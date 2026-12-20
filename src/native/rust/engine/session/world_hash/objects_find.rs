//! The capture's object find: dead objects and the camera anchor's subtree read as absent (C:
//! world_view_anchor_read, world_view_local, world_hash_find_live).
use x4::data::{component, component_lifecycle, universe};
use x4::{Address, image};

use super::c_api::{find_call, reader};
use super::rows_skip::{FIND_NULL, FIND_OBJECT, FIND_OTHER, SKIP};
use super::state::STATE;
use super::types::VIEW_DEPTH;

/// Note this capture part's camera anchor (X4's universe +0x428), or none.
pub fn view_anchor_read() {
    let reader = reader();
    let mut anchor = Address::NULL;
    if !image::address(0).is_null()
        && let Some(universe) = reader.read::<usize>(image::address(universe::global::INSTANCE.rva))
        && universe != 0
        && let Some(found) =
            reader.read::<usize>(Address::new(universe).offset(universe::proposed::CAMERA_ANCHOR))
    {
        anchor = Address::new(found);
    }
    STATE.capture.view_anchor.set(anchor);
}

/// Whether `object` is the camera anchor, its child or its grandchild (each client's own view).
pub fn view_local(object: Address) -> bool {
    let anchor = STATE.capture.view_anchor.get();
    let mut at = object;
    let mut depth = 0;
    while !at.is_null() && depth < VIEW_DEPTH {
        if at == anchor {
            return true;
        }
        if depth + 1 < VIEW_DEPTH {
            match reader().read::<usize>(at.offset(component::PARENT.offset)) {
                Some(up) => at = Address::new(up),
                None => return false,
            }
        }
        depth += 1;
    }
    false
}

/// The raw find's object unless it is dead (lifecycle 2) or the camera anchor's; counts each, and notes why for
/// the spread cut (rows_skip: FIND_*; C: world_hash_find_live).
pub fn find_live(map: Address, id: u64, mode: u32) -> Address {
    let object = find_call(STATE.hooks.find_raw.get(), map, id, mode);
    SKIP.find.set(if object.is_null() { FIND_NULL } else { FIND_OTHER });
    if !object.is_null()
        && reader().read::<u8>(object.offset(component::LIFECYCLE))
            == Some(component_lifecycle::proposed::DEAD as u8)
    {
        STATE.census.dead_skipped.set(STATE.census.dead_skipped.get() + 1);
        return Address::NULL;
    }
    if !object.is_null() && !STATE.capture.view_anchor.get().is_null() && view_local(object) {
        STATE.capture.view_left.set(STATE.capture.view_left.get() + 1);
        return Address::NULL;
    }
    if !object.is_null() {
        SKIP.find.set(FIND_OBJECT);
    }
    object
}
