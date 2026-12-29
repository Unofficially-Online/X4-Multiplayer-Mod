//! What a cue is for a place event: its state, whether it is a static cue, and whether its script (or its own
//! name) is one of those of one player space or per-client state that are not handed a place event.
use x4::Address;
use x4::data::cue;

use super::c_api::{self, NAME_BYTES, sample_u32, sample_u64};
use super::owners_find::{self, definition_of, is_cue_at};
use super::state::{STATE, count};
use super::types::{
    PLACE_DENIED_CUE, PLACE_DENIED_NAMES, PLACE_DENIED_SCRIPTS, PLACE_SEEN, STORY_PASS, STORY_STEP,
};

/// A cue's state, all ones when unreadable (mpp_cue_state).
pub fn cue_state(cue_at: Address) -> u32 {
    if cue_at.is_null() { u32::MAX } else { sample_u32(cue_at.offset(cue::STATE)).unwrap_or(u32::MAX) }
}

/// An MD cue that is a static cue (its definition is itself): its runtime ID, else 0 (mpp_static_id).
pub fn static_id(cue_at: Address) -> u64 {
    if !is_cue_at(cue_at) || sample_u64(cue_at.offset(cue::DEFINITION)) != Some(cue_at.value() as u64) {
        return 0;
    }
    sample_u64(cue_at.offset(cue::ID)).unwrap_or(0)
}

/// The script object of a cue (an instance or a static cue), 0 when unreadable (mpp_cue_script).
pub fn cue_script(cue_at: Address) -> usize {
    if cue_at.is_null() {
        return 0;
    }
    owners_find::script_of(cue_at).unwrap_or(0) as usize
}

/// A cue of the denied scripts, or the denied cue name; not counted (the chains of the other events ask too)
/// (mpp_script_denied).
pub fn script_denied(cue_at: Address) -> bool {
    if cue_at.is_null() {
        return false;
    }
    let def = definition_of(cue_at);
    let mut name = [0u8; NAME_BYTES];
    if let Some(script) = sample_u64(def.offset(cue::MD_SCRIPT)).filter(|&script| script != 0) {
        let script = script as usize;
        if (0..PLACE_DENIED_SCRIPTS).any(|i| STATE.place_scripts_denied.at(i) == script) {
            return true;
        }
        let seen = (script >> 4) % PLACE_SEEN;
        if STATE.place_scripts_allowed.at(seen) != script {
            let n = owners_find::script_name(script as u64, &mut name);
            if n > 0 {
                let read = &name[..n as usize];
                if let Some(i) = PLACE_DENIED_NAMES.iter().position(|&denied| read == denied) {
                    STATE.place_scripts_denied.set_at(i, script);
                    return true;
                }
                STATE.place_scripts_allowed.set_at(seen, script);
            }
        }
    }
    // The cue's own name is read even when its script was allowed or cached.
    let n = c_api::cue_string_at(def.value().wrapping_add(cue::OWN_NAME), &mut name);
    n > 0 && &name[..n as usize] == PLACE_DENIED_CUE
}

/// This cue's own name is this one (mpp_cue_named).
fn named(cue_at: Address, wanted: &[u8]) -> bool {
    let mut name = [0u8; NAME_BYTES];
    let n = c_api::cue_string_at(definition_of(cue_at).value().wrapping_add(cue::OWN_NAME), &mut name);
    n > 0 && &name[..n as usize] == wanted
}

/// The step of ours that also takes a story somebody holds (mpp_story_pass).
pub fn story_pass(cue_at: Address) -> bool {
    named(cue_at, STORY_PASS)
}

/// The steps of ours that stand for their whole story (mpp_story_step).
pub fn story_step(cue_at: Address) -> bool {
    named(cue_at, STORY_STEP) || story_pass(cue_at)
}

/// The forward does not hand a place event to this cue (its script or its own name above); counted
/// (mpp_place_denied).
pub fn place_denied(cue_at: Address) -> bool {
    if !script_denied(cue_at) {
        return false;
    }
    count(&STATE.counts.place_denials);
    true
}
