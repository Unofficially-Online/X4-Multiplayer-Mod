//! What the C unit sees of the UI reload hold while C code still reads it (tools/dev/rust_shell.py): the state
//! pilot_native, hud_boxes and the tests read and write, the four entry points; stats.issued and the native
//! pilot's stock mode.
use x4::c::*;
use x4::data::{ui, universe};
use x4::{Address, CText};

use super::state::STATE;
use super::types::{ORIGINAL_900, PATCHED_900};
use super::{hold_arm, hold_pass, hold_remove, status_write};

x4::c_api! {
    module "players/ui_reload_hold" prefix x4uirh;
    state {
        uirh_armed: c_int = STATE.armed;
        uirh_patched: c_int = STATE.patched;
        uirh_held: c_int = STATE.held;
        uirh_leave: c_int = STATE.leave;
        uirh_dropped: c_int = STATE.dropped;
        uirh_dropped_since: u64 = STATE.dropped_since;
        uirh_site: Address = STATE.site;
        uirh_flag: *const Volatile<u8> = STATE.flag;
        uirh_first_tick: u64 = STATE.first_tick;
        uirh_passes: u64 = STATE.passes;
        uirh_why: CText = STATE.why;
    }
    functions {
        fn uirh_pass(tick: u64) -> c_int = flag(hold_pass::pass(tick));
        fn uirh_uninstall() -> c_int = flag(hold_remove::uninstall());
        fn uirh_arm() -> c_int = flag(hold_arm::arm());
        fn uirh_leave_now(out: *mut c_char, capacity: usize) -> c_int = {
            hold_remove::leave_now();
            row(out, capacity, status_write::leave)
        };
        fn uirh_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    imports {
        fn test_read() = "uirh_test_read()";
        fn test_pass(tick: u64) = "uirh_test_pass(tick, uirh_flag)";
        fn stats_issued() -> u64 = "stats.issued";
        fn native_stock() -> c_int = "pnat_armed && pnat_mode == PNAT_MODE_STOCK";
        fn load_asked() -> c_int = "stats.active && boot_mode && boot_phase >= 1";
    }
    constants {
        UIRH_PIN = universe::proposed::pin::FRAME_UPDATE_RELOAD_BLOCK.rva;
        UIRH_PIN_SIZE = universe::proposed::pin::FRAME_UPDATE_RELOAD_BLOCK.size;
        UIRH_JUMP = universe::proposed::site::FRAME_UPDATE_RELOAD_BRANCH.rva;
        UIRH_FLAG = ui::global::RELOAD_REQUESTED.rva;
        UIRH_ORIGINAL_900 = ORIGINAL_900;
        UIRH_PATCHED_900 = PATCHED_900;
    }
}
