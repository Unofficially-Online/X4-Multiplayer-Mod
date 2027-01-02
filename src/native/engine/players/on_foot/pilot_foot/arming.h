/* Pilot foot, part: pins and arming. */

/* ---- Pins and arming ---- */

static const struct {
    unsigned rva, size;
    const char *sha;
} pfoot_pin_table[] = {
        {0xd7d3b0u, 0x202,
         "58d60fcacdfafd3774ced130c44131e71f4ca3a2e6b6f808bedabaf2dab77b11"}, /* FP state handler: the bank bytes, locks */
        {0xd7d5c0u, 0xcc,
         "4b0c11eb1c5beb2c0374d749f7c31d7c1116114fbd7f6250edc377f068c66b2e"}, /* FP range handler (and MOUSELOOK 7/8) */
        {0xd7d690u, 0x25, "1f705e75f9b1dd357870d6b9aa3f3353cdbdbb286e084da30ed8e075d8acee0f"}, /* FP_RUN */
        {0xd7d6c0u, 0x11b,
         "8b2bdb8076d8482fce964d20814c1a37db65e594ed45027da14c41ff44ddcd76"}, /* FIRST_PERSON context: bank reset, +0x6a0d, +0x9063 */
        {0x9ed1f0u, 0x1e9,
         "16fe9769e787fa69363180eb299f39f16cf23e06714eb705ff93ebfcb451337e"}, /* the registrations, the vector push */
        {0x1aba30u, 0xee,
         "660225ab26c7338fed04323a4aa29276d76ea24ba91b7f01a0340eb8424fafad"}, /* GetUp: the GetUpEvent as 71bd80 posts it */
        {0x9fe5f7u, 0x12,
         "af7021c000f35c075f5c978cd7468a5ed5cc41282fa1fe09286eb81a076e8737"}, /* UniverseFrameUpdate: 9fc670 -> d7f8d0 */
        {0x9fe29du, 0x3a,
         "fc26060e914758cedd0dd5b6c530350a8c19e32929aed8cd1dcf403a51408f9c"}, /* ... d95180 skipped without a PlayerController */
        {0x9fc670u, 0x71,
         "543cf545335045bfeaae3d2ff0613e2c38eba05eb8dcd6ab978177ab409c952e"}, /* the singleton's FirstPersonController (class 0x16) */
        {0xd81ce0u, 0x1de,
         "af55f30ec7fe532266d7dbfaf7d8730a27803cbace6610a79846dca3360d1266"}, /* FPC contexts: withdraw d81ce0, refresh d81d20 (K1) */
        {0xe9f90u, 0x39,
         "ae6892af6cb95a48d9756135fc891531d4f3aefceb69dc7b9f6d88a965f1cf19"}, /* the double-tap clock: real time under the time lock */
        {0xd7f2a4u, 0xf1,
         "af0a3d5cefeb02d700c33f541688e48b404463d5c4bf896e8c226a14b0022e80"}, /* the look step's mouse branch: its device tests (K3) */
};
/* The pin table, checked once. */
static int pfoot_pins(void) {
    if (!pfoot_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < PFOOT_PIN_COUNT; i++) {
            if (!(ok = hash_ok(X4P(pfoot_pin_table[i].rva), pfoot_pin_table[i].size,
                               pfoot_pin_table[i].sha))) {
                pin_failed_rva = pfoot_pin_table[i].rva;
            }
        }
        pfoot_pins_checked = ok ? 1 : -1;
    }
    return pfoot_pins_checked == 1;
}
/* X4's functions and sites from the image; the K1 helpers only where pinned. */
static void pfoot_use_image(void) {
    pfoot_context_original = (pfoot_context_fn)(X4P(PFOOT_CONTEXT_RVA));
    pfoot_handler_ptrs[0] = X4P(PFOOT_STATE_HANDLER);
    pfoot_handler_ptrs[1] = X4P(PFOOT_RANGE_HANDLER);
    pfoot_handler_ptrs[2] = X4P(PFOOT_ACTION_HANDLER);
    pfoot_fp_refresh = (void (*)(char))(X4P(PFOOT_FP_REFRESH_RVA));
    if (hash_ok(X4P(PFOOT_FP_UI_ON), PFOOT_FP_UI_ON_SIZE, PFOOT_FP_UI_ON_SHA) &&
        hash_ok(X4P(PFOOT_FP_UI_OFF), PFOOT_FP_UI_OFF_SIZE, PFOOT_FP_UI_OFF_SHA)) {
        pfoot_fp_ui[0] = (void (*)(void))(X4P(PFOOT_FP_UI_OFF));
        pfoot_fp_ui[1] = (void (*)(void))(X4P(PFOOT_FP_UI_ON));
    } else {
        pfoot_fp_ui[0] = pfoot_fp_ui[1] = NULL;
    }
    if (hash_ok(X4P(PFOOT_GETUP_REQUEST), PFOOT_GETUP_REQUEST_SIZE, PFOOT_GETUP_REQUEST_SHA) &&
        hash_ok(X4P(PFOOT_CONTEXT_WITHDRAW), PFOOT_CONTEXT_WITHDRAW_SIZE, PFOOT_CONTEXT_WITHDRAW_SHA)) {
        pfoot_getup_request = (void (*)(void))(X4P(PFOOT_GETUP_REQUEST));
        pfoot_context_withdraw = (void (*)(void *, int, int))(X4P(PFOOT_CONTEXT_WITHDRAW));
    } else {
        pfoot_getup_request = NULL;
        pfoot_context_withdraw = NULL;
    }
    pfoot_ui_set_player = hash_ok(X4P(PFOOT_UI_SET_PLAYER), PFOOT_UI_SET_PLAYER_SIZE, PFOOT_UI_SET_PLAYER_SHA)
                                  ? (void (*)(void *, void *))(X4P(PFOOT_UI_SET_PLAYER))
                                  : NULL;
    pfoot_undock_set = hash_ok(X4P(PFOOT_UNDOCK_SET), PFOOT_UNDOCK_SET_SIZE, PFOOT_UNDOCK_SET_SHA)
                               ? (void (*)(void *, unsigned char))(X4P(PFOOT_UNDOCK_SET))
                               : NULL;
    pfoot_look_site = X4P(PFOOT_LOOK_SITE);
    pfoot_time_lock = (CRITICAL_SECTION *)(X4P(PFOOT_TIME_LOCK));
}
/* With native_gate_pilot_foot_slots, client k wants the walking contexts while its own slot is on foot. */
static int pfoot_own_walking(void) {
    return pfslot_own_walking();
}
static int pfoot_reset_state(void) {
    pfoot_k1_held = 0;
    pfoot_lua_menus = -1;
    pfoot_lua_menus_tick = 0;
    pfoot_stale_run = 0;
    pfoot_stale_on = 0;
    pfoot_stale_left = 0;
    pfoot_seat_kind = 0;
    pfoot_seat_in = 0;
    pfoot_unstuck_due = 0;
    {
        unsigned char enabled = 0;
        pfoot_load_enabled =
                pnat_base && read_local(X4B(pnat_base, PFOOT_CONTROLS_ENABLED), &enabled, 1) && enabled;
    }
    pfoot_stale_row_count = 0;
    pfoot_failed = 0;
    pfoot_on = 0;
    pfoot_local_fp = -1;
    pfoot_state = PFOOT_SEATED;
    pfoot_script_seat = 0;
    pfoot_leave_tick = pfoot_transition_tick = 0;
    pfoot_stage = "armed";
    pfoot_why = "-";
    pfoot_frame_hash = 0;
    pfoot_frame_flag = 0;
    return 1;
}
/* After gate.pilot_stock, before the first tick; identical rerun 1. */
static int pfoot_arm_using(void) {
    if (pfoot_armed) {
        return 1;
    }
    if (!pnat_armed || pnat_mode != PNAT_MODE_STOCK) {
        return pstk_arm_refuse("foot_without_stock");
    }
    if (!pfoot_context_original || !pfoot_handler_ptrs[0]) {
        return pstk_arm_refuse("foot_functions");
    }
    if (!pfoot_claim()) {
        return 0; /* the docked menu's GetUp: this module's guard entry */
    }
    pfoot_reset_state();
    pfoot_armed = 1;
    return 1;
}
static int pfoot_arm(void) {
    if (!pfoot_armed) {
        if (stats.issued) {
            return pstk_arm_refuse("foot_after_first_tick");
        }
        if (GetCurrentThreadId() != ui_thread) {
            return pstk_arm_refuse("thread");
        }
        if (!pfoot_pins()) {
            snprintf(pstk_arm_why, sizeof(pstk_arm_why), "pins_foot:%x", pin_failed_rva);
            return 0;
        }
        if (!pfoot_context_original) {
            pfoot_use_image();
        }
    }
    return pfoot_arm_using();
}
static int uiguard_armed_now(void); /* presentation/ui/replay/ui_guard.h */
static int
pfoot_claim_ready(void); /* presentation/ui/replay/pilot_foot_guard.h: the GetUp entry is this module's */
static void pfoot_hold_fp_sensitivities(void);
/* Every live pass to the stop: the swap installed and intact, the guard holding GetUp, then K1. */
static int pfoot_pass(void) {
    if (!pfoot_armed) {
        return 1;
    }
    if (pfoot_failed) {
        return 0;
    }
    if (!uiguard_armed_now() || !pfoot_claim_ready()) {
        return pfoot_fail("foot_needs_guard");
    }
    if (!pfoot_installed) {
        if (!pfoot_install()) {
            return pfoot_fail("foot_install");
        }
        pfoot_stage = "live";
    } else if (!pfoot_intact()) {
        return pfoot_fail("foot_hook_lost");
    }
    pfoot_hold_fp_sensitivities();
    pfoot_k1_reconcile(); /* a client of slot 2..N: its own contexts (K1) */
    return 1;
}
static void pfoot_fail_async(const char *why) {
    pfoot_fail(why);
    pnat_async_fail(why);
}
