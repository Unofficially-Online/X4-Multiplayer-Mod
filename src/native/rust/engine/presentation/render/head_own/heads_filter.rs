//! The two hooks at X4's head maker and head drop, the sweep of every frame and the guard before a head's pose: heads
//! only for this client's own player, and none that outlives its controller.
use x4::c::Word;
use x4::data::{
    camera, camera_movement_controller as link_class, cockpit_head_camera_movement_controller as head,
    universe,
};
use x4::{Address, Ordering, os};

use super::c_api;
use super::heads_find::{Heads, heads};
use super::owners_resolve::{lives, maker, own, slot_of};
use super::state::STATE;
use super::types::{LINKS, MODE_OFF, MODE_ON};
use crate::players::camera::pilot_walk_camera;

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

/// `heads`, with the longest walk kept and one that did not get to the chain's end counted.
fn heads_seen(camera_at: Address, controller: Option<Address>) -> Heads {
    let found = heads(camera_at, controller);
    STATE.links.fetch_max(i64::from(found.links), Ordering::Relaxed);
    if found.cut {
        STATE.cut.fetch_add(1, Ordering::SeqCst);
    }
    found
}

/// The head `link` has no controller any more, if it still is `controller`'s: X4's pose then sways it with none.
fn part(link: Address, controller: Address) -> bool {
    let owner = link.offset(head::PLAYER_CONTROLLER);
    let was = controller.value() as u64;
    owner.compare_exchange_u64(was, 0) == was
}

/// The heads of `controller` on the chain that the walk camera took off for a scope: it puts them back as they are, so
/// they lose their controller there. The next sweep takes them off.
fn part_hidden(controller: Address) {
    if c_api::walk_camera_open() == 0 || STATE.head_vtable.get() == 0 {
        return;
    }
    let mut link = c_api::walk_camera_saved();
    let mut n = 0;
    while !link.is_null() && n < LINKS {
        let (Some(vtable), Some(next)) =
            (link.read::<usize>(), link.offset(link_class::proposed::NEXT).read::<Address>())
        else {
            break;
        };
        if vtable == STATE.head_vtable.get() && part(link, controller) {
            STATE.dead.fetch_add(1, Ordering::SeqCst);
        }
        link = next;
        n += 1;
    }
    if !link.is_null() {
        STATE.cut.fetch_add(1, Ordering::SeqCst);
    }
}

/// The end of `controller`: every head of it goes off this camera, wherever it stands; another player's stays.
fn drop_ended(camera_at: Address, controller: Address) {
    part_hidden(controller);
    let mut found = heads_seen(camera_at, Some(controller));
    if found.mine.is_none() && found.first.is_some() {
        STATE.kept.fetch_add(1, Ordering::SeqCst);
    }
    while let Some(mine) = found.mine {
        // First of all without its controller: if X4 did not find the link, it would stand there with a dead one.
        part(mine, controller);
        c_api::unlink(camera_at, mine);
        STATE.dropped.fetch_add(1, Ordering::SeqCst);
        found = heads_seen(camera_at, Some(controller));
    }
}

/// X4's head drop, at its entry: at a controller's end only its own heads go, else X4's own rule, the first
/// head off (hown_drop). X4's drop itself never runs.
pub fn drop() {
    let Some(camera_at) = camera_of(c_api::universe_now()) else {
        return;
    };
    let ending =
        if c_api::ending_thread() == os::thread_id() { c_api::ending_controller() } else { Address::new(0) };
    let ending = (!ending.is_null()).then_some(ending);
    if STATE.mode.get() == MODE_ON
        && let Some(controller) = ending
    {
        drop_ended(camera_at, controller);
        return;
    }
    let found = heads_seen(camera_at, ending);
    if ending.is_some() && found.first.is_some() && found.first != found.mine {
        // Observe: what it would have kept.
        STATE.kept.fetch_add(1, Ordering::SeqCst);
    }
    if let Some(first) = found.first {
        c_api::unlink(camera_at, first);
    }
    STATE.plain.fetch_add(1, Ordering::SeqCst);
}

/// How player 1's camera moves on his own PC, every frame (`own_shake=` in the row).
pub fn look(player: Address) {
    if !player.is_null()
        && let Some(camera) = camera_of(c_api::universe_now())
    {
        pilot_walk_camera::look(camera, player);
    }
}

/// Every frame on the frame thread outside every scope (camera_owner::frame): a head made for another slot's
/// controller goes off this client's camera, and one whose controller is gone: X4 makes no new head beside it
/// (hown_sweep). In a presentation scope the seat cameras hold the chain.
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
    STATE.sweeps.fetch_add(1, Ordering::Relaxed);
    let mut i = 0;
    while !link.is_null() && i < LINKS {
        let Some(vtable) = link.read::<usize>() else {
            break;
        };
        let Some(next) = link.offset(link_class::proposed::NEXT).read::<Address>() else {
            break;
        };
        if vtable == STATE.head_vtable.get()
            && let Some(owner) = link.offset(head::PLAYER_CONTROLLER).read::<Address>()
        {
            let k = slot_of(owner);
            if !lives(owner) {
                part(link, owner);
                c_api::unlink(camera_at, link);
                STATE.dead.fetch_add(1, Ordering::SeqCst);
            } else if k != 0 && k != own_slot {
                c_api::unlink(camera_at, link);
                STATE.swept.fetch_add(1, Ordering::SeqCst);
            }
        }
        link = next;
        i += 1;
    }
    STATE.links.fetch_max(i64::from(i), Ordering::Relaxed);
    if !link.is_null() {
        STATE.cut.fetch_add(1, Ordering::SeqCst);
    }
}

/// Before X4's pose of a head, whoever asks and whatever the mode (hown_pose_guard; the pose's own hook is
/// players/camera/fpc_base's): a head whose controller is gone has none from here on, and X4 sways it with none. X4
/// reads through the controller unasked; without one it asks first.
pub fn pose_guard(link: Address) {
    STATE.posed.fetch_add(1, Ordering::Relaxed);
    let Some(owner) = link.offset(head::PLAYER_CONTROLLER).read::<Address>() else {
        return;
    };
    if !owner.is_null() && !lives(owner) && part(link, owner) {
        STATE.gone.fetch_add(1, Ordering::SeqCst);
    }
}
