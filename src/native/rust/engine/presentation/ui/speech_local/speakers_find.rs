//! Whose a line or a request is: a speaker's noted owner, and the requesting player.
use x4::Address;
use x4::data::entity_speak_data as speak;

use super::c_api;
use super::request_apply::told_slots;
use super::state::STATE;

/// The owner noted for a speak data's entity; 0 for every other one (C: spl_speaker_owner).
pub fn speaker_owner(data: Address) -> u32 {
    speaker_slot(data, false)
}

/// Client hearing the start of the line, independent of the owner used to resolve requests.
pub fn speaker_voice(data: Address) -> u32 {
    speaker_slot(data, true)
}

/// Return the simulation owner except when an audible start has a presentation override.
fn speaker_slot(data: Address, audible: bool) -> u32 {
    if data.is_null() {
        return 0;
    }
    let id = match data.offset(speak::ENTITY_ID).read::<u64>() {
        Some(id) if id != 0 => id,
        _ => return 0,
    };
    let Some(entry) = STATE.lines.speakers.iter().find(|s| s.id.get() == id) else { return 0 };
    let voice = entry.voice.get();
    if audible && voice != 0 { voice } else { entry.owner.get() }
}

/// Whose a request to speak is: the player whose own cue's frame runs, else the player whose input feedback runs,
/// else the player 2..N whose scope is open (in slot k's scope X4's player is player k) (C: spl_request_slot).
pub fn request_slot() -> u32 {
    if let Some([owner, _]) = told_slots() {
        return owner;
    }
    let cue = c_api::cue_slot();
    if cue != 0 {
        return cue;
    }
    let input = STATE.lines.input_owner.get();
    if input != 0 {
        return input;
    }
    let scope = c_api::scope_slot();
    if (2..=c_api::SLOTS).contains(&scope) {
        return scope;
    }
    talk_slot(c_api::conversation_owner())
}

/// Outside a frame and scope, the manager may speak on behalf of a secondary player's conversation.
fn talk_slot(owner: u32) -> u32 {
    if (2..=c_api::SLOTS).contains(&owner) { owner } else { 0 }
}

/// Unowned and primary-slot lines retain the ordinary fallback.
#[cfg(test)]
mod tests {
    use super::*;

    /// Only secondary slots are assigned by the conversation fallback.
    #[test]
    fn unscoped_line() {
        assert_eq!(talk_slot(0), 0);
        assert_eq!(talk_slot(1), 0);
        assert_eq!(talk_slot(3), 3);
        assert_eq!(talk_slot(c_api::SLOTS), c_api::SLOTS);
        assert_eq!(talk_slot(c_api::SLOTS + 1), 0);
    }
}
