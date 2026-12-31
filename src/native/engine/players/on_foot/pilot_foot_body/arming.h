/* Pilot foot body, part: the parts' state; install, restore and arming. */

/* ---- Install, restore and arming ---- */

/* Whether `player` is one of slots 2..PILOT_SLOTS' synthetic U::Player objects (never slot 1). */
static int pfbody_is_slot_player(const void *player) {
    if (!player) {
        return 0;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].player && player == (const void *)pslots[k].player) {
            return 1;
        }
    }
    return 0;
}
/* Fallback: if X4 ever overwrote Universe+0x3c8/+0x3d0 during a slot player's parent change anyway,
 * restore +0x3c8 via X4's setter (0x97df60, as ptele_restore does) and +0x3d0 via plain write. */
static void pfbody_restore_cameras(unsigned char *universe, unsigned char *const before[2]) {
    unsigned char *now[2] = {NULL, NULL};
    if (!universe || !read_local(universe + PFBODY_CAMERAS, now, sizeof(now))) {
        return;
    }
    const int changed0 = before[0] && now[0] != before[0];
    const int changed1 = before[1] && now[1] != before[1];
    if (!changed0 && !changed1) {
        return;
    }
    if (changed0 && pfbody_set_camera) {
        __try {
            pfbody_set_camera(before[0]);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
        }
    }
    unsigned char *volatile *const cams = (unsigned char *volatile *)(universe + PFBODY_CAMERAS);
    if (changed0 && cams[0] != before[0]) {
        cams[0] = before[0];
    }
    if (changed1 && cams[1] != before[1]) {
        cams[1] = before[1];
    }
    InterlockedIncrement64(&pfbody_camera_reverted);
}
static void crash_note_write(const char *text, int length); /* diagnostics/crash_note.h */
/* Record the first guarded Player::ChangeParent caller (canonical 9.00 RVA when inside X4's image). */
static void pfbody_note_camera_caller(uintptr_t ret) {
    if (!ret || InterlockedCompareExchange64(&pfbody_camera_caller, 0, 0)) {
        return;
    }
    const uintptr_t base = (uintptr_t)pnat_base;
    const uint64_t caller = (base && ret >= base && ret - base < VPL_IMAGE_SPAN)
                                    ? (uint64_t)X4RB(pnat_base, (const unsigned char *)ret)
                                    : (uint64_t)ret;
    if (caller) {
        (void)InterlockedCompareExchange64(&pfbody_camera_caller, (LONG64)caller, 0);
    }
}
/* Count and log the first pfbody_parent_install(1) failure so a missed hook is never silent. */
static void pfbody_parent_install_fail(const char *why) {
    const LONG64 fails = InterlockedIncrement64(&pfbody_camera_install_fails);
    if (fails != 1) {
        return;
    }
    char line[160];
    const int n = snprintf(line, sizeof(line),
                           "[X4LAN] NATIVE_GATE PFBODY_CAMERA_GUARD install_failed why=%s entry=%x fails=%lld\r\n",
                           why, (unsigned)PFBODY_PARENT_ENTRY, (long long)fails);
    if (n > 0 && (size_t)n < sizeof(line)) {
        crash_note_write(line, n);
    }
}
/* U::Player vtable +0x1380 (Player::ChangeParent, 0x702f40) wrapper:
 * For synthetic slot players P_2..P_N without a camera (+0x4e8 == NULL), temporarily place the zeroed
 * pfbody_no_camera stand-in in +0x4e8 for the duration of 0x702f40 and remove it afterwards. X4 runs the
 * full parent change identically on every PC, makes no camera, leaves P_k+0x4e8 empty (no stop 222), and
 * leaves Universe+0x3c8/+0x3d0 untouched. Slot 1 and non-slot players pass straight through. */
