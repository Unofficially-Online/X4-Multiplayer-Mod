//! A picture starts here after the action or a conversation's add, as the UI's StartCutscene would start it, on
//! every client at one tick: the same table and current cutscene everywhere (the simulation's); only another
//! player's picture goes to a render target no monitor shows.
use core::sync::atomic::Ordering::SeqCst;

use x4::Address;
use x4::data::{cutscene, cutscene_descriptor, cutscene_manager, notification, std_string};

use super::c_api;
use super::pictures_find::{find_key, find_listed, listed, manager, shares, shown_here, valid};
use super::questions_told::Whose;
use super::state::STATE;
use super::types::{END_REASON_NEXT_NOTIFICATION, SAME_KEY_MAX};

/// A cutscene of the manager's ends as the next notification ends it: stop by ID, then reason 3 (C:
/// mdv_end_replaced).
fn end_replaced(manager: Address, replaced: Address, cid: i32) {
    c_api::stop(manager, cid);
    if replaced.offset(cutscene::NOTIFICATION_FLAG).load_plain::<u8>() != 0 {
        replaced.offset(cutscene::END_REASON).store_plain::<i32>(END_REASON_NEXT_NOTIFICATION);
    }
    STATE.replaced.fetch_add(1, SeqCst);
}

/// The notification's fields the start needs: ID, descriptor, interaction, timeout; None when a read fails or
/// the ID or the descriptor is 0 (C's first condition of mdv_begin, in its order).
fn note_read(note: Address) -> Option<(i32, Address, Address, f32)> {
    let id = note.offset(notification::ID).read::<i32>().filter(|&id| id != 0)?;
    let desc = note.offset(notification::DESCRIPTOR).read::<Address>().filter(|desc| !desc.is_null())?;
    let interaction = note.offset(notification::INTERACTION).read::<Address>()?;
    let seconds = note.offset(notification::TIMEOUT_SECONDS).read::<f32>()?;
    Some((id, desc, interaction, seconds))
}

/// The started notification's picture: its cutscene starts now, for whom `whose` says (C: mdv_begin).
pub fn begin(note: Address, whose: &Whose) {
    let &Whose { owner, show, scope, caller } = whose;
    let Some((id, desc, interaction, seconds)) = note_read(note) else {
        STATE.failed.fetch_add(1, SeqCst);
        return;
    };
    if !interaction.is_null() {
        // The player may answer it; its picture is the simulation's all the same.
        STATE.interactive.fetch_add(1, SeqCst);
    }
    for picture in &STATE.pictures {
        if picture.used.get() != 0 {
            let _ = valid(picture);
        }
    }
    let Some(entry) = STATE.pictures.iter().find(|e| e.used.get() == 0) else {
        STATE.full.fetch_add(1, SeqCst);
        return;
    };
    let Some(manager) = manager().filter(|manager| !manager.is_null()) else {
        STATE.failed.fetch_add(1, SeqCst);
        return;
    };
    if manager.offset(cutscene_manager::ON).read::<u8>().is_none_or(|on| on == 0) {
        STATE.failed.fetch_add(1, SeqCst);
        return;
    }
    // The pictures of ours that share a monitor with this one end; their notifications and lines go on.
    for picture in &STATE.pictures {
        if picture.used.get() == 0 || !shares(owner, picture.owner.get()) || picture.cutscene.get() == 0 {
            continue;
        }
        let older = find_listed(manager, Address::NULL, picture.cutscene.get());
        if !older.is_null() {
            end_replaced(manager, older, picture.cutscene.get());
        }
    }
    end_foreign_running(manager);
    let hidden_target = !shown_here(show) && c_api::cutscene_ready_armed();
    manager.offset(cutscene_manager::NOTIFICATION_CUTSCENE).store_plain::<Address>(Address::NULL);
    let target = c_api::target(hidden_target);
    let mode = manager.offset(cutscene_manager::MODE).load_plain::<i32>();
    let started = start_beside(manager, desc, id, target, mode);
    // every client: the simulation reads it (frame_apply's connected)
    manager.offset(cutscene_manager::NOTIFICATION_CUTSCENE).store_plain::<Address>(started);
    let cid = if started.is_null() {
        // A key the manager does not know: X4 says so in its log. The entry stands without a cutscene, so no
        // client's monitor starts it later, at a tick of its own.
        STATE.failed.fetch_add(1, SeqCst);
        0
    } else {
        STATE.started.fetch_add(1, SeqCst);
        if hidden_target {
            STATE.hidden_starts.fetch_add(1, SeqCst);
        }
        let cid = started.offset(cutscene::ID).load_plain::<i32>();
        desc.offset(cutscene_descriptor::proposed::CUTSCENE_ID).store_plain::<i32>(cid);
        cid
    };
    entry.clear();
    entry.note.set(note);
    entry.desc.set(desc);
    entry.id.set(id);
    entry.cutscene.set(cid);
    entry.owner.set(owner);
    entry.show.set(show);
    let scope = super::types::Picture::answer_scope(scope, c_api::player_slots());
    entry.scope.set(scope as u8);
    let seq = STATE.seq.get().wrapping_add(1);
    STATE.seq.set(seq);
    entry.seq.set(seq);
    if seconds > 0.0
        && let Some(now) = c_api::now()
    {
        entry.end.set(now + f64::from(seconds));
    }
    super::questions_name::give(entry, caller);
    entry.used.set(1);
}

/// X4's start of the picture beside those that run. It refuses a key that is playing, and nearly every call has the
/// key ShowCharacter: X4 has one monitor, here is one per player. A cutscene is a copy of the key's template with
/// its own shots, so two of a key share nothing. The running ones' keys are empty while X4 looks (C:
/// mdv_start_beside).
fn start_beside(manager: Address, desc: Address, id: i32, target: u64, mode: i32) -> Address {
    let mut hidden = [(Address::NULL, 0u64); SAME_KEY_MAX];
    let mut count = 0;
    let (mut ours, mut others) = (false, false);
    while count < SAME_KEY_MAX {
        let running = find_key(manager, desc);
        if running.is_null() {
            break;
        }
        let size = running.offset(cutscene::KEY + std_string::SIZE);
        hidden[count] = (size, size.load_plain::<u64>());
        size.store_plain::<u64>(0);
        count += 1;
        let rid = running.offset(cutscene::ID).load_plain::<i32>();
        let own = STATE.pictures.iter().any(|e| e.used.get() != 0 && e.cutscene.get() == rid);
        ours |= own;
        others |= !own;
    }
    let started = c_api::start(manager, desc, id, target, mode);
    for (size, held) in &hidden[..count] {
        size.store_plain::<u64>(*held);
    }
    if ours {
        STATE.same_key.fetch_add(1, SeqCst);
    }
    if others {
        STATE.same_key_menu.fetch_add(1, SeqCst);
    }
    started
}

/// A notification cutscene the UI started itself (none of ours): as before, the next one ends it.
fn end_foreign_running(manager: Address) {
    let Some(running) = manager.offset(cutscene_manager::NOTIFICATION_CUTSCENE).read::<Address>() else {
        return;
    };
    if running.is_null() || !listed(manager, running) {
        return;
    }
    let Some(rid) = running.offset(cutscene::ID).read::<i32>().filter(|&rid| rid != 0) else {
        return;
    };
    let ours = STATE.pictures.iter().any(|e| e.used.get() != 0 && e.cutscene.get() == rid);
    if !ours {
        end_replaced(manager, running, rid);
    }
}
