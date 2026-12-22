//! What the C unit sees of parked while C code still reads it (tools/dev/rust_shell.py): the state the gate and
//! the tests read and write, the entry points (the gate's step, check and stop; the shared fingerprint copy's two
//! questions); the gate's `used`.
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::frame;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{STOP_REASON, STRIDE_MAX};
use super::{branch_restore, branch_set, copies_filter, lua_export, session_arm, status_write, steps_set};

x4::c_api! {
    module "presentation/render/parked" prefix x4park;
    state {
        park_armed: c_int = STATE.armed;
        park_pins_checked: c_int = STATE.pins_checked;
        park_stride: c_uint = STATE.stride;
        park_patched: Volatile<c_long> = STATE.patched;
        park_failures: Volatile<i64> = STATE.failures;
        park_skipped: u64 = STATE.skipped;
        park_drawn: u64 = STATE.drawn;
        park_why: CText = STATE.why;
        park_stage: CText = STATE.stage;
    }
    functions {
        fn park_site() -> Address = branch_set::site();
        fn park_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(copies_filter::overlaps(Address::new(source as usize), bytes));
        fn park_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            copies_filter::unpatch_copy(Address::new(source as usize), Address::new(copy as usize), bytes);
        fn park_configure(stride: f64, started: c_int) -> c_int = flag(session_arm::configure(stride, started != 0));
        fn park_draws(stride: c_uint, tick: u64) -> c_int = flag(steps_set::draws(stride, tick));
        fn park_step(tick: u64, extra: c_int) -> c_int = flag(steps_set::step(tick, extra != 0));
        fn park_check() -> c_int = flag(steps_set::check());
        fn park_restore() -> c_int = flag(branch_restore::restore());
        fn park_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_parked = lua_export::parked;
        lua_parked_status = lua_export::parked_status;
    }
    imports {
        fn used() -> c_int = "used";
    }
    constants {
        PARK_PIN = frame::proposed::site::TICK_PRESENT_SITE.rva;
        PARK_PIN_SIZE = frame::proposed::pin::TICK_PRESENT_BLOCK.size;
        PARK_BRANCH = frame::proposed::TICK_DRAW_BRANCH_SITE_SIZE;
        PARK_STRIDE_MAX = STRIDE_MAX;
        PARK_STOP_REASON = STOP_REASON;
    }
}
