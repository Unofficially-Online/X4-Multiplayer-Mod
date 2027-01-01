//! The step at path_release (MoveWorker, after the pilot frame for the tick is published): each present slot's
//! guns leased, following its active group, and their triggers held at the record's want.
use x4::CText;
use x4::data::defensible;

use super::c_api;
use super::lease_apply::{follow, lease};
use super::missiles_apply;
use super::state::STATE;
use super::trigger_compute::{both, triggers};
use super::triggers_write::{end, hold};
use super::types::PRIMARY;
use crate::perf::sector_owner;

/// Fails the step at `stage`: false.
fn fail(stage: &'static core::ffi::CStr) -> bool {
    STATE.stage.set(CText::of(stage));
    false
}

/// The ship slot `slot` (1-based) flew last and has left, with another player at its controls now: its guns are that
/// player's. Asked of players 2..N alone: X4's one player is refused such a ship, unless it was given to them. And a ship
/// given to another player is not the slot's any more whoever sits in it, an AI captain too (pfire_flown_by_other).
fn flown_by_other(slot: u32) -> bool {
    let ship = c_api::slot_object(c_api::slot_at(slot - 1));
    c_api::ship_given(slot, ship)
        || !c_api::at_helm(slot, ship)
            && (2..=c_api::slot_count()).any(|k| k != slot && c_api::at_helm(k, ship))
}

/// Before anybody leases: every slot whose last ship another player flies now, or whose player left its controls (the
/// main guns are its captain's then, as in X4), lets its guns and launchers go. Two leases of one gun: the later slot's
/// trigger is written over the earlier one's, and the first lease found gives the aim. False: the session stops
/// (pfire_yield).
fn yield_flown(tick: u64) -> bool {
    if tick < c_api::pilot_start() {
        return true;
    }
    for i in 0..c_api::slot_count() {
        let (f, launchers) = (&STATE.slots[i as usize], STATE.missiles[i as usize].count.get());
        let slot = i + 1;
        if f.leased.get() == 0 && launchers == 0 {
            continue;
        }
        let other = flown_by_other(slot);
        if !other && !c_api::left_controls(slot) {
            continue;
        }
        let s = c_api::slot_at(i);
        if launchers != 0 && both() {
            missiles_apply::launchers_tick(s, slot, 0);
        } else if launchers != 0 {
            missiles_apply::tick(s, slot, tick, true);
        }
        if !end(s, f, slot) {
            return false;
        }
        f.leased.set(0);
        f.count.set(0);
        let count = if other { &STATE.counts.yielded.other } else { &STATE.counts.yielded.captain };
        count.bump();
    }
    true
}

/// One slot's step (`i` 0-based); false: the session stops.
fn slot_step(i: usize, tick: u64) -> bool {
    let s = c_api::slot_at(i as u32);
    let f = &STATE.slots[i];
    let slot = i as u32 + 1;
    if tick < c_api::pilot_start() || !c_api::slot_resolved(s) || !c_api::slot_enrolled(slot, tick) {
        if both() && STATE.missiles[i].count.get() != 0 {
            missiles_apply::launchers_tick(s, slot, 0); // its launchers stop once
        }
        return true; // absent: its guns stay its AI's
    }
    if flown_by_other(slot) || c_api::left_controls(slot) {
        return true; // its last ship is another player's now, or its captain's
    }
    if (STATE.stock_mask.get() >> i) & 1 != 0 {
        return true; // test: a stock reference, X4's own controllers
    }
    let held = if tick > c_api::pilot_stop() {
        0
    } else {
        // What was pressed while X4 did nothing with the ship's sector has its step behind that.
        let shoots = !c_api::slot_silent(slot, tick) && !c_api::slot_travel(s);
        let ship = c_api::slot_object(s).value();
        sector_owner::triggers::written(slot, tick, ship, triggers(s, slot, tick), shoots)
    };
    if both() {
        missiles_apply::launchers_tick(s, slot, held);
    } else if c_api::replay_missiles() {
        missiles_apply::tick(s, slot, tick, tick > c_api::pilot_stop());
    }
    if tick > c_api::pilot_stop() {
        return end(s, f, slot);
    }
    if f.leased.get() == 0 && !lease(i, c_api::slot_object(s)) {
        return fail(c"lease");
    }
    if f.leased.get() == 0 {
        return true;
    }
    // The UI replay's weapon family changes a slot's active group, the same tick on every client: the old guns'
    // triggers are cleared and the new group is leased.
    let changed = c_api::replay_weapons()
        && c_api::slot_object(s)
            .offset(defensible::ACTIVE_WEAPON_GROUPS)
            .read::<i32>()
            .is_some_and(|group| group != f.group.get());
    if changed {
        if !end(s, f, slot) {
            return false;
        }
        f.leased.set(0);
        f.count.set(0);
        STATE.counts.relets.bump();
        if !lease(i, c_api::slot_object(s)) {
            return fail(c"lease");
        }
        if f.leased.get() == 0 {
            return true;
        }
    } else if c_api::replay_weapons() && !follow(f, c_api::slot_object(s)) {
        return fail(c"follow");
    }
    if !hold(s, f, slot, held) {
        return false;
    }
    if held & PRIMARY != 0 {
        STATE.counts.triggered.bump();
    }
    true
}

/// path_release, MoveWorker: every slot's step; false stops the session (pfire_before_release).
pub fn before_release() -> bool {
    if c_api::armed() == 0 {
        return true;
    }
    let tick = c_api::issued();
    if c_api::pilot_frame_tick() != tick {
        return fail(c"frame");
    }
    if !yield_flown(tick) {
        return false;
    }
    let mut i = 0;
    while i < c_api::slot_count() as usize {
        if !slot_step(i, tick) {
            return false;
        }
        i += 1;
    }
    STATE.counts.tick.set(tick);
    STATE.counts.frames.bump();
    STATE.stage.set(CText::of(c"live"));
    true
}
