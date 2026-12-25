/* SETA by vote: X4's time acceleration for every player, at the same speed on every PC.
 * X4 ramps SETA by each PC's own real time in float, so the speed and the game time would part.
 * Each player votes with X4's own SETA key; when the session's rule is met the gate ramps the speed in ticks.
 * Turn on: native_gate_seta = 'all' (default) | 'majority' | 'host' | false; needs the stock slots and the UI
 * replay's travel family. Limits: Windows gate only; a join waits until the speed is at rest. Stop 243.
 * History: docs/native/history/seta.md (the reading of X4 and the design: docs/SETA.md) */

#ifndef X4MP_RUST_SETA /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * At every step boundary the gate reads every present player's activity and decides the speed by the rule.
 * The speed ramps up in 2.5 s and down in 0.5 s of ticks, as X4's own ramps, by smoothstep in double.
 * Any cancel ends every vote: X4 interrupting a voter, a voter turning it off, a player joining or
 * leaving, a client that stood still a second, and the first step of a session whose save holds votes.
 * Six of X4's calls go to stubs of ours: the player's SETA step, its start and ramp down, two cancels and
 * MD's availability test. */

/* Entry points (callers in core/gate.c unless named).
 * The gate.* methods are in session/lua/seta_lua.h.
 *   seta_arm(rule, skip)          gate.seta: frame thread, after the stock slots and UI replay, before tick 1
 *   seta_step(t)                  each step boundary, main thread, the MoveWorker joined, before FrameTick
 *   seta_check()                  every gate tick: our sites in place, reduced speed mode off, else stop 243
 *   seta_speed_ok()               stop 3: the speed word is what the gate wrote (or 1.0 after a noted cancel)
 *   seta_restore()                at the stop: X4's bytes back, a speed the gate wrote back to normal
 *   seta_frame_text(out, size)    players/slots/pilot_stock.h: the |V part of the per-tick receipt
 *   seta_may_start(player)        presentation/ui/replay/ui_replay.h: the adapter's SETA start for slots 2..N
 *   seta_start_kept, seta_take, seta_told   sector loading on (seta/own_tell.h): players/input/pilot_stock.h and
 *                                 ui_replay ask before a start, the record carries and brings an interruption
 *   seta_at_rest()                session/join/join.h: a join save waits for normal speed
 *   seta_overlaps / seta_unpatch_copy   core/gate.c fp_patch_view: other pins read X4's own bytes
 *   seta_status(out, size)        gate.seta_status: the SETA row; gate.seta_state: the HUD's values
 *   seta_frame, seta_enter, seta_leave, seta_cancel, seta_md_available
 *                                 called by X4 through our stubs */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_seta     'all' (D.ON) | 'majority' | 'host' | false (every start refused); true = 'all'.
 *                        tools/build_play_overlay.py sets it from --seta, false for the Linux gate.
 *   native_gate_parked   a parked host never votes (with the server slot: the skip mask of gate.seta)
 * Stop reason: SETA_STOP_REASON 243 (a site lost, reduced speed mode, a failure). */

/* ---- X4's code ---- */

#include "session/seta/types.h"

/* ---- Test seams and state ---- */

static seta_cond_fn seta_cond_test; /* tests: in place of X4's conditions */
static seta_cancel_fn seta_cancel_test; /* tests: in place of X4's cancel */
static void (*seta_stop_test)(unsigned k, void *player); /* tests: in place of ending a player's activity */
static seta_charged_fn seta_charged_test; /* tests: in place of X4's 'activitycharged' */
static int seta_charged; /* the simulation's: slot 1 told md/modes.xml that SETA runs at full speed */
static int seta_restored;
static const char *seta_why = "off";
static volatile LONG64 seta_failures;
/* The boundary's state (main thread) and what the simulation notes for it (the MoveWorker; read at the boundary). */
static double seta_speed = 1.0, seta_written = 1.0, seta_ramp_from = 1.0, seta_ramp_to = 1.0;
static uint64_t seta_ramp_t0, seta_ramp_n;
static int seta_engaged, seta_present_seen;
static unsigned seta_present_mask, seta_request_mask, seta_veto;
static volatile LONG seta_cancel_mask; /* bit k-1: slot k interrupted in the last frame */
static volatile LONG seta_last_slot, seta_last_reason;
static volatile LONG64 seta_last_tick;
/* The session's rule (native_gate_seta, the host's choice, the same on every client): who has to ask. */
static const char *const seta_rule_names[5] = {"-", "all", "majority", "host", "off"};
static int seta_rule = SETA_RULE_ALL;
/* Slots present that never vote (bit k-1): a parked host (an X4 nobody plays) and a server slot, the same on
 * every client. They count for no rule; the host that decides is the lowest present slot not among them. */
