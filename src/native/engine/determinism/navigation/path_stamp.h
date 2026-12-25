/* Path stamp: the navigation stamps' walk is done beside the waits for the pathing and radar passes.
 * The walk of path_determinism took 1.3 to 1.5 ms of each step after the pathing join, while the MoveWorker
 * had just waited 4 to 5 ms doing nothing. Here its list is made during the wait, the plain stamps are
 * written right after the pathing join, and X4's refresh runs where the walk was for the controllers that
 * post events. Same world as the whole walk: a client's own choice. 'check' compares instead of storing.
 * On in every session: native_gate_path_stamp = true | 'check'; needs path_determinism and path_parallel.
 * History: docs/native/history/path_stamp.md */

#ifndef X4MP_RUST_PATH_STAMP /* the C module; Rust: src/native/rust/engine */
/* How it works, in three places of path_release (core/gate.c), all on the MoveWorker.
 *   1. In the wait for the pathing pass, once its batches are laid out: the walk's sorted list (reads only).
 *   2. Right after the pathing join: the plain stamps. For a controller whose refresh would only store its
 *      stamp and cursor (no pending transition, no waypoint time over the limit, no arrival to tell), the two
 *      stores are made here, without X4's call.
 *   3. Where the walk was: X4's refresh for every other controller, in the walk's order.
 * A step it cannot take (no laid-out batches, no list, a hold or watch window open) runs the whole walk. */

/* Entry points (all from path_release in core/gate.c, MoveWorker, every step, unless named).
 *   pstamp_before_release()                   before the release
 *   pstamp_wait(manager, nav_vtable, ...)     the wait for the pass: makes the list
 *   pstamp_joined(manager, nav_vtable)        right after the pathing join: the plain stamps
 *   pstamp_frame(manager)                     where the walk was: X4's refresh for the rest
 *   pstamp_arm(mode)                          gate.path_parallel's fourth argument: UI thread, at setup
 *   pstamp_restore()                          at the stop
 *   pstamp_status(out, capacity)              gate.path_stamp_status: the PATH_STAMP row
 * gate.path_stamp_status is in determinism/navigation/lua/path_stamp_lua.h; gate.path_parallel in
 * determinism/navigation/path_parallel/path_parallel_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_path_stamp   true (default) | 'check'; needs native_gate_path_determinism (bit 1) and
 *                            native_gate_path_parallel
 * Status PATH_STAMP: steps, lists, steps whole (inline, held), remade, plain and late counts, unexpected
 * stores, times, and in 'check' the three kinds of difference; failures is their sum. */

#include "determinism/navigation/path_stamp/types.h"
/* pstamp_mode interlocked; the limit and stage set at arm (UI thread), then the MoveWorker's. */
static volatile LONG pstamp_mode;
static double pstamp_limit = -0.9999;
static const char *pstamp_stage = "idle";
/* One step's state (MoveWorker). */
static int pstamp_listed, pstamp_open; /* the list is made; 2 is done and 3 is owed */
static unsigned pstamp_count;
static uint64_t pstamp_skipped, pstamp_unmapped_before, pstamp_created_before;
static double pstamp_now;
static uint32_t pstamp_bank;
static unsigned char *pstamp_late[PATH_DET_CAPACITY];
static unsigned pstamp_late_count; /* 3's controllers in order */
static unsigned char pstamp_kinds[PATH_DET_CAPACITY];
static unsigned char *pstamp_seen[PATH_DET_CAPACITY]; /* 'check' */
static unsigned pstamp_check_at;
static int pstamp_recorded;
static uint64_t pstamp_check_walk;
/* Counted. */
static uint64_t pstamp_steps, pstamp_lists, pstamp_inline, pstamp_held, pstamp_remade, pstamp_plain_sum,
        pstamp_late_sum, pstamp_unexpected;
static unsigned pstamp_late_max;
static uint64_t pstamp_list_us, pstamp_plain_us, pstamp_late_us, pstamp_sum_list_us, pstamp_sum_plain_us,
        pstamp_sum_late_us;
