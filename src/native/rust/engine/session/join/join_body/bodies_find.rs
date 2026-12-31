//! An object's Jolt body along X4's chain (record, scene, system, body manager, body), as determinism/physics/body
//! walks it; every read through the join's reader, in C's order (C's join_body_locate).
use x4::Address;
use x4::data::{
    destructible, jolt_body, jolt_body_id, jolt_body_lock_interface, jolt_body_manager, physics_body,
    physics_body_record, physics_scene, physics_system,
};

use super::c_api::reader;
use super::types::BODIES_PER_OBJECT;

/// A located body: its physics record, the Jolt body, its motion properties (NULL: a static body).
#[derive(Clone, Copy)]
pub struct Body {
    /// The object's physics record (its owner is the object; the body's user data points at it).
    pub record: Address,
    /// The Jolt body.
    pub body: Address,
    /// The body's motion properties; NULL for a static body.
    pub motion: Address,
}

/// Body `which` (0, 1 or 2) of `object`; None without the record, or when any link is missing or does not agree.
pub fn find_body(object: Address, which: u32) -> Option<Body> {
    if which >= BODIES_PER_OBJECT {
        return None;
    }
    let read = reader();
    let record = read.read::<Address>(object.offset(destructible::PHYSICS_RECORDS + which as usize * 8))?;
    if record.is_null()
        || read.read::<Address>(record.offset(physics_body_record::proposed::OWNER.offset))? != object
    {
        return None;
    }
    let wrapper = non_null(read.read::<Address>(record.offset(physics_body_record::proposed::BODY))?)?;
    let id = read.read::<u32>(wrapper.offset(physics_body::proposed::ID))?;
    if id == jolt_body_id::proposed::INVALID {
        return None;
    }
    let scene = non_null(read.read::<Address>(record.offset(physics_body_record::proposed::SCENE))?)?;
    let body = place_of(scene, id)?;
    if read.read::<u32>(body.offset(jolt_body::proposed::ID))? != id
        || read.read::<Address>(body.offset(jolt_body::proposed::USER_DATA))? != record
    {
        return None;
    }
    let motion = read.read::<Address>(body.offset(jolt_body::proposed::MOTION_PROPERTIES))?;
    Some(Body { record, body, motion })
}

/// The body that stands at the place of the number `id` in `scene`: its own number, and the record it leads to. They need
/// not be those `id` was given to. None: the place is free, or there is none.
pub fn body_at(scene: Address, id: u32) -> Option<(u32, Address)> {
    let read = reader();
    let body = place_of(scene, id)?;
    let own = read.read::<u32>(body.offset(jolt_body::proposed::ID))?;
    Some((own, read.read::<Address>(body.offset(jolt_body::proposed::USER_DATA))?))
}

/// What stands at the place of the number `id` in the list of `scene`'s bodies; None: the place is free, or there is none.
fn place_of(scene: Address, id: u32) -> Option<Address> {
    let read = reader();
    let system = non_null(read.read::<Address>(scene.offset(physics_scene::proposed::SYSTEM))?)?;
    let lock_interface = non_null(
        read.read::<Address>(system.offset(physics_system::BODY_INTERFACE_NO_LOCK_LOCK_INTERFACE))?,
    )?;
    let manager =
        non_null(read.read::<Address>(lock_interface.offset(jolt_body_lock_interface::proposed::MANAGER))?)?;
    let count = read.read::<u64>(manager.offset(jolt_body_manager::BODIES_SIZE))?;
    let index = id & jolt_body_id::proposed::INDEX_MASK;
    if u64::from(index) >= count || count > u64::from(jolt_body_manager::proposed::MAX) {
        return None;
    }
    let bodies = non_null(read.read::<Address>(manager.offset(jolt_body_manager::proposed::BODIES))?)?;
    let body = non_null(read.read::<Address>(bodies.offset(index as usize * 8))?)?;
    (body.value() & jolt_body_manager::proposed::FREE_SLOT_BIT as usize == 0).then_some(body)
}

/// The address, or None for NULL (C's `|| !p` after a read).
fn non_null(address: Address) -> Option<Address> {
    (!address.is_null()).then_some(address)
}
