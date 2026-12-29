//! The scenes made at the first frame: B from the image, C, D (E..) new, as X4 makes its own (C's vsc_create).
use x4::Address;
use x4::data::physics_scene;
use x4::image;

use super::c_api::{self, EXTRA_SCENES};
use super::state::STATE;
use super::table_latch;
use super::types::*;

/// How many new scenes at the first frame (B is there): two for every slot but the first, for all of them can
/// leave their sectors in one step and a scene that was left rests (C's vsc_extra_count). Tests only:
/// X4LS_SCENE_START=0 to 9 is that number, and the table grows as ever.
pub fn extra_count() -> u32 {
    if let (true, Some(start)) = (STATE.spare_on.is_set(), start_read()) {
        return start;
    }
    let slots = c_api::pilot_slot_count();
    let wanted = match (STATE.spare_on.is_set(), slots) {
        (true, 3..) => 2 * (slots - 1) - 1,
        (false, 5..) => slots - 2,
        _ => 2,
    };
    wanted.min(EXTRA_SCENES as u32)
}

/// One more scene, when every one is held or rests; none when the table is full or X4 makes none. A sector
/// without a scene has no floor and no hull, for good: what is in it asks once, as its level rises (C's vsc_grow).
pub fn scene_grow() -> Option<&'static Entry> {
    let k = (1..ENTRIES).find(|&k| STATE.entries[k].scene.get().is_null())?;
    if !STATE.spare_on.is_set() || !STATE.created.is_set() {
        return None;
    }
    let scene = scene_new();
    c_api::extra_scene_set(k as u32 - 1, scene);
    if scene.is_null() {
        return None;
    }
    STATE.entries[k].scene.set(scene);
    STATE.grown.bump();
    Some(&STATE.entries[k])
}

/// The place of one more scene, the table's length when there is none (C's vsc_grow, for the late join).
pub fn grown_place() -> u32 {
    let Some(made) = scene_grow() else {
        return ENTRIES as u32;
    };
    STATE.entries.iter().position(|entry| core::ptr::eq(entry, made)).unwrap_or(ENTRIES) as u32
}

/// One new scene: X4's allocation and constructor, named "Cutscene" like B (C's vsc_new_scene).
fn scene_new() -> Address {
    let place = c_api::allocate(SCENE_BYTES);
    if place.is_null() {
        return Address::NULL;
    }
    let name = SceneName::CUTSCENE;
    c_api::scene_create(place, &name, 0, BODY_CAPACITY, BODY_CAPACITY, BODY_CAPACITY)
}

/// B read from the image, the new scenes made, the table and A's pin cleared; false when B is not there yet or a
/// scene could not be made (C's vsc_create).
pub fn scenes_arm() -> bool {
    let b = match image::read_global::<Address>(&physics_scene::global::CUTSCENE) {
        Some(b) if !b.is_null() => b,
        _ => return false,
    };
    STATE.spare_on.set(switch_read(c"X4LS_SCENE_SPARE"));
    let mut made = [Address::NULL; EXTRA_SCENES];
    let count = extra_count() as usize;
    for scene in made.iter_mut().take(count) {
        *scene = scene_new();
        if scene.is_null() {
            return false;
        }
    }
    for entry in &STATE.entries {
        entry.clear();
    }
    STATE.entries[0].scene.set(b);
    table_latch::views_forget();
    STATE.a.clear();
    if let Some(a) = image::read_global::<Address>(&physics_scene::global::MAIN) {
        STATE.a.scene.set(a);
    }
    for (i, &scene) in made.iter().enumerate().take(count) {
        STATE.entries[1 + i].scene.set(scene);
        c_api::extra_scene_set(i as u32, scene);
    }
    STATE.a_keep_on.set(switch_read(c"X4LS_SCENE_A_KEEP"));
    STATE.created.set(true);
    true
}

/// X4LS_SCENE_START, one figure; none when it is not set.
fn start_read() -> Option<u32> {
    let mut text = [0u8; 8];
    match x4::net::environment_variable(c"X4LS_SCENE_START", &mut text) {
        1 if text[0].is_ascii_digit() => Some(u32::from(text[0] - b'0')),
        _ => None,
    }
}

/// A switch of the environment: on unless it is "0" (C's vsc_switch_read).
fn switch_read(name: &core::ffi::CStr) -> bool {
    let mut text = [0u8; 8];
    !(x4::net::environment_variable(name, &mut text) == 1 && text[0] == b'0')
}
