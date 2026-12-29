//! The Lua method gate.mpp_discovery(1) (C's lua/offer_discovery_lua.h): before the first tick, after
//! gate.missions_per_player, on the frame thread; 1 when the routine's entry is ours.
use x4::gate;
use x4::lua::Lua;

use super::c_api;
use super::entry_install::install;

/// gate.mpp_discovery(1): 1 when missions per player is armed, no tick was issued yet or the hook is in
/// already (scripts that start again), the argument is 1 and the hook is installed, else 0 (C's order).
pub fn mpp_discovery(lua: &mut Lua) -> i32 {
    let ok = gate::accept_frame_thread()
        && c_api::missions_armed()
        && (c_api::issued() == 0 || c_api::installed())
        && lua.number(1) == 1.0
        && install();
    lua.push_flag(ok);
    1
}
