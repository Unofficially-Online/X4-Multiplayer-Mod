//! A mod's own background scripts hear an event as the player it concerns.
//! SIMULATION-AFFECTING: the names, the owners of ships and stations and the scopes are the same on every PC.
//!
//! Such a script listens to the whole galaxy, then asks 'is it the player's' and takes 'the player's money'. In a
//! frame nobody owns that is player 1 and player 1's company, so it passes over the ships of a player with a company
//! of their own. Here a frame of a mod's script is slot k's when its event is about a ship or station of slot k's own
//! company (the event's object, else its parameter: a wingman that left is named there), else when it is heard inside
//! slot k's scope: their click, or what their ship's own script signals. What it makes is slot k's too, so a step
//! that waits stays theirs. An event about player 1's company is left as it was, and the parameter says nothing where
//! it is the other side of a player's own event (whom they shot at, their target). Heard in nobody's scope and about
//! nobody, it may still say whose it is: a mod tells itself 'this ship needs that' by a signal on the galaxy with the
//! ship in a list or a table beside it (mod_held_resolve.rs). Player 1's scope is X4's own state,
//! none is open behind their click: the replay marks such a word, and while X4 hands it out (word_begin) the frame is
//! slot 1's, whatever it is about: their page opens on their PC alone. The names are those of the session's mods
//! (gate.mpp_mod_script); X4's own scripts are never among them.
use x4::c::Opaque;
use x4::data::{cue, value};
use x4::{Address, Ordering, Row};

use super::active_apply::cue_of_module;
use super::ai_frames_resolve::company_whose;
use super::c_api::{self, FRAME_SOURCE_CUE, NAME_BYTES, sample_u32, sample_u64};
use super::mod_held_resolve::held_slot;
use super::notices_resolve::{component_value, event_of, names_other_side};
use super::owners_find::{self, script_of};
use super::state::{STATE, count};
use super::types::{MOD_SEEN, MODS, SLOTS_U32};

/// A script object is at least this far from the next, so its lowest bit is free for the answer.
const A_MODS: usize = 1;

/// Name a script of the session's mods; true on the list, false no name or no room (mpp_mod_add).
pub fn add(script: Option<&[u8]>) -> bool {
    let name = script.unwrap_or_default();
    if name.is_empty() || name.len() >= NAME_BYTES {
        return false;
    }
    let key = c_api::key_of(name);
    let count = STATE.mod_count.get() as usize;
    if (0..count).any(|i| STATE.mod_names.at(i) == key) {
        return true;
    }
    if count == MODS {
        return false;
    }
    STATE.mod_names.set_at(count, key);
    STATE.mod_count.bump();
    STATE.mod_seen.fill(0); // a script seen before it was named is asked again
    true
}

/// This cue is of a script on the list. The answer is kept by the script's address from the first step on: a load
/// before it puts another script there (mpp_mod_script).
fn listed(cue_at: Address) -> bool {
    let script = match script_of(cue_at) {
        Some(script) if script != 0 => script as usize,
        _ => return false,
    };
    let at = (script >> 4) % MOD_SEEN;
    let seen = STATE.mod_seen.at(at);
    if seen & !A_MODS == script {
        return seen & A_MODS != 0;
    }
    let mut name = [0u8; NAME_BYTES];
    let n = owners_find::script_name(script as u64, &mut name);
    if n <= 0 {
        return false;
    }
    let key = c_api::key_of(&name[..n as usize]);
    let found = (0..STATE.mod_count.get() as usize).any(|i| STATE.mod_names.at(i) == key);
    if c_api::issued() != 0 {
        STATE.mod_seen.set_at(at, script | if found { A_MODS } else { 0 });
    }
    found
}

/// A mod's cue: asked while a guest loads into a running game (session/join: native_gate_join_mute_mod_load). Their PC
/// alone loads, so what a mod's scripts do at what a load raises would happen there alone (mpp_mod_load_deaf).
pub fn load_deaf(cue_at: Address) -> bool {
    STATE.mod_count.get() != 0 && listed(cue_at)
}

