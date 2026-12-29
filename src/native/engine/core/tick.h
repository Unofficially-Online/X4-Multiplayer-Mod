/* Tick: the simulation step rate and the pacing of steps to real time, shared by both gates.
 * Every admitted step advances game and real time by exactly dt = 1/hz, the same bits on every client.
 * Pacing holds a step that came early, so the world runs at real time; it changes no simulated value.
 * Turn on: native_gate_tick_hz = 30 (session default, any whole rate 20..60); native_gate_tick_pace (on).
 * Limits: the relay must run the same rate (--tick-hz); counts in ticks stay counts in ticks.
 * History: docs/native/history/tick.md */

#ifndef X4MP_RUST_TICK /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   gate_tick_configure(hz, pace, started)   gate.tick_rate: the UI thread, before gate.boot
 *   gate_tick_dt(), gate_step_dt()           every module with a per-step deadline or step length
 *   gate_tick_hz_valid(hz)                   core/gate.c, session/join/join.h, core/tick_rate.h
 *   gate_pace_wait()                         gate_step: the main thread, after the permit and the report
 *   gate_pace_deadline / _peek / _slip       gate_pace_wait; the render-only frames (time before a step)
 *   gate_sim_begin(), gate_sim_end()         the pathing kick, the mass traffic's wait hook (sim thread)
 *   gate_wait_pause(&since)                  the Gravidar and mass traffic waits, between looks at a flag */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_tick_hz     30 (any whole rate 20..60; the gate's own default is 60)
 *   native_gate_tick_pace   default on */
#pragma once
#include <math.h>
#include <stdint.h>
#include "core/tick/types.h"

/* ---- Rate ---- */

static unsigned gate_tick_hz =
        GATE_TICK_HZ_DEFAULT; /* the rate of the step that runs now (core/tick_rate.h may change it at a step) */
static unsigned gate_tick_base = GATE_TICK_HZ_DEFAULT; /* the configured one, the session's start rate */
static int gate_tick_pace;
/* dt = 1/hz is one double division, the same bits on every client for any whole rate. */
static int gate_tick_hz_valid(unsigned hz) {
    return hz >= GATE_TICK_HZ_MIN && hz <= GATE_TICK_HZ_MAX;
}
static double gate_tick_dt(void) {
    return 1.0 / (double)gate_tick_hz;
}
/* SETA's speed factor of the step that runs now (session/seta.h), 1 without SETA: game time is
 * gate_step_dt(). */
static __attribute__((unused)) double gate_step_speed = 1.0;
static __attribute__((unused)) double gate_step_dt(void) {
    return gate_tick_dt() * gate_step_speed;
}
/* Before the start only; afterwards (a reloaded UI state) only the same values pass. */
static int gate_tick_configure(double hz, double pace, int started) {
    if (!isfinite(hz) || floor(hz) != hz || hz < 1 || hz > 1000 || !gate_tick_hz_valid((unsigned)hz) ||
        (pace != 0 && pace != 1)) {
        return 0;
    }
    if (started) {
        return gate_tick_base == (unsigned)hz && gate_tick_pace == (int)pace;
    }
    gate_tick_hz = gate_tick_base = (unsigned)hz;
    gate_tick_pace = (int)pace;
    return 1;
}

/* ---- Simulation clock ---- */

/* The simulation thread's frame, from its pathing kick to its next wait for FrameTick: is the simulation the
 * limit? */
static LARGE_INTEGER gate_sim_started;
static uint64_t gate_sim_us;
static __attribute__((unused)) void gate_sim_begin(void) {
    QueryPerformanceCounter(&gate_sim_started);
}
static __attribute__((unused)) void gate_sim_end(void) {
    LARGE_INTEGER now, f;
    if (!gate_sim_started.QuadPart) {
        return;
    }
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&f);
    gate_sim_us =
            f.QuadPart ? (uint64_t)((now.QuadPart - gate_sim_started.QuadPart) * 1000000 / f.QuadPart) : 0;
    gate_sim_started.QuadPart = 0;
}

/* ---- Pacing (pure deadline math, in the performance counter's unit) ---- */

static gate_pace_state gate_pace;
/* A half-open range of local step numbers. Zero endpoints leave the debt off. */
static uint64_t gate_pace_debt_from, gate_pace_debt_to;
static __attribute__((unused)) void gate_pace_debt_note(uint64_t tick) {
    gate_pace.debt_on = tick >= gate_pace_debt_from && tick < gate_pace_debt_to;
    if (!gate_pace.debt_on) {
        gate_pace.debt = 0;
    }
}
static uint64_t gate_pace_us, gate_pace_sum_us;
/* When the next step's inputs were first held, 0 unknown: set by presentation/render/render_frames.h. */
static int64_t gate_pace_inputs_at;
/* Inputs held after the deadline move the origin once by the difference plus a cushion: the clock takes their
 * phase. They come late when the connection's delay grew, and whenever another PC had a slow step: what the clock
 * lost is owed (debt_on) and paid back by the next steps (24 Dec: without it the PC that waited stayed behind for
 * good and held the slow one back too: 2 to 8 % of the clock in four measured games). */
