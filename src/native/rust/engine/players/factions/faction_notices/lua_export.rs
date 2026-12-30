//! The Lua method gate.faction_notices(1, attacked) (UI thread).
use x4::lua::Lua;

use super::c_api;
use super::notices_arm::arm;
use super::state::STATE;

/// gate.faction_notices(1, attacked): 1, or 0 and why it refused (lua_faction_notices).
pub fn faction_notices(lua: &mut Lua) -> i32 {
    let ok = lua.number(1) == 1.0 && c_api::accept_ui() != 0 && arm(lua.number(2) == 1.0);
    lua.push_flag(ok);
    if ok {
        return 1;
    }
    lua.push_text(STATE.stage.get().bytes().unwrap_or_default());
    2 // why it refused
}