/// Before a listener of a cue's event is checked: true while a guest loads, for a mod's cue, when the event is one of
/// X4's Setup script. It hears the load too and signals its Start, which X4 names to script writers as the place to
/// begin; the signal is delivered before the admission, on the guest alone. Any other sender's is heard: it may be one
/// the session has waiting (mpp_mod_signal_deaf).
pub fn signal_deaf(listener: Address) -> bool {
    if c_api::load_asked() == 0 || listener.is_null() || !load_deaf(listener) {
        return false;
    }
    if sample_u32(listener.offset(cue::EVENT_OBJECT_KIND)) != Some(value::SCRIPT_VALUE_TYPE_CUE) {
        return false;
    }
    let sender = sample_u64(listener.offset(cue::EVENT_OBJECT)).unwrap_or(0);
    if !cue_of_module(c_api::mission_cue(sender), b"Setup") {
        return false;
    }
    c_api::load_signal();
    true
}

/// Around X4's delivery of an event on player 1: true for a word the replay marked as the player's own, until the end
/// (mpp_mod_word_begin); the mark comes off whoever hears it. X4 only queues a menu's word, so nothing the replay says
/// around its call would last.
pub fn word_begin(source: Opaque, event: Opaque) -> bool {
    let marked = c_api::ui_word_own(event) != 0;
    let p1 = c_api::slot_p1();
    let own = marked && !p1.is_null() && source.value() == p1.value() && c_api::scope_slot() == 0;
    STATE.mod_said.set(own as u32);
    own
}

/// The word is handed out (mpp_mod_word_end).
pub fn word_end() {
    STATE.mod_said.set(0);
}

/// gate.mpp_mod_word(): a marked word would be heard as player 1's: mods with scripts, our delivery, the slots are taken
/// (mpp_mod_word).
pub fn word_heard() -> bool {
    let taken = !c_api::slot_p1().is_null();
    c_api::armed() != 0 && STATE.mod_count.get() != 0 && taken && c_api::word_delivery() != 0
}

/// The slot whose frame this event frame of a mod's script is, 0 none (mpp_mod_slot).
pub fn mod_slot(cue_at: Address) -> u32 {
    if c_api::frame_present() == 0
        || c_api::frame_source() != FRAME_SOURCE_CUE
        || !owners_find::is_cue_at(cue_at)
        || c_api::slot_frame_thread() == 0
        || !listed(cue_at)
    {
        return 0;
    }
    let scope = c_api::scope_slot();
    if STATE.mod_said.get() != 0 && scope == 0 {
        count(&STATE.counts.mod_scoped);
        return 1;
    }
    let about = [
        (component_value(cue_at, cue::EVENT_OBJECT_KIND, cue::EVENT_OBJECT), &STATE.counts.mod_object),
        (component_value(cue_at, cue::EVENT_PARAM_KIND, cue::proposed::EVENT_PARAM), &STATE.counts.mod_param),
    ];
    let scoped = (2..=SLOTS_U32).contains(&scope);
    let own = if scoped { scope } else { 1 };
    let other = names_other_side(event_of(cue_at));
    for (i, (id, counter)) in about.into_iter().enumerate() {
        let k = id.map_or(0, |id| company_whose(c_api::command_component(id).value() as u64));
        if i == 1 && other {
            if k != 0 && k != own {
                count(&STATE.counts.notice_other);
            }
            break;
        }
        if k == 1 {
            return 0; // player 1's company's: as it was
        }
        if k != 0 {
            count(counter);
            return k;
        }
    }
    if scoped {
        count(&STATE.counts.mod_scoped);
        return scope;
    }
    let held = if scope == 0 && !other { held_slot(cue_at) } else { 0 };
    if held != 0 {
        count(&STATE.counts.mod_held);
    }
    held
}

/// ` mods=<scripts named>/<frames by the event's object>/<by its parameter>/<by the open scope, or player 1's own
/// word>/<by what its lists and tables hold>`: alike on every PC (mpp_status_mods).
pub fn status(row: &mut Row<'_>) {
    row.key("mods").append_uint(STATE.mod_count.get());
    let counts = &STATE.counts;
    for counter in [&counts.mod_object, &counts.mod_param, &counts.mod_scoped, &counts.mod_held] {
        row.append_text("/").append_i64(counter.load(Ordering::SeqCst));
    }
}