static void pfbody_parent_change(void *self, void *old_parent, void *old_conn, void *new_parent,
                                 void *new_conn, unsigned char flag) {
    pfbody_parent_change_fn const native = pfbody_parent_native;
    if (!native) {
        return;
    }
    if (!pfbody_is_slot_player(self)) {
        native(self, old_parent, old_conn, new_parent, new_conn, flag);
        return;
    }
    unsigned char *const p = (unsigned char *)self;
    unsigned char *universe = NULL, *before[2] = {NULL, NULL}, *camera = (unsigned char *)1;
    int have_cams = 0, placed_standin = 0;
    if (pnat_base && read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) && universe &&
        read_local(universe + PFBODY_CAMERAS, before, sizeof(before))) {
        have_cams = 1;
    }
    if (read_local(p + PFBODY_CAMERA, &camera, 8) && !camera) {
        *(unsigned char *volatile *)(p + PFBODY_CAMERA) = pfbody_no_camera;
        placed_standin = 1;
        InterlockedIncrement64(&pfbody_camera_guarded);
        pfbody_note_camera_caller((uintptr_t)__builtin_return_address(0));
    }
    __try {
        native(self, old_parent, old_conn, new_parent, new_conn, flag);
    } __finally {
        if (placed_standin) {
            unsigned char *after = NULL;
            if (read_local(p + PFBODY_CAMERA, &after, 8) && after == pfbody_no_camera) {
                *(unsigned char *volatile *)(p + PFBODY_CAMERA) = NULL;
            }
            for (unsigned i = 0; i < PFBODY_CAMERA_SIZE; i++) {
                if (pfbody_no_camera[i]) {
                    memset(pfbody_no_camera, 0, sizeof(pfbody_no_camera));
                    break;
                }
            }
        }
        if (have_cams) {
            pfbody_restore_cameras(universe, before);
        }
    }
}
/* on: pin verified, U::Player vtable +0x1380 swapped for pfbody_parent_change. off: X4's handler back. */
static void pfbody_parent_install(int on) {
    if (on && !pfbody_parent_installed) {
        if (!image || !pnat_base) {
            pfbody_parent_install_fail("image");
            return;
        }
        unsigned char *const handler = X4P(PFBODY_PARENT_HANDLER);
        if (!hash_ok(handler, x4_fn_player_change_parent.size, x4_fn_player_change_parent.sha900)) {
            pfbody_parent_install_fail("pin");
            return;
        }
        pfbody_parent_native = (pfbody_parent_change_fn)(void *)handler;
        if (!pfbody_set_camera && hash_ok(X4P(X4_RVA_UNIVERSE_SET_CAMERA_WHOLE),
                                          x4_pin_universe_set_camera_whole.size,
                                          x4_pin_universe_set_camera_whole.sha900)) {
            pfbody_set_camera = (pfbody_set_camera_fn)(void *)X4P(X4_RVA_UNIVERSE_SET_CAMERA_WHOLE);
        }
        if (script_rng_slot_swap(PFBODY_PARENT_ENTRY, handler, (void *)pfbody_parent_change)) {
            pfbody_parent_installed = 1;
        } else {
            pfbody_parent_install_fail("swap");
        }
    } else if (!on && pfbody_parent_installed) {
        if (script_rng_slot_swap(PFBODY_PARENT_ENTRY, (void *)pfbody_parent_change,
                                 (void *)pfbody_parent_native)) {
            pfbody_parent_installed = 0;
        }
    }
}

/* The Move hooks, the room wrapper and the parts, all on or all off. */
static void pfbody_moves_install(int on) {
    pfbody_parent_install(on);
    pt_slot_enter = on ? pfbody_move_enter : NULL;
    pt_slot_leave = on ? pfbody_move_leave : NULL;
    pt_slot_parked = on ? pfbody_move_parked : NULL;
    pfbody_room_install(on);
    pt_slot_drive = on && pfbody_room_installed ? pfbody_move_drive : NULL;
    pftr_install(on);
    pfdoor_install(on && pfbody_room_installed);
    pfagent_install(on && pfbody_room_installed);
    pfppl_install(on && pfbody_room_installed);
    pftold_install(on && pfbody_room_installed);
}
/* An abnormal stop, before the seats' release: the bodies off on the frame thread outside any scope, else
 * kept and said so (the seats stay as well). */
