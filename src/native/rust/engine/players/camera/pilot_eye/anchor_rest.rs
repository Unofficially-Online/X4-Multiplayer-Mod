//! The HUD's anchor scene: it answers the inverse of the head movement. With a pose held at a seat or at slot k's
//! own walk, the scene's published pose in both banks is the identity, as at rest (the w lanes kept); the
//! engine's pointers go back at the exit. The D pose keeps X4's scene. Counted eye_anchor=.
use x4::data::{component, ui_anchor_controller as ui_anchor};
use x4::{Address, Ordering, image};

use super::c_api;
use super::holder_rest;
use super::pose_compose::identity;
use super::state::{PaddedBlock, SAFE_ANCHOR_BLOCKS, STATE, ZERO_PADDED};
use super::types::{CAMERA_ANCHOR, MOVEMENT, Pose, VIEW_BLOCK};
use crate::players::camera::pilot_walk_camera;

/// Target address of the resting anchor block for `bank` (padded outside `STATE` when `pres_hooks` is active).
fn anchor_target(bank: u32) -> Address {
    if crate::perf::pres_hooks::active_for_client2() {
        Address::new(SAFE_ANCHOR_BLOCKS[bank as usize].as_ptr() as usize)
    } else {
        c_api::anchor_block_address(bank)
    }
}

/// Write `block` into the active resting anchor storage for `bank`.
fn store_anchor_block(bank: u32, block: Pose) {
    if crate::perf::pres_hooks::active_for_client2() {
        let mut padded = ZERO_PADDED;
        padded.0[..16].copy_from_slice(&block);
        SAFE_ANCHOR_BLOCKS[bank as usize].set(PaddedBlock(padded.0));
    } else {
        STATE.anchor_block.set_at(bank as usize, block);
    }
}

/// The camera's anchor scene when it is the canonical player's and wears X4's UI anchor controller (the checks of
/// peye_anchor_enter, in C's order).
pub(super) fn scene_of(p1: Address, camera: Address) -> Option<Address> {
    let scene = camera.offset(CAMERA_ANCHOR).read::<Address>().filter(|scene| !scene.is_null())?;
    let parent = scene.offset(component::PARENT.offset).read::<Address>()?;
    if parent != p1 {
        return None;
    }
    let ctl = scene.offset(MOVEMENT).read::<Address>().filter(|ctl| !ctl.is_null())?;
    let vt = ctl.read::<Address>()?;
    (vt == image::address_in(c_api::pnat_base(), ui_anchor::global::VTABLE.rva)).then_some(scene)
}

/// Where the scene rests: on the eye, and on foot with this slot's own shakes, which stand on the camera there: X4 moves
/// the HUD of a player on foot with his picture.
pub(super) fn rest_of(camera: Address) -> Pose {
    let is_on_foot = !STATE.walk_fpc.get().is_null();
    is_on_foot.then(|| pilot_walk_camera::own_movement(camera)).flatten().unwrap_or_else(identity)
}

/// Publish the resting block into a single view `bank` of `scene`.
fn publish_bank(scene: Address, bank: u32, rest: &Pose) {
    let at = scene.offset(component::VIEW_CACHE + bank as usize * component::VIEW_CACHE_STRIDE + VIEW_BLOCK);
    let published = at.load_plain::<Address>();
    let Some(pose) = (!published.is_null()).then(|| published.read::<Pose>()).flatten() else {
        return; // none: the identity already
    };
    let mut block = *rest;
    for i in 0..4 {
        block[4 * i + 3] = pose[4 * i + 3];
    }
    store_anchor_block(bank, block);
    let mut where_at = STATE.anchor_at.get();
    let mut saved = STATE.anchor_saved.get();
    where_at[bank as usize] = at;
    saved[bank as usize] = published;
    STATE.anchor_at.set(where_at);
    STATE.anchor_saved.set(saved);
    at.store_plain(anchor_target(bank));
    STATE.anchor_published.set(STATE.anchor_published.get() | 1 << bank);
}

/// In pres_enter, after the eye: both banks' published poses of the anchor scene become the identity with X4's
/// w lanes (peye_anchor_enter). Under active Client-2 `pres_hooks`, publish only the read-only `STATE.bank`.
pub fn enter(p1: Address, camera: Address) {
    STATE.anchor_published.set(0);
    let held = STATE.seat_mode.is_set() || !STATE.walk_fpc.get().is_null(); // at a seat or at slot k's own walk
    if !STATE.published.is_set() || !held || camera.is_null() {
        return;
    }
    let Some(scene) = scene_of(p1, camera) else {
        return;
    };
    let rest = rest_of(camera);
    if crate::perf::pres_hooks::active_for_client2() {
        let bank = STATE.bank.get();
        if bank <= 1 {
            holder_rest::enter(scene, camera, 1 << bank);
            publish_bank(scene, bank, &rest);
        }
    } else {
        holder_rest::enter(scene, camera, 0b11);
        for bank in 0..2u32 {
            publish_bank(scene, bank, &rest);
        }
    }
    if STATE.anchor_published.get() != 0 {
        STATE.anchor_scopes.fetch_add(1, Ordering::SeqCst);
    }
}

/// The anchor scene's entries back where they still hold our blocks; one the engine replaced stays (counted
/// lost) (peye_anchor_leave).
pub fn leave() {
    holder_rest::leave();
    for bank in 0..2u32 {
        if STATE.anchor_published.get() >> bank & 1 != 0 {
            let at = STATE.anchor_at.get()[bank as usize];
            let current = at.load_plain::<Address>();
            if current == c_api::anchor_block_address(bank)
                || current == Address::new(SAFE_ANCHOR_BLOCKS[bank as usize].as_ptr() as usize)
            {
                at.store_plain(STATE.anchor_saved.get()[bank as usize]);
            } else {
                STATE.lost.fetch_add(1, Ordering::SeqCst);
            }
        }
    }
    STATE.anchor_published.set(0);
}
