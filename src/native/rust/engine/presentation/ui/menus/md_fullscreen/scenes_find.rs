//! The scene table's lookups: whether the module acts now, X4's cutscene manager, whether a list of it holds a
//! cutscene, a cutscene's entry, another slot's entry, and the slot whose scene is live.
use x4::data::{cutscene, cutscene_manager, std_list};
use x4::{Address, gate, image};

use super::c_api;
use super::state::STATE;
use super::types::{LIST_STEPS, Scene};

/// This module acts now: armed, a session running, on the frame thread (C: mfs_live).
pub fn live() -> bool {
    STATE.armed.get() != 0 && gate::active() && gate::on_frame_thread()
}

/// X4's cutscene manager in the module's image, NULL none (C: mfs_manager).
pub fn manager() -> Address {
    let base = STATE.base.get();
    if base.is_null() {
        return Address::NULL;
    }
    image::address_in(base, cutscene_manager::global::INSTANCE.rva).read::<Address>().unwrap_or(Address::NULL)
}

/// The first node of the manager's list at `list` and its sentinel; None when a read fails or the list is NULL.
pub fn list_start(manager: Address, list: usize) -> Option<(Address, Address)> {
    if manager.is_null() {
        return None;
    }
    let sentinel = manager.offset(list).read::<Address>()?;
    if sentinel.is_null() {
        return None;
    }
    let node = sentinel.read::<Address>()?;
    Some((sentinel, node))
}

/// The manager's list at `list` (cutscene_manager::CUTSCENES or FINISHED) holds this cutscene with this ID (C:
/// mfs_listed).
pub fn listed(manager: Address, list: usize, wanted: Address, id: i32) -> bool {
    let Some((sentinel, mut node)) = list_start(manager, list) else {
        return false;
    };
    let mut steps = 0;
    while !node.is_null() && node != sentinel && steps < LIST_STEPS {
        let Some(at) = node.offset(std_list::proposed::NODE_VALUE).read::<Address>() else {
            return false;
        };
        if at == wanted && at.offset(cutscene::ID).read::<i32>() == Some(id) {
            return true;
        }
        let Some(next) = node.read::<Address>() else {
            return false;
        };
        node = next;
        steps += 1;
    }
    false
}

/// The first running cutscene of the manager that `matches`; NULL: none, or the list cannot be read.
pub fn first_listed(manager: Address, matches: impl Fn(Address) -> bool) -> Address {
    let Some((sentinel, mut node)) = list_start(manager, cutscene_manager::CUTSCENES) else {
        return Address::NULL;
    };
    for _ in 0..LIST_STEPS {
        if node.is_null() || node == sentinel {
            break;
        }
        match node.offset(std_list::proposed::NODE_VALUE).read::<Address>() {
            Some(at) if !at.is_null() && matches(at) => return at,
            Some(_) => {}
            None => break,
        }
        let Some(next) = node.read::<Address>() else {
            break;
        };
        node = next;
    }
    Address::NULL
}

/// The table's entry of this cutscene (its address and its ID now), None (C: mfs_find).
pub fn find(wanted: Address) -> Option<&'static Scene> {
    if wanted.is_null() {
        return None;
    }
    let id = wanted.offset(cutscene::ID).read::<i32>()?;
    STATE.scenes.iter().find(|e| e.used.get() != 0 && e.cutscene.get() == wanted && e.id.get() == id)
}

/// Another slot's scene: this client presents nothing of it (C: mfs_other).
pub fn other(scene: Option<&Scene>) -> bool {
    scene.is_some_and(|e| e.owner.get() != 0 && e.owner.get() != c_api::own_slot())
}

/// The slot whose full-screen cutscene is live now, the table's first owned one; 0 none or everybody's (the
/// probe's waiting save names it: X4 refuses saves while a cutscene is listed) (C: mfs_live_owner).
pub fn live_owner() -> u32 {
    STATE.scenes.iter().find(|e| e.used.get() != 0 && e.owner.get() != 0).map_or(0, |e| e.owner.get())
}

/// The slot whose live stream runs now: the owner of the first listed scene in X4's cinematic mode; 0 none, or a
/// stream whose streamer this client does not know (it joined during it). A save closes it on the streamer's client
/// (C: mfs_stream_owner).
pub fn stream_owner() -> u32 {
    let the_manager = manager();
    STATE
        .scenes
        .iter()
        .find(|e| {
            e.used.get() != 0
                && e.owner.get() != 0
                && listed(the_manager, cutscene_manager::CUTSCENES, e.cutscene.get(), e.id.get())
                && e.cutscene
                    .get()
                    .offset(cutscene::CINEMATIC)
                    .read::<u8>()
                    .is_some_and(|cinematic| cinematic != 0)
        })
        .map_or(0, |e| e.owner.get())
}
