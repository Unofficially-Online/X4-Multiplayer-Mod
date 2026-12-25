//! A notification's question on this client: an entry's interaction ID (checked against X4's handle table), the
//! sequence number of the notification that asks a given one, and the newest live question.
use x4::Address;
use x4::data::{interaction_descriptor, notification};

use super::c_api;
use super::pictures_find::{live, shown_here, valid};
use super::questions_name;
use super::state::STATE;
use super::types::Picture;
use super::x4_needs;

/// An entry's interaction ID on this client, checked against X4's handle table; 0 none (C: mdv_interaction_id).
pub fn interaction_id(picture: &Picture) -> i32 {
    let Some(interaction) = picture.note.get().offset(notification::INTERACTION).read::<Address>() else {
        return 0;
    };
    if interaction.is_null() {
        return 0;
    }
    let Some(id) = interaction.offset(interaction_descriptor::ID).read::<i32>() else {
        return 0;
    };
    if id <= 0 || !c_api::has_interaction_find() || c_api::interaction(id) != interaction {
        return 0;
    }
    id
}

/// The number (questions_name) of the live notification whose question has this interaction ID here; 0 not one of ours
/// (C: mdv_interaction_seq).
pub fn interaction_seq(id: i32) -> u32 {
    if !live() || id <= 0 {
        return 0;
    }
    for (at, picture) in STATE.pictures.iter().enumerate() {
        if picture.used.get() != 0
            && let Some(e) = valid(picture)
            && interaction_id(e) == id
        {
            return questions_name::number(at);
        }
    }
    0
}

/// The offer cue's ID when interaction `id` is a mission offer's here (the monitor's 'missionoffer interaction'),
/// checked against X4's handle table; 0 for any other ID (C: mdv_offer_interaction).
pub fn offer_interaction(id: i32) -> u64 {
    if id <= 0 || !c_api::has_interaction_find() {
        return 0;
    }
    let interaction = c_api::interaction(id);
    if interaction.is_null() || interaction.offset(interaction_descriptor::ID).read::<i32>() != Some(id) {
        return 0;
    }
    x4_needs::offer(interaction).unwrap_or(0)
}

/// The caller's component ID, only after validating the live interaction handle (C: mdv_question_actor).
pub fn actor(seq: u32) -> u64 {
    if !live() || seq == 0 {
        return 0;
    }
    questions_name::find(seq)
        .and_then(valid)
        .filter(|e| interaction_id(e) != 0)
        .and_then(|e| x4_needs::actor(e.note.get()))
        .unwrap_or(0)
}

/// The probe sees every notification, while a key press selects only visible questions.
fn newer(id: i32, seq: u32, previous: u32, here: bool, show: u32) -> bool {
    id != 0 && seq > previous && (!here || shown_here(show))
}

/// The newest live question and its simulation owner, both zero when absent (C: mdv_question_of).
pub fn question_of(here: bool) -> (i32, u32) {
    let (mut best, mut seq, mut owner) = (0, 0, 0);
    if !live() {
        return (0, 0);
    }
    for picture in &STATE.pictures {
        if picture.used.get() == 0 {
            continue;
        }
        let Some(e) = valid(picture) else {
            continue;
        };
        let id = interaction_id(e);
        if newer(id, e.seq.get(), seq, here, e.show.get()) {
            seq = e.seq.get();
            best = id;
            owner = e.owner.get();
        }
    }
    (best, owner)
}

/// The scripted probe retains its unrestricted query (C: mdv_question).
pub fn question() -> i32 {
    question_of(false).0
}

/// Question selection and delivery share the notification's lifetime.
#[cfg(test)]
mod tests {
    use super::{Picture, newer};

    /// The creating scope determines the player whose listeners can hear the event.
    #[test]
    fn retained_scope_is_not_the_screen() {
        let picture = Picture::new();
        picture.show.set(2);
        assert_eq!(picture.scope.get(), 0);
        for slot in [0, 1, 9] {
            assert_eq!(Picture::answer_scope(slot, 8), 0);
        }
        for slot in [2, 3, 8] {
            assert_eq!(Picture::answer_scope(slot, 8), slot);
        }
        picture.scope.set(3);
        picture.clear();
        assert_eq!(picture.scope.get(), 0);
    }

    /// Only a newer question wins. Chat and X4 may both submit it, even during the raise.
    #[test]
    fn answer_once_per_notification() {
        assert!(newer(11, 4, 3, true, 0));
        assert!(newer(11, 4, 3, false, 2));
        assert!(!newer(0, 5, 3, true, 0));
        assert!(!newer(11, 2, 3, false, 0));
        let picture = Picture::new();
        assert_eq!(picture.take_answer(0, || panic!()), 0);
        assert_eq!(picture.take_answer(11, || false), -1);
        assert_eq!(picture.take_answer(11, || true), 1);
        assert_eq!(picture.take_answer(11, || panic!()), 0);
        picture.clear();
        assert_eq!(picture.take_answer(11, || true), 1);
    }
}