static unsigned seta_skip;
/* Why the last cancel ended every vote (the HUD's line). */
static int seta_clear; /* decided at the boundary: every SETA activity ends in this step's frame */
static int seta_cause;
static unsigned seta_cause_mask;
static uint64_t seta_cause_tick, seta_clears;
static int (*seta_stall_test)(uint64_t t); /* tests: in place of the relay's stall mark */
static int seta_stall_at(uint64_t t); /* below: the release of tick t carried the relay's stall mark */
static uint64_t seta_steps, seta_fast_steps, seta_engages, seta_drops, seta_forced, seta_ramps;
static double seta_game_fast; /* game seconds the session ran at another speed than 1 */
static volatile LONG64 seta_frames, seta_checks, seta_interrupts, seta_x4_cancels, seta_enters, seta_leaves,
        seta_refused, seta_cond_faults, seta_md_asks;

/* ---- Players and slots ---- */

static int seta_fail(const char *why) {
    if (!strcmp(seta_why, "-") || !strcmp(seta_why, "armed")) {
        seta_why = why;
    }
    InterlockedIncrement64(&seta_failures);
    return 0;
}
/* The slot whose player this is (1: X4's own), 0 for any other player object. */
static unsigned seta_slot_of(const void *player) {
    if (!player) {
        return 0;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].player && (const void *)pslots[k].player == player) {
            return k;
        }
    }
    if (pslot_p1) {
        return (const void *)pslot_p1 == player ? 1u : 0u;
    }
    return (const void *)pnat_player() == player ? 1u : 0u;
}
static const unsigned char *seta_player(unsigned k) {
    if (k == 1) {
        return pslot_p1 ? pslot_p1 : pnat_player();
    }
    return k >= 2 && k <= PILOT_SLOTS ? pslots[k].player : NULL;
}
static unsigned seta_slot_total(void) {
    const unsigned n = pilot_armed && pilot_slot_count ? pilot_slot_count : wire_clients;
    return n < PILOT_SLOTS ? n : PILOT_SLOTS;
}
/* Slot k takes part in the step of tick t: its record applies at t (not absent, not dropped at t-delay). */
static int seta_present(unsigned k, uint64_t t) {
    if (!pilot_armed || !pilot_slot_count) {
        return k >= 1 && k <= wire_clients;
    }
    return k >= 1 && k <= pilot_slot_count && !pilot_slot_silent(k, t, pilot_delay);
}

/* ---- Ramps ---- */

/* The smoothstep from `from` to `to` after i of n ticks (pure, double; every client computes the same bits). */
static double seta_ramp_at(double from, double to, uint64_t i, uint64_t n) {
    if (!n || i >= n) {
        return to;
    }
    const double x = (double)i / (double)n, s = x * x * (3.0 - 2.0 * x);
    return from + (to - from) * s;
}
static uint64_t seta_ticks(double seconds) {
    const double t = seconds * (double)(gate_tick_hz ? gate_tick_hz : 30u);
    return t < 1.0 ? 1u : (uint64_t)(t + 0.5);
}
static volatile LONG seta_told_ends; /* own_tell.h */
static int seta_at_rest(void) {
    return seta_speed == 1.0 && !seta_ramp_n && !seta_engaged && !seta_veto &&
           !InterlockedCompareExchange(&seta_told_ends, 0, 0);
}

/* ---- X4's conditions ---- */

/* Sector loading on: the player's own PC judged the world around it before it sent the start (own_tell.h). */
static int seta_loading(void);
static int seta_of_world(int reason);

/* X4's conditions for a player (reason, 0 none, -1 a fault): check=0, and the notification the UI shows held
 * at none for the call, because reason 6 reads this client's UI. */
