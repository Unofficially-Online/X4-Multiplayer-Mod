//! A positional object's references, vectors and motion: the navigation controller's banks (schema 1) or its
//! held-still snapshot (schema 2), the dock controllers' state, and the two pose getters the census knows (C:
//! world_hash_reference, world_hash_vectors, world_hash_motion).
use x4::data::{
    dock_movement_controller, movement_controller, navigation_controller, pathing_state,
    undock_movement_controller,
};
use x4::{Address, image};

use super::super::world_nav::{MOTION_BYTES, RAW_BYTES, Snapshot, TIMING_BYTES};
use super::buffers_write::{add, read};
use super::c_api::{canonical_vtable, dock_state, nav_capture, nav_encode, reader};
use super::classes_read::image_start;
use super::state::{STATE, stage};
use super::types::{Data, FLAG_MOTION_UNKNOWN, FLAG_REFERENCE_UNKNOWN, Item};

/// The portable key of a runtime reference; flags a nonzero one without a key (C: world_hash_reference).
pub fn reference(runtime: u64, flags: &mut u32) -> u64 {
    let saved = crate::determinism::creation::world_identity::portable_key(runtime);
    if runtime != 0 && saved == 0 {
        *flags |= FLAG_REFERENCE_UNKNOWN;
    }
    saved
}

/// Append the first 12 bytes of each of `vectors` 16-byte vectors at `source` (C: world_hash_vectors).
pub fn vectors(buffer: &mut Data, source: Address, vectors: u32) -> bool {
    let mut bytes = [0u8; 6 * 16];
    if vectors > 6 || !reader().read_into(source, &mut bytes[..vectors as usize * 16]) {
        return false;
    }
    for i in 0..vectors as usize {
        if !add(buffer, &bytes[i * 16..i * 16 + 12]) {
            return false;
        }
    }
    true
}

/// The motion domain (and the navigation timing fields) of `object` through its movement `controller`; false
/// fails the capture. `item` is the row when the capture reads one (its controller kind and raw navigation).
pub fn motion(
    object: Address,
    controller: Address,
    motion: &mut Data,
    timing: &mut Data,
    flags: &mut u32,
    mut item: Option<&mut Item>,
) -> bool {
    let reader = reader();
    stage(c"controller");
    if controller.is_null() {
        *flags |= FLAG_MOTION_UNKNOWN;
        return add(motion, &0u32.to_le_bytes());
    }
    let Some(raw_vtable) = reader.read::<usize>(controller) else {
        return false;
    };
    // A stock slot's PlayerController is a PlayerController.
    let vtable = canonical_vtable(raw_vtable);
    if vtable < image_start() || vtable >= image::address(x4::data::image::rva::END).value() {
        return false;
    }
    let kind = image::rva900_of(Address::new(vtable)) as u32;
    if !add(motion, &kind.to_le_bytes()) {
        return false;
    }
    if let Some(item) = item.as_deref_mut() {
        item.ctl = kind;
    }
    if kind == navigation_controller::global::VTABLE.rva {
        if STATE.census.schema.get() == 2 {
            return navigation_snapshot(object, controller, motion, timing, flags, item);
        }
        return navigation_banks(controller, motion, timing, flags);
    }
    if kind == dock_movement_controller::global::VTABLE.rva
        || kind == undock_movement_controller::global::VTABLE.rva
    {
        stage(c"dock_controller");
        let mut dock = [0u8; 512];
        if !dock_state(controller, object, &mut dock) {
            return false;
        }
        let length = dock.iter().position(|&b| b == 0).unwrap_or(dock.len());
        return add(motion, &dock[..length]);
    }
    let Some(getter) = reader.read::<usize>(
        Address::new(vtable).offset(movement_controller::proposed::slot::GET_TRANSFORM.offset()),
    ) else {
        return false;
    };
    if getter
        == image::address(movement_controller::proposed::pin::TRANSFORM_CONTROLLER_POSE_AT_10.rva).value()
    {
        return vectors(motion, controller.offset(movement_controller::proposed::STORED_POSE as usize), 4);
    }
    if getter
        == image::address(movement_controller::proposed::function::POSE_CONSTANT_STORED_TRANSFORM.rva).value()
    {
        return vectors(motion, controller.offset(movement_controller::POSE), 4);
    }
    // Unknown controller identity is still visible; its state is not claimed.
    *flags |= FLAG_MOTION_UNKNOWN;
    true
}

