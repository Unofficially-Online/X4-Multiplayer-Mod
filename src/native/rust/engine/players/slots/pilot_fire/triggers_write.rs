//! The leased guns' triggers: held at the record's want each step, cleared once after the window, and the ones
//! still ours cleared at the stop.
use x4::data::mindless_shoot_controller;
use x4::{Address, CText};

use super::c_api;
use super::controller_resolve::{Outcome, replaced};
use super::lease_apply::{controller_of, firing, is_mindless, trigger_write};
use super::object_find::find;
use super::state::STATE;
use super::trigger_compute::group_wants;
use super::types::{AHEAD, FireSlot, SECONDARY};

/// Fails the step at `stage`: false.
fn fail(stage: &'static core::ffi::CStr) -> bool {
    STATE.stage.set(CText::of(stage));
    false
}

/// Keeps a leased slot's guns ours and their triggers as this step's `triggers` want them, before this tick's walk;
/// a gun no longer found (destroyed) is dropped. False: the session stops (pfire_hold).
pub fn hold(slot_record: Address, f: &FireSlot, slot: u32, triggers: u8) -> bool {
    let mut g = 0;
    while g < f.count.get() as usize {
        let gun = &f.guns[g];
        let want = group_wants(gun.groups.get(), triggers);
        if find(gun.runtime.get()) != gun.object.get() {
            f.remove_gun(g);
            STATE.counts.guns_lost.bump();
            continue;
        }
        let Some(mut controller) = controller_of(gun.object.get()) else { return fail(c"read") };
        if controller != gun.controller.get() || !is_mindless(controller) {
            match replaced(slot_record, gun, slot, g as u32, controller, true) {
                Outcome::Failed => return false,
                Outcome::Kept => {
                    g += 1;
                    continue;
                }
                Outcome::Taken => controller = gun.controller.get(),
            }
        }
        let Some(flag) = controller.offset(mindless_shoot_controller::TRIGGER).read::<u8>() else {
            return fail(c"read");
        };
        if flag != gun.flag.get() {
            STATE.counts.trigger_restored.bump(); // <shoot>/<stop_shooting> on our controller
        }
        if flag != want && !trigger_write(controller, want) {
            return fail(c"write");
        }
        gun.flag.set(want);
        if want != 0 && gun.groups.get() & triggers & SECONDARY != 0 {
            let counts = &STATE.second[slot as usize - 1];
            counts.guns.bump();
            if firing(gun.object.get()).is_some_and(|shot| shot != 0) {
                counts.fired.bump();
            }
        }
        g += 1;
    }
    true
}

/// After the window: each trigger still set is cleared once; a gun the simulation took meanwhile is let go.
/// False: the session stops (pfire_end; pilot_death calls it for a dead slot).
pub fn end(slot_record: Address, f: &FireSlot, slot: u32) -> bool {
    let mut g = 0;
    while f.leased.get() != 0 && g < f.count.get() as usize {
        let gun = &f.guns[g];
        let index = g;
        g += 1;
        if gun.flag.get() == 0 || gun.foreign.get() != 0 {
            continue;
        }
        if find(gun.runtime.get()) != gun.object.get() {
            gun.flag.set(0);
            continue;
        }
        let Some(controller) = controller_of(gun.object.get()) else { return fail(c"read") };
        if controller != gun.controller.get() || !is_mindless(controller) {
            if replaced(slot_record, gun, slot, index as u32, controller, false) == Outcome::Failed {
                return false;
            }
            gun.flag.set(0);
            STATE.counts.let_go.bump();
            continue;
        }
        if !trigger_write(controller, 0) {
            return fail(c"write");
        }
        gun.flag.set(0);
    }
    true
}

/// At the stop: the triggers that are still ours are cleared, once (pfire_restore).
pub fn restore() {
    if c_api::armed() == 0 || STATE.released.get() != 0 {
        return;
    }
    let mut i = 0;
    while i < c_api::slot_count() as usize {
        let f = &STATE.slots[i];
        i += 1;
        let mut g = 0;
        while f.leased.get() != 0 && g < f.count.get() as usize {
            let gun = &f.guns[g];
            g += 1;
            if gun.flag.get() == 0 || gun.foreign.get() != 0 || find(gun.runtime.get()) != gun.object.get() {
                continue; // only triggers that are still ours
            }
            let Some(controller) = controller_of(gun.object.get()) else { continue };
            if controller != gun.controller.get() || !is_mindless(controller) {
                continue;
            }
            if trigger_write(controller, 0) {
                gun.flag.set(0);
                STATE.counts.cleared.bump();
            }
        }
        // A launcher straight ahead would launch on without a player.
        let m = &STATE.missiles[i - 1];
        let mut l = 0;
        while l < m.count.get() as usize {
            let launcher = &m.launchers[l];
            l += 1;
            if launcher.flag.get() != AHEAD || find(launcher.runtime.get()) != launcher.object.get() {
                continue;
            }
            if let Some(controller) = controller_of(launcher.object.get())
                && is_mindless(controller)
                && trigger_write(controller, 0)
            {
                STATE.counts.cleared.bump();
            }
        }
    }
    STATE.released.set(1);
}
