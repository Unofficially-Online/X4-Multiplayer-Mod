/* Nav local hold: this client's own view never makes X4 refresh a ship's navigation state.
 * A refresh writes simulation state whenever some thread asks for a ship's transform, so a client's own view
 * would write it at moments of its own. One hook on X4's refresh holds those calls; the walk refreshes.
 * Turn on: native_gate_nav_local_hold, on in every session.
 * Limits: Windows gate. The hook is installed before the first admitted step and checked every tick.
 * History: docs/native/history/nav_refresh_watch.md (shared with the watch) */

#ifndef X4MP_RUST_NAV_LOCAL_HOLD /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The entry of X4's RefreshFromPathingState jumps to a stub on our page; a trampoline there replays the
 * entry's first instruction and goes on into X4's function. The hook predicts from the original's own test
 * whether a call would refresh. The hold returns at once for such a call inside one of this client's own
 * phases, as the original does when the controller is current; the walk then refreshes it at the step's time.
 * The preview hold: the Linear flight model's step consumes a pending move and stamps its start with the time
 * its caller supplies, so a local preview of it would take the move's start before the pathing pass. Its
 * vtable entry holds nlh_step, which keeps such a call on the UI thread (a local phase or an extra frame) from
 * running at all; every other call runs X4's step. */

/* Entry points (callers in core/gate.c unless named).
 *   nlh_arm()                   lua_nav_local_hold: the probe, before the first admitted step
 *   nlh_step_arm(enabled)       lua_nav_local_hold after nlh_arm: the preview hold (X4LS_PREVIEW_HOLD)
 *   nlh_step(model, ...)        called by X4 through the Linear model's vtable entry
 *   nlh_step_owned()            nrw_owned: the entry still holds nlh_step while installed
 *   nlh_step_restore()          finish(), at the stop: X4's step back in the entry
 *   nrw_install()               nlh_arm: the hook, once
 *   nrw_hook(controller, ...)   called by X4 through the patched entry, on any thread
 *   nrw_walk_refresh()          determinism/navigation/path_determinism.h and path_stamp.h: the walk
 *   nrw_overlaps, nrw_unpatch_copy   the gate's pin and copy helpers: X4's own bytes under the patch
 *   nrw_check()                 every gate tick while installed: site still ours, else stop 198
 *   nrw_owned()                 the gate's ownership list
 *   nrw_restore()               finish(), at the stop: the hold ends, X4's bytes back
 *   nlh_status, nlh_take_rows   the Lua status and row functions */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_nav_local_hold   on in every session: this client's own view never refreshes
 *   X4LS_PREVIEW_HOLD            environment, read at arming: the preview hold on unless exactly "0"
 *   Stop reason: NRW_STOP_REASON, the entry or our page changed.
 *   Status: nlh_status (NAV_LOCAL_HOLD); rows: nlh_take_rows. */

#include "determinism/navigation/nav_local_hold/types.h"

/* ---- State ---- */

/* The hook: installed at arming on the UI thread, restored by the gate thread; nrw_any is read by
 * the gate's copy helpers on any thread. */
static int nrw_installed, nrw_restored;
static unsigned char *nrw_page;
static volatile LONG nrw_any;
/* The hold's state: on, its counts (UI thread only), the rows' (owner, caller) pairs. */
static volatile LONG nlh_on;
static uint64_t nlh_held, nlh_ticks, nlh_tick_last, nlh_first_tick, nlh_first_owner, nlh_last_owner;
static uint64_t nlh_scopes[5];
static uint64_t nlh_pair_owner[NLH_ROWS];
static uintptr_t nlh_pair_caller[NLH_ROWS];
static unsigned nlh_pairs;
static char nlh_text[NLH_ROWS * 640u];
static size_t nlh_text_used; /* the rows the probe logs (gate.nav_local_hold_rows) */
static const char *nlh_stage = "idle";
static volatile LONG64 nrw_failures;
static const char *nrw_stage = "idle";
/* The preview hold (UI thread): X4's step the entry held, installed, the calls held and the tick of the last. */
static nlh_step_fn nlh_step_native;
static int nlh_step_installed;
static uint64_t nlh_steps_held, nlh_step_tick;
#include "determinism/navigation/nav_local_hold/c_kept_head.h"

