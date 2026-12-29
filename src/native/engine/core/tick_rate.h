/* Tick rate: the dynamic step rate: the relay changes the step rate in play, on every client at one step.
 * It decides from the clients' load reports (NGLOAD); each change is an entry: epoch, first step, rate.
 * A client applies an entry at its step, after the pace hold and before FrameTick.
 * Turn on: native_gate_tick_dynamic = '20:60' (session default; relay --tick-dynamic); off with Linux.
 * Limits: Windows gate only; not with peer links or wire crypto; any entry error stops the session (232).
 * History: docs/native/history/tick_rate.md */

#ifndef X4MP_RUST_TICK_RATE /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Every permit carries the newest entry the relay held when it issued the permit, frozen with it: a field
 * ~E.N.H after the window (protocol 4) or after the mask (protocol 5); none before the first entry.
 * The relay announces step N at least TRATE_LEAD steps ahead, one entry at a time. At step N each client
 * writes the dt word, sets the rate, rebases the pace origin and calls the presentation hook
 * (TRATE_SWITCHED).
 * Twice a second each client reports its load:
 * NGLOAD|1|token|slot|tick|mean_busy_us|steps|max_busy_us|hz|frame_us. */

/* Entry points (the main thread unless named).
 *   trate_configure(lo, hi, started)       gate.tick_dynamic: the UI thread, before the start
 *   trate_field(s, n, &e), trate_note()    the permit parsers (core/net/lookahead.h, core/net/adaptive.h)
 *   trate_step(tick, freq), trate_count()  gate_step: after the pace hold, before FrameTick
 *   gate_tick_dt_at(tick)                  the own ship's path ahead (own_predict, own_solver)
 *   trate_load_note(), trate_load_report() each step's start; the gate's waits (NGLOAD)
 *   trate_test_configure(), trate_test_due()   the test load (native_gate_tick_test_load)
 *   trate_reset()                          the gate's start
 *   trate_status(out, size)                gate.tick_dynamic_status(): the TICK_DYNAMIC row */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_tick_dynamic     '20:60' (needs native_gate_lookahead; not with peer links or wire crypto)
 *   native_gate_tick_test_load   test only, default off
 *   Stop TRATE_STOP_REASON (232), why in trate_why: not_armed, entry_invalid, entry_copy, join_rate, epoch,
 *   in_flight, entry_late, missed, dt_word. */
#ifndef LOCKSTEP_TICK_RATE_H
#define LOCKSTEP_TICK_RATE_H
#include <stdint.h>
#include <stdio.h>
#include <string.h>

/* ---- Constants and state (the main thread; armed, min and max by the UI thread before the start) ---- */

#include "core/tick_rate/types.h"
static int trate_armed; /* gate.tick_dynamic(min, max) */
static unsigned trate_min, trate_max;
static trate_entry trate_ring[TRATE_RING];
static uint64_t trate_epoch; /* the newest entry held (0: none, the configured rate) */
static int trate_pending; /* the newest entry is not applied yet */
static int trate_fresh; /* a hot joiner: its first entry may have any epoch */
static uint64_t trate_switches, trate_last_tick, trate_entries_seen, trate_copies;
static unsigned trate_last_from, trate_last_to, trate_hz_lo, trate_hz_hi;
static const char *trate_why = "none";
/* The platform's dt write: 1 when the dt word holds 1/hz (the Windows gate; NULL in tests without an image).
 */
static __attribute__((unused)) int (*trate_write_dt)(unsigned hz);
/* Load: the last FrameTick start, the window's sums, the last report. */
static int64_t trate_load_last, trate_load_since;
static uint64_t trate_load_sum_us, trate_load_n, trate_load_max_us, trate_load_reports, trate_load_stalls;
/* The session clock in millionths of a start-rate step: each step adds start rate / its rate (exact
 * integers). */
static uint64_t trate_units;
/* Test load. */
static unsigned trate_test_ms;
static uint64_t trate_test_from, trate_test_to, trate_test_steps;

/* ---- Arming ---- */

