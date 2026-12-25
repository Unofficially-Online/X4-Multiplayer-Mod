//! The two hooks at X4's head maker and head drop, and the per-tick sweep: heads only for this client's own player.
use x4::c::Word;
use x4::data::{
    camera, camera_movement_controller as link_class, cockpit_head_camera_movement_controller as head,
    universe,
};
use x4::{Address, Ordering, os};

use super::c_api;
use super::heads_find::heads;
use super::owners_resolve::{maker, own, slot_of};
use super::state::STATE;
use super::types::{LINKS, MODE_OFF, MODE_ON};

/// X4's head maker, at its entry: no head when it would be made for another client's player; observe counts
/// only (hown_make).
pub fn make(controller: Address) {
    STATE.asked.fetch_add(1, Ordering::SeqCst);
    let mode = STATE.mode.get();
    if mode != MODE_OFF && maker(controller) != own() {
        STATE.skipped.fetch_add(1, Ordering::SeqCst);
        if mode == MODE_ON {
            return;
        }
    }
    STATE.made.fetch_add(1, Ordering::SeqCst);
    // The head draws its sway's phases from the thread's dice, on this client alone: the simulation's word comes back.
    let word = if mode == MODE_ON { c_api::thread_word() } else { None };
    let before = word.map(Word::get);
    c_api::make_original(controller);
    if let (Some(word), Some(before)) = (word, before)
        && word.get() != before
    {
        word.set(before);
        STATE.dice.fetch_add(1, Ordering::SeqCst);
    }
}

/// This client's camera: the universe's player camera, None without a universe or a camera (C's two reads).
fn camera_of(universe_at: Address) -> Option<Address> {
    if universe_at.is_null() {
        return None;
    }
    universe_at.offset(universe::proposed::PLAYER_CAMERA).read::<Address>().filter(|camera| !camera.is_null())
}

/// X4's head drop, at its entry: at a controller's end only its own head goes, else X4's own rule, the first
/// head off (hown_drop). X4's drop itself never runs.
pub fn drop() {
    let Some(camera_at) = camera_of(c_api::universe_now()) else {
        return;
    };
    let ending =
        if c_api::ending_thread() == os::thread_id() { c_api::ending_controller() } else { Address::new(0) };
    let ending = (!ending.is_null()).then_some(ending);
    let found = heads(camera_at, ending);
    if STATE.mode.get() == MODE_ON && ending.is_some() {
        if let Some(mine) = found.mine {
            c_api::unlink(camera_at, mine);
            STATE.dropped.fetch_add(1, Ordering::SeqCst);
        } else if found.first.is_some() {
            STATE.kept.fetch_add(1, Ordering::SeqCst);
        }
        return;
    }
    if ending.is_some() && found.first.is_some() && found.first != found.mine {
        // Observe: what it would have kept.
        STATE.kept.fetch_add(1, Ordering::SeqCst);
    }
    if let Some(first) = found.first {
        c_api::unlink(camera_at, first);
    }
    STATE.plain.fetch_add(1, Ordering::SeqCst);
}

/// Every gate tick on the frame thread outside every scope: a head made for another slot's controller goes off
/// this client's camera (hown_sweep). In a presentation scope the seat cameras hold the chain.
pub fn sweep() {
    let universe_at = c_api::universe_now();
    let own_slot = own();
    if STATE.mode.get() != MODE_ON
        || c_api::scope_slot() != 0
        || os::thread_id() != c_api::ui_thread()
        || c_api::present_open() != 0
        || c_api::walk_camera_open() != 0
        || universe_at.is_null()
        || STATE.head_vtable.get() == 0
    {
        return;
    }
    let Some(camera_at) = camera_of(universe_at) else {
        return;
    };
    let Some(mut link) = camera_at.offset(camera::MOVEMENT_CONTROLLER).read::<Address>() else {
        return;
    };
    let mut i = 0;
    while !link.is_null() && i < LINKS {
        let Some(vtable) = link.read::<usize>() else {
            return;
        };
        let Some(next) = link.offset(link_class::proposed::NEXT).read::<Address>() else {
            return;
        };
        if vtable == STATE.head_vtable.get()
            && let Some(owner) = link.offset(head::PLAYER_CONTROLLER).read::<Address>()
        {
            let k = slot_of(owner);
            if k != 0 && k != own_slot {
                c_api::unlink(camera_at, link);
                STATE.swept.fetch_add(1, Ordering::SeqCst);
            }
        }
        link = next;
        i += 1;
    }
}