/* The plan moves, and with it how long before their time the last inputs were there. */
static void gate_pace_shift(gate_pace_state *p, int64_t by) {
    p->origin += by;
    p->lead_low += by;
    p->lead_before += by;
}
/* The clock lost this much against real time and shall make it up. */
static void gate_pace_owe(gate_pace_state *p, int64_t behind, int64_t freq) {
    if (!p->debt_on) {
        return;
    }
    const int64_t most = freq * GATE_PACE_OWED_MS / 1000;
    p->debt += behind;
    ++p->debt_made;
    if (p->debt > most) {
        p->debt = most;
        ++p->debt_dropped;
    }
}
static int gate_pace_slip(gate_pace_state *p, int64_t inputs_at, int64_t freq, unsigned hz) {
    if (!p->origin || !inputs_at || !hz) {
        return 0;
    }
    const int64_t deadline = p->origin + (int64_t)(p->count + 1) * freq / (int64_t)hz;
    if (inputs_at <= deadline || inputs_at - deadline > freq * GATE_PACE_CATCHUP_MS / 1000) {
        return 0;
    }
    const int64_t slip = inputs_at - deadline + freq * GATE_PACE_SLIP_CUSHION_US / 1000000;
    gate_pace_shift(p, slip);
    ++p->slips;
    p->slipped += slip;
    gate_pace_owe(p, slip, freq);
    return 1;
}
/* The next step pays back a part of what the clock owes, before gate_pace_deadline: a twentieth of its length at
 * most, and only what its inputs and those of the last steps left over (inputs_at: held at a look after one that
 * missed them; 0: there at the first look, in time however late the look). So a connection that brings them no
 * sooner, or not evenly, leaves the debt open and the steps even. The part paid. */
static int64_t gate_pace_pay(gate_pace_state *p, int64_t inputs_at, int64_t now, int64_t freq, unsigned hz) {
    if (!p->origin || !hz) {
        return 0;
    }
    const int64_t deadline = p->origin + (int64_t)(p->count + 1) * freq / (int64_t)hz;
    if (++p->lead_steps % GATE_PACE_LEAD_STEPS == 0) {
        p->lead_before = p->lead_low;
        p->lead_low = INT64_MAX / 4;
    }
    if (inputs_at) {
        const int64_t lead = deadline - inputs_at - freq * GATE_PACE_SLIP_CUSHION_US / 1000000;
        p->lead_low = lead < p->lead_low ? lead : p->lead_low;
    }
    const int64_t least = p->lead_low < p->lead_before ? p->lead_low : p->lead_before;
    int64_t pay = freq / (int64_t)hz / GATE_PACE_PAY_PART;
    pay = pay < p->debt ? pay : p->debt;
    pay = pay < least ? pay : least;
    pay = pay < deadline - now ? pay : deadline - now;
    if (pay <= 0) {
        return 0;
    }
    gate_pace_shift(p, -pay);
    p->debt -= pay;
    p->debt_paid += pay;
    ++p->debt_steps;
    return pay;
}
/* The time to hold until, or 0: the first frame sets the origin; a frame past the catch-up limit sets it
 * again. */
static int64_t gate_pace_deadline(gate_pace_state *p, int64_t now, int64_t freq, unsigned hz) {
    if (!p->origin) {
        p->origin = now;
        p->count = 0;
        p->debt = 0;
        return 0;
    }
    ++p->count;
    const int64_t deadline = p->origin + (int64_t)p->count * freq / (int64_t)hz;
    if (now - deadline > freq * GATE_PACE_CATCHUP_MS / 1000) {
        if (now - deadline > freq * GATE_PACE_OWED_MS / 1000) {
            p->debt = 0; /* a stop of the session: nothing to make up */
        } else {
            gate_pace_owe(p, now - deadline, freq);
        }
        gate_pace_shift(p, now - deadline);
        p->origin = now;
        p->count = 0;
        ++p->rebases;
        return 0;
    }
    if (now >= deadline) {
        return 0;
    }
    ++p->holds;
    return deadline;
}
/* The deadline the next gate_pace_deadline call would hold until, without taking it; 0 when it holds nothing.
 */
static __attribute__((unused)) int64_t gate_pace_peek(const gate_pace_state *p, int64_t now, int64_t freq,
                                                      unsigned hz) {
    if (!p->origin || !hz) {
        return 0;
    }
    int64_t deadline = p->origin + (int64_t)(p->count + 1) * freq / (int64_t)hz;
    if (now - deadline > freq * GATE_PACE_CATCHUP_MS / 1000) {
        return 0;
    }
    if (p->debt > 0 && deadline > now) {
        const int64_t most = freq / (int64_t)hz / GATE_PACE_PAY_PART;
        const int64_t pay = p->debt < most ? p->debt : most;
        deadline = pay < deadline - now ? deadline - pay : now;
    }
    return deadline;
}