static uint64_t pstamp_checks, pstamp_check_list, pstamp_check_kind, pstamp_check_store;
static path_det_refresh_fn pstamp_check_original;

/* ---- What X4's refresh would do ---- */

static uint64_t pstamp_us(LARGE_INTEGER from) {
    LARGE_INTEGER to;
    QueryPerformanceCounter(&to);
    return path_det_elapsed_us(from, to);
}
/* What X4's refresh does with controller c at time now and read bank bank (its own tests, in its order; a NaN
 * takes the branch its comisd takes). A controller whose pointers are not set up goes to X4's refresh. */
static int pstamp_kind(const unsigned char *c, double now, uint32_t bank) {
    double held, eta;
    uint64_t pending;
    if (*(const volatile uint32_t *)(c + X4_OFF_NAVIGATION_CONTROLLER_REFRESHED_BANK) == bank) {
        return PSTAMP_CURRENT;
    }
    memcpy(&held, c + X4_OFF_NAVIGATION_CONTROLLER_REFRESH_TIME, 8);
    if (!(now > held)) {
        return PSTAMP_STALE;
    }
    const unsigned char *state = *(unsigned char *const *)(c + PATH_DET_NAV_STATE),
                        *entries = *(unsigned char *const *)(c + PATH_DET_NAV_TRANSITIONS);
    if (!state || !entries) {
        return PSTAMP_EVENT;
    }
    state += (size_t)bank * PATH_DET_STATE_STRIDE;
    memcpy(&pending, entries + (size_t)bank * 16u, 8);
    memcpy(&eta, state + PATH_DET_STATE_EVENT, 8);
    return !pending && pstamp_limit >= eta &&
                           !(state[PATH_DET_STATE_EVENT + 9] && !state[PATH_DET_STATE_EVENT + 10])
                   ? PSTAMP_PLAIN
                   : PSTAMP_EVENT;
}

/* ---- 1. The list, in the wait for the pathing pass ---- */

static unsigned char *pstamp_cursor(const unsigned char *batch) {
    for (unsigned b = 0; b < ppar_pass_batches; b++) {
        if (ppar_jobs[b].batch == batch) {
            return ppar_jobs[b].cursor_after;
        }
    }
    return NULL;
}
static void pstamp_drop(void) { /* the list is not used: the whole walk counts its members again */
    if (pstamp_listed) {
        path_det_unmapped = pstamp_unmapped_before;
        path_det_created = pstamp_created_before;
    }
    pstamp_listed = 0;
}
static void pstamp_list(unsigned char *manager, const unsigned char *nav_vtable) {
    LARGE_INTEGER t0;
    QueryPerformanceCounter(&t0);
    pstamp_unmapped_before = path_det_unmapped;
    pstamp_created_before = path_det_created;
    path_det_cursor_after = pstamp_cursor;
    const int made = path_det_collect(manager, nav_vtable, &pstamp_count, &pstamp_skipped);
    path_det_cursor_after = NULL;
    pstamp_listed = 1;
    if (made != 1) {
        pstamp_drop();
        pstamp_stage = made ? "duplicate" : "list";
    } /* the whole walk answers for it */
    else {
        ++pstamp_lists;
    }
    pstamp_list_us = pstamp_us(t0);
    pstamp_sum_list_us += pstamp_list_us;
    path_det_collect_us = pstamp_list_us > path_det_sort_us ? pstamp_list_us - path_det_sort_us : 0;
}
static int pstamp_identities_same(void) {
    return path_det_id_table == (const void *)world_identities &&
           path_det_id_count == InterlockedCompareExchange64(&world_identity_count, 0, 0) &&
           path_det_id_created == world_identity_generation();
}
/* path_release before the release: last step's signal is gone. */
static void pstamp_before_release(void) {
    tp_settle(); /* determinism/attention/traffic_rows.h: behind the step's orders, before every pass */
    pstamp_listed = pstamp_open = pstamp_recorded = 0;
    if (pstamp_mode && ppar_lists_event) {
        ResetEvent(ppar_lists_event);
    }
}
#include "determinism/navigation/path_stamp/pass_wait.h"

