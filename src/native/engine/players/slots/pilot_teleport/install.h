/* Pilot teleport, part: the pins, X4's functions from the image, and arming. */

/* ---- Pins ---- */

static int ptele_pins(void) {
    if (!ptele_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < PTELE_PIN_COUNT; i++) {
            if (!(ok = hash_ok(X4P(ptele_pin_table[i].rva), ptele_pin_table[i].size,
                               ptele_pin_table[i].sha))) {
                pin_failed_rva = ptele_pin_table[i].rva;
            }
        }
        /* The two vtable entries (absolute: relocated in the game, the file's base in a mapped copy). */
        static const struct {
            unsigned entry, target;
        } entries[] = {{PTELE_ENTRY, PTELE_HANDLER}, {PTELE_DISPATCH_SLOT, PTELE_DISPATCH}};
        for (unsigned i = 0; ok && i < sizeof(entries) / sizeof(*entries); i++) {
            uint64_t at = 0;
            memcpy(&at, X4P(entries[i].entry), 8);
            if (!(ok = at == (uint64_t)(uintptr_t)(X4P(entries[i].target)) ||
                       at == 0x140000000ull + x4_rva(entries[i].target))) {
                pin_failed_rva = entries[i].entry;
            }
        }
        /* The fade's call at 0x713c3f returns to 0x713c44 (pvehk_fade's third site). */
        if (ok && !(ok = X4P(0x713c3f)[0] == 0xe8 &&
                         X4REL(0x713c44u, *(const int32_t *)(X4P(0x713c40))) == PVEHK_FADE &&
                         PVEHK_FADE_RET_TELEPORT == 0x713c44u)) {
            pin_failed_rva = 0x713c3fu;
        }
        ptele_pins_checked = ok ? 1 : -1;
    }
    return ptele_pins_checked == 1;
}

/* ---- X4's functions, and arming ---- */

static void ptele_use_image(void) {
    ptele_room_handler = (pfbody_room_fn)(X4P(PFBODY_ROOM_HANDLER));
    ptele_set_camera = (void (*)(void *))(X4P(PTELE_SET_CAMERA));
    ptele_teleport_to = (ptele_teleport_fn)(X4P(PTELE_TELEPORT_TO));
    ptele_may = (ptele_may_fn)(X4P(PTELE_MAY_TELEPORT));
    ptele_notice = (ptele_notice_fn)(X4P(PTELE_NOTICE));
}
/* After gate.pilot_foot_slots and gate.pilot_foot_bodies, before the first tick; identical rerun 1. */
static int ptele_arm_using(void) {
    if (ptele_armed) {
        return 1;
    }
    if (!pfslot_armed) {
        return pstk_arm_refuse("teleport_without_foot_slots");
    }
    if (!pfbody_armed) {
        return pstk_arm_refuse("teleport_without_bodies");
    }
    if (!ptele_room_handler || !ptele_set_camera ||
        (ptele_room_entry && (!pfbody_connect || !pfbody_filter || !pfbody_mark || !pfbody_attention))) {
        return pstk_arm_refuse("teleport_functions");
    }
    ptele_arrival_pending = 0;
    ptele_failed = 0;
    ptele_failed_slot = 0;
    ptele_why = "-";
    ptele_digest = PTELE_DOMAIN;
    memset(ptele_slots, 0, sizeof(ptele_slots));
    ptele_applied = ptele_held = ptele_refused = ptele_passed = ptele_cameras_back = ptele_taken_off =
            ptele_kept = 0;
    ptele_row_count = 0;
    ptele_rows_dropped = 0;
    ptele_picker_slot = 0;
    ptele_board_noted = ptele_board_done = ptele_board_gone = 0;
    ptele_keys = ptele_keys_moved = ptele_keys_none = ptele_keys_refused = ptele_keys_busy = 0;
    if (!ptele_install(1)) {
        return pstk_arm_refuse("teleport_entry");
    }
    pslot_moved_note = ptele_moved;
    ptele_fade_site = 1;
    ptele_stage = "armed";
    ptele_armed = 1;
    return 1;
}
static int ptele_arm(int entry) {
    if (ptele_armed && ptele_room_entry != entry) {
        return pstk_arm_refuse("teleport_settings");
    }
    if (!ptele_armed) {
        if (stats.issued) {
            return pstk_arm_refuse("teleport_after_first_tick");
        }
        if (GetCurrentThreadId() != ui_thread) {
            return pstk_arm_refuse("thread");
        }
        if (!ptele_pins()) {
            snprintf(pstk_arm_why, sizeof(pstk_arm_why), "pins_teleport:%x", pin_failed_rva);
            return 0;
        }
        ptele_use_image();
        ptele_room_entry = entry;
#ifdef PTELE_STORY
        if (!ptele_story_pinned()) {
            snprintf(pstk_arm_why, sizeof(pstk_arm_why), "pins_story:%x", pin_failed_rva);
            return 0;
        }
        ptele_story_arm();
#endif
    }
    return ptele_arm_using();
}