static int seta_conditions(void *player) {
    unsigned char *notes = NULL;
    uint32_t shown = 0;
    int masked = 0, reason = -1;
    if (!seta_cond_test && read_local(X4P(SETA_NOTES), &notes, 8) && notes &&
        read_local(notes + SETA_NOTES_SHOWN, &shown, 4) && shown) {
        const uint32_t none = 0;
        memcpy(notes + SETA_NOTES_SHOWN, &none, 4);
        masked = 1;
    }
    __try {
        reason = (seta_cond_test ? seta_cond_test : (seta_cond_fn)(void *)(X4P(SETA_COND)))(player, NULL, 0);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        reason = -1;
    }
    if (masked) {
        memcpy(notes + SETA_NOTES_SHOWN, &shown, 4);
    }
    if (reason < 0) {
        InterlockedIncrement64(&seta_cond_faults);
    }
    return reason;
}
/* md/modes.xml's own test before it sets SETA: the adapter's start for slots 2..N
 * (presentation/ui/replay/ui_replay.h). */
static int seta_may_start(const unsigned char *player) {
    if (!seta_armed || !player) {
        return 0;
    }
    if (seta_rule == SETA_RULE_OFF) {
        InterlockedIncrement64(&seta_refused);
        return 0;
    } /* the host switched SETA off */
    const int reason = seta_conditions((void *)player);
    if (reason && !(seta_loading() && seta_of_world(reason))) {
        InterlockedIncrement64(&seta_refused);
        return 0;
    }
    return 1;
}
/* MD's player.timewarp.available: asked as the frame asks the conditions; a fault is "not available". */
__attribute__((noinline)) static int seta_md_available(void *player, void *unused, unsigned char check) {
    (void)unused;
    (void)check;
    InterlockedIncrement64(&seta_md_asks);
    if (seta_rule == SETA_RULE_OFF) {
        InterlockedIncrement64(&seta_refused);
        return 1;
    } /* the host switched SETA off: "no SETA" */
    const int reason = seta_conditions(player);
    if (seta_loading() && seta_of_world(reason)) {
        return 0;
    }
    return reason < 0 ? 1 : reason;
}

/* ---- Interruptions ---- */

static void seta_note(unsigned k, int reason) {
    if (!k || k > PILOT_SLOTS) {
        return;
    }
    InterlockedOr(&seta_cancel_mask, (LONG)(1u << (k - 1)));
    InterlockedExchange(&seta_last_slot, (LONG)k);
    InterlockedExchange(&seta_last_reason, (LONG)reason);
    InterlockedExchange64(&seta_last_tick, (LONG64)stats.issued);
    InterlockedIncrement64(&seta_interrupts);
}
/* A requesting player's interruption: noted, and its activity ended as X4's cancel ends it (player 1: X4's activity
 * stop, md/modes.xml; players 2..N: the adapter's stop on its own player). */
static void seta_stop_activity(unsigned k, void *player) {
    if (seta_stop_test) {
        seta_stop_test(k, player);
        return;
    }
    if (k == 1) {
        if (uirep_fn.stop) {
            uirep_fn.stop(NULL, SETA_ACT, 1);
        } else {
            seta_fail("no_activity_stop");
        }
    } /* the UI replay's hooks are not in */
    else {
        uirep_set_activity(&pslots[k], 0);
    }
}
static void seta_interrupt(unsigned k, void *player, int reason) {
    seta_note(k, reason);
    if (seta_stop_test) {
        seta_stop_test(k, player);
        return;
    }
    if (k == 1) {
        if (uirep_fn.stop) {
            uirep_fn.stop(NULL, SETA_ACT, 1);
        } else {
            seta_fail("no_activity_stop");
        }
    } /* the UI replay's hooks are not in */
    else {
        uirep_set_activity(&pslots[k], 0);
    }
}

static int seta_votes(const unsigned char *player) {
    int activity = 0;
    return player && read_local(player + SETA_ACTIVITY, &activity, 4) && activity == SETA_ACT;
}
/* X4's own step tells md/modes.xml once its ramp is done ('activitycharged': the cockpit tint stops pulsing); here for
 * player 1 (MD's player) once the session's SETA runs at full speed, in its Move as X4's step does (sector loading
 * on: at the replay). */
