//! The Move hooks, the Player's room handler wrapper and the parts (transport, doors, agent, people): all on or
//! all off; the restore at an abnormal stop.
use x4::CText;
use x4::data::{entity, first_person_controller, player};

use super::bodies_apply::disconnect_slot;
use super::{c_api, kill_restore, parent_guard};
use super::state::STATE;
use super::types::LAST_SLOT;

/// The RVA of the Player vtable's word of transport_to_room_at_offset (its entity slot), the word the wrapper takes.
fn room_entry_rva() -> u32 {
    player::global::VTABLE.rva + entity::proposed::slot::TRANSPORT_TO_ROOM_AT_OFFSET.offset() as u32
}

/// `on`: the Player's room handler swapped for the wrapper, the rebase taken when pinned; off: X4's back
/// (pfbody_room_install).
fn room_install(on: bool) {
    let handler = &entity::proposed::pin::TRANSPORT_TO_ROOM_AT_OFFSET_WHOLE;
    let step = &first_person_controller::proposed::function::STEP;
    let rebase = &first_person_controller::proposed::function::REBASE;
    let x4_handler = x4::image::address(handler.rva);
    if on && !STATE.room_installed.is_set() {
        if c_api::pin_holds(handler)
            && c_api::pin_holds(step)
            && c_api::slot_swap(room_entry_rva(), x4_handler, c_api::room_hook()) != 0
        {
            STATE.room_installed.set(true);
            // The move needs X4's rebase routine as pinned; without it a slot's room changes stay held.
            if STATE.rebase.get().is_none() && c_api::pin_holds(rebase) {
                STATE.rebase.set(x4::image::address(rebase.rva).as_c_fn());
            }
        }
    } else if !on
        && STATE.room_installed.is_set()
        && c_api::slot_swap(room_entry_rva(), c_api::room_hook(), x4_handler) != 0
    {
        STATE.room_installed.set(false);
    }
}

/// The Move hooks, the room wrapper and the parts, all on or all off (pfbody_moves_install).
pub fn moves_install(on: bool) {
    parent_guard::install(on);
    c_api::set_move_hooks(i32::from(on));
    room_install(on);
    c_api::set_drive_hook(i32::from(on && STATE.room_installed.is_set()));
    c_api::transport_install(i32::from(on));
    c_api::doors_install(i32::from(on && STATE.room_installed.is_set()));
    c_api::agent_install(i32::from(on && STATE.room_installed.is_set()));
    c_api::people_install(i32::from(on && STATE.room_installed.is_set()));
}

/// An abnormal stop, before the seats' release: the bodies off on the frame thread outside any scope, else kept
/// and said so (the seats stay as well) (pfbody_restore).
pub fn restore() {
    moves_install(false);
    if !STATE.armed.is_set() {
        return;
    }
    if STATE.mask.get() != 0 {
        if x4::os::thread_id() != c_api::ui_thread() || c_api::scope_slot() != 0 {
            STATE.stage.set(CText::of(c"left_connected"));
            return; // the guard stays: a body is in a room
        }
        for k in 2..=LAST_SLOT {
            let _ = disconnect_slot(k);
        }
        if STATE.mask.get() != 0 {
            STATE.stage.set(CText::of(c"left_connected"));
            return;
        }
    }
    if !kill_restore::uninstall() {
        STATE.stage.set(CText::of(c"kill_left")); // the site keeps the stub, which answers as X4 then
    }
}
