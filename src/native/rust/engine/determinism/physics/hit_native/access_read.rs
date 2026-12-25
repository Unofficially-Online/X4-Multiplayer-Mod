//! Guarded reads of the live registry, ship banks, bullet defaults and kinematics.
use x4::data::{bullet, bullet_defaults, component, linear_velocity_controller, movement_controller};
use x4::data::{navigation_controller, player_controller, positional, thread_state};
use x4::{Address, gate, image, registry, tls};

use super::c_api;
use super::types::{BEAM, DEPTH, PIERCE};

/// The hits this PC has seen for its own player that are not in a message yet.
pub fn waiting() -> u32 {
    c_api::QUEUED.get()
}

/// A test lookup supersedes even the zero-ID guard.
pub fn find(runtime: u64) -> Address {
    if let Some(find) = c_api::override_find() {
        return find(Address::NULL, runtime, registry::FIND_MODE_COMPONENT);
    }
    if runtime == 0 {
        return Address::NULL;
    }
    registry::find(runtime).map_or(Address::NULL, Address::of)
}

/// A guarded runtime ID, zero for absent or unreadable objects.
pub fn runtime(object: Address) -> u64 {
    if object.is_null() {
        return 0;
    }
    object.offset(component::RUNTIME_ID.offset).read().unwrap_or(0)
}

/// Prefer the renewed slot's runtime ID, then creation mappings, then the reverse pilot table.
pub fn runtime_of(portable: u64) -> u64 {
    let mut i = 0;
    while portable != 0 && i < c_api::slot_count() {
        if c_api::renewed(i) != 0 && c_api::saved(i) == portable {
            return c_api::slot_runtime(i);
        }
        i += 1;
    }
    let created = c_api::created_runtime(portable);
    if created != 0 { created } else { c_api::reverse(portable) }
}

/// Compare a vtable only after undoing any pilot-slot substitution.
pub fn vtable_is(object: Address, rva: u32) -> bool {
    !object.is_null()
        && object.read::<usize>().is_some_and(|v| c_api::canonical(v) == image::address(rva).value())
}

/// Walk toward the parent, stopping on an unreadable link or a self-loop.
fn parent(object: Address) -> Option<Address> {
    object.offset(component::PARENT.offset).read::<Address>().filter(|next| *next != object)
}

/// A resolved but absent slot ends the search immediately and owns no hit. A ship its player gave away is not theirs.
pub fn slot_of(mut object: Address) -> u32 {
    for _ in 0..DEPTH {
        if object.is_null() {
            break;
        }
        let mut i = 0;
        while i < c_api::slot_count() {
            if c_api::resolved(i) != 0
                && c_api::slot_object(i) == object
                && c_api::ship_given(i + 1, object) == 0
            {
                return if c_api::present(i + 1, gate::tick()) != 0 { i + 1 } else { 0 };
            }
            i += 1;
        }
        let Some(next) = parent(object) else {
            break;
        };
        object = next;
    }
    0
}

/// Saved ID only for a resolved ship already handed to its player, and not given to another since.
pub fn saved(slot: u32) -> u64 {
    if slot != 0
        && slot <= c_api::slot_count()
        && c_api::resolved(slot - 1) != 0
        && c_api::present(slot, gate::tick()) != 0
        && c_api::ship_given(slot, c_api::slot_object(slot - 1)) == 0
    {
        c_api::saved(slot - 1)
    } else {
        0
    }
}

/// Locate the selected pose and velocity after checking both the controller and bank index.
fn bank_address(ship: Address) -> Option<Address> {
    if ship.is_null() {
        return None;
    }
    let controller = ship.offset(positional::MOVEMENT_CONTROLLER).read::<Address>()?;
    if controller.is_null()
        || !(vtable_is(controller, navigation_controller::global::VTABLE.rva)
            || vtable_is(controller, player_controller::global::VTABLE.rva))
    {
        return None;
    }
    let slots = controller.offset(navigation_controller::STATE_SLOTS).read::<Address>()?;
    if slots.is_null() {
        return None;
    }
    let index = image::read_global::<u32>(&navigation_controller::proposed::global::BANK_READ)?;
    if index >= 2 {
        return None;
    }
    let stride = navigation_controller::proposed::PATHING_SLOT_SIZE;
    Some(slots.offset((index * stride) as usize))
}

/// Read the selected pose and velocity as one 96-byte bank.
pub fn bank(ship: Address) -> Option<[f32; 24]> {
    bank_address(ship)?.read()
}

/// Preserve even a partially filled bank in the owner cache on a short read.
pub fn cache_bank(ship: Address) -> bool {
    let Some(source) = bank_address(ship) else {
        return false;
    };
    let mut body = c_api::owner().body.get();
    let ok = x4::mem::read_into(source.as_c(), &mut body);
    c_api::owner().body.set(body);
    ok
}

/// Find the first containing component for which the complete bank is readable.
pub fn ship_of(mut object: Address) -> Option<Address> {
    for _ in 0..DEPTH {
        if object.is_null() {
            return None;
        }
        if bank(object).is_some() {
            return Some(object);
        }
        object = parent(object)?;
    }
    None
}

/// The defaults getter returns a nullable descriptor for the bullet's macro.
pub fn flags(object: Address) -> Option<(u32, u32)> {
    let kind = object.offset(component::MACRO).read::<usize>()?;
    let get = bullet::proposed::function::GET_DEFAULTS.as_c_fn::<extern "C" fn(usize) -> Address>();
    let defaults = get(kind);
    if defaults.is_null() {
        return None;
    }
    let beam = defaults.offset(bullet_defaults::proposed::IS_BEAM).read::<u8>()?;
    let limit = defaults.offset(bullet_defaults::proposed::HIT_LIMIT).read::<u32>()?;
    let flags = if beam != 0 { BEAM } else { 0 };
    Some((flags | if limit > 1 { PIERCE } else { 0 }, limit))
}

/// Sample the double clock, falling back to zero for missing TLS or a failed read.
pub fn now() -> f64 {
    if c_api::NOW_OVERRIDE.get() != 0.0 {
        return c_api::NOW_OVERRIDE.get();
    }
    let block = tls::x4_block();
    if block.is_null() {
        return 0.0;
    }
    block.offset(thread_state::GAME_TIME).read().unwrap_or(0.0)
}

/// Extrapolate each axis with a single narrowing of elapsed time and separate float multiply and add.
pub fn motion(object: Address, time: f64) -> Option<([f32; 3], [f32; 3])> {
    let controller = object.offset(positional::MOVEMENT_CONTROLLER).read::<Address>()?;
    if !vtable_is(controller, linear_velocity_controller::global::VTABLE.rva) {
        return None;
    }
    let start = controller.offset(movement_controller::POSE).read::<[f32; 3]>()?;
    let t0 = controller.offset(linear_velocity_controller::START_TIME).read::<f64>()?;
    let velocity = controller.offset(linear_velocity_controller::VELOCITY).read::<[f32; 3]>()?;
    let dt = (time - t0) as f32;
    let mut position = [0.0; 3];
    for i in 0..3 {
        position[i] = dt * velocity[i] + start[i];
        if !position[i].is_finite() || !velocity[i].is_finite() {
            return None;
        }
    }
    Some((position, velocity))
}