static void pfbody_restore(void) {
    pfbody_moves_install(0);
    if (!pfbody_armed) {
        return;
    }
    if (pfbody_mask) {
        if (GetCurrentThreadId() != ui_thread || pstk_scope_slot) {
            pfbody_stage = "left_connected";
            return;
        } /* the guard stays: a body is in a room */
        for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
            (void)pfbody_disconnect_slot(k);
        }
        if (pfbody_mask) {
            pfbody_stage = "left_connected";
            return;
        }
    }
    if (!pfbody_kill_uninstall()) {
        pfbody_stage = "kill_left"; /* the site keeps the stub, which answers as X4 then */
    }
}
/* The pin table, the seat's call of X4's connect with the filter, and the kill guard's site; checked once. */
static int pfbody_pins(void) {
    if (!pfbody_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < sizeof(pfbody_pin_table) / sizeof(*pfbody_pin_table); i++) {
            if (!(ok = hash_ok(X4P(pfbody_pin_table[i].rva), pfbody_pin_table[i].size,
                               pfbody_pin_table[i].sha))) {
                pin_failed_rva = pfbody_pin_table[i].rva;
            }
        }
        /* 716670 passes this filter to this function (the seat); the filter object is the player slot's. */
        if (ok && !(ok = X4P(0x71673b)[0] == 0x48 && X4P(0x71673c)[0] == 0x8d && X4P(0x71673d)[0] == 0x15 &&
                         X4REL(0x716742u, *(const int32_t *)(X4P(0x71673e))) == PFBODY_FILTER &&
                         X4P(0x716745)[0] == 0xe8 &&
                         X4REL(0x71674au, *(const int32_t *)(X4P(0x716746))) == PFBODY_CONNECT)) {
            pin_failed_rva = 0x71673bu;
        }
        /* The kill guard's site: KillRecursive's first call, in one 16-byte block, its answer tested next. */
        if (ok && !(ok = !memcmp(X4P(PFBODY_KILL_SITE), pfbody_kill_bytes, sizeof(pfbody_kill_bytes)) &&
                         ((PFBODY_KILL_SITE + 4u) & ~15u) == (PFBODY_KILL_SITE & ~15u))) {
            pin_failed_rva = PFBODY_KILL_SITE;
        }
        pfbody_pins_checked = ok ? 1 : -1;
    }
    return pfbody_pins_checked == 1;
}
/* After gate.pilot_foot (and the stock slots), before the first tick; identical rerun 1. */
static int pfbody_arm_using(void) {
    if (pfbody_armed) {
        return 1;
    }
    if (!pfoot_armed) {
        return pstk_arm_refuse("bodies_without_foot");
    }
    if (!pslot_armed || !(pslot_mask & ~1u)) {
        return pstk_arm_refuse("bodies_without_slots");
    }
    if (!pfbody_connect || !pfbody_filter) {
        return pstk_arm_refuse("bodies_functions");
    }
    pfbody_failed = 0;
    pfbody_mask = 0;
    pfbody_parked = 0;
    pfbody_seated_since = 0;
    memset(pfbody_back, 0, sizeof(pfbody_back));
    pfbody_returns = pfbody_roomless = 0;
    pfbody_kill_installed = 0;
    pfbody_kill_off = pfbody_kill_spared = pfbody_kill_late = 0;
    pfbody_camera_guarded = pfbody_camera_reverted = pfbody_camera_caller = pfbody_camera_install_fails = 0;
    pfbody_held = 0;
    memset(pfbody_no_camera, 0, sizeof(pfbody_no_camera));
    pfbody_moves_scoped = pfbody_moves_parked = pfbody_moves_plain = 0;
    pfbody_drives = pfbody_drive_skips = pfbody_rooms_held = pfbody_rooms_passed = 0;
    pfbody_rooms_moved = pfbody_rooms_home = pfbody_rooms_sat = pfbody_room_notices = 0;
    memset(pfground, 0, sizeof(pfground));
    pfbody_moves_install(1);
    pfbody_stage = "armed";
    pfbody_why = "-";
    pfbody_armed = 1;
    return 1;
}
static int pfbody_arm(void) {
    if (!pfbody_armed) {
        if (stats.issued) {
            return pstk_arm_refuse("bodies_after_first_tick");
        }
        if (GetCurrentThreadId() != ui_thread) {
            return pstk_arm_refuse("thread");
        }
        if (!pfbody_pins()) {
            snprintf(pstk_arm_why, sizeof(pstk_arm_why), "pins_bodies:%x", pin_failed_rva);
            return 0;
        }
        /* The running process's filter object: its vtable is the player slot filter's, relocated. */
        const void *vtable = NULL;
        if (!pnat_base || !read_local(X4B(pnat_base, PFBODY_FILTER), &vtable, 8) ||
            vtable != (const void *)(X4B(pnat_base, PFBODY_FILTER_VTABLE))) {
            return pstk_arm_refuse("bodies_filter");
        }
        pfbody_connect = (pfbody_connect_fn)(X4P(PFBODY_CONNECT));
        pfbody_filter = X4B(pnat_base, PFBODY_FILTER);
        pfbody_mark = (pfbody_mark_fn)(X4P(PFBODY_MARK));
        pslot_unplace = pfbody_unplace;
        pfbody_attention = (pfbody_attention_fn)(X4P(
                PFBODY_ATTENTION_FN)); /* its entry may be the attention module's hook: called as it is */
    }
    return pfbody_arm_using();
}