static unsigned seta_book; /* own_tell.h */
static void seta_charge(void) {
    if (!seta_engaged) {
        seta_charged = 0;
    }
    if (seta_engaged && seta_speed == SETA_FACTOR && !seta_charged && !seta_clear &&
        (seta_loading() ? (int)(seta_book & 1u) : seta_votes(seta_player(1)))) {
        seta_charged = 1;
        (seta_charged_test ? seta_charged_test : (seta_charged_fn)(void *)(X4P(SETA_CHARGED)))(NULL,
                                                                                               SETA_ACT);
    }
}
#include "session/seta/own_tell.h"

/* ---- The stubs X4 calls ---- */

/* U::Player's Move, for every player object, in its slot's scope (players/player_timer.h). */
__attribute__((noinline)) static void seta_frame(void *player) {
    InterlockedIncrement64(&seta_frames);
    if (!seta_armed || !stats.active || !stats.issued || GetCurrentThreadId() != ui_thread) {
        return;
    }
    const unsigned k = seta_slot_of(player);
    int activity = 0;
    if (!k || !read_local((const unsigned char *)player + SETA_ACTIVITY, &activity, 4)) {
        return;
    }
    if (seta_loading()) {
        seta_own_judge(k, player, activity == SETA_ACT);
        return; /* the rest at the replay, on every PC (seta_end_votes) */
    }
    if (k == 1) {
        seta_charge();
    }
    if (activity != SETA_ACT) {
        /* majority and host: a player who has not voted still ends a running SETA when X4 says it is in danger (hit, under
         * fire: reasons 7 and 10); its other reasons (on foot, in a conversation...) are only the asking player's business */
        if (seta_non_voter_heard(k)) {
            InterlockedIncrement64(&seta_checks);
            const int reason = seta_conditions(player);
            if (seta_danger(reason)) {
                seta_note(k, reason);
            }
        }
        return;
    }
    if (seta_clear) {
        seta_stop_activity(k, player);
        return;
    } /* a cancel ends every vote: this step's frame ends this one */
    InterlockedIncrement64(&seta_checks);
    const int reason = seta_conditions(player);
    if (reason > 0) {
        seta_interrupt(k, player, reason);
    }
}
__attribute__((noinline)) static void seta_enter(void *player) {
    (void)player;
    InterlockedIncrement64(&seta_enters);
}
__attribute__((noinline)) static void seta_leave(void *player) {
    (void)player;
    InterlockedIncrement64(&seta_leaves);
}
/* X4's own cancels (game over, the STOP key): run as ever; when they changed the speed, the scope's player was
 * interrupted (its activity is ended by the cancel itself). */
__attribute__((noinline)) static void seta_cancel(void *player, int reason, void *unused,
                                                  unsigned char flag) {
    double before = 0, after = 0;
    read_local(X4P(SPEED_RVA), &before, 8);
    (seta_cancel_test ? seta_cancel_test : (seta_cancel_fn)(void *)(X4P(SETA_CANCEL)))(player, reason, unused,
                                                                                       flag);
    read_local(X4P(SPEED_RVA), &after, 8);
    InterlockedIncrement64(&seta_x4_cancels);
    if (seta_armed && memcmp(&before, &after, 8)) {
        const unsigned k = seta_slot_of(player);
        seta_note(k ? k : 1u, reason);
    }
}

/* ---- The speed at the step boundary ---- */