/* ---- The original's test, read before it runs ---- */

/* The original's test, read before it runs: now past the stamp, the selector not the cursor. */
static void nrw_read_before(const unsigned char *nav, uint32_t sel, int have_now, double now, nrw_before *b) {
    memset(b, 0, sizeof(*b));
    b->sel = sel;
    b->have_now = have_now;
    b->now = now;
    unsigned char *owner = NULL; /* direct reads: the controller's words the original reads next */
    if (!nav) {
        return;
    }
    memcpy(&b->stamp, nav + NRW_STAMP, 8);
    memcpy(&b->cursor, nav + NRW_CURSOR, 4);
    memcpy(&owner, nav + NRW_OWNER, 8);
    if (owner) {
        memcpy(&b->owner, owner + 8, 8);
    }
    b->ok = 1;
    b->refresh = have_now && now > b->stamp && sel != b->cursor;
}

/* ---- Row text (the hold's rows) ---- */

/* One row. kind: NAV_LOCAL_HOLD (the hold's); held: the hold kept the call from
 * running (won is then 0); scope: the hold's phase name (NULL none). */
static int nrw_row_kind(char *out, size_t capacity, const char *kind, uint64_t tick, int ui, uintptr_t caller,
                        const nrw_before *b, int won, int held, const char *scope, const char *frames) {
    uint64_t sb, nb;
    memcpy(&sb, &b->stamp, 8);
    memcpy(&nb, &b->now, 8);
    char now_text[20];
    if (b->have_now) {
        snprintf(now_text, sizeof(now_text), "%016llx", (unsigned long long)nb);
    } else {
        strcpy(now_text, "-");
    }
    status_row row = status_begin(out, capacity);
    status_word(&row, "[X4LAN]");
    status_word(&row, "NATIVE_GATE");
    status_separate(&row);
    status_append_text(&row, kind);
    status_u64(&row, "tick", tick);
    status_uint(&row, "thread", GetCurrentThreadId());
    status_int(&row, "ui", ui);
    status_hex_u64(&row, "caller", caller);
    status_hex64(&row, "nav", b->owner);
    status_uint(&row, "sel", b->sel);
    status_uint(&row, "cursor_before", b->cursor);
    status_hex64(&row, "t_before", sb);
    status_text(&row, "now", now_text);
    status_key(&row, "won");
    status_append_int(&row, won);
    status_append_text(&row, held ? " held=1" : "");
    status_append_text(&row, scope ? " scope=" : "");
    status_append_text(&row, scope ? scope : "");
    status_append_text(&row, frames[0] ? " frames=" : "");
    status_append_text(&row, frames);
    status_append_text(&row, "\r\n");
    return status_end(&row);
}
/* The calling stack's frames in the image, as image offsets (the owner filter's rows). */
static void nrw_frames(char *out, size_t capacity) {
    void *stack[NRW_FRAMES + 4];
    const USHORT got = unwind_capture(1, NRW_FRAMES + 4, stack, NULL);
    const uintptr_t low = (uintptr_t)image, high = low + x4_rva(0x6fa9000u); /* the build's own end */
    size_t at = 0;
    unsigned n = 0;
    out[0] = 0;
    for (USHORT i = 0; i < got && n < NRW_FRAMES && at + 12 < capacity; i++) {
        if ((uintptr_t)stack[i] >= low && (uintptr_t)stack[i] < high) {
            at += (size_t)snprintf(out + at, capacity - at, "%s%llx", n++ ? "," : "",
                                   (unsigned long long)(X4R(stack[i])));
        }
    }
}

/* ---- The hold ---- */

static const char *const nlh_scope_names[6] = {"-", "ui", "dispatch", "present", "render", "view"};
/* The read selector's word in the running build (set at the install). */
static volatile uint32_t *nrw_selector;
/* Which of this client's own phases the calling thread is in: uirep_local_phase's set (read here without its
 * counter) and a client-only view call. NLH_NONE on any other thread, outside them, and inside the claims'
 * damage, which is the simulation's. Every flag is the UI thread's own: plain reads. */
