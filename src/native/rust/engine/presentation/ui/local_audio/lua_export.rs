//! Lua: gate.local_audio(1), gate.local_audio_status() (the probe, frame thread).
use x4::lua::Lua;

use super::c_api;
use super::state::STATE;
use super::status_write::status;

/// gate.local_audio(1): 1 armed (C: lua_local_audio).
pub fn local_audio(lua: &mut Lua) -> i32 {
    if STATE.installed.get() == 0 {
        STATE.alert_on.set(i32::from(lua.number(2) == 1.0));
    }
    let armed = lua.number(1) == 1.0 && c_api::accept_ui() && c_api::arm();
    if armed {
        let _ = super::super::p2_sensory::install();
    }
    lua.push_flag(armed);
    1
}

/// gate.local_audio_status(): the LOCAL_AUDIO row (C: lua_local_audio_status).
pub fn local_audio_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 1024];
    lua.push_status_row(c"local_audio_status", &mut out, |row| {
        if c_api::accept_ui() {
            status(row);
            super::super::p2_sensory::status(row);
            row.end()
        } else {
            0
        }
    });
    1
}
