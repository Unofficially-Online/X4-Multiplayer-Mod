//! Speakers noted with their owners: at the target readout's option check, at a request made in a player's own
//! cue, at the apply of a player's conversation start; a request outside every player's cue clears a cue note.
use core::sync::atomic::Ordering;

use x4::Address;
use x4::data::entity_speak_data as speak;

use super::c_api;
use super::request_apply::told_slots;
use super::speakers_find::request_slot;
use super::state::STATE;
use super::types::{KIND_CONV, KIND_CUE, KIND_VOICE, SPEAKERS};

/// The speaker `id` is `owner`'s, noted as `kind`: its own entry, else the first free one, else the next in turn
/// (C: spl_speaker_note).
pub fn speaker_note(id: u64, owner: u32, kind: u32) {
    let lines = &STATE.lines;
    if id == 0 || owner == 0 || (kind == KIND_VOICE && owner > c_api::SLOTS) {
        return;
    }
    let mut at = lines.speakers.iter().position(|s| s.id.get() == id);
    if kind == KIND_VOICE && at.is_some_and(|i| lines.speakers[i].kind.get() != KIND_VOICE) {
        return;
    }
    if at.is_none() {
        at = lines.speakers.iter().position(|s| s.id.get() == 0);
    }
    let at = at.unwrap_or_else(|| {
        let next = lines.speaker_next.get();
        lines.speaker_next.set((next + 1) % SPEAKERS as u32);
        next as usize
    });
    let entry = &lines.speakers[at];
    entry.id.set(id);
    entry.owner.set(if kind == KIND_VOICE { 0 } else { owner });
    entry.voice.set(if kind == KIND_VOICE { owner } else { 0 });
    entry.kind.set(kind);
    let counter = match kind {
        KIND_CUE => &lines.cues_noted,
        KIND_CONV => &lines.convs_noted,
        KIND_VOICE => &lines.voices_noted,
        _ => &lines.lines_noted,
    };
    counter.fetch_add(1, Ordering::SeqCst);
}

/// A player's conversation: the person it talks to is slot `slot`'s speaker, noted at the apply of the start on
/// every client at one tick (C: spl_conv_note).
pub fn conv_note(id: u64, slot: u32) {
    if STATE.answer.armed.get() == 0 || id == 0 || !(1..=c_api::SLOTS).contains(&slot) {
        return;
    }
    speaker_note(id, slot, KIND_CONV);
}

/// A request to speak, before X4's own: whose the speaker's coming lines are (C: spl_queue_note).
pub fn queue_note(data: Address) {
    if STATE.answer.armed.get() == 0 || !x4::gate::active() || !x4::gate::on_frame_thread() || data.is_null()
    {
        return;
    }
    let id = match data.offset(speak::ENTITY_ID).read::<u64>() {
        Some(id) if id != 0 => id,
        _ => return,
    };
    let owner = request_slot();
    if owner != 0 {
        speaker_note(id, owner, KIND_CUE);
        return;
    }
    let lines = &STATE.lines;
    if let Some(entry) = lines.speakers.iter().find(|s| s.id.get() == id && s.kind.get() == KIND_CUE) {
        if data.offset(speak::STATE).read::<i32>() != Some(0) {
            return;
        }
        entry.id.set(0);
        entry.owner.set(0);
        entry.kind.set(0);
        entry.voice.set(0);
        lines.cues_cleared.fetch_add(1, Ordering::SeqCst);
    }
    let told = told_slots();
    let command = told.map_or_else(|| c_api::present_slot(), |[_, fleet]| fleet);
    let world = told.is_none() && command == 0 && c_api::scope_slot() == 0 && c_api::world_frame() != 0;
    let voice = voice_slot(command, world);
    if voice != 0 {
        speaker_note(id, voice, KIND_VOICE);
        return;
    }
    for entry in &lines.speakers {
        if entry.id.get() == id && entry.kind.get() == KIND_VOICE {
            entry.id.set(0);
            entry.owner.set(0);
            entry.kind.set(0);
            entry.voice.set(0);
        }
    }
}

/// A fleet command outranks a world story. Ordinary unowned speech uses the step's answer.
fn voice_slot(command: u32, world: bool) -> u32 {
    if command != 0 { command } else { u32::from(world) }
}

/// Cases where a line has no simulation owner.
#[cfg(test)]
mod tests {
    use super::*;

    /// Only the audible destination changes.
    #[test]
    fn voice_sources() {
        assert_eq!(voice_slot(3, true), 3);
        assert_eq!(voice_slot(3, false), 3);
        assert_eq!(voice_slot(0, true), 1);
        assert_eq!(voice_slot(0, false), 0);
    }
}
