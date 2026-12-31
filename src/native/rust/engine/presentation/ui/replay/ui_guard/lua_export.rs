//! The gate.ui_guard_* functions, on X4's UI thread: the pin check before modules patch X4, the arming after
//! gate.ui_replay, the UI_GUARD_STATUS row and the refusals for the info line.
use x4::lua::Lua;
use x4::state::CText;
use x4::{Row, float, math};

use super::c_api;
use super::entries_filter::is_selected;
use super::guard_arm::{arm, refuse};
use super::pins_verify::verify_pins;
use super::state::STATE;
use super::status_write::{write_refusals, write_status};
use super::types::{ALL_GROUPS, PIN_WHY_BYTES};
use super::wait_resolve::{arm_wait, count_refused, write_wait};

/// gate.ui_guard_status's buffer (C's `static char out[4096]`).
const STATUS_BYTES: usize = 4096;
/// gate.ui_guard_refusals's buffer (C's `char out[4096]`).
const REFUSALS_BYTES: usize = 4096;

/// The first `n` bytes of `out`, or nil when there are none.
fn push_text_or_nil(lua: &mut Lua, out: &[u8], n: i32) -> i32 {
    if n != 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}

/// gate.ui_guard_pins(): 1, or 0 and the first entry whose bytes differ from the pinned build. gate.ui_guard
/// answers later from this cached check.
pub fn ui_guard_pins(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui() != 0 && verify_pins();
    lua.push_flag(ok);
    if ok {
        return 1;
    }
    let mut why = [0u8; PIN_WHY_BYTES];
    let failed = c_api::pin_failed();
    let n = Row::begin(&mut why).append_text("pins_ui_guard:").append_hex(failed).len();
    lua.push_text(&why[..n]);
    2
}

/// gate.ui_guard(groups): a bit mask of the groups in ui_guard.h's order, all = 65535. 1 and the number of
/// entries, or 0 and the reason.
pub fn ui_guard(lua: &mut Lua) -> i32 {
    let groups = lua.number(1);
    refuse(CText::of(c"arguments"));
    // the rows' arguments (types.rs ARGS_*)
    STATE.lua_string.set(c_api::lua_tolstring());
    STATE.lua.set(Some(lua.state()));
    let ok = math::isfinite(groups)
        && math::floor(groups) == groups
        && groups >= 1.0
        && groups <= f64::from(ALL_GROUPS)
        && c_api::accept_ui() != 0
        && arm(float::to_u32_c(groups));
    lua.push_flag(ok);
    if ok {
        let mut n = 0u32;
        for i in 0..c_api::guard_count() {
            n = n.wrapping_add(u32::from(is_selected(i)));
        }
        lua.push_number(f64::from(n));
        return 2;
    }
    lua.push_text(STATE.arm_why.get().bytes().expect("uiguard_arm_why"));
    2
}

/// gate.ui_guard_wait(groups): arms the wait before the first step; `groups` as gate.ui_guard's are refused in it, 0
/// counts alone. 1, or 0 and the reason.
pub fn ui_guard_wait(lua: &mut Lua) -> i32 {
    let groups = lua.number(1);
    refuse(CText::of(c"arguments"));
    let ok = math::isfinite(groups)
        && math::floor(groups) == groups
        && groups >= 0.0
        && groups <= f64::from(ALL_GROUPS)
        && c_api::accept_ui() != 0
        && arm_wait(float::to_u32_c(groups));
    lua.push_flag(ok);
    if ok {
        return 1;
    }
    lua.push_text(STATE.arm_why.get().bytes().expect("uiguard_arm_why"));
    2
}

/// gate.ui_guard_wait_status(): the wait's state (WAIT_*), how many calls it refused, and its row. Reads alone, from any
/// thread: in the wait the gate does not know the UI's thread yet (accept_ui).
pub fn ui_guard_wait_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    let n = write_wait(&mut Row::begin(&mut out));
    lua.push_number(f64::from(STATE.wait.get()));
    lua.push_number(count_refused() as f64);
    push_text_or_nil(lua, &out, n) + 2
}

/// gate.ui_guard_status(): the guard's status row, nil when it is not armed. C's buffer is a function static
/// nobody else reads: a stack buffer here (declared in the card), so no borrow is held across Lua.
pub fn ui_guard_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; STATUS_BYTES];
    let n = if c_api::accept_ui() != 0 && c_api::guard_armed() != 0 {
        write_status(&mut Row::begin(&mut out))
    } else {
        0
    };
    push_text_or_nil(lua, &out, n)
}

/// gate.ui_guard_refusals(): "tick:name:group:verdict:args,..." since the last call, nil when none.
pub fn ui_guard_refusals(lua: &mut Lua) -> i32 {
    let mut out = [0u8; REFUSALS_BYTES];
    let n = if c_api::accept_ui() != 0 && c_api::guard_armed() != 0 { write_refusals(&mut out) } else { 0 };
    push_text_or_nil(lua, &out, n)
}
