//! gate.tempzone_order, gate.tempzone_record, gate.tempzone_live, gate.tempzone_near,
//! gate.tempzone_order_status and gate.tempzone_order_row (the session's arming and the probes call them on the UI thread).
use x4::gate;
use x4::lua::Lua;

use super::c_api::{arm, live_arm, near_arm, record_arm};
use super::rows_write::row;
use super::status_write::status_write;
use super::types::{MODE_OBSERVE, MODE_OFF, MODE_ORDER};

/// gate.tempzone_order(mode): 'order' or 'observe', before the first admitted frame; 1 armed.
pub fn tempzone_order(lua: &mut Lua) -> i32 {
    let mode = match lua.text(1) {
        Some(b"order") => MODE_ORDER,
        Some(b"observe") => MODE_OBSERVE,
        _ => MODE_OFF,
    };
    let armed = mode != MODE_OFF && arm(mode);
    lua.push_flag(armed);
    1
}

/// gate.tempzone_record(): native_gate_tempzone_record, right after gate.tempzone_order('order').
pub fn tempzone_record(lua: &mut Lua) -> i32 {
    let armed = record_arm();
    lua.push_number(f64::from(armed));
    1
}

/// gate.tempzone_live(): native_gate_tempzone_live, right after gate.tempzone_order('order').
pub fn tempzone_live(lua: &mut Lua) -> i32 {
    let armed = live_arm();
    lua.push_number(f64::from(armed));
    1
}

/// gate.tempzone_near(): native_gate_tempzone_near, right after gate.tempzone_order('order').
pub fn tempzone_near(lua: &mut Lua) -> i32 {
    let armed = near_arm();
    lua.push_number(f64::from(armed));
    1
}

/// gate.tempzone_order_status(): the module's status row, or nil (about 1150 characters at the widest
/// values).
pub fn tempzone_order_status(lua: &mut Lua) -> i32 {
    let mut out = [0u8; 1536];
    lua.push_status_row(c"tempzone_order_status", &mut out, |text| {
        if gate::accept_frame_thread() && status_write(text) { text.length() } else { 0 }
    });
    1
}

/// gate.tempzone_order_row(index): the TEMPZONE_ROW of that index, or nil.
pub fn tempzone_order_row(lua: &mut Lua) -> i32 {
    let index = lua.number(1);
    let mut out = [0u8; 384];
    let mut n = 0;
    if gate::accept_frame_thread()
        && index.is_finite()
        && (0.0..9007199254740992.0).contains(&index)
        && x4::float::floor(index) == index
    {
        let mut text = x4::Row::begin(&mut out);
        n = row(x4::float::to_u64_c(index), &mut text);
    }
    if n > 0 {
        lua.push_text(&out[..n as usize]);
    } else {
        lua.push_nil();
    }
    1
}
