//! How a slot's ship died, for the chat's death lines (presentation only; C's pdeath_cause_note and
//! pdeath_cause_of). X4's KillEvent of a ship names the kill method and the killer; kept per slot: the last
//! kill of its ship, or of the ship it had at its last death or loss. A delivery off the frame thread is
//! counted, not kept. The records are C's (pdeath_causes, pdeath_cause_ships: the tests read them by name).
use core::ffi::c_void;

use x4::{Component, gate};

use super::c_api;
use super::types::{CauseRecord, PLAYER_SLOTS};

/// A slot's last kill as the probe reads it.
pub struct Cause {
    /// The tick of the note.
    pub tick: u64,
    /// The killed ship's runtime ID.
    pub ship: u64,
    /// The killer's runtime ID, 0 none or gone.
    pub killer: u64,
    /// X4's kill method.
    pub method: u32,
    /// Kills noted for the slot.
    pub count: u32,
    /// The ship the slot had at its last death or loss.
    pub dead_ship: u64,
}

/// The runtime ID of the object at `object`, None when null or unreadable.
fn runtime_id(object: *mut c_void) -> Option<u64> {
    Component::from_ptr(object).and_then(Component::runtime_id)
}

/// Whether an incoming kill event with `method` should overwrite a slot's recorded cause for `id`.
/// A synthetic/cleanup `KILL_METHOD_REMOVED` (13) must not clobber a real cause (such as suffocation = 15)
/// already noted for that same ship/suit.
pub fn should_record(
    existing_count: u32,
    existing_ship: u64,
    existing_method: u32,
    ship: u64,
    method: u32,
) -> bool {
    let removed = x4::data::component::proposed::KILL_METHOD_REMOVED;
    !(method == removed && existing_count != 0 && existing_ship == ship && existing_method != removed)
}

/// X4's KillEvent of `own` (determinism/random/death.h): noted when armed, a ship's own kill, and the ship is
/// a slot's (now, or at its last death or loss).
pub fn note(own: *mut c_void, source: *mut c_void, method: u32, killer: *mut c_void) {
    if c_api::armed() == 0 || own != source {
        return;
    }
    let Some(id) = runtime_id(own).filter(|&id| id != 0) else {
        return;
    };
    let slots = c_api::slot_count().min(PLAYER_SLOTS);
    let theirs = |k: &u32| c_api::slot_runtime(*k) == id || c_api::cause_dead_ship(*k) == id;
    let Some(k) = (1..=slots).find(theirs) else {
        return;
    };
    if !gate::on_frame_thread() {
        c_api::causes_elsewhere_add();
        return;
    }
    if !should_record(c_api::cause_count(k), c_api::cause_ship(k), c_api::cause_method(k), id, method) {
        return;
    }
    c_api::cause_set(k, c_api::issued(), id, runtime_id(killer).unwrap_or(0), method);
    c_api::causes_noted_add();
}

/// Slot k has a noted kill to answer (C's pdeath_cause_of's condition).
fn held(k: u32) -> bool {
    let listed = k >= 1 && k <= c_api::slot_count() && k <= PLAYER_SLOTS;
    c_api::armed() != 0 && listed && c_api::cause_count(k) != 0
}

/// Slot k's last kill and the ship it had at its last death or loss; None before any.
pub fn of(k: u32) -> Option<Cause> {
    held(k).then(|| Cause {
        tick: c_api::cause_tick(k),
        ship: c_api::cause_ship(k),
        killer: c_api::cause_killer(k),
        method: c_api::cause_method(k),
        count: c_api::cause_count(k),
        dead_ship: c_api::cause_dead_ship(k),
    })
}

/// C's pdeath_cause_of: the record and the dead ship copied out when slot k has a noted kill.
pub fn copy_to(k: u32, out: *mut CauseRecord, dead_ship: *mut u64) -> bool {
    let has = held(k);
    if has {
        c_api::cause_copy(k, out, dead_ship);
    }
    has
}

#[cfg(test)]
mod tests {
    use super::should_record;

    #[test]
    fn removed_does_not_clobber_suffocated_for_same_suit() {
        let removed = x4::data::component::proposed::KILL_METHOD_REMOVED;
        let suffocated = 15;
        assert!(should_record(0, 0, 0, 0x777, suffocated));
        assert!(!should_record(1, 0x777, suffocated, 0x777, removed));
        // A different ship/suit or a real kill method still records normally.
        assert!(should_record(1, 0x777, suffocated, 0x888, removed));
        assert!(should_record(1, 0x777, removed, 0x777, suffocated));
        assert!(should_record(1, 0x777, removed, 0x777, removed));
    }
}