/* ---- 2. The plain stamps, right after the pathing join ---- */

/* 1: made (3 is owed; 'check': recorded). 0: the whole walk runs where it was. */
static int pstamp_plain(path_det_sync_fn sync, unsigned char *tls, const volatile uint32_t *read_bank,
                        int check) {
    uint64_t saved_time, saved_previous;
    memcpy(&saved_time, tls + PATH_DET_TLS_TIME, 8);
    memcpy(&saved_previous, tls + PATH_DET_TLS_PREVIOUS, 8);
    LARGE_INTEGER t0;
    QueryPerformanceCounter(&t0);
    int ok = 0;
    __try {
        double before, now;
        memcpy(&before, &saved_time, 8);
        sync();
        memcpy(&now, tls + PATH_DET_TLS_TIME, 8);
        const uint32_t bank = *read_bank;
        if (isfinite(now) && now > before && bank <= 1) { /* else the whole walk refuses, as ever */
            uint64_t order = 0xcbf29ce484222325ULL, stamp = order, stamped = 0, current = 0, stale = 0,
                     restamped = 0, plain = 0;
            uint64_t now_word;
            memcpy(&now_word, &now, 8);
            pstamp_now = now;
            pstamp_bank = bank;
            pstamp_late_count = 0;
            for (unsigned i = 0; i < pstamp_count; i++) {
                if (i + 16 < pstamp_count) {
                    unsigned char *ahead = path_det_items[i + 16].controller;
                    __builtin_prefetch(ahead);
                    __builtin_prefetch(ahead + X4_OFF_NAVIGATION_CONTROLLER_REFRESH_TIME, 1);
                }
                if (i + 8 < pstamp_count) {
                    unsigned char *ahead = path_det_items[i + 8].controller;
                    unsigned char *state = *(unsigned char **)(ahead + PATH_DET_NAV_STATE),
                                  *entry = *(unsigned char **)(ahead + PATH_DET_NAV_TRANSITIONS);
                    if (state) {
                        __builtin_prefetch(state + (size_t)bank * PATH_DET_STATE_STRIDE +
                                           PATH_DET_STATE_EVENT);
                    }
                    if (entry) {
                        __builtin_prefetch(entry + (size_t)bank * 16u);
                    }
                }
                unsigned char *c = path_det_items[i].controller;
                const int kind = pstamp_kind(c, now, bank);
                if (check) {
                    pstamp_kinds[i] = (unsigned char)kind;
                    pstamp_seen[i] = c;
                    continue;
                }
                uint64_t when = now_word;
                uint32_t relation = 0;
                if (kind == PSTAMP_PLAIN) {
                    memcpy(c + X4_OFF_NAVIGATION_CONTROLLER_REFRESH_TIME, &now_word, 8);
                    *(volatile uint32_t *)(c + X4_OFF_NAVIGATION_CONTROLLER_REFRESHED_BANK) = bank;
                    ++stamped;
                    ++plain;
                } else if (kind == PSTAMP_EVENT) {
                    pstamp_late[pstamp_late_count++] = c;
                    ++stamped;
                } /* X4's refresh stores these two */
                else if (kind == PSTAMP_CURRENT) {
                    memcpy(&when, c + X4_OFF_NAVIGATION_CONTROLLER_REFRESH_TIME, 8);
                    if (path_det_restamp && when != now_word) {
                        memcpy(c + X4_OFF_NAVIGATION_CONTROLLER_REFRESH_TIME, &now_word, 8);
                        when = now_word;
                        ++restamped;
                    }
                    ++current;
                } else {
                    memcpy(&when, c + X4_OFF_NAVIGATION_CONTROLLER_REFRESH_TIME, 8);
                    const uint32_t cursor =
                            *(volatile uint32_t *)(c + X4_OFF_NAVIGATION_CONTROLLER_REFRESHED_BANK);
                    relation = cursor == 2 ? 2 : 1;
                    ++stale;
                }
                if (path_det_items[i].klass != PATH_DET_LOCAL) { /* path_det_refresh_frame's two hashes */
                    order = path_det_mix(order, path_det_items[i].id);
                    stamp = path_det_mix(path_det_mix(path_det_mix(stamp, path_det_items[i].id), when),
                                         relation);
                }
            }
            if (!check) {
                path_det_stamped += stamped;
                path_det_current += current;
                path_det_stale += stale;
                path_det_skipped += pstamp_skipped;
                path_det_restamped += restamped;
                path_det_players_last = path_det_walk_players;
                path_det_players_total += path_det_walk_players;
                path_det_order_hash = order;
                path_det_stamp_hash = stamp;
                path_det_last_time = now_word;
                path_det_last_count = pstamp_count;
                path_det_last_bank = bank;
                ++path_det_frames;
                path_det_stage = "late";
                ++pstamp_steps;
                pstamp_plain_sum += plain;
                pstamp_late_sum += pstamp_late_count;
                if (pstamp_late_count > pstamp_late_max) {
                    pstamp_late_max = pstamp_late_count;
                }
            }
            ok = 1;
        }
    } __finally {
        memcpy(tls + PATH_DET_TLS_TIME, &saved_time, 8);
        memcpy(tls + PATH_DET_TLS_PREVIOUS, &saved_previous, 8);
    }
    pstamp_plain_us = pstamp_us(t0);
    pstamp_sum_plain_us += pstamp_plain_us;
    return ok;
}
/* path_release right after the pathing join, the radar pass perhaps still running. */
static void pstamp_joined(unsigned char *manager, const unsigned char *nav_vtable) {
    if (!pstamp_listed) {
        return;
    }
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    const int check = pstamp_mode == PSTAMP_CHECK;
    if (!slots || !slots[0] || !nrw_walk_refresh()) {
        ++pstamp_held;
        pstamp_drop();
        return;
    }
    if (!pstamp_identities_same()) {
        ++pstamp_remade;
        pstamp_drop();
        pstamp_list(manager, nav_vtable);
        if (!pstamp_listed) {
            return;
        }
    }
    path_det_walk_thread = GetCurrentThreadId();
    InterlockedExchange(&path_det_walking, 1);
    const int made = pstamp_plain((path_det_sync_fn)(X4P(PATH_DET_SYNC)), (unsigned char *)slots[0],
                                  (const volatile uint32_t *)(X4P(PATH_DET_READ_BANK)), check);
    InterlockedExchange(&path_det_walking, 0);
    if (made && !check) {
        pstamp_open = 1;
        return;
    }
    if (made) {
        pstamp_recorded = 1;
        pstamp_check_walk = path_det_walk_hash;
    }
    pstamp_drop();
}

