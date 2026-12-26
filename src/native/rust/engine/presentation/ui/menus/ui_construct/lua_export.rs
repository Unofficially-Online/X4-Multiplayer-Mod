//! The Lua surface: gate.runtime_ids_probe(1|0), the edges of the probe's own frame (it runs in slot 6 and is not
//! the view: the station editor's ID draws are put back around it).
use crate::win_ffi::c_long;

use x4::lua::Lua;

use super::c_api;
use super::ids_restore;

/// gate.runtime_ids_probe(on): rid_probe_frame set; on a change the counter's window follows.
pub fn runtime_ids_probe(lua: &mut Lua) -> i32 {
    if c_api::accept_ui() != 0 {
        let on = c_long::from(lua.number(1) != 0.0);
        if c_api::exchange_probe_frame(on) != on {
            ids_restore::probe(on != 0);
            c_api::codes_probe(on);
            c_api::needs_probe(on);
        }
    }
    0
}
