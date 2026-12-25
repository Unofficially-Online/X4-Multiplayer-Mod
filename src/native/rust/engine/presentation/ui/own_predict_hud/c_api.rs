//! What the C unit sees of the own predict HUD while C code still reads it (tools/dev/rust_shell.py), and its
//! neighbours: own_predict, render_display, render_ahead, pilot_present, pilot_native (all C).
use core::ffi::{c_char, c_int};

use x4::Address;
use x4::CText;
use x4::c::{flag, row_length};
use x4::data::ui_controller;

use super::state::STATE;
use super::{entry_arm, entry_restore, scope_apply, scope_restore, status_write};

x4::c_api! {
    module "presentation/ui/own_predict_hud" prefix x4ophud;
    state {
        ophud_armed: c_int = STATE.armed;
        ophud_open: c_int = STATE.open;
        ophud_presented: c_int = STATE.presented;
        ophud_followed: c_int = STATE.followed;
        ophud_ui_installed: c_int = STATE.ui_installed;
        ophud_restored: c_int = STATE.restored;
        ophud_enters: u64 = STATE.enters;
        ophud_applied: u64 = STATE.applied;
        ophud_nested: u64 = STATE.nested;
        ophud_unbalanced: u64 = STATE.unbalanced;
        ophud_ui_calls: u64 = STATE.ui_calls;
        ophud_forced: u64 = STATE.forced;
        ophud_outside: u64 = STATE.outside;
        ophud_why: CText = STATE.why;
    }
    functions {
        fn ophud_enter_as(force: c_int) -> c_int = flag(scope_apply::enter_as(force != 0));
        fn ophud_enter() -> c_int = flag(scope_apply::enter());
        fn ophud_leave() = scope_restore::leave();
        fn ophud_arm() -> c_int = flag(entry_arm::arm());
        fn ophud_restore() = entry_restore::restore();
        fn ophud_status(out: *mut c_char, cap: usize) -> c_int = row_length(out, cap, status_write::status);
    }
    imports {
        fn frame_word_enter() -> c_int = "fw_ui_enter()";
        fn frame_word_leave(entered: c_int) = "fw_ui_leave(entered)";
        fn in_ui() -> c_int = "ophud_in_ui";
        fn set_in_ui(value: c_int) = "(ophud_in_ui = value)";
        fn present_enter_as(hud: c_int) -> c_int = "opred_present_enter_as(hud)";
        fn present_leave(entered: c_int) = "opred_present_leave(entered)";
        fn follow_enter(displayed: c_int) -> c_int = "rdisp_follow_enter(displayed)";
        fn follow_leave(entered: c_int) = "rdisp_follow_leave(entered)";
        fn more_enter_set() -> c_int = "(ophud_more_enter != NULL)";
        fn more_enter() = "ophud_more_enter()";
        fn more_leave_set() -> c_int = "(ophud_more_leave != NULL)";
        fn more_leave() = "ophud_more_leave()";
        fn own_predict_armed() -> c_int = "opred_armed";
        fn own_predict_mode() -> c_int = "opred_mode";
        fn own_predict_present() -> c_int = "OPRED_PRESENT";
        fn display_pins() -> c_int = "rdisp_pins()";
        fn present_pins() -> c_int = "pres_pins()";
        fn present_slot() -> u32 = "pres_slot";
        fn local_slot() -> u32 = "stats.slot";
        fn view_mark(slot: u32) = "fpres_view_mark(slot)";
        fn first_rooms() = "phr_first_pass()";
        fn pnat_base() -> Address = "(unsigned char *)pnat_base";
        fn swap8(slot: Address, expected: Address, value: Address, protect: c_int) -> c_int = "pnat_swap8((void *)slot, (void *)expected, (void *)value, protect)";
        fn hud_exact() -> u64 = "opred_hud_exact";
        fn hud_provisional() -> u64 = "opred_hud_provisional";
        fn hud_stale() -> u64 = "opred_hud_stale";
        fn hud_refused() -> u64 = "opred_hud_refused";
        fn hud_offset() -> f64 = "opred_hud_offset()";
    }
    constants {
        PRES_UI_MOVE = ui_controller::function::MOVE.rva;
        PRES_UI_ENTRY = ui_controller::proposed::global::VBI_MOVE_ENTRY.rva;
    }
}
