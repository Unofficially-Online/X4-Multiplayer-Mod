//! C ABI bridge for `session/cutscene_keep`, exposing both `ckeep_*` and `cutscene_keep_*` entry points.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::Address;
use x4::CText;
use x4::c::*;

use super::state::STATE;
use super::{keep_install, keep_restore, pins_check, status_write, word_swap};

x4::c_api! {
    module "session/cutscene_keep" prefix x4ckeep;
    state {
        ckeep_armed: c_int = STATE.armed;
        ckeep_patched: c_int = STATE.patched;
        ckeep_why: CText = STATE.why;
    }
    functions {
        fn ckeep_pins(base: *mut u8) -> c_int = flag(pins_check::pins(Address::new(base as usize)));
        fn ckeep_swap(site: *mut u8, expected: u64, value: u64) -> c_int =
            flag(word_swap::swap(Address::new(site as usize), expected, value));
        fn ckeep_arm_at(base: *mut u8) -> c_int = flag(keep_install::install_at(Address::new(base as usize)));
        fn ckeep_arm() -> c_int = flag(keep_install::arm());
        fn ckeep_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn ckeep_install_at(base: *mut u8) -> c_int = flag(keep_install::install_at(Address::new(base as usize)));
        fn cutscene_keep_install(flags: c_int) -> c_int = flag(keep_install::install(flags));
        fn cutscene_keep_stop_due() -> c_int = keep_restore::stop_due();
        fn cutscene_keep_restore() = keep_restore::restore();
        fn cutscene_keep_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
}
