//! The Lua method gate.mpp_waypoint(1) (C's lua/mission_waypoint_lua.h): before the first tick, after
//! gate.missions_per_player; 1 when the property's call is ours.
use x4::lua::Lua;

use super::c_api;
use super::patch_install::install;
use super::state::STATE;

/// gate.mpp_waypoint(1): the UI thread, missions per player armed, no tick issued yet or the call installed
/// already (scripts that start again), the argument 1 and the call installed (C's checks in C's order).
pub fn mpp_waypoint(lua: &mut Lua) -> i32 {
    let ok = c_api::accept_ui()
        && c_api::missions_armed()
        && (c_api::issued() == 0 || STATE.installed.get() != 0)
        && lua.number(1) == 1.0
        && install();
    lua.push_number(f64::from(u8::from(ok)));
    1
}
