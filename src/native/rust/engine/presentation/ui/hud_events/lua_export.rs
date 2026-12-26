//! Lua: gate.hud_event(kind), gate.hud_mission(), gate.hud_event_status().
use x4::Row;
use x4::lua::Lua;

use super::types::{ACTIVITY, RADAR, SHIP, WEAPONS};
use super::{c_api, event_apply, mission_apply, status_write};

/// gate.hud_event(kind): 1 queued (kind 1 weaponGroupChanged, 2 teleportSucceeded, 3 playerActivityChanged, 6 the radar
/// made anew), else 0.
pub fn hud_event(lua: &mut Lua) -> i32 {
    let kind = lua.number(1);
    let is_known = [WEAPONS, SHIP, ACTIVITY, RADAR].iter().any(|&known| kind == f64::from(known));
    let queued = is_known && event_apply::raise(x4::float::to_i32_c(kind));
    lua.push_flag(queued);
    1
}

/// gate.hud_mission(): 1 told (X4's HUD looks at the active mission again).
pub fn hud_mission(lua: &mut Lua) -> i32 {
    lua.push_flag(c_api::accept_ui() && mission_apply::mission());
    1
}

/// gate.hud_event_status(): the counts (an empty text when the row is cut).
pub fn hud_event_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 160];
    let length = {
        let mut row = Row::begin(&mut out);
        status_write::status(&mut row);
        row.end()
    };
    lua.push_text(&out[..usize::try_from(length).unwrap_or(0)]);
    1
}
