/* Body pose, part: arming, the per-tick check and restore. */

/* Every site of ours back to X4's call; a site someone else changed is left (restore_foreign, the rest
 * restored). */
static void bpose_restore(void) {
    if (!bpose_installed) {
        return;
    }
    InterlockedExchange(&bpose_active, 0);
    int all = 1;
    for (unsigned i = 0; i < BPOSE_SITES; i++) {
        const int s = bpose_site_state_at(i);
        if (s == 1) {
            if (!bpose_site_cas(i, bpose_stub(i), X4P(PTF_HIER))) {
                all = 0;
            }
        } else if (s != 0) {
            all = 0;
        }
    }
    if (bpose_active_done) {
        const int s = bpose_active_state();
        if (s == 0 || (s == 1 && view_cas_bytes(BPOSE_ACTIVE, bpose_active_patched, bpose_active_original,
                                                BPOSE_ACTIVE_SIZE))) {
            bpose_active_done = 0;
        } else {
            all = 0;
        }
    }
    if (!bpose_dock_restore()) {
        all = 0;
    }
    if (bpose_refs_done) {
        const int s = bpose_refs_state();
        if (s == 0 || (s == 1 && bpose_refs_swap(0))) {
            bpose_refs_done = 0;
        } else {
            all = 0;
        }
    }
    if (bpose_nav_done) {
        if (bpose_nav_swap(0) && bpose_nav_state() == 0) {
            bpose_nav_done = 0;
        } else {
            all = 0;
        }
    }
    if (all) {
        bpose_done = 0;
        bpose_installed = 0;
        bpose_restored = 1;
        bpose_stage = "restored";
    } else {
        bpose_stage = "restore_foreign";
    }
}
/* gate.body_pose(mode): the UI thread (MoveWorker), before the first admitted frame; every site or none. */
static int bpose_arm(int mode) {
    if (bpose_installed) {
        return stats.active && mode == bpose_mode; /* an identical rerun after a loading-UI reload */
    }
    if ((mode != BPOSE_SIM && mode != BPOSE_OBSERVE) || !stats.active || !boot_mode || boot_phase ||
        stats.issued || GetCurrentThreadId() != ui_thread) {
        bpose_stage = "state";
        return 0;
    }
    if (bpose_site_state() != 0 || bpose_active_state() != 0 || bpose_dock_state() != 0 ||
        bpose_nav_state() != 0 || (bpose_refs && bpose_refs_state() != 0)) {
        bpose_stage = "site";
        return 0;
    }
    if (!bpose_pinned()) {
        bpose_stage = "pins";
        return 0;
    }
    if (!bpose_ring) {
        bpose_ring = VirtualAlloc(NULL, sizeof(bpose_row_t) * BPOSE_RING, MEM_COMMIT | MEM_RESERVE,
                                  PAGE_READWRITE);
    }
    if (!bpose_ring) {
        bpose_stage = "ring";
        return 0;
    }
    if (!bpose_page) {
        bpose_page = bpose_alloc_page();
    }
    if (!bpose_page || !bpose_dock_code()) {
        bpose_stage = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(bpose_page, 0x1000, PAGE_READWRITE, &old)) {
        bpose_stage = "page";
        return 0;
    }
    bpose_write_code(bpose_page);
    if (!VirtualProtect(bpose_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        bpose_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), bpose_page, 0x1000);
    bpose_mode = mode;
    bpose_installed = 1;
    bpose_restored = 0;
    bpose_done = bpose_active_done = bpose_nav_done = 0;
    bpose_dock_reset();
    InterlockedExchange(&bpose_active, 1);
    for (unsigned i = 0; i < BPOSE_SITES; i++) {
        if (!bpose_site_cas(i, X4P(PTF_HIER), bpose_stub(i))) {
            bpose_restore();
            bpose_stage = "cas";
            return 0;
        }
    }
    bpose_done = 1;
    if (mode == BPOSE_SIM) {
        bpose_active_done = 1; /* first: the view shows the original bytes from the swap on */
        if (!view_cas_bytes(BPOSE_ACTIVE, bpose_active_original, bpose_active_patched, BPOSE_ACTIVE_SIZE)) {
            bpose_active_done = 0;
            bpose_restore();
            bpose_stage = "cas";
            return 0;
        }
        if (!bpose_dock_install()) {
            bpose_restore();
            bpose_stage = "dock_cas";
            return 0;
        }
        bpose_nav_done = 1; /* first: the view shows the original bytes from the swap on */
        if (!bpose_nav_swap(1)) {
            if (bpose_nav_state() == 0) {
                bpose_nav_done = 0;
            }
            bpose_restore();
            bpose_stage = "nav_cas";
            return 0;
        }
        if (bpose_refs) {
            bpose_refs_done = 1; /* first, as above */
            if (!bpose_refs_swap(1)) {
                if (bpose_refs_state() == 0) {
                    bpose_refs_done = 0;
                }
                bpose_restore();
                bpose_stage = "refs_cas";
                return 0;
            }
        }
    }
    bpose_stage = "armed";
    return 1;
}
static int bpose_owned(void) {
    if (!bpose_installed) {
        return 1;
    }
    if (bpose_site_state() != 1 ||
        (bpose_mode == BPOSE_SIM &&
         (bpose_active_state() != 1 || bpose_dock_state() != 1 || bpose_nav_state() != 1))) {
        return 0;
    }
    if (bpose_refs_done && bpose_refs_state() != 1) {
        return 0;
    }
    unsigned char want[BPOSE_CODE_SIZE];
    bpose_write_code(want);
    return bpose_page && !memcmp(bpose_page, want, sizeof(want));
}
/* Gate tick (main thread, no frame running): any failure or a changed site stops the gate with reason
 * 181. */
static int bpose_check(void) {
    InterlockedExchange64(&bpose_tick_rows, 0);
    if (InterlockedCompareExchange64(&bpose_failures, 0, 0)) {
        return 0;
    }
    if (!bpose_owned()) {
        bpose_stage = "site_changed";
        InterlockedIncrement64(&bpose_failures);
        return 0;
    }
    return 1;
}