/* ---- 3. X4's refresh for the rest, where the walk was; 'check' ---- */

static int pstamp_rest(path_det_refresh_fn refresh, path_det_sync_fn sync, unsigned char *tls) {
    uint64_t saved_time, saved_previous;
    memcpy(&saved_time, tls + PATH_DET_TLS_TIME, 8);
    memcpy(&saved_previous, tls + PATH_DET_TLS_PREVIOUS, 8);
    LARGE_INTEGER t0;
    QueryPerformanceCounter(&t0);
    int ok = 0;
    path_det_stage = "late_time";
    __try {
        double now;
        sync();
        memcpy(&now, tls + PATH_DET_TLS_TIME, 8);
        if (now == pstamp_now) { /* the game's time stands still inside path_release */
            for (unsigned i = 0; i < pstamp_late_count; i++) {
                unsigned char *c = pstamp_late[i];
                double when;
                refresh(c);
                memcpy(&when, c + X4_OFF_NAVIGATION_CONTROLLER_REFRESH_TIME, 8);
                if (when != now ||
                    *(volatile uint32_t *)(c + X4_OFF_NAVIGATION_CONTROLLER_REFRESHED_BANK) != pstamp_bank) {
                    ++pstamp_unexpected;
                }
            }
            path_det_stage = "done";
            pstamp_stage = "done";
            ok = 1;
        }
    } __finally {
        memcpy(tls + PATH_DET_TLS_TIME, &saved_time, 8);
        memcpy(tls + PATH_DET_TLS_PREVIOUS, &saved_previous, 8);
    }
    pstamp_late_us = pstamp_us(t0);
    pstamp_sum_late_us += pstamp_late_us;
    path_det_refresh_us = pstamp_plain_us + pstamp_late_us;
    path_det_total_us = pstamp_list_us + path_det_refresh_us;
    if (path_det_total_us > path_det_max_total_us) {
        path_det_max_total_us = path_det_total_us;
    }
    return ok;
}
/* 'check': the whole walk's refresh, compared with what 2 took the controller for. */
static void pstamp_check_refresh(void *controller) {
    unsigned char *c = controller, before[PSTAMP_CONTROLLER];
    const unsigned at = pstamp_check_at++;
    const int listed = at < pstamp_count && pstamp_seen[at] == c,
              kind = pstamp_kind(c, pstamp_now, pstamp_bank);
    ++pstamp_checks;
    if (!listed) {
        ++pstamp_check_list;
    } else if (kind != pstamp_kinds[at]) {
        ++pstamp_check_kind;
    }
    unsigned char *state = *(unsigned char **)(c + PATH_DET_NAV_STATE),
                  *entry = *(unsigned char **)(c + PATH_DET_NAV_TRANSITIONS);
    unsigned char marks[2][27];
    memset(marks, 0, sizeof(marks));
    for (unsigned side = 0; side < 2; side++) {
        if (state) {
            memcpy(marks[side], state + (size_t)pstamp_bank * PATH_DET_STATE_STRIDE + PATH_DET_STATE_EVENT,
                   11);
        }
        if (entry) {
            memcpy(marks[side] + 11, entry + (size_t)pstamp_bank * 16u, 16);
        }
        if (!side) {
            memcpy(before, c, sizeof(before));
            pstamp_check_original(c);
        }
    }
    if (kind == PSTAMP_EVENT) {
        return;
    }
    if (kind == PSTAMP_PLAIN) {
        memcpy(before + 0xc0, &pstamp_now, 8);
        memcpy(before + 0xc8, &pstamp_bank, 4);
    }
    if (memcmp(before, c, sizeof(before)) || memcmp(marks[0], marks[1], sizeof(marks[0]))) {
        ++pstamp_check_store;
    }
}
/* path_release where the walk runs (instead of path_det_frame). */
static int pstamp_frame(unsigned char *manager) {
    if (!pstamp_open && !pstamp_recorded) {
        return path_det_frame(manager);
    }
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    if (!slots || !slots[0]) {
        path_det_stage = "tls";
        return 0;
    }
    const path_det_sync_fn sync = (path_det_sync_fn)(X4P(PATH_DET_SYNC));
    path_det_walk_thread = GetCurrentThreadId();
    InterlockedExchange(&path_det_walking, 1);
    int ok;
    if (pstamp_open) {
        pstamp_open = 0;
        void *direct = path_det_fast == 1 ? nrw_walk_refresh() : NULL;
        if (direct) {
            ++path_det_direct;
        }
        ok = pstamp_rest(direct ? (path_det_refresh_fn)direct : (path_det_refresh_fn)(X4P(PATH_DET_REFRESH)),
                         sync, (unsigned char *)slots[0]);
    } else {
        pstamp_recorded = 0;
        pstamp_check_at = 0;
        pstamp_check_original = (path_det_refresh_fn)(X4P(PATH_DET_REFRESH));
        ok = path_det_refresh_frame(pstamp_check_refresh, sync, manager, (unsigned char *)slots[0],
                                    X4P(PATH_DET_NAV_VTABLE),
                                    (const volatile uint32_t *)(X4P(PATH_DET_READ_BANK)));
        if (ok && (pstamp_check_at != pstamp_count || pstamp_check_walk != path_det_walk_hash)) {
            ++pstamp_check_list;
        }
        ++pstamp_steps;
        pstamp_stage = "checked";
    }
    InterlockedExchange(&path_det_walking, 0);
    return ok;
}

