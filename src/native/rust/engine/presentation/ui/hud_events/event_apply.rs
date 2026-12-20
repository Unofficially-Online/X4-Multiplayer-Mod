//! The weapon and ship events: X4's own Lua event raised on the UI controller for this client's player 2..N.
use x4::guard::{self, Filter};
use x4::{CText, gate};

use super::c_api;
use super::controller_find::controller;
use super::pins_verify::pins;
use super::state::STATE;
use super::types::{KINDS, NAMES};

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

/// 1: the event is in the UI's queue (C: hudev_raise); kind 1 weaponGroupChanged, 2 teleportSucceeded, 3 playerActivityChanged.
pub fn raise(kind: i32) -> bool {
    let own = own_slot();
    if kind <= 0 || kind >= KINDS as i32 {
        return refuse(CText::of(c"kind"));
    }
    if own < 2 || own > c_api::SLOTS as i32 {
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