static void seta_ramp(uint64_t t, double to, uint64_t n) {
    seta_ramp_from = seta_speed;
    seta_ramp_to = to;
    seta_ramp_t0 = t - 1u;
    seta_ramp_n = n;
    ++seta_ramps;
}
static void seta_word_write(double value) {
    memcpy(X4P(SPEED_RVA), &value, 8);
}
static unsigned seta_count(unsigned mask) {
    unsigned n = 0;
    for (; mask; mask &= mask - 1u) {
        ++n;
    }
    return n;
}
/* The rule: whether these votes of the present players run SETA (the slots that never vote left out). */
static int seta_wants(unsigned present, unsigned voters) {
    const unsigned humans = present & ~seta_skip,
                   host = humans & (0u - humans); /* host: the lowest present slot that plays */
    voters &= humans;
    switch (seta_rule) {
        case SETA_RULE_ALL:
            return humans && voters == humans;
        case SETA_RULE_MAJORITY:
            return humans && 2u * seta_count(voters) > seta_count(humans);
        case SETA_RULE_HOST:
            return host && (voters & host);
        default:
            return 0;
    }
}
/* Main thread, the MoveWorker joined, before the FrameTick of the step of tick t (gate_step). */
static void seta_step(uint64_t t) {
    if (!seta_armed) {
        return;
    }
    const unsigned cancels = (unsigned)InterlockedExchange(&seta_cancel_mask, 0);
    unsigned present = 0, requests = 0;
    const unsigned n = seta_slot_total();
    for (unsigned k = 1; k <= n; k++) {
        if (!seta_present(k, t)) {
            continue;
        }
        present |= 1u << (k - 1);
        const unsigned char *p = seta_player(k);
        int a = 0;
        if (p && read_local(p + SETA_ACTIVITY, &a, 4) && a == SETA_ACT) {
            requests |= 1u << (k - 1);
        }
    }
    if (seta_loading()) { /* the votes the records told; a save's own ones at the first step */
        seta_book = (!seta_present_seen && t <= 1u ? requests : seta_book) & present;
        requests = seta_book;
    }
    seta_clear = 0;
    /* A cancel ends every vote (the session's rule, any mode): while SETA runs, X4's interruption of any player (its
     * conditions, the STOP key, game over) or a voter turning it off; at any time a player joining or leaving, a client
     * the relay saw fall behind, and the first step of a session whose save holds requests. Every SETA activity ends in
     * this step's frame (seta_frame); the requests that are still on until then are held (veto). */
    const int running = seta_engaged || seta_speed != 1.0;
    const unsigned joined = seta_present_seen ? present & ~seta_present_mask : 0u,
                   left = seta_present_seen ? seta_present_mask & ~present : 0u;
    const unsigned withdrew =
            seta_engaged ? seta_request_mask & present & ~requests & ~cancels & ~seta_veto : 0u;
    int cause = SETA_CAUSE_NONE;
    unsigned who = 0;
    if (!seta_present_seen && t <= 1u && requests) {
        cause = SETA_CAUSE_START;
        who = requests;
    } else if (left) {
        cause = SETA_CAUSE_LEFT;
        who = left;
    } else if (joined) {
        cause = SETA_CAUSE_JOINED;
        who = joined;
    } else if (seta_stall_at(t)) {
        cause = SETA_CAUSE_STALL;
        who = 0;
    } else if (running && cancels) {
        cause = SETA_CAUSE_INTERRUPT;
        who = cancels;
    } else if (withdrew) {
        cause = SETA_CAUSE_WITHDREW;
        who = withdrew;
    }
    if (cause != SETA_CAUSE_NONE && (running || requests)) {
        seta_clear = 1;
        if (seta_loading()) {
            InterlockedOr(&seta_told_ends, (LONG)((1u << n) - 1u)); /* at the next replay, on every PC */
        }
        ++seta_clears;
        seta_veto |= requests;
        seta_cause = cause;
        seta_cause_mask = who;
        seta_cause_tick = t;
        if (running) {
            seta_engaged = 0;
            if (cause == SETA_CAUSE_WITHDREW) {
                seta_ramp(t, 1.0, seta_ticks(SETA_DOWN_S));
                ++seta_drops;
            } /* X4's own ramp down */
            else {
                seta_speed = 1.0;
                seta_ramp_n = 0;
                ++seta_forced;
            } /* at once */
        }
    } else {
        seta_veto = (seta_veto | cancels) &
                    requests; /* an interrupted request counts again once its activity was off */
        const int want = seta_wants(present, requests & ~seta_veto);
        if (want != seta_engaged) {
            seta_engaged = want;
            if (want) {
                seta_ramp(t, SETA_FACTOR, seta_ticks(SETA_UP_S));
                ++seta_engages;
            } else {
                seta_ramp(t, 1.0, seta_ticks(SETA_DOWN_S));
                ++seta_drops;
            }
        }
    }
    seta_present_mask = present;
    seta_present_seen = 1;
    seta_request_mask = requests;
    if (seta_ramp_n) {
        const uint64_t i = t - seta_ramp_t0;
        seta_speed = seta_ramp_at(seta_ramp_from, seta_ramp_to, i, seta_ramp_n);
        if (i >= seta_ramp_n) {
            seta_ramp_n = 0;
        }
    }
    seta_word_write(seta_speed);
    seta_written = seta_speed;
    gate_step_speed = seta_speed;
    ++seta_steps;
    if (seta_speed != 1.0) {
        ++seta_fast_steps;
        seta_game_fast += gate_step_dt();
    }
}
/* The stall mark on tick t: a stock record that applies at t says its client stood still a second or more
 * (PSTK_FLAG_HITCH). Records are inputs every client holds alike, so every client cancels at t. */