/* Both valid rates, min <= max, and the configured rate within them; after the start only the same values. */
static __attribute__((unused)) int trate_configure(double lo, double hi, int started) {
    if (!(lo >= 1 && lo <= 1000 && hi >= 1 && hi <= 1000 && lo == (double)(unsigned)lo &&
          hi == (double)(unsigned)hi)) {
        return 0;
    }
    const unsigned a = (unsigned)lo, b = (unsigned)hi;
    if (!gate_tick_hz_valid(a) || !gate_tick_hz_valid(b) || a > b || gate_tick_base < a ||
        gate_tick_base > b) {
        return 0;
    }
    if (started) {
        return trate_armed && trate_min == a && trate_max == b;
    }
    trate_armed = 1;
    trate_min = a;
    trate_max = b;
    trate_hz_lo = trate_hz_hi = gate_tick_hz;
    return 1;
}
static __attribute__((unused)) void trate_reset(void) {
    trate_armed = 0;
    trate_min = trate_max = 0;
    memset(trate_ring, 0, sizeof(trate_ring));
    trate_epoch = 0;
    trate_pending = trate_fresh = 0;
    trate_switches = trate_last_tick = trate_entries_seen = trate_copies = 0;
    trate_last_from = trate_last_to = trate_hz_lo = trate_hz_hi = 0;
    trate_why = "none";
    trate_load_last = trate_load_since = 0;
    trate_load_sum_us = trate_load_n = trate_load_max_us = trate_load_reports = trate_load_stalls = 0;
    trate_units = 0;
    trate_test_ms = 0;
    trate_test_from = trate_test_to = trate_test_steps = 0;
}

/* ---- Permit entries (receive time) ---- */

/* Canonical decimal (no leading zero) at s[0..n): digits used, 0 none. */
static __attribute__((unused)) size_t trate_decimal(const char *s, size_t n, uint64_t *out) {
    size_t i = 0;
    uint64_t v = 0;
    for (; i < n && s[i] >= '0' && s[i] <= '9'; i++) {
        const unsigned d = (unsigned)(s[i] - '0');
        if ((i && s[0] == '0') || v > (UINT64_MAX - d) / 10) {
            return 0;
        }
        v = v * 10 + d;
    }
    if (i) {
        *out = v;
    }
    return i;
}
/* The permit's rate field at s[0..n): 0 none (epoch 0), its length when it is ~E.N.H, -1 malformed. */
static __attribute__((unused)) int trate_field(const char *s, size_t n, trate_entry *e) {
    memset(e, 0, sizeof(*e));
    if (!n || s[0] != '~') {
        return 0;
    }
    uint64_t v[3] = {0, 0, 0};
    size_t at = 1;
    for (unsigned i = 0; i < 3; i++) {
        if (i) {
            if (at >= n || s[at] != '.') {
                return -1;
            }
            ++at;
        }
        const size_t d = trate_decimal(s + at, n - at, &v[i]);
        if (!d) {
            return -1;
        }
        at += d;
    }
    if (!v[0] || !v[1] || v[2] > 1000 || at > 64) {
        return -1;
    }
    e->epoch = v[0];
    e->start = v[1];
    e->hz = (unsigned)v[2];
    return (int)at;
}
/* A permit's entry against the entries held (completed: the last step this client ran).
 * 0 held or adopted, else TRATE_STOP_REASON with trate_why. */
