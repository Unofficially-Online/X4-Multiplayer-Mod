/* Nav meshes, part: sites, stubs, pins, arm, check, restore. */

/* ---- Sites, stubs, pins, arm, check, restore ---- */

/* X4's functions the hooks call, and the app-state flags (at arming). */
static void nmesh_calls_native(void) {
    nmesh_hier_call = (nmesh_hier_fn)(void *)(X4P(NMESH_HIER));
    nmesh_gtr_call = (nmesh_gtr_fn)(void *)(X4P(NMESH_GTR));
    nmesh_part_pose_call = (nmesh_part_pose_fn)(void *)(X4P(NMESH_PART_POSE));
    nmesh_node_call = (nmesh_node_fn)(void *)(X4P(NMESH_NODE));
    nmesh_gather_call = (nmesh_gather_fn)(void *)(X4P(NMESH_GATHER));
    nmesh_publish_call = (nmesh_publish_fn)(void *)(X4P(NMESH_PUBLISH));
    nmesh_tile_call = (nmesh_tile_fn)(void *)(X4P(NMESH_TILE));
    nmesh_post_call = (nmesh_post_fn)(void *)(X4P(NMESH_POST));
    nmesh_slots_post_call = (nmesh_slots_post_fn)(void *)(X4P(NMESH_SLOTS_POST));
    nmesh_tile_ref_call = (nmesh_tile_ref_fn)(void *)(X4P(NMESH_TILE_REF));
    nmesh_tile_remove_call = (nmesh_tile_remove_fn)(void *)(X4P(NMESH_TILE_REMOVE));
    nmesh_tile_add_call = (nmesh_tile_add_fn)(void *)(X4P(NMESH_TILE_ADD));
    nmesh_free_call = (nmesh_free_fn)(void *)(X4P(NMESH_FREE));
    nmesh_delete_call = (nmesh_delete_fn)(void *)(X4P(NMESH_DELETE));
    nmesh_ask_call = (nmesh_ask_fn)(void *)(X4P(NMESH_ASK));
    nmesh_erase_call = (nmesh_erase_fn)(void *)(X4P(NMESH_SET_ERASE));
    nmesh_app_flags = X4P(NMESH_APP_FLAGS);
    nmesh_exists = nmesh_exists_native;
    nmesh_is_there = nmesh_is_there_native;
    nmesh_is_owned = nmesh_is_owned_native;
    nmesh_lies_owned = nmesh_lies_owned_native;
    nmesh_is_shared = nmesh_is_shared_native;
    nmesh_common_waits = nmesh_common_waits_native;
#ifdef X4_RUST_BRIDGE
    static const nmesh_plan_doors plans = {nmesh_lane, nmesh_row_told, nmesh_hurry, nmesh_hurried_now,
                                           nmesh_waiting_now};
    x4sown_plans_by(&plans);
    nmesh_has_owner = x4sown_has_owner;
    nmesh_sector_of = nmesh_sector_of_native;
    nmesh_handed_rests = x4sown_plans_rest;
    nmesh_slots_kept = x4sown_room_ready;
#endif
}
/* A call site's stub is a jump to our function; the wait site's is the pointer cell its import call reads. */
static unsigned char *nmesh_stub(unsigned i) {
    return nmesh_stubs + 0x20u * i;
}
/* The displacement from site i to target. */
static int32_t nmesh_rel_to(unsigned i, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(nmesh_sites[i].rva) + nmesh_sites[i].len));
}
/* The site's bytes as X4 has them (a call or an import call, its displacement to the function or the
 * import's slot). */