static int seta_stall_at(uint64_t t) {
    if (seta_stall_test) {
        return seta_stall_test(t);
    }
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        if (!(pstk_slot_mask >> (k - 1) & 1u)) {
            continue;
        }
        const pstk_staged *e = &pstk_ring[k - 1][t % PSTK_RING];
        if (e->tick == t && e->length >= 2 && (e->bytes[1] & PSTK_FLAG_HITCH)) {
            return 1;
        }
    }
    return 0;
}
/* stop 3 (gate_sites_owned): the speed word as the gate left it (X4's own cancel may set normal speed in a frame). */
static int seta_speed_ok(void) {
    double w = 0;
    memcpy(&w, X4P(SPEED_RVA), 8);
    if (!seta_armed) {
        return w == 1.0;
    }
    return w == seta_written || (w == 1.0 && InterlockedCompareExchange(&seta_cancel_mask, 0, 0) != 0);
}

#include "session/seta/c_kept.h"

/* ---- Arm, check, restore ---- */

static void seta_reset(void) {
    seta_speed = seta_written = seta_ramp_from = seta_ramp_to = 1.0;
    seta_ramp_t0 = seta_ramp_n = 0;
    seta_engaged = seta_present_seen = 0;
    seta_present_mask = seta_request_mask = seta_veto = 0;
    seta_cancel_mask = 0;
    seta_charged = 0;
    seta_last_slot = seta_last_reason = 0;
    seta_last_tick = 0;
    seta_clear = 0;
    seta_cause = SETA_CAUSE_NONE;
    seta_cause_mask = 0;
    seta_cause_tick = 0;
    seta_clears = 0;
    seta_skip = 0;
    seta_told_ends = 0;
    seta_own_reason = seta_own_wanted = 0;
    seta_book = seta_book_off = 0;
    seta_own_held = seta_own_vote = 0;
    seta_own_vote_asked = seta_own_votes = 0;
    seta_own_asked = seta_own_asks = seta_own_told = seta_own_stale = seta_own_kept = seta_own_ended = 0;
    seta_steps = seta_fast_steps = seta_engages = seta_drops = seta_forced = seta_ramps = 0;
    seta_game_fast = 0;
    seta_frames = seta_checks = seta_interrupts = seta_x4_cancels = seta_enters = seta_leaves = seta_refused =
            seta_cond_faults = seta_md_asks = 0;
    seta_failures = 0;
    gate_step_speed = 1.0;
}
/* gate.seta(1): after the stock slots and the UI replay, before the first tick, on the frame thread. */
static int seta_arm(int rule, unsigned skip) {
    if (rule < SETA_RULE_ALL || rule > SETA_RULE_OFF || skip >> PILOT_SLOTS) {
        seta_why = "rule";
        return 0;
    }
    if (seta_armed) {
        return stats.active != 0 && rule == seta_rule &&
               skip == seta_skip; /* an identical re-arm after a loading-UI reload */
    }
    if (!stats.active || stats.issued || GetCurrentThreadId() != ui_thread) {
        seta_why = "late_or_thread";
        return 0;
    }
    /* (X4's activity stop, uirep_fn.stop, comes with the UI replay's hooks at their install, after the arming) */
    if (!pnat_armed || pnat_mode != PNAT_MODE_STOCK || !uirep_armed ||
        !(uirep_families & UIREP_FAMILY_TRAVEL)) {
        seta_why = "needs_stock_and_travel";
        return 0;
    }
    if (portable_wire_enabled) {
        seta_why = "transport";
        return 0;
    }
    double w = 0;
    memcpy(&w, X4P(SPEED_RVA), 8);
    if (w != 1.0 || *(volatile unsigned char *)(X4P(SETA_REDUCED_ON))) {
        seta_why = "speed_not_normal";
        return 0;
    }
    if (!seta_pins()) {
        seta_why = "pins";
        return 0;
    }
    seta_reset();
    seta_rule = rule;
    seta_skip = skip;
    seta_why = "armed";
    if (!seta_install()) {
        return 0;
    }
    seta_armed = 1;
    seta_restored = 0;
    seta_why = "-";
    return 1;
}
/* Main-thread tick check; a failure stops the gate with reason 243. */
static int seta_check(void) {
    if (!seta_armed) {
        return 1;
    }
    if (InterlockedCompareExchange64(&seta_failures, 0, 0)) {
        return 0;
    }
    for (unsigned i = 0; i < SETA_SITES; i++) {
        if (!seta_patched[i] || memcmp(X4P(seta_sites[i].call), seta_now[i], 5)) {
            return seta_fail("site_lost");
        }
    }
    if (*(volatile unsigned char *)(X4P(SETA_REDUCED_ON))) {
        return seta_fail("reduced_speed");
    }
    return 1;
}
/* At the gate's stop: X4's bytes back; a speed the gate wrote goes back to normal (the client plays on alone). */
static void seta_restore(void) {
    if (!seta_armed && !seta_page) {
        return;
    }
    seta_unpatch();
    double w = 0;
    memcpy(&w, X4P(SPEED_RVA), 8);
    if (seta_armed && w == seta_written && w != 1.0) {
        seta_word_write(1.0);
    }
    seta_armed = 0;
    seta_restored = 1;
    gate_step_speed = 1.0;
}