/* ---- Waiting (platform) ---- */

#ifdef _WIN32
/* A high-resolution timer where the system has one, else a short Sleep only when it cannot overshoot much. */
static void gate_pace_nap(int64_t left_us) {
    static HANDLE timer;
    static int tried;
    if (!tried) {
        tried = 1;
        timer = CreateWaitableTimerExW(NULL, NULL, 0x00000002u /* CREATE_WAITABLE_TIMER_HIGH_RESOLUTION */,
                                       0x1F0003u /* TIMER_ALL_ACCESS */);
    }
    if (left_us <= GATE_PACE_SPIN_US) {
        YieldProcessor();
        return;
    }
    if (timer) {
        LARGE_INTEGER due;
        due.QuadPart = -(LONGLONG)(left_us - GATE_PACE_SPIN_US) * 10;
        if (SetWaitableTimer(timer, &due, 0, NULL, NULL, FALSE)) {
            WaitForSingleObject(timer, 100);
            return;
        }
    }
    if (left_us > 20000) {
        Sleep(1);
    } else {
        SwitchToThread();
    }
}
/* Between two looks at another thread's ready flag: pause and yield, then short naps on a high-resolution
 * timer (one per thread), then Sleep(1). Naps keep the wait near the pass's end without spinning a core. */
static __attribute__((unused)) _Thread_local HANDLE gate_wait_timer;
static __attribute__((unused)) _Thread_local int gate_wait_timer_tried;
static __attribute__((unused)) void gate_wait_pause(const LARGE_INTEGER *since) {
    LARGE_INTEGER now, f;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&f);
    const int64_t us = f.QuadPart ? (int64_t)((now.QuadPart - since->QuadPart) * 1000000 / f.QuadPart)
                                  : GATE_WAIT_SPIN_US;
    if (us < GATE_WAIT_YIELD_US) {
        for (unsigned i = 0; i < 64; i++) {
            YieldProcessor();
        }
        SwitchToThread();
        return;
    }
    if (us < GATE_WAIT_SPIN_US) {
        if (!gate_wait_timer_tried) {
            gate_wait_timer_tried = 1;
            gate_wait_timer = CreateWaitableTimerExW(NULL, NULL,
                                                     0x00000002u /* CREATE_WAITABLE_TIMER_HIGH_RESOLUTION */,
                                                     0x1F0003u /* TIMER_ALL_ACCESS */);
        }
        LARGE_INTEGER due;
        due.QuadPart = -(LONGLONG)GATE_WAIT_NAP_US * 10;
        if (gate_wait_timer && SetWaitableTimer(gate_wait_timer, &due, 0, NULL, NULL, FALSE)) {
            WaitForSingleObject(gate_wait_timer, 10);
            return;
        }
        SwitchToThread();
        return;
    }
    Sleep(1);
}
#else
static void gate_pace_nap(int64_t left_us) {
    if (left_us <= GATE_PACE_SPIN_US) {
        __builtin_ia32_pause();
        return;
    }
    struct timespec pause = {0, (long)(left_us - GATE_PACE_SPIN_US) * 1000};
    nanosleep(&pause, NULL);
}
#endif

/* ---- Pacing wait ---- */

/* On the gate's thread, after the permit, before FrameTick. */
static void gate_pace_wait(void) {
    gate_pace_us = 0;
    if (!gate_tick_pace) {
        return;
    }
    LARGE_INTEGER now, start, f;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&now);
    start = now;
    if (gate_pace_inputs_at) {
        gate_pace_slip(&gate_pace, gate_pace_inputs_at, f.QuadPart, gate_tick_hz);
    }
    gate_pace_pay(&gate_pace, gate_pace_inputs_at, now.QuadPart, f.QuadPart, gate_tick_hz);
    gate_pace_inputs_at = 0;
    int64_t deadline = gate_pace_deadline(&gate_pace, now.QuadPart, f.QuadPart, gate_tick_hz);
    if (!deadline) {
        return;
    }
    while (now.QuadPart < deadline) {
        gate_pace_nap((deadline - now.QuadPart) * 1000000 / f.QuadPart);
        QueryPerformanceCounter(&now);
    }
    gate_pace_us = (uint64_t)((now.QuadPart - start.QuadPart) * 1000000 / f.QuadPart);
    gate_pace_sum_us += gate_pace_us;
}
#else
#include "core/tick/rust.h"
#endif
#include "core/tick_rate.h" /* the dynamic step rate (native_gate_tick_dynamic) */
#ifndef X4MP_RUST_TICK

#ifdef X4MP_RUST_SHELL_CHECK
#include "core/tick/rust_check.h"
#endif
#endif