/// Schema 2: the controller's held-still snapshot, checked against the capture's bank phase, the object's
/// attention and type, then encoded into the timing and motion preimages.
fn navigation_snapshot(
    object: Address,
    controller: Address,
    motion: &mut Data,
    timing: &mut Data,
    flags: &mut u32,
    item: Option<&mut Item>,
) -> bool {
    stage(c"nav_identity_missing");
    let Some(item) = item else {
        return false;
    };
    let mut captured = Snapshot::ZERO;
    if !nav_capture(object, controller, item.runtime, &mut captured) {
        return false;
    }
    stage(c"nav_census_phase_changed");
    let before = STATE.capture.banks_before.get();
    if captured.links.read != before.read || captured.links.write != before.write {
        return false;
    }
    stage(c"nav_attention_changed");
    if timing.length != 4 || timing.data[..4] != captured.links.attention.to_le_bytes() {
        return false;
    }
    stage(c"nav_object_type_changed");
    if captured.links.object_vtable.value() != image::address(item.r#type).value() {
        return false;
    }
    let mut canonical = [0u8; TIMING_BYTES];
    let mut movement = [0u8; MOTION_BYTES];
    nav_encode(&captured, &mut canonical, &mut movement, &mut item.nav_raw, flags);
    item.nav_raw_length = RAW_BYTES as u8;
    add(timing, &canonical[4..]) && add(motion, &movement[4..])
}

/// Schema 1: both banks of the navigation controller, the read bank first, with their references as portable
/// keys, and the controller's refresh fields into timing.
fn navigation_banks(controller: Address, motion: &mut Data, timing: &mut Data, flags: &mut u32) -> bool {
    let reader = reader();
    stage(c"navigation");
    let Some(slots) = reader.read::<usize>(controller.offset(navigation_controller::STATE_SLOTS)) else {
        return false;
    };
    if slots == 0 {
        return false;
    }
    let Some(index) =
        reader.read::<u32>(image::address(navigation_controller::proposed::global::BANK_READ.rva))
    else {
        return false;
    };
    if index > 1
        || !read(timing, reader, controller.offset(navigation_controller::proposed::REFRESH_TIME), 12)
        || !read(timing, reader, controller.offset(navigation_controller::PARAMS_DUE), 9)
    {
        return false;
    }
    for i in 0..2u32 {
        let bank = if i != 0 { 1 - index } else { index };
        let state = Address::new(slots).offset(bank as usize * pathing_state::BANK_SIZE as usize);
        if !vectors(motion, state, 6) {
            return false;
        }
        let Some(mut refs) = reader.read::<[u64; 2]>(state.offset(pathing_state::REFERENCES)) else {
            return false;
        };
        for r in refs.iter_mut() {
            *r = reference(*r, flags);
        }
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&refs[0].to_le_bytes());
        bytes[8..].copy_from_slice(&refs[1].to_le_bytes());
        if !add(motion, &bytes)
            || !read(motion, reader, state.offset(pathing_state::FLIGHT_BEHAVIOUR), 4)
            || !read(motion, reader, state.offset(pathing_state::MASS_TRAFFIC), 1)
            || !read(timing, reader, state.offset(pathing_state::APPROACHING_WAYPOINT_TIME), 8)
            || !read(timing, reader, state.offset(pathing_state::ARRIVED), 2)
        {
            return false;
        }
    }
    true
}