static __attribute__((unused)) unsigned trate_note(const trate_entry *e, uint64_t completed) {
    if (!e->epoch) {
        return 0;
    }
    if (!trate_armed) {
        trate_why = "not_armed";
        return TRATE_STOP_REASON;
    }
    if (!gate_tick_hz_valid(e->hz) || e->hz < trate_min || e->hz > trate_max || !e->start) {
        trate_why = "entry_invalid";
        return TRATE_STOP_REASON;
    }
    ++trate_entries_seen;
    if (e->epoch <= trate_epoch && !trate_fresh) {
        if (trate_epoch - e->epoch < TRATE_RING) {
            const trate_entry *held = &trate_ring[e->epoch % TRATE_RING];
            if (held->epoch != e->epoch) {
                return 0; /* a joiner never held it (its first entry was a later one) */
            }
            if (held->start != e->start || held->hz != e->hz) {
                trate_why = "entry_copy";
                return TRATE_STOP_REASON;
            }
            ++trate_copies;
        }
        return 0;
    }
    if (trate_fresh) {
        trate_fresh = 0;
        if (e->start <=
            completed) { /* in force at the joiner's first step: it must be the rate its package holds */
            if (e->hz != gate_tick_hz) {
                trate_why = "join_rate";
                return TRATE_STOP_REASON;
            }
            trate_ring[e->epoch % TRATE_RING] = *e;
            trate_epoch = e->epoch;
            trate_pending = 0;
            return 0;
        }
    } else {
        if (e->epoch != trate_epoch + 1) {
            trate_why = "epoch";
            return TRATE_STOP_REASON;
        }
        if (trate_pending) {
            trate_why = "in_flight";
            return TRATE_STOP_REASON;
        }
        if (e->start <= completed) {
            trate_why = "entry_late";
            return TRATE_STOP_REASON;
        }
    }
    trate_ring[e->epoch % TRATE_RING] = *e;
    trate_epoch = e->epoch;
    trate_pending = 1;
    return 0;
}
/* Hot-join (X4MJ JOIN_SEC_ADAPT): snapshot live dynamic tick-rate state at save tick T. */
static __attribute__((unused)) void trate_join_snapshot(uint64_t *epoch, uint64_t *start, unsigned *hz,
                                                        int *armed, int *pending) {
    *armed = trate_armed ? 1 : 0;
    *pending = trate_pending ? 1 : 0;
    *hz = gate_tick_hz;
    *epoch = trate_epoch;
    *start = trate_epoch ? trate_ring[trate_epoch % TRATE_RING].start : 0;
}
/* Hot-join admission: restore the session's live dynamic tick-rate epoch at save tick T. 1 accepted, 0 refused. */
static __attribute__((unused)) int trate_join_adopt(uint64_t epoch, uint64_t start, unsigned hz, int pending) {
    if (!trate_armed || !gate_tick_hz_valid(hz) || hz < trate_min || hz > trate_max) {
        return 0;
    }
    if (!epoch) {
        trate_epoch = 0;
        trate_pending = 0;
        trate_fresh = 0;
        return 1;
    }
    if (!start) {
        return 0;
    }
    trate_pending = trate_fresh = 0;
    /* A change on its way: hz is step T's rate, not the one it brings. Every permit up to its step carries it
     * whole, and it is taken from there as the others took it. */
    if (pending) {
        trate_epoch = epoch - 1;
        return 1;
    }
    trate_entry e = {epoch, start, hz};
    trate_ring[epoch % TRATE_RING] = e;
    trate_epoch = epoch;
    return 1;
}

/* ---- Applying an entry ---- */

/* The dt of a step: the pending entry's rate from its step on, the last switch's old rate before it, else
 * today's. */
static __attribute__((unused)) double gate_tick_dt_at(uint64_t tick) {
    if (trate_pending) {
        const trate_entry *e = &trate_ring[trate_epoch % TRATE_RING];
        if (tick >= e->start) {
            return 1.0 / (double)e->hz;
        }
    }
    if (trate_switches && tick < trate_last_tick && trate_last_from) {
        return 1.0 / (double)trate_last_from;
    }
    return gate_tick_dt();
}
/* The pace schedule from the deadline just held at the old rate: the next deadline is one new step later.
 * Pure. */
static __attribute__((unused)) void gate_pace_rebase(gate_pace_state *p, int64_t freq, unsigned old_hz) {
    if (!p->origin || !old_hz) {
        return;
    }
    p->origin += (int64_t)p->count * freq / (int64_t)old_hz;
    p->count = 0;
}
#ifndef TRATE_SWITCHED
#define TRATE_SWITCHED(from, to) ((void)(from), (void)(to))
#endif
/* gate_step, before step tick's FrameTick, after its pace hold: the pending entry when tick is its step. 0,
 * or the stop. */
static __attribute__((unused)) unsigned trate_step(uint64_t tick, int64_t freq) {
    if (!trate_pending) {
        return 0;
    }
    const trate_entry *e = &trate_ring[trate_epoch % TRATE_RING];
    if (tick < e->start) {
        return 0;
    }
    if (tick > e->start) {
        trate_why = "missed";
        return TRATE_STOP_REASON;
    }
    trate_pending = 0;
    if (e->hz == gate_tick_hz) {
        return 0;
    }
    const unsigned from = gate_tick_hz;
    if (trate_write_dt && !trate_write_dt(e->hz)) {
        trate_why = "dt_word";
        return TRATE_STOP_REASON;
    }
    gate_pace_rebase(&gate_pace, freq, from);
    gate_tick_hz = e->hz;
    ++trate_switches;
    trate_last_tick = tick;
    trate_last_from = from;
    trate_last_to = e->hz;
    if (e->hz < trate_hz_lo) {
        trate_hz_lo = e->hz;
    }
    if (e->hz > trate_hz_hi) {
        trate_hz_hi = e->hz;
    }
    TRATE_SWITCHED(from, e->hz);
    return 0;
}
/* Every step, after trate_step: the session clock. */
static __attribute__((unused)) void trate_count(void) {
    if (gate_tick_hz) {
        trate_units += (uint64_t)gate_tick_base * 1000000u / gate_tick_hz;
    }
}