/* ---- Arming ---- */

/* The refresh's limit from its own load (a rip-relative constant: the running build's). */
static int pstamp_read_limit(void) {
    unsigned char load[8];
    int32_t d;
    double limit;
    if (!read_local(X4P(PATH_DET_REFRESH) + PSTAMP_LIMIT_AT, load, 8) || load[0] != 0xf2 || load[1] != 0x0f ||
        load[2] != 0x10 || load[3] != 0x05) {
        return 0;
    }
    memcpy(&d, load + 4, 4);
    if (!read_local(X4P(PATH_DET_REFRESH) + PSTAMP_LIMIT_AT + 8 + d, &limit, 8) ||
        !(limit < 0.0 && limit >= -1.0)) {
        return 0;
    }
    pstamp_limit = limit;
    return 1;
}
static int pstamp_pins(void) {
    return path_det_pins() && hash_ok(X4P(PSTAMP_POST), PSTAMP_POST_SIZE, PSTAMP_POST_SHA);
}
/* With gate.path_parallel (its fourth argument 'stamp' or 'check'): the UI thread before the first admitted frame. */
static int pstamp_arm(int mode) {
    if (mode != PSTAMP_ON && mode != PSTAMP_CHECK) {
        return 0;
    }
    if (pstamp_mode) {
        return pstamp_mode == mode;
    }
    if (!ppar_installed || !path_det_armed || !(path_det_mask & PATH_DET_REFRESH_BIT) || !stats.active ||
        stats.issued || GetCurrentThreadId() != ui_thread) {
        pstamp_stage = "state";
        return 0;
    }
    if (!pstamp_pins() || !pstamp_read_limit()) {
        pstamp_stage = "pins";
        return 0;
    }
    if (!ppar_lists_event) {
        ppar_lists_event = CreateEventW(NULL, FALSE, FALSE, NULL);
    }
    if (!ppar_lists_event) {
        pstamp_stage = "event";
        return 0;
    }
    pstamp_stage = "armed";
    InterlockedExchange(&pstamp_mode, mode);
    return 1;
}
static void pstamp_restore(void) {
    InterlockedExchange(&pstamp_mode, 0);
    pstamp_listed = pstamp_open = pstamp_recorded = 0;
} /* the event stays: the pathing thread may set it */

