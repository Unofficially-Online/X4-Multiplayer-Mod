/* Character play, part: the pins' check, the play's vtable entry, arming, the tick check and restore. */

/* ---- Install, check, restore ---- */

static int cplay_pins_ok(void) {
    for (unsigned i = 0; i < sizeof(cplay_pins) / sizeof(*cplay_pins); i++) {
        if (!hash_ok(X4P(cplay_pins[i].rva), cplay_pins[i].size, cplay_pins[i].sha)) {
            return 0;
        }
    }
    return 1;
}
/* The manager object still has SCharacterBaseClass's vtable (set by the static initializer 0x8f090). */
static int cplay_object_ok(void) {
    void *vtable = NULL;
    return read_local(X4P(CPLAY_OBJECT), &vtable, 8) && vtable == (void *)(X4P(CPLAY_VTABLE));
}
/* Slot 17's vtable entry from expected to value, by compare-and-swap. */
static int cplay_swap(void *expected, void *value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(CPLAY_SLOT), 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)(X4P(CPLAY_SLOT)), value, expected);
    VirtualProtect(X4P(CPLAY_SLOT), 8, old, &ignored);
    return actual == expected;
}
/* Before the first admitted frame, on the MoveWorker; an identical rerun after a loading-UI reload is
 * accepted. */
static int cplay_arm(int mode) {
    if (cplay_installed) {
        return stats.active && cplay_mode == mode;
    }
    if ((mode != CPLAY_OBSERVE && mode != CPLAY_SYNC) || !stats.active || !boot_mode || boot_phase ||
        stats.issued || GetCurrentThreadId() != ui_thread) {
        cplay_stage = "guard";
        return 0;
    }
    if (!cplay_pins_ok()) {
        cplay_stage = "pins";
        return 0;
    }
    if (!cplay_object_ok()) {
        cplay_stage = "object";
        return 0;
    }
    if (*(void *volatile *)(X4P(CPLAY_SLOT)) != (void *)(X4P(CPLAY_PLAY))) {
        cplay_stage = "slot";
        return 0;
    }
    if (mode == CPLAY_SYNC && !cplay_apart_install()) {
        cplay_stage = "apart";
        return 0;
    }
    cplay_failures = cplay_rows = cplay_foreign = 0;
    cplay_calls = cplay_frame_calls = cplay_native = cplay_resident = cplay_absent = cplay_invalid =
            cplay_loads = cplay_unloaded = 0;
    cplay_load_us = cplay_load_max_us = cplay_keyed = cplay_declined = cplay_draws = cplay_uncounted =
            cplay_overflow = 0;
    cplay_tick = UINT64_MAX;
    cplay_pair_count = 0;
    cplay_caller_count = 0;
    cplay_mode = mode;
    cplay_restored = 0;
    if (!cplay_swap(X4P(CPLAY_PLAY), (void *)cplay_play)) {
        cplay_apart_restore();
        cplay_stage = "swap";
        cplay_mode = CPLAY_OFF;
        return 0;
    }
    cplay_installed = 1;
    cplay_stage = "armed";
    cplay_lookup_absent = cplay_lookup_loaded = 0;
    cplay_lookup_late = 0;
    cplay_lookup_missed_tick = UINT64_MAX;
    if (mode == CPLAY_SYNC) {
        cplay_lookup_install(1); /* not there (another value in the entry): the plays work as before */
    }
    if (mode == CPLAY_SYNC && cplay_near > 0) {
        cplay_activate_install(1);
        if (!cplay_activate_installed) {
            cplay_near = 0;
        }
    }
    return 1;
}
/* 1 when every entry and call we installed is still ours. */
static int cplay_owned(void) {
    if (cplay_activate_installed &&
        *(void *volatile *)(X4P(CPLAY_NPC_VTABLE) + CPLAY_ACTIVATE_SLOT) != (void *)cplay_activate) {
        return 0;
    }
    return cplay_apart_owned() &&
           (!cplay_installed || *(void *volatile *)(X4P(CPLAY_SLOT)) == (void *)cplay_play);
}
/* Main-thread tick check; any failure stops the gate with CPLAY_STOP_REASON. */
static int cplay_check(void) {
    if (InterlockedCompareExchange64(&cplay_failures, 0, 0)) {
        return 0;
    }
    const char *why = !cplay_owned()                                             ? "slot_changed"
                      : !cplay_object_ok()                                       ? "object_changed"
                      : !cplay_pins_ok() || (cplay_apart && !cplay_apart_pins()) ? "block_changed"
                                                                                 : NULL;
    return why ? cplay_fail(why) : 1;
}
/* At the stop: X4's entries and call back; a foreign value stays. */
static void cplay_restore(void) {
    cplay_activate_install(0);
    cplay_lookup_install(0);
    const int apart = cplay_apart_restore();
    if (!cplay_installed) {
        return;
    }
    if (cplay_swap((void *)cplay_play, X4P(CPLAY_PLAY)) && apart) {
        cplay_installed = 0;
        cplay_restored = 1;
    } /* a foreign value stays */
}