static void nmesh_site_original(unsigned i, unsigned char *out) {
    int32_t d = nmesh_rel_to(i, X4P(nmesh_sites[i].target));
    if (nmesh_sites[i].len == 5) {
        out[0] = 0xe8;
    } else {
        out[0] = 0xff;
        out[1] = 0x15;
    }
    memcpy(out + nmesh_sites[i].len - 4, &d, 4);
}
/* 0 original, 1 ours (its stub), -1 anything else. */
static int nmesh_site_state(unsigned i) {
    unsigned len = nmesh_sites[i].len;
    unsigned char now[6];
    int32_t d;
    if (!read_local(X4P(nmesh_sites[i].rva), now, len) ||
        (len == 5 ? now[0] != 0xe8 : (now[0] != 0xff || now[1] != 0x15))) {
        return -1;
    }
    memcpy(&d, now + len - 4, 4);
    if (d == nmesh_rel_to(i, X4P(nmesh_sites[i].target))) {
        return 0;
    }
    return nmesh_stubs && d == nmesh_rel_to(i, nmesh_stub(i)) ? 1 : -1;
}
/* Every pin hashes as pinned, our sites and the watch's bounds call read as X4's bytes. */
static int nmesh_pins_ok(void) {
    static unsigned char copy[0xd80];
    for (unsigned p = 0; p < sizeof(nmesh_pins) / sizeof(*nmesh_pins); p++) {
        if (nmesh_pins[p].size > sizeof(copy) ||
            !read_local(X4P(nmesh_pins[p].rva), copy, nmesh_pins[p].size)) {
            return 0;
        }
        for (unsigned i = 0; i < NMESH_SITES; i++) {
            unsigned at = nmesh_sites[i].rva;
            if (at < nmesh_pins[p].rva || at + nmesh_sites[i].len > nmesh_pins[p].rva + nmesh_pins[p].size) {
                continue;
            }
            if (nmesh_site_state(i) < 0) {
                return 0;
            }
            nmesh_site_original(i, copy + (at - nmesh_pins[p].rva));
        }
        /* The watch's bounds call while it is ours: its X4 bytes (anything else fails the hash). */
        if (nmesh_bounds_installed && NMESH_BOUNDS_SITE >= nmesh_pins[p].rva &&
            NMESH_BOUNDS_SITE + 6u <= nmesh_pins[p].rva + nmesh_pins[p].size &&
            !memcmp(copy + (NMESH_BOUNDS_SITE - nmesh_pins[p].rva), nmesh_bounds_patched, 5)) {
            memcpy(copy + (NMESH_BOUNDS_SITE - nmesh_pins[p].rva), nmesh_bounds_original, 5);
        }
        if (!hash_ok(copy, nmesh_pins[p].size, nmesh_pins[p].sha)) {
            return 0;
        }
    }
    return 1;
}
/* The stubs page, within a rel32 of every site. */
static unsigned char *nmesh_alloc_near(unsigned size) {
    uintptr_t at = (uintptr_t)(X4P(nmesh_sites[0].rva)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int fits = 1;
            for (unsigned i = 0; fits && i < NMESH_SITES; i++) {
                intptr_t next = (intptr_t)(X4P(nmesh_sites[i].rva) + nmesh_sites[i].len);
                fits = (intptr_t)p - next >= INT32_MIN && (intptr_t)(p + size) - next <= INT32_MAX;
            }
            if (fits) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* The function site i's stub leads to. */
static void *nmesh_target(unsigned i) {
    switch (i) {
        case 0:
            return (void *)nmesh_generate;
        case 1:
            return (void *)nmesh_regenerate;
        case NMESH_WAIT_SITE:
            return (void *)nmesh_wait;
        case 3:
        case 4:
            return (void *)nmesh_gather;
        case 5:
            return (void *)nmesh_publish;
        case 6:
            return (void *)nmesh_tile_generate;
        case 7:
            return (void *)nmesh_tile_rebuild;
        case 8:
            return (void *)nmesh_post;
        case 9:
            return (void *)nmesh_hier;
        case 11:
        case 12:
        case 13:
        case 14:
        case 15:
        case 16:
            return (void *)nmesh_slots_post;
        default:
            return (void *)nmesh_part_pose;
    }
}
static int nmesh_write_stubs(void) {
    /* Executable throughout: the stubs are live once a site points at them (a re-arming, the watch's). */
    DWORD old, ignored;
    if (!VirtualProtect(nmesh_stubs, NMESH_STUB_SIZE, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
        void *target = nmesh_target(i);
        if (i == NMESH_WAIT_SITE) {
            memcpy(nmesh_stub(i), &target, 8);
        } else {
            memcpy(nmesh_stub(i), jump, 6);
            memcpy(nmesh_stub(i) + 6, &target, 8);
        }
    }
    int ok = VirtualProtect(nmesh_stubs, NMESH_STUB_SIZE, PAGE_EXECUTE_READ, &ignored) != 0;
    FlushInstructionCache(GetCurrentProcess(), nmesh_stubs, NMESH_STUB_SIZE);
    return ok;
}
/* The stubs still lead to our functions. */
static int nmesh_stubs_owned(void) {
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        void *t = NULL;
        if (i == NMESH_WAIT_SITE) {
            if (!read_local(nmesh_stub(i), &t, 8) || t != nmesh_target(i)) {
                return 0;
            }
            continue;
        }
        if (!read_local(nmesh_stub(i) + 6, &t, 8) || t != nmesh_target(i) || nmesh_stub(i)[0] != 0xff ||
            nmesh_stub(i)[1] != 0x25) {
            return 0;
        }
    }
    return 1;
}
/* A call site whose displacement crosses a 16-byte block (9.00: 0x108793c the generate's call, 0x1088c5d the
 * gather's link). One aligned 16-byte CAS cannot change it, and two in turn leave a torn displacement that
 * X4's builder can call through. Such a site is rewritten as code is patched under running threads: a jump to
 * itself over the call's first two bytes (a thread arriving waits there), every processor serialized, the far
 * block's bytes, serialized again, then the call with its new near bytes. */
static int nmesh_split(unsigned i) {
    return nmesh_sites[i].len == 5 && (((uintptr_t)X4P(nmesh_sites[i].rva) + 1u) & 15u) > 12u;
}
#include "determinism/navigation/nav_mesh/c_kept_split.h"
/* The displacement only: one 16-byte block for the wait site and the call sites that fit one; a split call
 * site by nmesh_split_cas. */
static int nmesh_cas(unsigned i, int32_t expected, int32_t value) {
    if (nmesh_split(i)) {
        return nmesh_split_cas(i, expected, value);
    }
    unsigned char e[4], v[4];
    memcpy(e, &expected, 4);
    memcpy(v, &value, 4);
    return view_cas_bytes(nmesh_sites[i].rva + nmesh_sites[i].len - 4, e, v, 4);
}
/* Every site we patched back to X4's call; 1 when none is left. */
static int nmesh_unpatch(void) {
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        if (nmesh_done & (1u << i)) {
            int state = nmesh_site_state(i);
            if (state == 1 &&
                nmesh_cas(i, nmesh_rel_to(i, nmesh_stub(i)), nmesh_rel_to(i, X4P(nmesh_sites[i].target)))) {
                nmesh_done &= ~(1u << i);
            } else if (state == 0) {
                nmesh_done &= ~(1u << i);
            }
        }
    }
    return !nmesh_done;
}
/* A new arming's state (under the lock). */
static void nmesh_reset_counters(void) {
    nmesh_closed = nmesh_busy_now = nmesh_held = nmesh_deferred = nmesh_joining = 0;
    nmesh_gate = NMESH_GATE_WAIT;
    nmesh_held_id = nmesh_join_tick = nmesh_join_seq = nmesh_deferred_seq = 0;
    nmesh_held_busy = NULL;
    nmesh_time = 0;
    nmesh_join_count = 0;
    nmesh_rows = nmesh_failures = 0;
    nmesh_tstate = NS_NATIVE;
    nmesh_generated = nmesh_regenerated = nmesh_join_builds = nmesh_free_builds = nmesh_waited =
            nmesh_deferrals = nmesh_held_deferred = 0;
    nmesh_joins = nmesh_join_passes = nmesh_join_us = nmesh_max_join_us = nmesh_build_us =
            nmesh_max_build_us = nmesh_last_pending = nmesh_max_pending = 0;
    nmesh_tls_set = nmesh_tls_inits = nmesh_tls_missing = nmesh_receipt_builds = nmesh_unkeyed = nmesh_gated =
            nmesh_pre_gate = nmesh_released = nmesh_gone = nmesh_ended = 0;
    nmesh_async_builds = nmesh_async_inline = nmesh_stalls = nmesh_stall_us = nmesh_max_stall_us =
            nmesh_gather_total_us = nmesh_max_gather_us = 0;
    nmesh_merged = nmesh_merges = nmesh_tiles_swapped = nmesh_tiles_dropped = nmesh_tiles_skipped =
            nmesh_tiles_failed = nmesh_max_k = nmesh_flushed = nmesh_resets = nmesh_wait_us = 0;
    nmesh_win_on = 0;
    nmesh_win_from = nmesh_win_until = 0;
    nmesh_ag_take = nmesh_ready_take = 0;
    memset(nmesh_slot_ready, 0, sizeof(nmesh_slot_ready));
    memset(nmesh_slot_seen, 0, sizeof(nmesh_slot_seen));
    memset(nmesh_slot_holds, 0, sizeof(nmesh_slot_holds));
    nmesh_agreements = nmesh_agree_wait = nmesh_agree_max_wait = nmesh_agree_capped = nmesh_agree_unheard =
            nmesh_agree_admissions = nmesh_agree_reports = 0;
    nmesh_agree_flushed = 0;
    nmesh_agree_silent = 0;
    nmesh_owned_builds = nmesh_owned_first = nmesh_shared_builds = nmesh_shared_late = 0;
    nmesh_asides = nmesh_nhurried = 0;
    nmesh_common_run = 1; /* what waits as a session begins is everybody's */
    nmesh_opens = 0;
    nmesh_shut = nmesh_handed = nmesh_own_in_hand = nmesh_aside_full = 0;
    nmesh_shuts = nmesh_shut_steps = nmesh_shut_most = nmesh_shut_capped = 0;
    memset(&nmesh_shut_by, 0, sizeof(nmesh_shut_by));
    nmesh_hurried_out = nmesh_cuts = nmesh_cut_id = 0;
    nmesh_took = nmesh_took_reopened = nmesh_took_sum = 0;
    nmesh_set_asides = nmesh_aside_skipped = nmesh_asides_back = nmesh_asides_dropped = 0;
    nmesh_asides_lost = nmesh_asides_opened = 0;
    char text[4];
    nmesh_opened_off =
            GetEnvironmentVariableA("X4MP_PLANS_OPENED", text, sizeof(text)) == 1 && text[0] == '0';
    nmesh_ended_off = GetEnvironmentVariableA("X4MP_PLANS_ENDED", text, sizeof(text)) == 1 && text[0] == '0';
    InterlockedExchange64(&nmesh_plans_over, 0);
    nmesh_reopened_off =
            GetEnvironmentVariableA("X4MP_PLANS_REOPENED", text, sizeof(text)) == 1 && text[0] == '0';
    nmesh_shut_reopened = 0;
    free(nmesh_b.tiles_held);
    memset(&nmesh_b, 0, sizeof(nmesh_b));
    nmesh_gathers = nmesh_gathers_native = nmesh_pose_links = nmesh_pose_parts = nmesh_pose_failed = 0;
    nmesh_gq.state = NMESH_GQ_NONE;
    nmesh_gq_thread = 0;
    nmesh_receipt = 0xcbf29ce484222325ull;
    nmesh_restored = 0;
    nmesh_join_forget();
}
/* Under the lock: the mode's first state. Gated modes start open, the gate waiting for the thread's arrival
 * (or the load's request); 'observe' never closes. */
static void nmesh_begin_locked(int mode) {
    nmesh_mode = mode;
    nmesh_closed = 0;
    nmesh_gate = mode == NMESH_SYNC || mode == NMESH_ASYNC ? NMESH_GATE_WAIT : NMESH_GATE_ARRIVED;
    if (nmesh_open) {
        SetEvent(nmesh_open);
    }
}
/* Before the first admitted frame, on the MoveWorker (the probe's arming). */
static int nmesh_arm(int mode) {
    if (nmesh_installed) {
        return stats.active && nmesh_mode == mode;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        (mode != NMESH_OBSERVE && mode != NMESH_SYNC && mode != NMESH_ASYNC)) {
        return 0;
    }
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        if (nmesh_site_state(i) != 0) {
            nmesh_stage = "site";
            return 0;
        }
    }
    if (!nmesh_pins_ok()) {
        nmesh_stage = "pins";
        return 0;
    }
    unsigned char *cache = NULL;
    HANDLE semaphore = NULL;
    if (!read_local(X4P(NMESH_CACHE), &cache, 8) || !cache || nmesh_pending(cache) < 0 ||
        !read_local(cache + NMESH_SEMAPHORE, &semaphore, 8) || !semaphore || nmesh_stopping(cache)) {
        nmesh_stage = "cache";
        return 0;
    }
    if (!nmesh_stubs) {
        nmesh_stubs = nmesh_alloc_near(NMESH_STUB_SIZE);
    }
    if (!nmesh_stubs) {
        nmesh_stage = "memory";
        return 0;
    }
    if (!nmesh_write_stubs()) {
        nmesh_stage = "stubs";
        return 0;
    }
    if (!nmesh_open) {
        nmesh_open = CreateEventW(NULL, TRUE, TRUE, NULL);
    }
    if (!nmesh_open) {
        nmesh_stage = "event";
        return 0;
    }
    if (!nmesh_gq_wake) {
        nmesh_gq_wake = CreateEventW(NULL, FALSE, FALSE, NULL);
    }
    if (!nmesh_gq_done) {
        nmesh_gq_done = CreateEventW(NULL, FALSE, FALSE, NULL);
    }
    if (!nmesh_gq_wake || !nmesh_gq_done) {
        nmesh_stage = "event";
        return 0;
    }
    if (mode == NMESH_OBSERVE) {
        nmesh_pose_sim = 0; /* 'observe' changes nothing */
    }
    if (!nmesh_lock_ready) {
        InitializeCriticalSection(&nmesh_lock);
        nmesh_lock_ready = 1;
    }
    EnterCriticalSection(&nmesh_lock);
    nmesh_reset_counters();
    nmesh_begin_locked(mode);
    LeaveCriticalSection(&nmesh_lock);
    nmesh_tls = nmesh_tls_native;
    nmesh_calls_native();
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        if (!nmesh_cas(i, nmesh_rel_to(i, X4P(nmesh_sites[i].target)), nmesh_rel_to(i, nmesh_stub(i)))) {
            nmesh_unpatch();
            nmesh_mode = NMESH_OFF;
            nmesh_stage = "cas";
            return 0;
        }
        nmesh_done |= 1u << i;
    }
    nmesh_installed = 1;
    nmesh_stage = "armed";
    /* An idle thread sits in X4's own wait (called before the patch): one empty pass brings it to ours. */
    if (mode == NMESH_SYNC || mode == NMESH_ASYNC) {
        ReleaseSemaphore(semaphore, 1, NULL);
    }
    return 1;
}
/* 'async': the release model, before arming (0 refused). */
static int nmesh_set_model(const char *text, size_t length) {
    nmesh_model_t m;
    if (!nmesh_model_parse(text, length, &m)) {
        return 0;
    }
    if (nmesh_installed) {
        return !memcmp(&m, &nmesh_model,
                       sizeof(m)); /* the probe arms again after a UI reload: the same model */
    }
    nmesh_model = m;
    return 1;
}
/* native_gate_nav_mesh_release before arming: 1 'agreed', NMESH_APART, 0 'model' (0 refused: another rule once armed). */
static int nmesh_set_release(int agreed) {
    if (nmesh_installed) {
        return nmesh_agreed == agreed;
    }
    nmesh_agreed = agreed;
    return 1;
}
/* native_gate_nav_mesh_pose before arming: 1 'sim', 0 'stock' (0 refused: another rule once armed). */
static int nmesh_set_pose(int sim) {
    if (nmesh_installed) {
        return nmesh_pose_sim == (sim != 0);
    }
    nmesh_pose_sim = sim != 0;
    return 1;
}
/* Every site we patched, the stubs and the watch are still ours. */
static int nmesh_owned(void) {
    if (!nmesh_installed) {
        return 1;
    }
    for (unsigned i = 0; i < NMESH_SITES; i++) {
        if ((nmesh_done & (1u << i)) && nmesh_site_state(i) != 1) {
            return 0;
        }
    }
    return nmesh_stubs_owned() && nmesh_watch_owned();
}
/* Main-thread tick check; any failure stops the gate with reason 186. */
static int nmesh_check(void) {
    if (InterlockedCompareExchange64(&nmesh_failures, 0, 0)) {
        nmesh_open_builds();
        return 0;
    }
    const char *why = !nmesh_owned() ? "site_changed" : !nmesh_pins_ok() ? "block_changed" : NULL;
    if (why) {
        nmesh_open_builds();
        return nmesh_fail(why);
    }
    return 1;
}
/* At the stop: the builds open first (a build waiting in a stub runs as natively), then the sites go back. */
static void nmesh_restore(void) {
    if (!nmesh_installed) {
        return;
    }
    nmesh_open_builds();
    nmesh_watch_uninstall();
    if (nmesh_unpatch() && !nmesh_watch_on) {
        nmesh_installed = 0;
        nmesh_restored = 1;
    }
}
