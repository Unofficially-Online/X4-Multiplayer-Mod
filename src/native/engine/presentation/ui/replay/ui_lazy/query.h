/* UI lazy, part: who asks, and the decision.
 * A call with the Lua runtime or one of X4's display sites on its stack is a UI query. Every UI query
 * is a row, and so is every call in the row window. The simulation's own calls are counted by call
 * site. */

/* ---- Who asks: the Lua runtime on the stack ---- */

static int ul_display_rva(uint32_t rva);
#include "presentation/ui/replay/ui_lazy/c_kept_query.h"
/* The row window; a configuration rerun with the same window is accepted. Before arming. */
static int ul_window(uint64_t from, uint64_t to) {
    if (ul_installed) {
        return from == ul_window_from && to == ul_window_to;
    }
    if (to && (from < 1 || to < from || to - from > 600)) {
        return 0;
    }
    ul_window_from = from;
    ul_window_to = to;
    return 1;
}

/* ---- Simulation calls by caller ---- */

/* (target, the image return address of the call, the one above it) -> count, always on while armed: a run
 * whose clients part on a lazy update names the call site without a row window. MoveWorker only: no lock. */
static ul_caller_t ul_callers[UL_CALLERS];
static uint64_t ul_callers_full;
static void ul_caller_count(unsigned target, const uint32_t *chain) {
    uint32_t h = (chain[0] * 0x9e3779b1u) ^ (chain[1] * 0x85ebca6bu) ^ target;
    for (unsigned i = 0; i < UL_CALLERS; i++) {
        ul_caller_t *e = &ul_callers[(h + i) & (UL_CALLERS - 1)];
        if (!e->used) {
            e->used = 1;
            e->target = (uint8_t)target;
            e->c0 = chain[0];
            e->c1 = chain[1];
            e->count = 1;
            return;
        }
        if (e->target == target && e->c0 == chain[0] && e->c1 == chain[1]) {
            ++e->count;
            return;
        }
    }
    ++ul_callers_full;
}
static int ul_caller_order(const void *a, const void *b) {
    const ul_caller_t *p = a, *q = b;
    if (p->target != q->target) {
        return p->target < q->target ? -1 : 1;
    }
    if (p->c0 != q->c0) {
        return p->c0 < q->c0 ? -1 : 1;
    }
    return p->c1 < q->c1 ? -1 : p->c1 > q->c1;
}
/* UI_LAZY_CALLERS: one token per call site in a fixed order, 'c|t|u|b|m|n|w|p|o|r|s|a:caller/above=count'. */
static int ul_callers_text(char *out, size_t cap) {
    static ul_caller_t sorted[UL_CALLERS];
    unsigned n = 0;
    for (unsigned i = 0; i < UL_CALLERS; i++) {
        if (ul_callers[i].used) {
            sorted[n++] = ul_callers[i];
        }
    }
    qsort(sorted, n, sizeof(sorted[0]), ul_caller_order);
    status_row row = status_begin(out, cap);
    status_uint(&row, "sites", n);
    status_u64(&row, "full", ul_callers_full);
    for (unsigned i = 0; i < n && status_fits(&row); i++) {
        status_separate(&row);
        status_append_char(&row, "ctubmnwporsa"[sorted[i].target < UL_TARGETS ? sorted[i].target : 0]);
        status_append_text(&row, ":");
        status_append_hex(&row, sorted[i].c0);
        status_append_text(&row, "/");
        status_append_hex(&row, sorted[i].c1);
        status_append_text(&row, "=");
        status_append_uint(&row, sorted[i].count);
    }
    return status_end(&row);
}

/* ---- X4's own display code that asks like the UI ---- */

/* A display request may come from a budget row several calls above the recorded chain. */
#include "presentation/ui/replay/ui_lazy/c_shared_sites.h"
static struct {
    uint64_t blocked, passed, target[UL_TARGETS];
} ul_display;
#define ul_display_blocked ul_display.blocked
#define ul_display_passed ul_display.passed
#define ul_display_target ul_display.target

static int ul_display_rva(uint32_t rva) {
    for (unsigned i = 0; i < UL_DISPLAY_RANGES; i++) {
        if (rva - ul_display_ranges[i].start < ul_display_ranges[i].size) {
            return 1;
        }
    }
    return 0;
}

/* ---- The decision ---- */

/* 1: X4's menus or their Lua ask before the first step, on the main thread, while the MoveWorker loads the world
 * (ui_guard/c_kept.h). An update they made then would be made on this PC alone. The load's own calls come on the
 * MoveWorker. No row: the identities are being read. */
static int ul_before_steps(void) {
    if (ul_mode < UL_BLOCK || !boot_mode || boot_phase >= 3 || GetCurrentThreadId() != main_thread) {
        return 0;
    }
    uint32_t chain[UL_CHAIN];
    int display = 0;
    if (!(ul_from_lua_fn ? ul_from_lua_fn : ul_stack_from_lua)(chain, &display) && !display) {
        return 0;
    }
    ++ul_early;
    return 1;
}
/* 1: a UI query in an admitted frame, or before the first one, that 'block' skips; 0: run natively. */
static int ul_ui_query(unsigned target, const void *container, uint64_t a1, uint64_t a2) {
    if (!ul_mode || !(stats.active && boot_phase == 3)) {
        return ul_before_steps();
    }
    int window = ul_window_to && stats.issued >= ul_window_from && stats.issued <= ul_window_to;
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&ul_other[target]);
        if (window) {
            uint32_t off[UL_CHAIN];
            int display;
            (ul_from_lua_fn ? ul_from_lua_fn : ul_stack_from_lua)(off, &display);
            ul_record(target, container, off, 0, 0, a1, a2, ul_state_of(target, container));
        }
        return 0;
    }
    uint32_t chain[UL_CHAIN];
    int display = 0;
    int lua = (ul_from_lua_fn ? ul_from_lua_fn : ul_stack_from_lua)(chain, &display);
    if (!lua && display) {
        int skip = ul_mode >= UL_BLOCK;
        if (skip) {
            ++ul_display_blocked;
            ++ul_display_target[target];
        } else {
            ++ul_display_passed;
        }
        if (window) {
            ul_record(target, container, chain, skip, 0, a1, a2, ul_state_of(target, container));
        }
        return skip;
    }
    if (!lua) {
        ++ul_sim[target];
        ul_caller_count(target, chain);
        if (window) {
            ul_record(target, container, chain, 0, 0, a1, a2, ul_state_of(target, container));
        }
        return 0;
    }
    /* A replayed call that forces the update, reaches a container's builds or a ship's trade orders, sets a
     * limit by the table of its needs, or runs nested inside an admitted replayed step (e.g. Container::UpdateTradeOffers
     * calling UpdateProduction/units) is a simulation step. */
    if (((target == UL_CARGO && (a2 & 0xff)) || (target == UL_TRADE && (a1 & 0xff)) ||
         target == UL_BUILD || target == UL_ORDERS || (target == UL_NEED && (a2 & 0xff)) ||
         (ul_replayed_depth > 0 && target != UL_MAP)) &&
        InterlockedCompareExchange(&uirep_replaying, 0, 0)) {
        ++ul_replayed;
        if (window) {
            ul_record(target, container, chain, 0, 1, a1, a2, ul_state_of(target, container));
        }
        return 0;
    }
    ++ul_lua[target];
    int block = ul_mode >= UL_BLOCK;
    if (block) {
        ++ul_blocked;
    }
    ul_record(target, container, chain, block, 1, a1, a2, ul_state_of(target, container));
    return block;
}
