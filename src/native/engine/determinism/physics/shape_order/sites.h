/* Shape order, part: the patched calls. The entries X4 calls through the stubs (with the mass request),
 * the stubs near the image, the pins, the compare-and-swap of each call, arming, the tick check, restore. */

/* The apply's NotifyShapeChanged with new mass properties for every body. */
static void sorder_notify_with(sorder_notify_fn original, void *iface, void *body_id, void *previous_com,
                               uint64_t update, uint64_t activation) {
    if (sorder_ready() && !(update & 0xffu)) {
        update = (update & ~0xffull) | 1u;
        ++sorder_mass_forced;
        if (boot_phase != 3) {
            ++sorder_boot_forced;
        }
    }
    original(iface, body_id, previous_com, update, activation);
}
static void sorder_notify(void *iface, void *body_id, void *previous_com, uint64_t update,
                          uint64_t activation) {
    sorder_notify_with((sorder_notify_fn)(void *)(X4P(SORDER_NOTIFY)), iface, body_id, previous_com, update,
                       activation);
}
static void sorder_prepass(void *scene) {
    const sorder_loader loader = sorder_native_loader();
    sorder_prepass_with((sorder_pass_fn)(void *)(X4P(SORDER_PREPASS)), &loader, scene, SORDER_WAIT_MS);
}
static void sorder_remove(void *compound, uint32_t index) {
    sorder_remove_with((sorder_remove_fn)(void *)(X4P(SORDER_REMOVE)), compound, index);
}
static uint64_t sorder_add(void *compound, void *position, void *rotation, void *shape, uint64_t a5,
                           uint64_t a6) {
    return sorder_add_with((sorder_add_fn)(void *)(X4P(SORDER_ADD)),
                           (sorder_bounds_fn)(void *)(X4P(SORDER_BOUNDS)), compound, position, rotation,
                           shape, a5, a6);
}
static unsigned char *sorder_stub(unsigned i) {
    return sorder_stubs + 0x20u * i;
}
static int32_t sorder_rel_to(unsigned i, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(sorder_calls[i].rva) + 5));
}
/* 0 original, 1 ours (its stub), -1 anything else. */
static int sorder_call_state(unsigned i) {
    unsigned char now[5];
    int32_t d;
    if (!read_local(X4P(sorder_calls[i].rva), now, 5) || now[0] != 0xe8) {
        return -1;
    }
    memcpy(&d, now + 1, 4);
    if (d == sorder_rel_to(i, X4P(sorder_calls[i].target))) {
        return 0;
    }
    return sorder_stubs && d == sorder_rel_to(i, sorder_stub(i)) ? 1 : -1;
}
static int sorder_pins_ok(void) {
    static unsigned char copy[0x900];
    const unsigned base = sizeof(sorder_pins) / sizeof(*sorder_pins),
                   waits = sizeof(sorder_wait_pins) / sizeof(*sorder_wait_pins),
                   syncs = sizeof(sorder_sync_pins) / sizeof(*sorder_sync_pins);
    unsigned total =
            base + (sorder_mode >= SORDER_WAIT ? waits : 0) + (sorder_mode == SORDER_SYNC ? syncs : 0);
    for (unsigned p = 0; p < total; p++) {
        unsigned rva, size;
        const char *sha;
        if (p < base) {
            rva = sorder_pins[p].rva;
            size = sorder_pins[p].size;
            sha = sorder_pins[p].sha;
        } else if (p < base + waits) {
            rva = sorder_wait_pins[p - base].rva;
            size = sorder_wait_pins[p - base].size;
            sha = sorder_wait_pins[p - base].sha;
        } else {
            rva = sorder_sync_pins[p - base - waits].rva;
            size = sorder_sync_pins[p - base - waits].size;
            sha = sorder_sync_pins[p - base - waits].sha;
        }
        if (size > sizeof(copy) || !read_local(X4P(rva), copy, size)) {
            return 0;
        }
        for (unsigned i = 0; i < SORDER_CALLS; i++) {
            unsigned at = sorder_calls[i].rva;
            if (at < rva || at + 5 > rva + size) {
                continue;
            }
            if (sorder_call_state(i) < 0) {
                return 0;
            }
            int32_t d = sorder_rel_to(i, X4P(sorder_calls[i].target));
            memcpy(copy + (at - rva) + 1, &d, 4);
        }
        if (!hash_ok(copy, size, sha)) {
            return 0;
        }
    }
    return 1;
}
static unsigned char *sorder_alloc_near(unsigned size) {
    uintptr_t at = (uintptr_t)(X4P(sorder_calls[0].rva)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int fits = 1;
            for (unsigned i = 0; fits && i < SORDER_CALLS; i++) {
                intptr_t lo = (intptr_t)p - (intptr_t)(X4P(sorder_calls[i].rva) + 5),
                         hi = (intptr_t)(p + size) - (intptr_t)(X4P(sorder_calls[i].rva) + 5);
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
static void *sorder_target(unsigned i) {
    return i == 0   ? (void *)sorder_remove
           : i == 1 ? (void *)sorder_add
           : i == 2 ? (void *)sorder_prepass
           : i == 3 ? (void *)sorder_shape_request
           : i == 4 ? (void *)sorder_mesh_request
                    : (void *)sorder_notify;
}
static int sorder_write_stubs(void) {
    DWORD old, ignored;
    if (!VirtualProtect(sorder_stubs, SORDER_STUB_SIZE, PAGE_READWRITE, &old)) {
        return 0;
    }
    for (unsigned i = 0; i < SORDER_CALLS; i++) {
        static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
        void *target = sorder_target(i);
        memcpy(sorder_stub(i), jump, 6);
        memcpy(sorder_stub(i) + 6, &target, 8);
    }
    int ok = VirtualProtect(sorder_stubs, SORDER_STUB_SIZE, PAGE_EXECUTE_READ, &ignored) != 0;
    FlushInstructionCache(GetCurrentProcess(), sorder_stubs, SORDER_STUB_SIZE);
    return ok;
}
static int sorder_stubs_owned(void) {
    for (unsigned i = 0; i < SORDER_CALLS; i++) {
        void *t = NULL;
        if (!read_local(sorder_stub(i) + 6, &t, 8) || t != sorder_target(i) || sorder_stub(i)[0] != 0xff ||
            sorder_stub(i)[1] != 0x25) {
            return 0;
        }
    }
    return 1;
}
static int sorder_cas(unsigned i, int32_t expected, int32_t value) {
    unsigned char e[4], v[4];
    memcpy(e, &expected, 4);
    memcpy(v, &value, 4);
    return view_cas_bytes(sorder_calls[i].rva + 1, e, v, 4);
}
static int sorder_unpatch(void) {
    for (unsigned i = 0; i < SORDER_CALLS; i++) {
        if (sorder_done & (1u << i)) {
            int state = sorder_call_state(i);
            if (state == 1 && sorder_cas(i, sorder_rel_to(i, sorder_stub(i)),
                                         sorder_rel_to(i, X4P(sorder_calls[i].target)))) {
                sorder_done &= ~(1u << i);
            } else if (state == 0) {
                sorder_done &= ~(1u << i);
            }
        }
    }
    return !sorder_done;
}
/* Calls patched per mode: remove, add and notify always; the pre-pass from
 * 'wait'; the two lookups in 'sync'. */
static int sorder_call_used(unsigned i) {
    return i < 2 || i == 5 || (i == 2 && sorder_mode >= SORDER_WAIT) ||
           ((i == 3 || i == 4) && sorder_mode == SORDER_SYNC);
}
/* Before the first admitted frame, on the MoveWorker (which runs the apply and the steps). */
static int sorder_arm(int mode) {
    if (sorder_installed) {
        return stats.active && sorder_mode == mode;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        mode < SORDER_PLACE || mode > SORDER_SYNC) {
        return 0;
    }
    sorder_mode = mode;
    for (unsigned i = 0; i < SORDER_CALLS; i++) {
        if (sorder_call_used(i) && sorder_call_state(i) != 0) {
            sorder_stage = "site";
            sorder_mode = SORDER_OFF;
            return 0;
        }
    }
    if (!sorder_pins_ok()) {
        sorder_stage = "pins";
        sorder_mode = SORDER_OFF;
        return 0;
    }
    if (!sorder_stubs) {
        sorder_stubs = sorder_alloc_near(SORDER_STUB_SIZE);
    }
    if (!sorder_stubs) {
        sorder_stage = "memory";
        sorder_mode = SORDER_OFF;
        return 0;
    }
    if (!sorder_write_stubs()) {
        sorder_stage = "stubs";
        sorder_mode = SORDER_OFF;
        return 0;
    }
    sorder_rows = sorder_failures = 0;
    sorder_removals = sorder_moves = sorder_appends = sorder_native = sorder_frame_moves = 0;
    sorder_tick = UINT64_MAX;
    sorder_waits = sorder_wait_passes = sorder_wait_us = sorder_wait_max_us = sorder_last_pending = 0;
    sorder_given_up = sorder_given_up_file = sorder_late = sorder_late_file =
            sorder_behind_file = 0;
    sorder_requests = sorder_cached_hits = sorder_loads = sorder_load_us = sorder_load_max_us =
            sorder_passed = sorder_alt_keys = sorder_mass_forced = 0;
    sorder_direct = 0;
    sorder_resident = sorder_invalid = sorder_unloaded = sorder_boot_moves = sorder_boot_forced =
            sorder_boot_loads = sorder_boot_native = 0;
    memset(sorder_scenes_seen, 0, sizeof(sorder_scenes_seen));
    sorder_scenes_count = 0;
    sorder_scene_syncs = 0;
    sorder_sync_tick_set = 0;
    memset(&sorder_cur, 0, sizeof(sorder_cur));
    sorder_restored = 0;
    memset(sorder_seen, 0, sizeof(sorder_seen));
    sorder_files = sorder_first_loads = sorder_repeat_loads = sorder_held = sorder_held_full = 0;
    for (unsigned i = SORDER_CALLS;
         i-- > 0;) { /* the removal last: every other call passes through until a removal is recorded */
        if (!sorder_call_used(i)) {
            continue;
        }
        if (!sorder_cas(i, sorder_rel_to(i, X4P(sorder_calls[i].target)), sorder_rel_to(i, sorder_stub(i)))) {
            sorder_unpatch();
            sorder_stage = "cas";
            return 0;
        }
        sorder_done |= 1u << i;
    }
    sorder_installed = 1;
    sorder_stage = "armed";
    return 1;
}
static int sorder_owned(void) {
    if (!sorder_installed) {
        return 1;
    }
    for (unsigned i = 0; i < SORDER_CALLS; i++) {
        if ((sorder_done & (1u << i)) && sorder_call_state(i) != 1) {
            return 0;
        }
    }
    return sorder_stubs_owned();
}
/* Main-thread tick check; any failure stops the gate with reason 135. */
static int sorder_check(void) {
    if (InterlockedCompareExchange64(&sorder_failures, 0, 0)) {
        return 0;
    }
    const char *why = !sorder_owned()      ? "site_changed"
                      : !sorder_pins_ok()  ? "block_changed"
                      : sorder_cur.pending ? "removal_unpaired"
                      : sorder_mode == SORDER_SYNC && sorder_keep_on && !sorder_keep_layout_ok()
                              ? "keep_layout"
                              : NULL;
    return why ? sorder_fail(why) : 1;
}
static void sorder_restore(void) {
    if (!sorder_installed) {
        return;
    }
    if (sorder_unpatch()) {
        sorder_installed = 0;
        sorder_restored = 1;
    }
}
