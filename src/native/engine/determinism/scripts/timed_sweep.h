/* Timed sweep: an object's timed influences are swept only by simulation reads, the same on every PC.
 * X4 deletes expired influences (hits, stances, region fields) at the first read after a sweep falls due.
 * The render reads what one client sees, so the sweeps, and the simulation reads between them, differed.
 * On in every session: native_gate_timed_sweep = true; 'observe' sweeps as X4 does and writes rows.
 * Limits: a read in a client's own scope may still see an expired entry (a glow, a weapon's look).
 * History: docs/native/history/timed_sweep.md */

#ifndef X4MP_RUST_TIMED_SWEEP /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Every read of an object's influence list first calls X4's sweep (TSW_ENTRY), whose entry is hooked here.
 * Not due (most calls): X4's own path at once. Due in a client's own scope (render, camera, UI, presentation,
 * view, a cache build, X4's main thread or a helper of its save): no sweep; the simulation's next read
 * makes it.
 * Every other caller is the simulation's, so every sweep happens at a simulation read on every client. */

/* Entry points (callers in core/gate.c unless named).
 * The gate.* methods are in determinism/scripts/lua/timed_sweep_lua.h.
 *   tsw_arm(mode)                       gate.timed_sweep(1 on | 2 observe): before the first tick, frame thread
 *   tsw_entry(list)                     called by X4 through the entry jump, on any thread
 *   tsw_status(out, capacity)           the TIMED_SWEEP status row
 *   tsw_row_text(index, out, capacity)  gate.timed_sweep_row: one row of a sweep in a client's scope (observe)
 * Status: sim= sweeps at a simulation read / their hash; local= due in a client's own scope; by= those per
 * scope (render/camera/ui/present/view/cache/main); passed= not due. Two clients agree on the hash only when
 * they swept the same lists at the same steps. */

/* ---- X4 facts ---- */

#include "determinism/scripts/timed_sweep/types.h"
static int tsw_mode, tsw_installed;
static const char *tsw_why = "off";
#include "determinism/scripts/timed_sweep/c_shared_page.h"
static volatile LONG64 tsw_sim, tsw_local, tsw_passed, tsw_by[TSW_BY_N], tsw_rows;
static volatile LONG64 tsw_hash;
#include "determinism/scripts/timed_sweep/c_shared_ring.h"
static tsw_fn tsw_original_test; /* tests: in place of the trampoline */
static int (*tsw_scope_test)(void); /* tests: the caller's scope (-1 the simulation) */

/* ---- Whose read ---- */

/* The caller's own scope (TSW_BY_*), -1: the simulation's. */
static int tsw_scope(void) {
    if (tsw_scope_test) {
        return tsw_scope_test();
    }
    if (tsw_saver || (main_thread && GetCurrentThreadId() == main_thread)) {
        return TSW_BY_MAIN;
    }
    switch (view_ui_scope()) {
        case VIEW_UI_RENDER:
            return TSW_BY_RENDER;
        case VIEW_UI_CAMERA:
            return TSW_BY_CAMERA;
        case VIEW_UI_SLOT6:
            return TSW_BY_UI;
        case VIEW_UI_PRESENT:
            return TSW_BY_PRESENT;
        case VIEW_UI_VIEW:
            return TSW_BY_VIEW;
        case VIEW_UI_NONE:
            return GetCurrentThreadId() == ui_thread && animl_local_context() ? TSW_BY_CACHE : -1;
        default:
            return -1; /* a replayed action's dispatch: every client's */
    }
}

/* ---- The sweep ---- */

static uint64_t tsw_mix(uint64_t h, uint64_t v) {
    h ^= v + 0x9e3779b97f4a7c15ULL + (h << 6) + (h >> 2);
    return h;
}
#include "determinism/scripts/timed_sweep/c_kept_row.h"
static void tsw_dispatch(void *list) {
    tsw_fn original = tsw_original_test ? tsw_original_test : (tsw_fn)(void *)(tsw_page + TSW_TRAMPOLINE);
    const double *now = animc_now();
    double next = 0;
    if (!now || !list || !read_local((unsigned char *)list + TSW_NEXT, &next, 8) ||
        next > *now) { /* not due: X4 returns at once */
        InterlockedIncrement64(&tsw_passed);
        original(list);
        return;
    }
    const double t = *now;
    const int by = tsw_scope();
    if (by >= 0) {
        InterlockedIncrement64(&tsw_local);
        InterlockedIncrement64(&tsw_by[by]);
        if (tsw_mode == TSW_ON) {
            return; /* the simulation's next read sweeps (counted, no row: the render reads every frame) */
        }
        original(list);
        double after = 0;
        read_local((unsigned char *)list + TSW_NEXT, &after, 8);
        tsw_row((unsigned)by, next, t, after, 1);
        return;
    }
    original(list);
    double after = 0;
    read_local((unsigned char *)list + TSW_NEXT, &after, 8);
    InterlockedIncrement64(&tsw_sim);
    uint64_t tb = 0, ab = 0;
    memcpy(&tb, &t, 8);
    memcpy(&ab, &after, 8);
    for (;;) { /* order-free over the step's sweeps: a sum of per-sweep mixes */
        const LONG64 was = InterlockedCompareExchange64(&tsw_hash, 0, 0);
        const uint64_t add = tsw_mix(tsw_mix(tsw_mix(0x51ed270b2c7a5e1dULL, stats.issued), tb), ab);
        if (InterlockedCompareExchange64(&tsw_hash, (LONG64)((uint64_t)was + add), was) == was) {
            break;
        }
    }
}
#include "determinism/scripts/timed_sweep/c_kept.h"

/* ---- Status and rows ---- */

static int tsw_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_text(&row, "mode", tsw_mode == TSW_ON ? "on" : tsw_mode == TSW_OBSERVE ? "observe" : "off");
    status_int(&row, "installed", tsw_installed);
    status_int(&row, "intact", tsw_intact());
    status_text(&row, "why", tsw_why);
    status_key(&row, "sim");
    status_append_i64(&row, tsw_sim);
    status_append_text(&row, "/");
    status_append_hex64(&row, InterlockedCompareExchange64(&tsw_hash, 0, 0));
    status_i64(&row, "local", tsw_local);
    status_key(&row, "by");
    status_append_i64(&row, tsw_by[0]);
    status_append_text(&row, "/");
    status_append_i64(&row, tsw_by[1]);
    status_append_text(&row, "/");
    status_append_i64(&row, tsw_by[2]);
    status_append_text(&row, "/");
    status_append_i64(&row, tsw_by[3]);
    status_append_text(&row, "/");
    status_append_i64(&row, tsw_by[4]);
    status_append_text(&row, "/");
    status_append_i64(&row, tsw_by[5]);
    status_append_text(&row, "/");
    status_append_i64(&row, tsw_by[6]);
    status_i64(&row, "passed", tsw_passed);
    status_i64(&row, "rows", tsw_rows);
    return status_end(&row);
}
/* gate.timed_sweep_row(i): the row of index i, nil past the last (older ones evicted). */
static int tsw_row_text(uint64_t index, char *out, size_t capacity) {
    const LONG64 count = InterlockedCompareExchange64(&tsw_rows, 0, 0);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)TSW_ROWS && index < (uint64_t)(count - (LONG64)TSW_ROWS)) {
        status_row row = status_begin(out, capacity);
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    tsw_row_t r;
    EnterCriticalSection(&tsw_lock);
    r = tsw_ring[index % TSW_ROWS];
    LeaveCriticalSection(&tsw_lock);
    status_row row = status_begin(out, capacity);
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r.tick);
    status_text(&row, "scope", r.by < TSW_BY_N ? tsw_by_names[r.by] : "?");
    status_uint(&row, "swept", r.swept);
    status_fixed(&row, "next", r.next, 6);
    status_fixed(&row, "now", r.now, 6);
    status_fixed(&row, "after", r.after, 6);
    return status_end(&row);
}
#else
#include "determinism/scripts/timed_sweep/rust.h"
#endif
