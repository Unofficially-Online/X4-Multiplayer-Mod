//! X4's player aim rules restated, the assist's side: the option (mode, mouse steering), the range gate of a
//! targeted gun, the slot's target and its class flag; pilot_aim_present asks them too, with the quiet flag set.
use x4::data::{class_id, component, game_parameters, input_config, macro_ship_data, options, weapon};
use x4::{Address, image};

use super::c_api;
use super::state::{STATE, count_loud};
use super::types::SLOTS;

/// The player's side of X4's aim assist decision (0x7e86fc..0x7e8728): mode 3 takes the other word; 1 always,
/// 2 without mouse steering.
pub fn assist_rule(mode: u32, other: u32, steering: bool) -> bool {
    let mode = if mode == 3 { other } else { mode };
    mode == 1 || (mode == 2 && !steering)
}

/// Whether this client's player wants the aim assist now (paim_assist_wanted; a test's override first).
pub fn assist_wanted(steering: bool) -> bool {
    let wanted = STATE.assist_override.get();
    if wanted != 0 {
        return wanted > 0;
    }
    let base = c_api::pnat_base();
    let Some(mode) = image::address_in(base, options::global::OPTION_AIM_ASSIST_MODE.rva).read::<u32>()
    else {
        return false;
    };
    let Some(other) = image::address_in(base, options::global::OPTION_AIM_ASSIST.rva).read::<u32>() else {
        return false;
    };
    assist_rule(mode, other, steering)
}

/// X4's range gate for a targeted gun (Weapon::Move 0x813f45..0x8140dd), asked the same way (paim_in_range).
pub fn in_range(target: Address, gun: Address) -> bool {
    let wanted = STATE.range_override.get();
    if wanted != 0 {
        return wanted > 0;
    }
    if gun.is_null() || !c_api::distance_set() {
        return false;
    }
    let Some(vtable) = gun.read::<Address>().filter(|v| !v.is_null()) else {
        return false;
    };
    let Some(range) = vtable.offset(weapon::slot::RANGE.offset()).read::<Address>().filter(|r| !r.is_null())
    else {
        return false;
    };
    let Some(scale) = image::address_in(c_api::pnat_base(), game_parameters::global::INSTANCE.rva)
        .read::<Address>()
        .filter(|s| !s.is_null())
    else {
        return false;
    };
    let Some(factor) = scale.offset(input_config::proposed::WEAPON_RANGE_FACTOR).read::<f32>() else {
        return false;
    };
    let Some(now) = c_api::fire_now() else {
        return false;
    };
    let distance2 = c_api::distance(target, gun, now, 1);
    let reach = c_api::call_range(range, gun) * factor;
    if STATE.quiet.get() == 0 {
        STATE.last_distance2.set(distance2);
        STATE.last_reach.set(reach);
    }
    distance2.is_finite() && reach.is_finite() && distance2 < reach * reach
}

/// The slot's target: its player's soft target, a live object, not the slot's own ship (paim_slot_target).
pub fn slot_target(slot: u32) -> Address {
    if slot < 1 || slot as usize > SLOTS {
        return Address::NULL;
    }
    let target = if c_api::target_override_set() {
        c_api::target_override(slot)
    } else {
        let id = c_api::fire_slot_target(slot);
        if id != 0 { c_api::fire_find(id) } else { Address::NULL }
    };
    if !target.is_null() && target != c_api::slot_object(slot - 1) { target } else { Address::NULL }
}

/// `target` is a person (X4's class Entity: crew, passengers, players).
fn is_person(target: Address) -> bool {
    target
        .read::<Address>()
        .filter(|vtable| !vtable.is_null())
        .and_then(|vtable| vtable.offset(component::slot::IS_CLASS.offset()).read::<Address>())
        .filter(|test| !test.is_null())
        .is_some_and(|test| c_api::call_is_class(test, target, class_id::proposed::ENTITY))
}

/// The target of the slot's guns: the slot's, but never a person. X4 aims at the middle of a person's model as
/// this client has loaded and animated it, or at a zero where it has not: another point on every client.
pub fn gun_target(slot: u32) -> Address {
    let target = slot_target(slot);
    if !target.is_null() && is_person(target) { Address::NULL } else { target }
}

/// X4's aim assist flag of the target's class (0x7e8734..0x7e8744: the macro's ship data + aim_assist).
fn class_ok(target: Address) -> bool {
    if !c_api::class_of_set() {
        return false;
    }
    let Some(r#macro) = target.offset(component::MACRO).read::<Address>().filter(|m| !m.is_null()) else {
        return false;
    };
    let data = c_api::class_of(r#macro);
    if data.is_null() {
        return false;
    }
    data.offset(macro_ship_data::proposed::AIM_ASSIST).read::<u8>().is_some_and(|flag| flag != 0)
}

/// The slot's target for the aim assist of one of its guns: armed, X4's class flag, and in the gun's range where
/// X4 asks for that (ranged: Weapon::Move's gate without manual aim); NULL otherwise (paim_assist_target).
pub fn assist_target(slot: u32, gun: Address, ranged: bool) -> Address {
    if STATE.assist_on.get() == 0 {
        return Address::NULL;
    }
    let target = slot_target(slot);
    if target.is_null() {
        return Address::NULL;
    }
    if is_person(target) {
        count_loud(&STATE.counts.persons);
        return Address::NULL;
    }
    if !class_ok(target) {
        count_loud(&STATE.counts.class_refused);
        return Address::NULL;
    }
    if ranged && !in_range(target, gun) {
        count_loud(&STATE.counts.out_of_range);
        return Address::NULL;
    }
    target
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thing with the parent at its place in X4's objects.
    #[repr(align(16))]
    struct Thing([usize; 16]);

    impl Thing {
        /// Under `parent` (0: none).
        fn under(parent: usize) -> Self {
            let mut words = [0; 16];
            words[component::PARENT.offset / size_of::<usize>()] = parent;
            Self(words)
        }

        /// Its address.
        fn at(&self) -> Address {
            Address::new(core::ptr::from_ref(self) as usize)
        }
    }

    /// X4's class test of a person.
    extern "C" fn of_a_person(_: *mut core::ffi::c_void, class: core::ffi::c_int) -> u8 {
        u8::from(class as u32 == class_id::proposed::ENTITY || class as u32 == class_id::proposed::COMPONENT)
    }

    /// X4's class test of anything else.
    extern "C" fn of_a_thing(_: *mut core::ffi::c_void, class: core::ffi::c_int) -> u8 {
        u8::from(class as u32 == class_id::proposed::COMPONENT)
    }

    #[test]
    fn only_a_person_is_a_person() {
        const ENTRY: usize = component::slot::IS_CLASS.0 as usize;
        for (test, person) in [(of_a_person as c_api::ClassFn, true), (of_a_thing as c_api::ClassFn, false)] {
            let mut vtable = [0usize; ENTRY + 1];
            vtable[ENTRY] = test as *const () as usize;
            let mut thing = Thing::under(0);
            thing.0[0] = vtable.as_ptr() as usize;
            assert_eq!(is_person(thing.at()), person);
            vtable[ENTRY] = 0;
            thing.0[0] = vtable.as_ptr() as usize;
            assert!(!is_person(thing.at()));
        }
        assert!(!is_person(Thing::under(0).at()));
    }
}
