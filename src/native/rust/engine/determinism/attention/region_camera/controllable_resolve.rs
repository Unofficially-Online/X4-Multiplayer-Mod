//! The controllable of a stand-in camera (C's rc_controllable_of, rc_controllable and its stubs 4 and 5): as X4's
//! 0x9f9da0 finds it from the camera's anchor, from the view point up: its ship ancestor, then every container
//! parent that is also a ship replaces it, until one is not. All reads guarded (the view point may be gone).
use x4::Address;
use x4::c::Opaque;
use x4::data::{camera, class_id, component};

use super::ancestors_find::ancestor;
use super::c_api::{call_native_out, stub_count};
use super::highway::highway_frames_apply::{follow, others};
use super::slots_locate::manager_camera;
use super::standin_answers_get::{is_class, two_sectors};
use super::world_watch::standin;
use crate::perf::sector_owner::rides;

/// The controllable call that also sets the further stand-ins' highways first (stub 4).
const CONTROLLABLE_HIGHWAY_CALL: u32 = 4;

/// The parent of `object` (guarded); None when unreadable.
fn parent_of(object: Address) -> Option<Address> {
    object.offset(component::PARENT.offset).read::<usize>().map(Address::new)
}

/// The controllable of a stand-in camera (NULL when it has no view point or no ship).
pub fn controllable_of(standin_camera: Address) -> Address {
    let view_point = Address::new(standin_camera.offset(camera::ANCHOR).read::<usize>().unwrap_or(0));
    let mut at =
        if view_point.is_null() { Address::NULL } else { ancestor(view_point, class_id::proposed::SHIP) };
    let mut found = at;
    while !at.is_null() {
        let Some(mut parent) = parent_of(at) else {
            break;
        };
        at = Address::NULL;
        while !parent.is_null() {
            if is_class(parent, class_id::proposed::CONTAINER) {
                if is_class(parent, class_id::proposed::SHIP) {
                    found = parent;
                    at = parent;
                }
                break;
            }
            match parent_of(parent) {
                Some(next) => parent = next,
                None => break,
            }
        }
    }
    found
}

/// The controllable call `call` (4 or 5): the stand-in's controllable (on 4 with two Sectors the further
/// stand-ins' highways first); X4's without a stand-in. While the PCs share the sectors out by the rule `near` the frames
/// are laid by perf/sector_owner/rides, and X4's block, on 4, gets nobody.
pub fn controllable(call: u32, unused: Opaque, out: Address) -> Address {
    stub_count(call);
    let standin_camera = standin(manager_camera());
    if !standin_camera.is_null() && call == CONTROLLABLE_HIGHWAY_CALL && rides::lay(follow) {
        out.store_plain(0usize);
        return out;
    }
    if !standin_camera.is_null() && call == CONTROLLABLE_HIGHWAY_CALL && two_sectors() {
        others(standin_camera);
    }
    if standin_camera.is_null() {
        return call_native_out(call, unused, out);
    }
    out.store_plain(controllable_of(standin_camera).value());
    out
}
