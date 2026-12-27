//! Once per step in the probe's frame, on every client (gate.md_media_frame): the install (kept C), the gone
//! notifications leave the table, a timeout that is over removes its notification (X4's remove), the manager's
//! current notification cutscene stays the newest of ours, and the UI's displayed ID is not one of ours.
use core::sync::atomic::Ordering::SeqCst;

use x4::Address;
use x4::data::{cutscene_manager, notification_manager};

use super::c_api;
use super::pictures_find::{find_listed, listed, live, manager, notes, valid};
use super::state::STATE;

/// The manager's current notification cutscene is simulation input (X4's speech reads it): when it ended while an
/// older picture of ours runs, the newest running one takes its place (C: mdv_connected).
fn connected() {
    let Some(manager) = manager().filter(|manager| !manager.is_null()) else {
        return;
    };
    let Some(now) = manager.offset(cutscene_manager::NOTIFICATION_CUTSCENE).read::<Address>() else {
        return;
    };
    if !now.is_null() && listed(manager, now) {
        return;
    }
    let (mut best, mut seq) = (Address::NULL, 0);
    for picture in &STATE.pictures {
        if picture.used.get() == 0 || picture.seq.get() <= seq || picture.cutscene.get() == 0 {
            continue;
        }
        let at = find_listed(manager, Address::NULL, picture.cutscene.get());
        if at.is_null() {
            continue;
        }
        best = at;
        seq = picture.seq.get();
    }
    if !best.is_null() {
        manager.offset(cutscene_manager::NOTIFICATION_CUTSCENE).store_plain::<Address>(best);
        STATE.refills.fetch_add(1, SeqCst);
    }
}

/// The step's upkeep; answers how many pictures the table holds (C: mdv_frame).
pub fn frame() -> i32 {
    let mut live_pictures = 0;
    if !live() {
        return 0;
    }
    c_api::install();
    let now = c_api::now();
    let notes = notes();
    for picture in &STATE.pictures {
        let Some(e) = valid(picture) else {
            continue;
        };
        if let (Some(now), Some(notes)) = (now, notes)
            && e.end.get() > 0.0
            && now >= e.end.get()
        {
            let id = e.id.get();
            e.clear();
            c_api::remove(notes, id);
            STATE.timeouts.fetch_add(1, SeqCst);
            continue;
        }
        live_pictures += 1;
    }
    if live_pictures != 0 {
        connected();
    }
    if let Some(notes) = notes {
        let shown =
            notes.offset(notification_manager::proposed::DISPLAYED_ID.offset).read::<i32>().unwrap_or(0);
        if shown != 0 && STATE.pictures.iter().any(|e| e.used.get() != 0 && e.id.get() == shown) {
            notes.offset(notification_manager::proposed::DISPLAYED_ID.offset).store_plain::<i32>(0);
            STATE.ui_shown.fetch_add(1, SeqCst);
        }
    }
    live_pictures
}
