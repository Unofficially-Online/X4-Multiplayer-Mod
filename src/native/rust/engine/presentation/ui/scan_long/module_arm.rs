//! Arming (gate.scan_long(1): after the stock slots and the UI replay, before the first tick) and the stop.
use x4::CText;

use super::c_api::{self, Functions};
use super::pins_verify::pins;
use super::state::STATE;
use super::types::{PLAYER_SLOTS, Slot};

/// Record why arming was refused; always false.
fn arming_refuse(why: &'static core::ffi::CStr) -> bool {
    STATE.why.set(CText::of(why));
    false
}

/// Every slot's charge and the counters to zero.
fn counts_clear() {
    STATE.slots.set([Slot::EMPTY; PLAYER_SLOTS as usize]);
    STATE.starts.set(0);
    STATE.sends.set(0);
    STATE.lost.set(0);
    STATE.cancelled.set(0);
    STATE.refused.set(0);
    STATE.no_resource.set(0);
    STATE.sound_starts.set(0);
    STATE.sound_voices.set(0);
    STATE.sound_stops.set(0);
    STATE.sound_none.set(0);
    STATE.last_tick.set(0);
    STATE.last_power.set(0.0);
}

/// Arm the module: true when armed now, or an identical re-arm after a loading-UI reload in a session
/// (C: scl_arm).
pub fn arm() -> bool {
    if c_api::armed() {
        return c_api::session_active();
    }
    if !c_api::session_active() || c_api::issued() != 0 || !c_api::on_ui_thread() {
        return arming_refuse(c"late_or_thread");
    }
    if !c_api::stock_and_travel() {
        return arming_refuse(c"needs_stock_and_travel");
    }
    if !pins() {
        return arming_refuse(c"pins");
    }
    counts_clear();
    STATE.functions.set(Functions::from_image());
    c_api::armed_set(true);
    STATE.why.set(CText::of(c"-"));
    true
}

/// The stop: disarmed, every slot's charge cleared (C: scl_stop).
pub fn stop() {
    c_api::armed_set(false);
    STATE.slots.set([Slot::EMPTY; PLAYER_SLOTS as usize]);
}
