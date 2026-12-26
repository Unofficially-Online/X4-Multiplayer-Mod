//! The weapon and ship events: X4's own Lua event raised on the UI controller for this client's player 2..N.
use x4::guard::{self, Filter};
use x4::{CText, Component, gate};

use super::c_api;
use super::controller_find::{controller, tells_radar};
use super::pins_verify::pins;
use super::state::STATE;
use super::types::{KINDS, NAMES, RADAR};

/// Note why a call refused and count it; always 0 (C: hudev_refuse).
pub fn refuse(why: CText) -> bool {
    STATE.why.set(why);
    STATE.refused.set(STATE.refused.get().wrapping_add(1));
    false
}

/// This client's own slot, or the test's (C: hudev_own_slot_test ? ... : stats.slot).
pub fn own_slot() -> i32 {
    match STATE.own_slot_test.get() {
        Some(test) => test(),
        None => c_api::own_slot() as i32,
    }
}

/// X4's own radar option without its setting: off, then on. X4 has one radar; its HUD script takes it away at off and makes
/// it in the cockpit the player sits in at on (C: hudev_radar).
fn radar(controller: Component) -> bool {
    if !tells_radar(controller) {
        return refuse(CText::of(c"radar"));
    }
    let told = guard::catch(Filter::AccessViolation, || {
        c_api::tell_radar(controller, false);
        c_api::tell_radar(controller, true);
    });
    if told.is_err() {
        STATE.ok.set(false);
        return refuse(CText::of(c"fault"));
    }
    STATE.raised.set_at(RADAR as usize, STATE.raised.at(RADAR as usize).wrapping_add(1));
    STATE.why.set(CText::of(c"-"));
    true
}

/// 1: the event is in the UI's queue (C: hudev_raise); kind 1 weaponGroupChanged, 2 teleportSucceeded, 3 playerActivityChanged,
/// 6 the radar made anew (player 1's client too: another player's teleport takes the radar along).
pub fn raise(kind: i32) -> bool {
    let own = own_slot();
    if kind <= 0 || kind >= KINDS as i32 {
        return refuse(CText::of(c"kind"));
    }
    let least = if kind == RADAR { 1 } else { 2 };
    if own < least || own > c_api::SLOTS as i32 {
        return refuse(CText::of(c"slot"));
    }
    if !gate::on_frame_thread() {
        return refuse(CText::of(c"thread"));
    }
    if !pins() {
        return refuse(CText::of(c"pins"));
    }
    let Some(controller) = controller() else {
        return refuse(CText::of(c"controller"));
    };
    if kind == RADAR {
        return radar(controller);
    }
    let name = NAMES[kind as usize];
    let queued = guard::catch(Filter::AccessViolation, || c_api::raise_lua_event(controller, name));
    let Ok(queued) = queued else {
        STATE.ok.set(false);
        return refuse(CText::of(c"fault"));
    };
    if queued == 0 {
        // X4's UI takes no events now (loading).
        return refuse(CText::of(c"ui"));
    }
    STATE.raised.set_at(kind as usize, STATE.raised.at(kind as usize).wrapping_add(1));
    STATE.why.set(CText::of(c"-"));
    true
}