/* ---- Receipt and status ---- */

/* The per-tick receipt's part (pstk_frame_text): |V<rule>.<running>.<held mask>.<non-voting mask>; nothing
 * when unarmed. A client that armed another rule or skip mask differs at the first tick. */
static int seta_frame_text(char *out, size_t capacity) {
    if (!seta_armed) {
        return 0;
    }
    const int n = snprintf(out, capacity, "|V%d.%d.%x.%x", seta_rule, seta_engaged, seta_veto, seta_skip);
    return n > 0 && (size_t)n < capacity ? n : -1;
}
static int seta_status(char *out, size_t capacity) {
    char own[192] = "";
    if (seta_loading()) {
        snprintf(own, sizeof(own),
                 " own=%d asks=%llu told=%llu stale=%llu kept=%llu ended=%llu book=0x%x votes=%llu",
                 seta_own_reason, (unsigned long long)seta_own_asks, (unsigned long long)seta_own_told,
                 (unsigned long long)seta_own_stale, (unsigned long long)seta_own_kept,
                 (unsigned long long)seta_own_ended, seta_book, (unsigned long long)seta_own_votes);
    }
    int n = snprintf(
            out, capacity,
            "armed=%d rule=%s skip=0x%x speed=%.4f engaged=%d present=0x%x requests=0x%x veto=0x%x ramp=%llu steps=%llu fast=%llu "
            "game_fast=%.1f engages=%llu drops=%llu forced=%llu interrupts=%lld x4_cancels=%lld last=%ld:%ld@%lld frames=%lld checks=%lld "
            "enters=%lld leaves=%lld refused=%lld md_asks=%lld cond_faults=%lld clears=%llu cause=%d:0x%x@%llu%s restored=%d why=%s failures=%lld",
            seta_armed, seta_rule_names[seta_rule >= 1 && seta_rule <= 4 ? seta_rule : 0], seta_skip,
            seta_speed, seta_engaged, seta_present_mask, seta_request_mask, seta_veto,
            (unsigned long long)seta_ramp_n, (unsigned long long)seta_steps,
            (unsigned long long)seta_fast_steps, seta_game_fast, (unsigned long long)seta_engages,
            (unsigned long long)seta_drops, (unsigned long long)seta_forced, (long long)seta_interrupts,
            (long long)seta_x4_cancels, (long)seta_last_slot, (long)seta_last_reason,
            (long long)seta_last_tick, (long long)seta_frames, (long long)seta_checks, (long long)seta_enters,
            (long long)seta_leaves, (long long)seta_refused, (long long)seta_md_asks,
            (long long)seta_cond_faults, (unsigned long long)seta_clears, seta_cause, seta_cause_mask,
            (unsigned long long)seta_cause_tick, own, seta_restored, seta_why, (long long)seta_failures);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#else
#include "session/seta/rust.h"
#endif
