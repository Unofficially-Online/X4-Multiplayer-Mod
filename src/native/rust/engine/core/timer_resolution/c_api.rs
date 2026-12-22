//! What the C unit sees of the timer resolution module while C code still reads it (tools/dev/rust_shell.py):
//! the stop's restore, the status row, test_gate's full speed check and the three Lua methods; the gate's
//! start flag, the UI thread's id and accept_ui().
use x4::c::*;
use crate::win_ffi::c_ulong;
use x4::os;
use x4::thread::Handle;

use super::types::FullSpeedState;
use super::{lua_export, period_arm, period_restore, status_write, throttling_arm};

x4::c_api! {
    module "core/timer_resolution" prefix x4tres;
    functions {
        fn timer_resolution_arm(ms: c_uint) -> c_int = flag(period_arm::arm(ms));
        fn timer_resolution_restore() = period_restore::restore();
        fn full_speed_arm() -> c_uint = throttling_arm::arm();
        fn timer_resolution_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::status);
    }
    lua {
        lua_timer_resolution = lua_export::timer_resolution;
        lua_full_speed = lua_export::full_speed;
        lua_timer_resolution_status = lua_export::timer_resolution_status;
    }
    imports {
        fn gate_active_c() -> c_int = "stats.active";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn accept_ui_c() -> c_int = "accept_ui()";
    }
    layouts {
        type full_speed_state = FullSpeedState {
            Version: version, ControlMask: control_mask, StateMask: state_mask
        };
    }
}

/// kernel32's SetProcessInformation(process, class, record, size): nonzero on success.
pub type SetProcessInformationFn = extern "C" fn(Handle, c_int, *mut FullSpeedState, u32) -> c_int;

/// SetProcessInformation on this process with `record` (its size as C's sizeof): true on success.
pub fn set_process_information(
    set: SetProcessInformationFn,
    class: c_int,
    record: &mut FullSpeedState,
) -> bool {
    set(os::current_process(), class, record, size_of::<FullSpeedState>() as u32) != 0
}

/// The gate runs (C's stats.active): the period is set only then.
pub fn gate_active() -> bool {
    gate_active_c() != 0
}

/// The Lua call comes from the probe's UI state (C's accept_ui()).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}
