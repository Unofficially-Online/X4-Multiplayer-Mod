/* Pilot foot guard: the docked menu's Get Up button becomes the seated player's GET_UP key.
 * The UI guard refuses world-changing UI calls on one client; this part claims X4's GetUp export instead, so
 * the click is recorded and every client stands that player up at the same tick. X4's own GetUp never runs.
 * Part of pilot_foot (player 1) and pilot_foot_slots (players 2..N); armed by pilot_foot's arming.
 * No switch of its own: on with native_gate_pilot_foot (on in every session; needs native_gate_ui_guard).
 * History: docs/native/history/pilot_foot_guard.md */

#ifndef X4MP_RUST_PILOT_FOOT_GUARD /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   pfoot_claim()                  players/on_foot/pilot_foot.h pfoot_arm_using: at arming, UI thread.
 *                                  Refusals foot_guard_entry, foot_<the guard's reason> go to pstk_arm_why.
 *   pfoot_claim_ready()            players/on_foot/pilot_foot.h pfoot_pass: every live tick, GetUp ours
 *   uiguard_armed_now()            players/on_foot/pilot_foot.h pfoot_pass: the UI guard is armed.
 *                                  Without both, pilot_foot stops with foot_needs_guard.
 *   pfoot_claim_decide(i, f, ret)  presentation/ui/replay/ui_guard.h uiguard_decide: every GetUp call */

#include "presentation/ui/replay/pilot_foot_guard/c_shared.h"

/* ---- The UI guard's state, for pilot_foot ---- */

static int uiguard_armed_now(void) {
    return uiguard_armed;
}

/* ---- Claimed GetUp: decide per call ---- */

/* 1 when the call is handled here and *ret is the menu's answer; 0 hands it on to the guard. */
static int pfoot_claim_decide(unsigned index, const uint64_t *frame, uint64_t *ret) {
    (void)frame;
    *ret = 0;
    if (!pfoot_armed || index != pfoot_getup_index) {
        return 0;
    }
    /* Sector loading on: this PC's conversation keeps the player seated, as it keeps the key. */
    if (pnat_is_live() && pstk_capturing && cvo_key_kept(pstk_capture_slot, PFOOT_GET_UP)) {
        return 1;
    }
    /* Slot 1 sitting, in this client's local phase: the click becomes this tick's GET_UP key. */
    if (pnat_is_live() && pstk_capturing && pstk_capture_slot == 1 &&
        (pfoot_state == PFOOT_SEATED || pfoot_state == PFOOT_DOCKED || pfoot_state == PFOOT_POST) &&
        pstk_record_event(0u, PFOOT_GET_UP, 0u)) {
        InterlockedIncrement64(&pfoot_getups_claimed);
        *ret = 1;
        return 1;
    }
    /* Slot k sitting in its ship: slot k's GET_UP, consumed in slot k's scope at the apply tick. */
    if (pnat_is_live() && pstk_capturing && pstk_capture_slot >= 2 && pfslot_claim_ok(pstk_capture_slot) &&
        pstk_record_event(0u, PFOOT_GET_UP, 0u)) {
        InterlockedIncrement64(&pfslot_getups_claimed);
        *ret = 1;
        return 1;
    }
    InterlockedIncrement64(&pfoot_getups_refused);
    if (index < uiguard_count && uiguard_selected(&uiguard_tab[index])) {
        return 0;   /* the guard refuses: its row, its info line */
    }
    return 1; /* refused here: X4's GetUp does not run */
}

/* ---- Arming ---- */

/* GetUp's guard entry made this module's; 0 with pstk_arm_why when the table has none or another holds it. */
static int pfoot_claim(void) {
    pfoot_getup_index = UINT_MAX;
    for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
        if (uiguard_tab[i].kind == UIGUARD_FFI && uiguard_tab[i].name &&
            !strcmp(uiguard_tab[i].name, "GetUp")) {
            pfoot_getup_index = i;
            break;
        }
    }
    if (pfoot_getup_index == UINT_MAX) {
        return pstk_arm_refuse("foot_guard_entry");
    }
    if (!uiguard_claim(pfoot_getup_index, pfoot_claim_decide)) {
        snprintf(pstk_arm_why, sizeof(pstk_arm_why), "foot_%s", uiguard_claim_why);
        pfoot_getup_index = UINT_MAX;
        return 0;
    }
    return 1;
}
/* 1 while GetUp's guard entry is still claimed by this module. */
static int pfoot_claim_ready(void) {
    return pfoot_getup_index < UIGUARD_MAX && uiguard_claimed[pfoot_getup_index] &&
           uiguard_claim_by[pfoot_getup_index] == pfoot_claim_decide;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/replay/pilot_foot_guard/rust_check.h"
#endif
#else
#include "presentation/ui/replay/pilot_foot_guard/rust.h"
#endif
