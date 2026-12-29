//! Arm the schedule and expose the main status and optional fallback rows.
use x4::lua::Lua;
use x4::{Row, float, math};

use super::{c_api, schedule_arm, status_write};

/// gate.ai_schedule([mask]) defaults a missing or zero mask to cursor checks only.
pub fn arm(lua: &mut Lua) -> i32 {
    let value = lua.number(1);
    let mask = if value == 0.0 { 1.0 } else { value };
    lua.push_flag(
        math::isfinite(mask)
            && (1.0..=7.0).contains(&mask)
            && float::floor(mask) == mask
            && schedule_arm::arm(float::to_u32_c(mask)),
    );
    1
}

/// The main row participates in the status completion check.
pub fn status(lua: &mut Lua) -> i32 {
    lua.push_status_row(c"ai_schedule_status", &mut [0; 1280], |row| {
        if c_api::accept_ui() == 0 {
            return 0;
        }
        status_write::status(row);
        row.end()
    });
    1
}

/// gate.ai_schedule_fallbacks is optional and has no status completion check.
pub fn fallbacks(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 1200];
    if c_api::accept_ui() != 0 && status_write::notes_due() {
        let mut row = Row::begin(&mut out);
        status_write::fallbacks(&mut row);
        let n = row.end();
        if n != 0 {
            lua.push_text(&out[..n as usize]);
            return 1;
        }
    }
    lua.push_nil();
    1
}
