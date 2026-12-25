//! Which guns a slot ship has: the weapons of its active group, in group order, and why a ship had none.
use x4::data::{defensible, ship, weapon};
use x4::{Address, image};

use super::c_api::PILOT_SLOTS;
use super::object_find::{find, is_class, under};
use super::state::STATE;
use super::trigger_compute::both;
use super::types::{GROUP_ID_BYTES, GUNS, GunValue, PRIMARY, SECONDARY};

/// Bytes of one weapon group (a vector of runtime IDs).
const GROUP_BYTES: usize = ship::proposed::WEAPON_GROUP_SIZE as usize;

/// The weapons a group read found (the first `count` are set; the rest stay zero).
pub struct Found {
    /// The weapons, in group order.
    pub guns: [GunValue; GUNS],
    /// How many.
    pub count: usize,
}

/// A vector's begin and end pointers, read as one 16-byte read; None when unreadable.
fn read_vector(at: Address) -> Option<[usize; 2]> {
    let mut pair = [0usize; 2];
    at.read_slice(&mut pair).then_some(pair)
}

/// The weapons of the ship's active group of a kind (groups at `groups_at`, the active index at `active_at`)
/// whose vtable is `vtable` and that are under the ship; an ID listed twice counts once (pfire_collect_in).
pub fn collect_in(ship: Address, groups_at: usize, active_at: usize, vtable: u32) -> Found {
    let mut found = Found { guns: [GunValue::ZERO; GUNS], count: 0 };
    let Some(groups) = read_vector(ship.offset(groups_at)) else { return found };
    let Some(active) = ship.offset(active_at).read::<u32>() else { return found };
    if groups[0] == 0 || groups[1] < groups[0] || (groups[1] - groups[0]) % GROUP_BYTES != 0 {
        return found;
    }
    if active as usize >= (groups[1] - groups[0]) / GROUP_BYTES {
        return found;
    }
    let Some(ids) = read_vector(Address::new(groups[0]).offset(active as usize * GROUP_BYTES)) else {
        return found;
    };
    if ids[0] == 0 || ids[1] < ids[0] || (ids[1] - ids[0]) % GROUP_ID_BYTES != 0 {
        return found;
    }
    let mut at = ids[0];
    while at < ids[1] && found.count < GUNS {
        let entry = at;
        at += GROUP_ID_BYTES;
        let Some(runtime) = Address::new(entry).read::<u64>() else { continue };
        let gun = find(runtime);
        if gun.is_null() || !is_class(gun, vtable) || !under(gun, ship) {
            continue;
        }
        // X4's SetWeaponGroup lists a weapon again when it is asked twice.
        if found.guns[..found.count].iter().any(|g| g.runtime == runtime) {
            continue;
        }
        found.guns[found.count] = GunValue { object: gun, runtime, ..GunValue::ZERO };
        found.count += 1;
    }
    found
}

/// The weapons of that class in the ship's active primary group, in group order, then those only in the active
/// secondary one; `groups` says which. Without both triggers: the primary group's (pfire_collect_both).
pub fn collect_both(ship: Address, vtable: u32) -> Found {
    let mut found =
        collect_in(ship, ship::proposed::PRIMARY_WEAPON_GROUPS, defensible::ACTIVE_WEAPON_GROUPS, vtable);
    for gun in &mut found.guns[..found.count] {
        gun.groups = PRIMARY;
    }
    if !both() {
        return found;
    }
    let second = collect_in(
        ship,
        ship::proposed::SECONDARY_WEAPON_GROUPS,
        ship::proposed::SECONDARY_ACTIVE_GROUP,
        vtable,
    );
    for gun in &second.guns[..second.count] {
        if let Some(at) = found.guns[..found.count].iter().position(|g| g.runtime == gun.runtime) {
            found.guns[at].groups |= SECONDARY;
        } else if found.count < GUNS {
            found.guns[found.count] = GunValue { groups: SECONDARY, ..*gun };
            found.count += 1;
        }
    }
    found
}

/// The guns the slot's triggers fire (pfire_collect).
pub fn collect(ship: Address) -> Found {
    collect_both(ship, weapon::global::VTABLE.rva)
}

/// Records why slot `slot` (1-based) had no gun: groups, active group, its IDs, the first ID's object's vtable,
/// found, under the ship (pfire_look; a slot out of range is ignored).
pub fn look(slot: u32, ship: Address) {
    if slot < 1 || slot as usize > PILOT_SLOTS {
        return;
    }
    let why = &STATE.why[slot as usize - 1];
    why.clear();
    if ship.is_null() {
        return;
    }
    let Some(groups) = read_vector(ship.offset(ship::proposed::PRIMARY_WEAPON_GROUPS)) else { return };
    let Some(active) = ship.offset(defensible::ACTIVE_WEAPON_GROUPS).read::<u32>() else { return };
    if groups[0] == 0 || groups[1] < groups[0] {
        return;
    }
    // C's (uint32_t) of the count: a cut to 32 bits.
    why.groups.set(((groups[1] - groups[0]) / GROUP_BYTES) as u32);
    why.active.set(active);
    if active >= why.groups.get() {
        return;
    }
    let Some(ids) = read_vector(Address::new(groups[0]).offset(active as usize * GROUP_BYTES)) else {
        return;
    };
    if ids[0] == 0 || ids[1] < ids[0] {
        return;
    }
    why.ids.set(((ids[1] - ids[0]) / GROUP_ID_BYTES) as u32);
    if why.ids.get() == 0 {
        return;
    }
    let Some(runtime) = Address::new(ids[0]).read::<u64>() else { return };
    let gun = find(runtime);
    if gun.is_null() {
        return;
    }
    why.found.set(1);
    why.under.set(u8::from(under(gun, ship)));
    if let Some(vtable) = gun.read::<Address>()
        && !vtable.is_null()
    {
        why.vtable.set(image::rva900_of(vtable) as u32);
    }
}