static unsigned nlh_scope(void) {
    const DWORD me = GetCurrentThreadId();
    if (me != ui_thread) {
        return NLH_NONE;
    }
    const unsigned scope = pres_open                                    ? NLH_PRESENT
                           : render_rng_in_slot                         ? NLH_RENDER
                           : uirep_dispatch_depth > 0                   ? NLH_DISPATCH
                           : rid_scope_thread && rid_scope_thread == me ? NLH_VIEW
                           : uirep_ui_depth > 0                         ? NLH_UI
                                                                        : NLH_NONE;
    return scope && hitn_apply_depth ? NLH_NONE : scope;
}
/* 1: the hold keeps this call in a local phase (scope) from running, since the original would refresh.
 * Counted. A new (owner, caller) pair keeps a NAV_LOCAL_HOLD row with the stack for the probe (the first
 * NLH_ROWS). */
static int nlh_hold(const unsigned char *nav, unsigned scope, uint32_t sel, int have_now, double now,
                    uint64_t tick, uintptr_t caller, nrw_before *b) {
    if (!scope || scope > NLH_VIEW) {
        return 0;
    }
    nrw_read_before(nav, sel, have_now, now, b);
    if (!b->ok || !b->refresh) {
        return 0;
    }
    if (!nlh_held++) {
        nlh_first_tick = tick;
        nlh_first_owner = b->owner;
    }
    if (nlh_ticks == 0 || tick != nlh_tick_last) {
        ++nlh_ticks;
        nlh_tick_last = tick;
    }
    nlh_last_owner = b->owner;
    ++nlh_scopes[scope - 1];
    unsigned i = 0;
    while (i < nlh_pairs && !(nlh_pair_owner[i] == b->owner && nlh_pair_caller[i] == caller)) {
        ++i;
    }
    char frames[NRW_FRAMES * 12 + 4];
    frames[0] = 0;
    char row[600];
    if (i == nlh_pairs && nlh_pairs < NLH_ROWS) {
        nlh_pair_owner[nlh_pairs] = b->owner;
        nlh_pair_caller[nlh_pairs] = caller;
        ++nlh_pairs;
        nrw_frames(frames, sizeof(frames));
        static const char prefix[] = "[X4LAN] NATIVE_GATE ";
        const int n = nrw_row_kind(row, sizeof(row), "NAV_LOCAL_HOLD", tick, 1, caller, b, 0, 1,
                                   nlh_scope_names[scope], frames);
        /* the row without the prefix and the \r\n */
        const size_t body = n > (int)(sizeof(prefix) + 1) ? (size_t)n - (sizeof(prefix) - 1) - 2 : 0;
        if (body && nlh_text_used + body + 1 <= sizeof(nlh_text)) {
            memcpy(nlh_text + nlh_text_used, row + sizeof(prefix) - 1, body);
            nlh_text_used += body;
            nlh_text[nlh_text_used++] = '\n';
        }
    }
    return 1;
}

#include "determinism/navigation/nav_local_hold/c_kept_hook.h"

/* ---- The walk's direct call ---- */

/* Walk calls outside hold phases bypass the hook through the original trampoline. */
static void *nrw_walk_refresh(void) {
    if (!nrw_installed || !nrw_page) {
        return NULL;
    }
    if (nlh_on && nlh_scope() != NLH_NONE) {
        return NULL;
    }
    return nrw_page + NRW_TRAMP;
}

#include "determinism/navigation/nav_local_hold/c_kept_page.h"

/* ---- The preview hold: the Linear step ---- */

/* The Linear step consumes a pending move and stamps its start with the time supplied by its caller. A local
 * preview must leave the whole update to the pathing pass, including the previous time and the write bank:
 * substituting a time alone would step it twice. The UI thread also runs simulation code; only its local
 * phases and extra frames count here, never replayed damage, another thread, loading or a stopped gate. */
static void nlh_step(void *model, const void *pose, float dt, double time) {
    if (GetCurrentThreadId() == ui_thread && nlh_on && stats.active && boot_phase == 3 && stats.issued &&
        !hitn_apply_depth && (InterlockedCompareExchange(&rf_frame_open, 0, 0) || nlh_scope() != NLH_NONE)) {
        ++nlh_steps_held;
        nlh_step_tick = stats.issued;
        return;
    }
    nlh_step_native(model, pose, dt, time);
}
/* Not installed, or the entry holds nlh_step. */
static int nlh_step_owned(void) {
    return !nlh_step_installed || *(void *volatile *)(X4P(NLH_STEP_SLOT)) == (void *)nlh_step;
}
/* lua_nav_local_hold after nlh_arm: the entry swapped to nlh_step when enabled; again: whether it is still
 * ours. 0: the entry or X4's step is not the pinned one, or the swap failed. */
