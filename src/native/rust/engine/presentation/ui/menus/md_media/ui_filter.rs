//! What the UI's four Lua functions answer here (kept C's mdv_lua_* hooks ask): another player's notification
//! never reaches this client's monitor, and no UI starts, stops or releases one of ours.
use core::sync::atomic::Ordering::SeqCst;

use x4::Address;

use super::c_api;
use super::pictures_find::{live, running, valid};
use super::questions_told::is_held;
use super::state::STATE;

/// StartCutscene(descriptor): the running cutscene's ID; 0 one of ours that runs no more, so nothing starts; -1
/// not ours (C: mdv_ui_cutscene).
pub fn ui_cutscene(desc: Address) -> i32 {
    if !live() || desc.is_null() {
        return -1;
    }
    let Some(picture) = STATE.pictures.iter().find(|e| e.used.get() != 0 && e.desc.get() == desc) else {
        return -1;
    };
    let Some(e) = valid(picture) else {
        return -1;
    };
    let id = running(e);
    if id != 0 {
        STATE.ui_starts.fetch_add(1, SeqCst);
    } else {
        STATE.ui_none.fetch_add(1, SeqCst);
    }
    id
}

/// StopCutscene(ID): true when the cutscene is one of ours (the UI stops nothing) (C: mdv_ui_keep).
pub fn ui_keep(cutscene: i32) -> bool {
    if !live() || cutscene == 0 {
        return false;
    }
    for picture in &STATE.pictures {
        if picture.used.get() != 0 && picture.cutscene.get() == cutscene && valid(picture).is_some() {
            STATE.ui_stops.fetch_add(1, SeqCst);
            return true;
        }
    }
    false
}

/// A notification's ID: bit 1 it is ours, so ReleaseNotification removes nothing; bit 2 it is another player's,
/// so this client's monitor is not told; `release` counts the first, else the second (C: mdv_ui_note).
pub fn ui_note(id: i32, release: bool) -> i32 {
    if !live() || id == 0 {
        return 0;
    }
    if is_held(id) {
        return 1 | 2; // no monitor hears of it before its step
    }
    let Some(picture) = STATE.pictures.iter().find(|e| e.used.get() != 0 && e.id.get() == id) else {
        return 0;
    };
    let Some(e) = valid(picture) else {
        return 0;
    };
    let hidden = e.show.get() != 0 && e.show.get() != c_api::own_slot();
    if release {
        STATE.ui_releases.fetch_add(1, SeqCst);
    } else if hidden {
        STATE.ui_hidden.fetch_add(1, SeqCst);
    }
    1 | if hidden { 2 } else { 0 }
}
