//! The UI guard calls the same C wrapper whose address it records when pilot_foot arms.
use x4::CText;
use x4::c::*;

use super::{claim_arm, clicks_resolve};

/// The UI guard's claim table capacity, checked against UIGUARD_MAX.
pub const MAX_ENTRIES: u32 = 320;

x4::c_api! {
    module "presentation/ui/replay/pilot_foot_guard" prefix x4pfg;
    functions {
        fn uiguard_armed_now() -> c_int = guard_armed();
        fn pfoot_claim() -> c_int = claim_arm::arm();
        fn pfoot_claim_ready() -> c_int = flag(claim_arm::ready());
        fn pfoot_claim_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int = {
            let _ = frame;
            flag(clicks_resolve::handle(index, Word::from_c(ret).expect("ret")))
        };
    }
    imports {
        fn entry() -> c_uint = "pfoot_getup_index";
        fn set_entry(index: c_uint) = "(void)(pfoot_getup_index = index)";
        fn guard_armed() -> c_int = "uiguard_armed";
        fn count() -> c_uint = "uiguard_count";
        fn is_export(i: c_uint, name: CText) -> c_int =
            "(uiguard_tab[i].kind == UIGUARD_FFI && uiguard_tab[i].name && !strcmp(uiguard_tab[i].name, name))";
        fn claim(i: c_uint) -> c_int = "uiguard_claim(i, pfoot_claim_decide)";
        fn claimed(i: c_uint) -> c_int = "uiguard_claimed[i]";
        fn ours(i: c_uint) -> c_int = "(uiguard_claim_by[i] == pfoot_claim_decide)";
        fn selected(i: c_uint) -> c_int = "uiguard_selected(&uiguard_tab[i])";
        fn refuse(reason: CText) -> c_int = "pstk_arm_refuse(reason)";
        fn write_reason() = "(void)snprintf(pstk_arm_why, sizeof(pstk_arm_why), \"foot_%s\", uiguard_claim_why)";
        fn foot_armed() -> c_int = "pfoot_armed";
        fn live() -> c_int = "pnat_is_live()";
        fn capturing() -> c_int = "pstk_capturing";
        fn slot() -> c_uint = "pstk_capture_slot";
        fn first_seated() -> c_int =
            "(pfoot_state == PFOOT_SEATED || pfoot_state == PFOOT_DOCKED || pfoot_state == PFOOT_POST)";
        fn slot_ready(k: c_uint) -> c_int = "pfslot_claim_ok(k)";
        fn talk_keeps() -> c_int = "cvo_key_kept(pstk_capture_slot, PFOOT_GET_UP)";
        fn record_key() -> c_int = "pstk_record_event(0u, PFOOT_GET_UP, 0u)";
        fn count_first() = "(void)InterlockedIncrement64(&pfoot_getups_claimed)";
        fn count_other() = "(void)InterlockedIncrement64(&pfslot_getups_claimed)";
        fn count_refusal() = "(void)InterlockedIncrement64(&pfoot_getups_refused)";
    }
    constants {
        UIGUARD_MAX = MAX_ENTRIES;
    }
}