/* ---- Status ---- */

static int pstamp_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_text(&row, "mode", pstamp_mode == PSTAMP_CHECK ? "check" : pstamp_mode ? "on" : "off");
    status_u64(&row, "steps", pstamp_steps);
    status_u64(&row, "lists", pstamp_lists);
    status_u64(&row, "inline", pstamp_inline);
    status_u64(&row, "held", pstamp_held);
    status_u64(&row, "remade", pstamp_remade);
    status_u64(&row, "plain", pstamp_plain_sum);
    status_u64(&row, "late", pstamp_late_sum);
    status_uint(&row, "late_max", pstamp_late_max);
    status_u64(&row, "unexpected", pstamp_unexpected);
    status_u64(&row, "list_us", pstamp_list_us);
    status_u64(&row, "plain_us", pstamp_plain_us);
    status_u64(&row, "late_us", pstamp_late_us);
    status_u64(&row, "sum_list_us", pstamp_sum_list_us);
    status_u64(&row, "sum_plain_us", pstamp_sum_plain_us);
    status_u64(&row, "sum_late_us", pstamp_sum_late_us);
    status_u64(&row, "checks", pstamp_checks);
    status_u64(&row, "check_list", pstamp_check_list);
    status_u64(&row, "check_kind", pstamp_check_kind);
    status_u64(&row, "check_store", pstamp_check_store);
    status_text(&row, "stage", pstamp_stage);
    status_u64(&row, "failures",
               pstamp_check_list + pstamp_check_kind + pstamp_check_store + pstamp_unexpected);
    return status_end(&row);
}
#else
#include "determinism/navigation/path_stamp/rust.h"
#endif
