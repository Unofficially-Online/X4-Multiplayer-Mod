//! Another slot's scene on this client: each camera its shots made gets an entry above the shot's own in the
//! camera's activity tree that turns it off, with the simulation's RNG word held around X4's calls.
use core::sync::atomic::Ordering::SeqCst;

use x4::data::shot_tree_node;
use x4::data::{
    activity_entry, camera, cutscene, cutscene_shot, environment_camera, overlay_camera, shot_camera,
};
use x4::facts::Global;
use x4::{Address, image};

use super::c_api;
use super::state::STATE;
use super::types::{CAMERAS, HIDE_PRIORITY, Scene, TREE_STACK, TREE_STEPS};

/// A camera at this address was hidden for this scene before. Not that it is hidden now: X4 makes a shot's cameras
/// anew and may give them the address of an earlier shot's (C: mfs_has_camera).
fn has_camera(scene: &Scene, wanted: Address) -> bool {
    (0..scene.cameras.get() as usize).any(|i| scene.camera.at(i) == wanted)
}

/// One camera of the scene draws nothing here: an entry above the shot's own in its activity tree; `vtable` is
/// the class the camera must be (C: mfs_hide_camera).
fn hide_camera(scene: &Scene, wanted: Address, vtable: &Global) {
    if wanted.is_null() {
        return;
    }
    if wanted.read::<Address>() != Some(image::address_in(STATE.base.get(), vtable.rva)) {
        return;
    }
    let Some(active) = wanted.offset(camera::ACTIVE).read::<u8>() else {
        return;
    };
    let known = has_camera(scene, wanted);
    let full = scene.cameras.get() as usize >= CAMERAS;
    if active == 0 && (known || full) {
        return; // off, and no picture asks it again
    }
    let (rng, word) = c_api::rng_hold();
    let entry = c_api::insert(wanted.offset(camera::ACTIVITY_TREE));
    if !entry.is_null() {
        entry.offset(activity_entry::proposed::PRIORITY).store_plain::<u32>(HIDE_PRIORITY);
        entry.offset(activity_entry::proposed::ON).store_plain::<u8>(0);
        c_api::recompute(wanted);
    }
    if !rng.is_null() && rng.load_plain::<u64>() != word {
        STATE.rng_moved.fetch_add(1, SeqCst);
        rng.store_plain::<u64>(word);
    }
    if entry.is_null() {
        return;
    }
    STATE.cameras.fetch_add(1, SeqCst);
    if known {
        STATE.camera_again.fetch_add(1, SeqCst);
    } else if full {
        STATE.camera_full.fetch_add(1, SeqCst);
    } else {
        let n = scene.cameras.get();
        scene.camera.set_at(n as usize, wanted);
        scene.cameras.set(n + 1);
    }
}

/// Every camera the scene's shots made so far: the shots' tree in any order; a shot is the scene's own by its
/// playback (C: mfs_hide_cameras).
pub fn hide_cameras(scene: &Scene) {
    let owner_scene = scene.cutscene.get();
    let Some(root) = owner_scene.offset(cutscene::SHOTS_ROOT).read::<Address>() else {
        return;
    };
    if root.is_null() {
        return;
    }
    let mut stack = [Address::NULL; TREE_STACK];
    let mut depth = 0;
    let mut visited = 0;
    stack[depth] = root;
    depth += 1;
    while depth != 0 && visited < TREE_STEPS {
        depth -= 1;
        let node = stack[depth];
        visited += 1;
        let Some((left, right, shot)) = node_read(node) else {
            continue;
        };
        if shot_is_scenes(shot, owner_scene) {
            if let Some(overlay) = shot.offset(shot_camera::OVERLAY_CAMERA).read::<Address>() {
                hide_camera(scene, overlay, &overlay_camera::global::VTABLE);
            }
            if let Some(environment) = shot.offset(shot_camera::ENVIRONMENT_CAMERA).read::<Address>() {
                hide_camera(scene, environment, &environment_camera::global::VTABLE);
            }
        }
        if !left.is_null() && depth < TREE_STACK {
            stack[depth] = left;
            depth += 1;
        }
        if !right.is_null() && depth < TREE_STACK {
            stack[depth] = right;
            depth += 1;
        }
    }
}

/// A shots-tree node's left and right child and its shot, read in that order; None at the first failed read.
fn node_read(node: Address) -> Option<(Address, Address, Address)> {
    let left = node.offset(shot_tree_node::proposed::LEFT).read::<Address>()?;
    let right = node.offset(shot_tree_node::proposed::RIGHT).read::<Address>()?;
    let shot = node.offset(shot_tree_node::proposed::SHOT).read::<Address>()?;
    Some((left, right, shot))
}

/// The shot belongs to this cutscene: its playback names it.
fn shot_is_scenes(shot: Address, owner_scene: Address) -> bool {
    if shot.is_null() {
        return false;
    }
    let Some(playback) = shot.offset(shot_camera::PLAYBACK).read::<Address>() else {
        return false;
    };
    !playback.is_null()
        && playback.offset(cutscene_shot::proposed::CUTSCENE).read::<Address>() == Some(owner_scene)
}
