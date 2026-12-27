//! A save the session needs ends the full-screen scenes (gate.md_media_frame(2) and up): X4 saves nothing while one
//! is listed. Each ends by X4's own stop key, as its player's Escape ends it.
use x4::Address;
use x4::data::{cutscene, input_action};

use super::c_api;
use super::scenes_find::{find, first_listed, live, manager, other};
use super::state::STATE;
use super::types::SCENES;

/// Ends the started full-screen scenes a player could end, with `every` the others as well; how many.
pub fn end(every: bool) -> i32 {
    if live() && c_api::has_key_handler() { end_listed(manager(), every) } else { 0 }
}

/// The cutscene's byte at `offset` is set.
fn set(scene: Address, offset: usize) -> bool {
    scene.offset(offset).read::<u8>().is_some_and(|value| value != 0)
}

/// One scene after the other. A scene that has not started yet stays for the next time: its story waits for that event.
fn end_listed(manager: Address, every: bool) -> i32 {
    let mut ended = 0;
    let ends = |at: Address| {
        set(at, cutscene::FULL_SCREEN)
            && set(at, cutscene::STARTED)
            && (every || set(at, cutscene::ABORTABLE))
    };
    for _ in 0..SCENES {
        let scene = first_listed(manager, ends);
        if scene.is_null() {
            break;
        }
        end_alone(manager, scene);
        if first_listed(manager, |at| at == scene) == scene {
            break; // X4 kept it: it is not asked for ever
        }
        ended += 1;
    }
    ended
}

/// X4's stop takes the first abortable cutscene of its list, so this one is the only one while the key runs. The UI's
/// event of the end stays with the scene's own player.
fn end_alone(manager: Address, scene: Address) {
    let mut masked = [Address::NULL; SCENES];
    for slot in &mut masked {
        *slot = first_listed(manager, |at| at != scene && set(at, cutscene::ABORTABLE));
        if slot.is_null() {
            break;
        }
        slot.offset(cutscene::ABORTABLE).store_plain::<u8>(0);
    }
    scene.offset(cutscene::ABORTABLE).store_plain::<u8>(1);
    STATE.key_foreign_now.set(i32::from(other(find(scene))));
    c_api::key(input_action::proposed::STOP_CUTSCENE as i32);
    STATE.key_foreign_now.set(0);
    for scene in masked.iter().filter(|scene| !scene.is_null()) {
        scene.offset(cutscene::ABORTABLE).store_plain::<u8>(1);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use core::ffi::c_int;
    use core::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    use x4::data::{cutscene_manager, std_list};

    use super::*;

    /// The test's manager.
    static MANAGER: AtomicUsize = AtomicUsize::new(0);

    /// X4's stop: the first abortable cutscene leaves the list.
    extern "C" fn key(id: c_int) {
        assert_eq!(id as u32, input_action::proposed::STOP_CUTSCENE);
        let manager = Address::new(MANAGER.load(SeqCst));
        let mut before = manager.offset(cutscene_manager::CUTSCENES).read::<Address>().unwrap();
        let sentinel = before;
        loop {
            let node = before.read::<Address>().unwrap();
            assert_ne!(node, sentinel);
            if set(
                node.offset(std_list::proposed::NODE_VALUE).read::<Address>().unwrap(),
                cutscene::ABORTABLE,
            ) {
                before.store_plain::<Address>(node.read::<Address>().unwrap());
                return;
            }
            before = node;
        }
    }

    /// Four cutscenes: a call, a scene a player can end, one nobody can end, one that has not started. The second goes
    /// first, the third only with `every`, the call and the last stay; what was abortable is so afterwards.
    #[test]
    fn a_scene_ends_alone() {
        let mut scenes = [[0u8; 0x540]; 4];
        let mut nodes = [[0u64; 3]; 5]; // the list's sentinel and four nodes: next, previous, the cutscene
        let mut manager = [0u64; 0x20];
        for (i, (full, started, abortable)) in
            [(0, 1, 1), (1, 1, 1), (1, 1, 0), (1, 0, 1)].into_iter().enumerate()
        {
            scenes[i][cutscene::FULL_SCREEN] = full;
            scenes[i][cutscene::STARTED] = started;
            scenes[i][cutscene::ABORTABLE] = abortable;
        }
        for i in 0..5 {
            nodes[i][0] = nodes[(i + 1) % 5].as_ptr() as u64;
        }
        for (i, scene) in scenes.iter().enumerate() {
            nodes[i + 1][std_list::proposed::NODE_VALUE / 8] = scene.as_ptr() as u64;
        }
        manager[cutscene_manager::CUTSCENES / 8] = nodes[0].as_ptr() as u64;
        MANAGER.store(manager.as_ptr() as usize, SeqCst);
        let mut functions = STATE.functions.get();
        functions.key = Some(key);
        STATE.functions.set(functions);
        let at = Address::new(manager.as_ptr() as usize);
        let scene = |i: usize| Address::new(scenes[i].as_ptr() as usize);
        let there = |i: usize| !first_listed(at, |listed| listed == scene(i)).is_null();
        assert_eq!(end_listed(at, false), 1);
        assert_eq!([there(0), there(1), there(2), there(3)], [true, false, true, true]);
        assert!(set(scene(0), cutscene::ABORTABLE) && set(scene(3), cutscene::ABORTABLE));
        assert_eq!(end_listed(at, false), 0);
        assert_eq!(end_listed(at, true), 1);
        assert_eq!([there(0), there(2), there(3)], [true, false, true]);
        assert!(set(scene(0), cutscene::ABORTABLE) && set(scene(3), cutscene::ABORTABLE));
    }
}