/* ---- Load reports (advisory, never part of the simulation) ---- */

/* One step's start (performance counter) with the idle time before it (pace hold, permit wait, midstep
 * MoveWorker). */
static __attribute__((unused)) void trate_load_note(int64_t at, int64_t freq, uint64_t idle_us) {
    if (!trate_armed || freq <= 0) {
        return;
    }
    if (trate_load_last && at > trate_load_last) {
        const uint64_t period = (uint64_t)((at - trate_load_last) * 1000000 / freq);
        if (period > TRATE_STALL_US) {
            ++trate_load_stalls;
        } else {
            const uint64_t busy = period > idle_us ? period - idle_us : 0;
            trate_load_sum_us += busy;
            ++trate_load_n;
            if (busy > trate_load_max_us) {
                trate_load_max_us = busy;
            }
        }
    }
    if (!trate_load_since) {
        trate_load_since = at;
    }
    trate_load_last = at;
}
/* The load report when one is due (twice a second, with steps in it): its text into out, else 0. Resets the
 * window. */
static __attribute__((unused)) int trate_load_report(char *out, size_t capacity, int64_t now, int64_t freq,
                                                     const char *token, unsigned slot, uint64_t tick,
                                                     uint64_t frame_us) {
    if (!trate_armed || freq <= 0 || !trate_load_since ||
        (now - trate_load_since) * 1000000 / freq < (int64_t)TRATE_LOAD_US || !trate_load_n) {
        return 0;
    }
    int n = snprintf(out, capacity, "NGLOAD|1|%s|%u|%llu|%llu|%llu|%llu|%u|%llu", token, slot,
                     (unsigned long long)tick, (unsigned long long)(trate_load_sum_us / trate_load_n),
                     (unsigned long long)trate_load_n, (unsigned long long)trate_load_max_us, gate_tick_hz,
                     (unsigned long long)frame_us);
    trate_load_since = now;
    trate_load_sum_us = trate_load_n = trate_load_max_us = 0;
    if (n <= 0 || (size_t)n >= capacity) {
        return 0;
    }
    ++trate_load_reports;
    return n;
}

/* ---- Test load ---- */

/* Before the start; afterwards only the same values. */
static __attribute__((unused)) int trate_test_configure(double ms, double from, double to, int started) {
    if (!(ms >= 0 && ms <= TRATE_TEST_MS_MAX && from >= 1 && to >= from && ms == (double)(unsigned)ms)) {
        return 0;
    }
    if (started) {
        return trate_test_ms == (unsigned)ms && trate_test_from == (uint64_t)from &&
               trate_test_to == (uint64_t)to; /* the UI reloaded */
    }
    trate_test_ms = (unsigned)ms;
    trate_test_from = (uint64_t)from;
    trate_test_to = (uint64_t)to;
    return 1;
}
static __attribute__((unused)) int trate_test_due(uint64_t tick) {
    return trate_test_ms && tick >= trate_test_from && tick < trate_test_to;
}

/* ---- Status row ---- */

static __attribute__((unused)) int trate_status(char *out, size_t capacity) {
    const trate_entry *e = trate_epoch ? &trate_ring[trate_epoch % TRATE_RING] : NULL;
    int n = snprintf(
            out, capacity,
            "dynamic=%d min=%u max=%u hz=%u epoch=%llu pending=%s%llu:%u switches=%llu last=%llu:%u->%u "
            "lo=%u hi=%u entries=%llu copies=%llu load_reports=%llu stalls=%llu test_steps=%llu why=%s",
            trate_armed, trate_min, trate_max, gate_tick_hz, (unsigned long long)trate_epoch,
            trate_pending ? "" : "-", (unsigned long long)(trate_pending && e ? e->start : 0),
            trate_pending && e ? e->hz : 0u, (unsigned long long)trate_switches,
            (unsigned long long)trate_last_tick, trate_last_from, trate_last_to, trate_hz_lo, trate_hz_hi,
            (unsigned long long)trate_entries_seen, (unsigned long long)trate_copies,
            (unsigned long long)trate_load_reports, (unsigned long long)trate_load_stalls,
            (unsigned long long)trate_test_steps, trate_why);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#endif
#else
#include "core/tick_rate/rust.h"
#endif