static int nlh_step_arm(int enabled) {
    if (nlh_step_installed) {
        return nlh_step_owned();
    }
    if (!enabled) {
        return 1;
    }
    static unsigned char body[NLH_STEP_SIZE];
    void *entry = X4P(NLH_STEP);
    if (*(void *volatile *)(X4P(NLH_STEP_SLOT)) != entry || !read_local(entry, body, NLH_STEP_SIZE) ||
        !hash_ok(body, NLH_STEP_SIZE, NLH_STEP_SHA)) {
        return 0;
    }
    nlh_step_native = (nlh_step_fn)entry;
    nlh_steps_held = nlh_step_tick = 0;
    if (!script_rng_slot_swap(NLH_STEP_SLOT, entry, (void *)nlh_step)) {
        return 0;
    }
    nlh_step_installed = 1;
    return 1;
}
/* At the stop: X4's step back while the entry holds nlh_step; a foreign value stays. */
static void nlh_step_restore(void) {
    if (nlh_step_installed &&
        script_rng_slot_swap(NLH_STEP_SLOT, (void *)nlh_step, (void *)nlh_step_native)) {
        nlh_step_installed = 0;
    }
}

/* ---- Arming the hold, its rows and status ---- */

/* gate.nav_local_hold(): the hold on (UI thread, before the first admitted frame). Again: 1, no change. */
static int nlh_arm(void) {
    if (nlh_on) {
        return 1;
    }
    if (!stats.active || stats.issued || (boot_mode && boot_phase) || GetCurrentThreadId() != ui_thread) {
        nlh_stage = "state";
        return 0;
    }
    nlh_held = nlh_ticks = nlh_tick_last = nlh_first_tick = nlh_first_owner = nlh_last_owner = 0;
    nlh_pairs = 0;
    memset(nlh_scopes, 0, sizeof(nlh_scopes));
    if (!nrw_install()) {
        nlh_stage = nrw_stage;
        return 0;
    }
    InterlockedExchange(&nlh_on, 1);
    nlh_stage = "armed";
    return 1;
}
/* The hold's rows since the last call, one a line (the probe logs them), and cleared; 0 none. */
static size_t nlh_take_rows(char *out, size_t capacity) {
    const size_t n = nlh_text_used <= capacity ? nlh_text_used : 0;
    if (n) {
        memcpy(out, nlh_text, n);
    }
    nlh_text_used = 0;
    return n;
}
/* The NAV_LOCAL_HOLD status row. */
static int nlh_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "on", nlh_on);
    status_text(&row, "stage", nlh_stage);
    status_int(&row, "installed", nrw_installed);
    status_u64(&row, "held", nlh_held);
    status_u64(&row, "ticks", nlh_ticks);
    status_key(&row, "first");
    status_append_u64(&row, nlh_first_tick);
    status_append_text(&row, ":");
    status_append_hex_u64(&row, nlh_first_owner);
    status_key(&row, "last");
    status_append_u64(&row, nlh_tick_last);
    status_append_text(&row, ":");
    status_append_hex_u64(&row, nlh_last_owner);
    status_u64(&row, "ui", nlh_scopes[0]);
    status_u64(&row, "dispatch", nlh_scopes[1]);
    status_u64(&row, "present", nlh_scopes[2]);
    status_u64(&row, "render", nlh_scopes[3]);
    status_u64(&row, "view", nlh_scopes[4]);
    status_uint(&row, "pairs", nlh_pairs);
    status_int(&row, "preview_step", nlh_step_installed);
    status_u64(&row, "blocked", nlh_steps_held);
    status_u64(&row, "at", nlh_step_tick);
    return status_end(&row);
}

#include "determinism/navigation/nav_local_hold/c_kept_owned.h"
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/navigation/nav_local_hold/rust_check.h"
#endif
#else
#include "determinism/navigation/nav_local_hold/rust.h"
#endif
