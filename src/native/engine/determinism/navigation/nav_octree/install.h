/* Nav octrees, part: sites, pins, arm, check, restore. */

/* ---- Sites, pins, arm, check, restore ---- */

#include "x4/ui/nav_view.h"

static int noct_site_used(unsigned i) {
    if (noct_sites[i].kind == NOCT_K_POSE || noct_sites[i].kind == NOCT_K_PLACE) {
        return noct_snapshot;
    }
    if (i < NOCT_BASE_SITES || noct_mode >= NOCT_DEADLINE) {
        return 1;
    }
    return noct_snapshot && (noct_sites[i].kind == NOCT_K_REQUEST || noct_sites[i].kind == NOCT_K_INVALIDATE);
}
static unsigned char *noct_stub(unsigned i) {
    return noct_stubs + 0x20u * i;
}
static int32_t noct_rel_to(unsigned i, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(noct_sites[i].rva) + 5));
}
/* 0 original, 1 ours (its stub), -1 anything else. */
static int noct_site_state(unsigned i) {
    unsigned char now[5];
    int32_t d;
    if (!read_local(X4P(noct_sites[i].rva), now, 5) || now[0] != noct_sites[i].op) {
        return -1;
    }
    memcpy(&d, now + 1, 4);
    if (d == noct_rel_to(i, X4P(noct_sites[i].target))) {
        return 0;
    }
    return noct_stubs && d == noct_rel_to(i, noct_stub(i)) ? 1 : -1;
}
static int noct_pin_ok(const noct_pin *pin) {
    static unsigned char copy[0xc00];
    if (pin->size > sizeof(copy) || !read_local(X4P(pin->rva), copy, pin->size)) {
        return 0;
    }
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        unsigned at = noct_sites[i].rva;
        if (at < pin->rva || at + 5 > pin->rva + pin->size) {
            continue;
        }
        if (noct_site_state(i) < 0) {
            return 0;
        }
        int32_t d = noct_rel_to(i, X4P(noct_sites[i].target));
        memcpy(copy + (at - pin->rva) + 1, &d, 4);
    }
    return hash_ok(copy, pin->size, pin->sha);
}
static int noct_pins_ok(void) {
    for (unsigned p = 0; p < sizeof(noct_pins) / sizeof(*noct_pins); p++) {
        if (!noct_pin_ok(&noct_pins[p])) {
            return 0;
        }
    }
    if (noct_snapshot) {
        for (unsigned p = 0; p < sizeof(noct_snapshot_pins) / sizeof(*noct_snapshot_pins); p++) {
            if (!noct_pin_ok(&noct_snapshot_pins[p])) {
                return 0;
            }
        }
    }
    if (noct_mode >= NOCT_DEADLINE) {
        for (unsigned p = 0; p < sizeof(noct_deadline_pins) / sizeof(*noct_deadline_pins); p++) {
            if (!noct_pin_ok(&noct_deadline_pins[p])) {
                return 0;
            }
        }
    }
    return 1;
}
static unsigned char *noct_alloc_near(unsigned size) {
    uintptr_t at = (uintptr_t)(X4P(noct_sites[0].rva)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int fits = 1;
            for (unsigned i = 0; fits && i < NOCT_SITES; i++) {
                intptr_t lo = (intptr_t)p - (intptr_t)(X4P(noct_sites[i].rva) + 5),
                         hi = (intptr_t)(p + size) - (intptr_t)(X4P(noct_sites[i].rva) + 5);
                fits = lo >= INT32_MIN && hi <= INT32_MAX;
            }
            if (fits) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static void *noct_target(unsigned i) {
    switch (noct_sites[i].kind) {
        case NOCT_K_POP:
            return (void *)noct_pop;
        case NOCT_K_BUILD:
            return (void *)noct_build;
        case NOCT_K_OCTREE:
            return (void *)noct_octree;
        case NOCT_K_REQUEST:
            return (void *)noct_request;
        case NOCT_K_INVALIDATE:
            return (void *)noct_invalidate;
        case NOCT_K_EXISTING:
            return (void *)noct_existing;
        case NOCT_K_POSE:
            return (void *)noct_part_pose;
        case NOCT_K_PLACE:
            return (void *)noct_child_place;
        default:
            return (void *)noct_get;
    }
}
static int noct_write_stubs(void) {
    DWORD old, ignored;
    if (!VirtualProtect(noct_stubs, NOCT_STUB_SIZE, PAGE_READWRITE, &old)) {
        return 0;
    }
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
        void *target = noct_target(i);
        memcpy(noct_stub(i), jump, 6);
        memcpy(noct_stub(i) + 6, &target, 8);
    }
    int ok = VirtualProtect(noct_stubs, NOCT_STUB_SIZE, PAGE_EXECUTE_READ, &ignored) != 0;
    FlushInstructionCache(GetCurrentProcess(), noct_stubs, NOCT_STUB_SIZE);
    return ok;
}
static int noct_stubs_owned(void) {
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        void *t = NULL;
        if (!read_local(noct_stub(i) + 6, &t, 8) || t != noct_target(i) || noct_stub(i)[0] != 0xff ||
            noct_stub(i)[1] != 0x25) {
            return 0;
        }
    }
    return 1;
}
static int noct_cas(unsigned i, int32_t expected, int32_t value) {
    unsigned char e[4], v[4];
    memcpy(e, &expected, 4);
    memcpy(v, &value, 4);
    return view_cas_bytes(noct_sites[i].rva + 1, e, v, 4);
}
static int noct_unpatch(void) {
    if (noct_view_ask_done) {
        const int state = noct_view_ask_state();
        if (state == 0 || (state == 1 && noct_view_ask_patch(0))) {
            noct_view_ask_done = 0;
        }
    }
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        if (noct_done & (1u << i)) {
            int state = noct_site_state(i);
            if (state == 1 &&
                noct_cas(i, noct_rel_to(i, noct_stub(i)), noct_rel_to(i, X4P(noct_sites[i].target)))) {
                noct_done &= ~(1u << i);
            } else if (state == 0) {
                noct_done &= ~(1u << i);
            }
        }
    }
    return !noct_done && !noct_view_ask_done;
}
static int noct_slot1_swap(void *expected, void *value) {
    unsigned char *p = X4P(NOCT_SLOT1_ENTRY);
    DWORD old, ignored;
    if (!VirtualProtect(p, 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)p, value, expected);
    VirtualProtect(p, 8, old, &ignored);
    return actual == expected;
}
static void noct_restore_slot1(void) {
    if (noct_slot1_swapped && noct_slot1_swap((void *)noct_slot1, X4P(NOCT_SLOT1))) {
        noct_slot1_swapped = 0;
    }
}
static void noct_reset_counters(void) {
    noct_join_nmarked = 0;
    noct_join_marked_hides = 0;
    noct_join_nwaits = 0;
    noct_join_native_records = noct_join_waited_ms = noct_join_wait_left = noct_join_shown_added = 0;
    noct_join_hold = 0;
    noct_join_nextra = 0;
    noct_join_sweep = 0;
    memset(noct_join_swept, 0, sizeof(noct_join_swept));
    noct_closed = noct_busy = noct_held = noct_deferred = noct_joining = noct_drained = 0;
    noct_rows = noct_failures = 0;
    noct_pops = noct_builds = noct_deferrals = noct_join_builds = noct_free_builds = noct_build_us =
            noct_max_build_us = noct_waited = 0;
    noct_joins = noct_join_passes = noct_join_us = noct_max_join_us = noct_last_pending = noct_max_pending =
            noct_held_deferred = noct_asks_held = 0;
    noct_view_asks = 0;
    noct_requested = noct_published = noct_hides = noct_rerequests = noct_invalidations = noct_stale =
            noct_unrecorded = noct_inline = 0;
    noct_inline_us = noct_max_inline_us = noct_postponed = noct_max_records = noct_max_hidden =
            noct_drain_us = 0;
    memset(noct_records, 0, sizeof(noct_records));
    memset(noct_id_bloom, 0, sizeof(noct_id_bloom));
    noct_record_count = noct_live = 0;
    noct_hidden_count = 0;
    noct_next_due = NOCT_NEVER;
    noct_gen = noct_serial = noct_inval_count = noct_visible_tick = 0;
    noct_restored = 0;
    memset(noct_order, 0, sizeof(noct_order));
    memset(noct_slot_reports, 0, sizeof(noct_slot_reports));
    noct_fresh_count = 0;
    noct_next_index = noct_shown_index = noct_local_w = noct_agreed_total = noct_local_records =
            noct_reports = noct_max_wait = noct_held_id = noct_unheard = 0;
    noct_silent = 0;
    noct_keys_hash = 0xcbf29ce484222325ull;
    noct_enumerated = 0;
    noct_apart = 0;
    noct_ready_count = 0;
    noct_meet_count = 0;
    noct_own_opened = noct_own_looks = noct_own_given = noct_own_thrown = noct_own_stays = noct_own_spared = 0;
    noct_own_unseen = noct_own_lacked = noct_own_shared_met = 0;
    noct_left_count = noct_left_dropped = 0;
    noct_first_count = 0;
    noct_first_taken = noct_oldest_taken = noct_reports_short = 0;
    memset(noct_left, 0, sizeof(noct_left));
    noct_own_count = noct_named_count = noct_late_count = noct_absent_count = 0;
    memset(noct_told_was, 0, sizeof(noct_told_was));
    memset(noct_order_told, 0, sizeof(noct_order_told));
    noct_told_all = noct_told_kept = noct_told_absent = noct_told_missing = noct_told_unlike = noct_told_after = 0;
    noct_held_flag = 0;
    noct_building = 0;
    noct_look_frame_count = 0;
    noct_looks = 0;
    noct_look_overflow = 0;
    noct_snap_clear();
    noct_snap_captured = noct_snap_gone = noct_snap_used = noct_snap_live = noct_snap_waits =
            noct_snap_max_parts = noct_snap_us = 0;
    noct_snap_max_us = noct_snap_dropped = noct_snap_unwanted = 0;
    noct_builder_view = -1;
    noct_main_view = -1;
}
/* Before the first admitted frame, on the MoveWorker. */
static int noct_arm(int mode, unsigned delay, int snapshot) {
    if (noct_installed) {
        return stats.active && noct_mode == mode && noct_snapshot == !!snapshot;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        mode < NOCT_OBSERVE || mode > NOCT_AGREED) {
        return 0;
    }
    if (mode == NOCT_DEADLINE && (!delay || delay > NOCT_DELAY_MAX)) {
        noct_stage = "delay";
        return 0;
    }
    if (mode == NOCT_AGREED && wire_version != 3) {
        noct_stage = "wire";
        return 0;
    } /* reports ride the protocol 3 input wire */
    int prior = noct_mode, prior_snapshot = noct_snapshot;
    noct_mode = mode;
    noct_snapshot = !!snapshot;
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        if (noct_site_used(i) && noct_site_state(i) != 0) {
            noct_mode = prior;
            noct_snapshot = prior_snapshot;
            noct_stage = "site";
            return 0;
        }
    }
    if (noct_snapshot && *(void **)(X4P(NOCT_SLOT1_ENTRY)) != (void *)(X4P(NOCT_SLOT1))) {
        noct_mode = prior;
        noct_snapshot = prior_snapshot;
        noct_stage = "slot1";
        return 0;
    }
    if (!noct_pins_ok()) {
        noct_mode = prior;
        noct_snapshot = prior_snapshot;
        noct_stage = "pins";
        return 0;
    }
    if (mode >= NOCT_DEADLINE && noct_view_ask_state() != 0) {
        noct_mode = prior;
        noct_snapshot = prior_snapshot;
        noct_stage = "view_ask";
        return 0;
    }
    noct_mode = prior;
    noct_snapshot = prior_snapshot;
    if (snapshot && !noct_snap_scratch) {
        noct_snap_scratch = VirtualAlloc(NULL, (size_t)NOCT_SNAP_PARTS * NOCT_SNAP_ENTRY,
                                         MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        SESSION_BUFFER(noct_snap_scratch);
    }
    if (snapshot && !noct_snap_event) {
        noct_snap_event = CreateEventW(NULL, TRUE, FALSE, NULL);
    }
    if (snapshot && (!noct_snap_scratch || !noct_snap_event)) {
        noct_stage = "snapshot_memory";
        return 0;
    }
    unsigned char *cache = NULL;
    if (!read_local(X4P(NOCT_CACHE), &cache, 8) || !cache || noct_pending(cache) < 0) {
        noct_stage = "cache";
        return 0;
    }
    if (!noct_stubs) {
        noct_stubs = noct_alloc_near(NOCT_STUB_SIZE);
    }
    if (!noct_stubs) {
        noct_stage = "memory";
        return 0;
    }
    if (!noct_write_stubs()) {
        noct_stage = "stubs";
        return 0;
    }
    if (!noct_open) {
        noct_open = CreateEventW(NULL, TRUE, TRUE, NULL);
    }
    if (!noct_open) {
        noct_stage = "event";
        return 0;
    }
    if (!noct_lock_ready) {
        InitializeCriticalSection(&noct_lock);
        noct_lock_ready = 1;
    }
    EnterCriticalSection(&noct_lock);
    noct_reset_counters();
    noct_mode = mode;
    noct_delay = mode == NOCT_DEADLINE ? delay : NOCT_DELAY_DEFAULT;
    SetEvent(noct_open);
    noct_snapshot = !!snapshot;
    noct_slot1_original = (noct_slot1_fn)(void *)(X4P(NOCT_SLOT1));
    noct_lookup_original = (noct_lookup_fn)(void *)(X4P(NOCT_LOOKUP));
    noct_append_original = (noct_append_fn)(void *)(X4P(NOCT_APPEND));
    LeaveCriticalSection(&noct_lock);
    /* The octree hook and the build first: a pop or a request through our stub always meets them. */
    static const unsigned order[NOCT_SITES] = {18, 17, 16, 3, 2, 0, 1, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15};
    for (unsigned k = 0; k < NOCT_SITES; k++) {
        unsigned i = order[k];
        if (!noct_site_used(i)) {
            continue;
        }
        if (!noct_cas(i, noct_rel_to(i, X4P(noct_sites[i].target)), noct_rel_to(i, noct_stub(i)))) {
            noct_unpatch();
            noct_mode = NOCT_OFF;
            noct_snapshot = 0;
            noct_stage = "cas";
            return 0;
        }
        noct_done |= 1u << i;
    }
    /* Slot 1 last: a request through our stub has always marked its object before a build can look for it. */
    if (snapshot) {
        if (!noct_slot1_swap(X4P(NOCT_SLOT1), (void *)noct_slot1)) {
            noct_unpatch();
            noct_mode = NOCT_OFF;
            noct_snapshot = 0;
            noct_stage = "slot1_swap";
            return 0;
        }
        noct_slot1_swapped = 1;
    }
    if (mode >= NOCT_DEADLINE) {
        if (!noct_view_ask_patch(1)) {
            noct_restore_slot1();
            noct_unpatch();
            noct_mode = NOCT_OFF;
            noct_snapshot = 0;
            noct_stage = "view_ask_cas";
            return 0;
        }
        noct_view_ask_done = 1;
    }
    noct_installed = 1;
    noct_stage = "armed";
    noct_told_open();
    return 1;
}
static int noct_owned(void) {
    if (!noct_installed) {
        return 1;
    }
    if (noct_slot1_swapped && *(void **)(X4P(NOCT_SLOT1_ENTRY)) != (void *)noct_slot1) {
        return 0;
    }
    if (noct_view_ask_done && noct_view_ask_state() != 1) {
        return 0;
    }
    for (unsigned i = 0; i < NOCT_SITES; i++) {
        if ((noct_done & (1u << i)) && noct_site_state(i) != 1) {
            return 0;
        }
    }
    return noct_stubs_owned();
}
/* Main-thread tick check; any failure stops the gate with reason 137. */
static int noct_check(void) {
    if (InterlockedCompareExchange64(&noct_failures, 0, 0)) {
        noct_open_builds();
        return 0;
    }
    const char *why = !noct_owned() ? "site_changed" : !noct_pins_ok() ? "block_changed" : NULL;
    if (why) {
        noct_open_builds();
        return noct_fail(why);
    }
    return 1;
}
static void noct_restore(void) {
    if (!noct_installed) {
        return;
    }
    noct_open_builds();
    noct_restore_slot1();
    x4octs_end();
    if (noct_unpatch() && !noct_slot1_swapped) {
        noct_installed = 0;
        noct_restored = 1;
    }
}
