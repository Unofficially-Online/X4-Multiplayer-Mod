//! The lease: a gun's controller becomes X4's Mindless one with its trigger clear; a slot's guns are leased
//! together; a leased slot follows its active group's changes.
use x4::Address;
use x4::data::{defensible, mindless_shoot_controller, weapon};

use super::c_api;
use super::guns_read::{collect, look};
use super::object_find::{find, is_class};
use super::state::STATE;
use super::types::{FireSlot, GUNS, GunValue};

/// The gun's shoot controller; None when unreadable.
pub fn controller_of(gun: Address) -> Option<Address> {
    gun.offset(weapon::SHOOT_CONTROLLER).read::<Address>()
}

/// The gun is in a shot (its firing byte); None when unreadable.
pub fn firing(gun: Address) -> Option<u8> {
    gun.offset(weapon::IS_FIRING).read::<u8>()
}

/// The controller is X4's Mindless shoot controller.
pub fn is_mindless(controller: Address) -> bool {
    is_class(controller, mindless_shoot_controller::global::VTABLE.rva)
}

/// The controller's trigger byte set to `value` (C's WriteProcessMemory); false when the write failed.
pub fn trigger_write(controller: Address, value: u8) -> bool {
    controller.offset(mindless_shoot_controller::TRIGGER).write(value)
}

/// One gun's controller becomes our Mindless with its trigger clear; false: not X4's answer (pfire_take).
fn take(gun: &mut GunValue) -> bool {
    let object = gun.object;
    let Some(mut controller) = controller_of(object) else { return false };
    if !controller.is_null() && !is_mindless(controller) {
        c_api::stop_shooting(object);
        STATE.counts.replaced_at_lease.bump(); // deletes the foreign controller
        match controller_of(object) {
            Some(now) if now.is_null() => controller = now,
            _ => return false,
        }
    }
    if controller.is_null() {
        c_api::start_shooting(object);
        STATE.counts.installs.bump();
    }
    let Some(controller) = controller_of(object) else { return false };
    if !is_mindless(controller) || !trigger_write(controller, 0) {
        return false;
    }
    gun.controller = controller;
    true
}

/// Leases slot `index`'s (0-based) guns; a gun that is firing makes the lease wait (identical on every client);
/// a ship without guns counts as empty. False: X4 did not answer as expected (pfire_lease).
pub fn lease(index: usize, ship: Address) -> bool {
    let f = &STATE.slots[index];
    let mut found = collect(ship);
    if found.count == 0 {
        look(index as u32 + 1, ship);
        f.empty.set(f.empty.get().wrapping_add(1));
        return true;
    }
    let Some(group) = ship.offset(defensible::ACTIVE_WEAPON_GROUPS).read::<i32>() else { return false };
    f.group.set(group);
    for gun in &found.guns[..found.count] {
        let Some(shooting) = firing(gun.object) else { return false };
        if shooting != 0 {
            STATE.counts.lease_waits.bump();
            return true;
        }
    }
    for gun in &mut found.guns[..found.count] {
        if !take(gun) {
            return false;
        }
    }
    for (slot_gun, gun) in f.guns.iter().zip(found.guns) {
        slot_gun.store(gun);
    }
    f.count.set(found.count as u32);
    f.leased.set(1);
    true
}

/// A leased slot's guns as its active group holds them now: a gun that left is let go (or counted lost), a new one
/// is taken after the others (firing: a later tick). False: X4 did not answer as expected (pfire_follow).
pub fn follow(f: &FireSlot, ship: Address) -> bool {
    let mut found = collect(ship);
    let mut g = 0;
    while g < f.count.get() as usize {
        let gun = &f.guns[g];
        if let Some(now) = found.guns[..found.count].iter().find(|x| x.runtime == gun.runtime.get()) {
            gun.groups.set(now.groups);
            g += 1;
            continue;
        }
        if find(gun.runtime.get()) != gun.object.get() {
            STATE.counts.guns_lost.bump();
        } else {
            let Some(controller) = controller_of(gun.object.get()) else { return false };
            if gun.flag.get() != 0
                && gun.foreign.get() == 0
                && controller == gun.controller.get()
                && is_mindless(controller)
                && !trigger_write(controller, 0)
            {
                return false;
            }
            STATE.counts.follow_left.bump();
        }
        f.remove_gun(g);
    }
    for i in 0..found.count {
        if f.count.get() as usize >= GUNS {
            break;
        }
        let runtime = found.guns[i].runtime;
        if f.guns[..f.count.get() as usize].iter().any(|g| g.runtime.get() == runtime) {
            continue;
        }
        let Some(shooting) = firing(found.guns[i].object) else { return false };
        if shooting != 0 {
            STATE.counts.lease_waits.bump();
            continue;
        }
        if !take(&mut found.guns[i]) {
            return false;
        }
        let at = f.count.get() as usize;
        f.guns[at].store(found.guns[i]);
        f.count.set(f.count.get() + 1);
        STATE.counts.follow_taken.bump();
    }
    true
}
