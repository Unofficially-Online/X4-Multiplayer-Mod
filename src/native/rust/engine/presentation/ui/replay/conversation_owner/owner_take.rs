//! Ownership: the replayed start or answer takes the conversation for its slot, the probe's frame releases it
//! (the manager went idle again) or lets it expire (nothing started within the hold); who may answer; whose
//! screen shows it. The same on every client: the apply and the frame run in lockstep.
use core::ffi::c_int;

use super::c_api;
use super::state::{STATE, bump};
use super::types::IDLE;

/// The manager is idle and holds no conversation (cvo_idle; no reader: not idle).
pub fn manager_idle() -> bool {
    let mut state: c_int = -1;
    let mut current: c_int = 0;
    match STATE.state_reader.get() {
        Some(reader) => reader(&mut state, &mut current) != 0 && state == IDLE && current == 0,
        None => false,
    }
}

/// Once per tick, the probe's frame: the owner of now, 0 nobody (cvo_frame).
pub fn frame(tick: u64) -> u32 {
    if STATE.armed.get() == 0 || STATE.owner.get() == 0 {
        return 0;
    }
    if !manager_idle() {
        STATE.owner_left_idle.set(1);
        return STATE.owner.get();
    }
    if STATE.owner_left_idle.get() != 0 {
        if STATE.ends_on.get() != 0 {
            // Its finished event comes in the next pass of due events.
            STATE.ended.set(STATE.owner.get());
            STATE.ended_tick.set(tick);
        }
        STATE.owner.set(0);
        STATE.owner_left_idle.set(0);
        bump(&STATE.released);
    } else if tick > STATE.owner_tick.get().wrapping_add(u64::from(STATE.owner_grace.get())) {
        STATE.owner.set(0);
        bump(&STATE.expired);
    }
    STATE.owner.get()
}

/// The apply of slot's replayed start (hold GRACE) or answer (ANSWER_GRACE): true the conversation is slot's,
/// false busy; the same on every client (cvo_take_for).
pub fn take_for(slot: u32, tick: u64, grace: u32) -> bool {
    if STATE.armed.get() == 0 || slot < 1 || slot > c_api::player_slots() {
        return false;
    }
    // Its own again, nothing started yet: C asks the manager last.
    if STATE.owner.get() == slot && STATE.owner_left_idle.get() == 0 && manager_idle() {
        STATE.owner_tick.set(tick);
        STATE.owner_grace.set(grace);
        bump(&STATE.again);
        return true;
    }
    if STATE.owner.get() != 0 || !manager_idle() {
        bump(&STATE.busy);
        return false;
    }
    STATE.owner.set(slot);
    STATE.owner_tick.set(tick);
    STATE.owner_left_idle.set(0);
    STATE.owner_grace.set(grace);
    bump(&STATE.taken);
    true
}

/// Read the live conversation only after checking which player owns it.
fn current_state() -> Option<i32> {
    let read = STATE.state_reader.get()?;
    let mut state = -1;
    let mut current = 0;
    (read(&mut state, &mut current) != 0 && current != 0).then_some(state)
}

/// Pure decision for whether `slot` owns the active conversation at `state` (choices=5, speech=3..=5).
fn owns_conversation_state(armed: bool, owner: u32, slot: u32, state: Option<i32>, choices_only: bool) -> bool {
    if !armed || slot == 0 {
        return false;
    }
    if owner != slot && !(slot == 1 && owner == 0) {
        return false;
    }
    match state {
        Some(5) => true,
        Some(3..=4) => !choices_only,
        _ => false,
    }
}

/// A player's own choices need the pointer, even if that player is still walking.
pub fn own_choices(slot: u32) -> bool {
    owns_conversation_state(STATE.armed.get() != 0, STATE.owner.get(), slot, current_state(), true)
}

/// This client's own active speech or choice wheel legitimately holds one first-person count.
pub fn own_speaking(slot: u32) -> bool {
    owns_conversation_state(STATE.armed.get() != 0, STATE.owner.get(), slot, current_state(), false)
}

/// Ignore the input hold of another player's active speech or choices only.
pub fn other_speaking(slot: u32) -> bool {
    if slot == 0 {
        return false;
    }
    let owner = owner_now();
    owner != 0 && owner != slot && matches!(current_state(), Some(3..=5))
}

/// Pure decision for whether a conversation state blocks `slot` from standing up or teleporting.
fn blocks_stand_decision(armed: bool, owner: u32, slot: u32, readable: bool, state: i32) -> bool {
    if !readable || state == IDLE {
        return false;
    }
    if armed && slot != 0 && owner != 0 && owner != slot {
        return false;
    }
    true
}

/// Whether an active or suspended conversation blocks `slot` from standing up or teleporting to its ship
/// (cvo_blocks_stand). Idle or unreadable manager never blocks; when armed and another slot owns the
/// conversation (including state 6 suspended menus), `slot` is not blocked.
pub fn blocks_stand(slot: u32) -> bool {
    let mut state: c_int = IDLE;
    let mut current: c_int = 0;
    let readable = match STATE.state_reader.get() {
        Some(reader) => reader(&mut state, &mut current) != 0,
        None => c_api::conv_state(&mut state, &mut current) != 0,
    };
    blocks_stand_decision(STATE.armed.get() != 0, STATE.owner.get(), slot, readable, state)
}

/// The conversation's owner slot, 0 nobody or not armed: whose client shows its picture (cvo_owner_now).
pub fn owner_now() -> u32 {
    if STATE.armed.get() != 0 { STATE.owner.get() } else { 0 }
}

/// May slot answer the conversation of now? Its owner may; slot 1 also when nobody owns it (MD started it)
/// (cvo_may).
pub fn may(slot: u32) -> bool {
    if STATE.armed.get() == 0 {
        return slot == 1;
    }
    let owner = STATE.owner.get();
    if if owner != 0 { owner == slot } else { slot == 1 } {
        return true;
    }
    bump(&STATE.refused);
    false
}

/// This client shows nothing of the conversation of now: it has an owner, and the owner is another slot
/// (cvo_foreign).
pub fn foreign() -> bool {
    STATE.armed.get() != 0 && STATE.owner.get() != 0 && STATE.owner.get() != c_api::own_slot()
}

/// A guest queued by the Mission Director can supply the owner up to and including the last hold tick.
fn queued_owner(slot: u32, issued: u64, at: u64, window: u64) -> u32 {
    if issued <= at.wrapping_add(window) { slot } else { 0 }
}

/// The active conversation takes precedence over an earlier queued start.
pub fn mode_slot() -> u32 {
    if STATE.armed.get() == 0 {
        return 0;
    }
    let owner = STATE.owner.get();
    if owner != 0 {
        return owner;
    }
    let slot = STATE.pending.get();
    if slot == 0 {
        return 0;
    }
    queued_owner(slot, c_api::issued(), STATE.pending_tick.get(), super::types::MD_PENDING)
}

/// Only turn the speaker toward a guest when setup runs in that guest's own scope.
pub fn turn_owner(slot: u32, entered: bool, scope: u32) -> u32 {
    if entered || (slot >= 2 && scope == slot) { slot } else { 0 }
}

/// Selection of the player whose conversation is starting.
#[cfg(test)]
mod mode_tests {
    use super::{queued_owner, turn_owner};

    /// A queued start expires after its last tick. A different guest's scope cannot redirect the turn.
    #[test]
    fn queued_start_and_turn_are_scoped() {
        assert_eq!(queued_owner(2, 130, 100, 30), 2);
        assert_eq!(queued_owner(2, 131, 100, 30), 0);
        assert_eq!(turn_owner(1, false, 1), 0);
        assert_eq!(turn_owner(2, false, 3), 0);
        assert_eq!(turn_owner(2, false, 2), 2);
        assert_eq!(turn_owner(2, true, 0), 2);
    }
}

/// Match setup's owner. An unrelated scope must stay intact, even on cancellation.
pub fn end_scope(k: u32, scope: u32, ui: bool, slots: u32) -> i32 {
    if !ui || k < 2 || k > slots {
        return 0;
    }
    match scope {
        slot if slot == k => 1,
        0 => 2,
        _ => 3,
    }
}

/// Count live guest targets while the manager is idle without changing the target.
pub fn look_guard() {
    if STATE.armed.get() != 0 && manager_idle() {
        for k in 2..=c_api::player_slots() {
            if c_api::target_live(k) != 0 {
                c_api::record_stale(k);
            }
        }
    }
}

#[cfg(test)]
mod end_tests {
    use super::{blocks_stand_decision, end_scope, owns_conversation_state};

    /// Slot 1 owns explicit slot-1 and unowned MD conversations; guests only own their own slot.
    #[test]
    fn own_conversation_state_guards_speech_and_choices() {
        assert!(owns_conversation_state(true, 1, 1, Some(4), false));
        assert!(!owns_conversation_state(true, 1, 1, Some(4), true));
        assert!(owns_conversation_state(true, 1, 1, Some(5), true));
        assert!(owns_conversation_state(true, 0, 1, Some(4), false));
        assert!(owns_conversation_state(true, 0, 1, Some(5), true));
        assert!(!owns_conversation_state(true, 0, 2, Some(4), false));
        assert!(!owns_conversation_state(true, 2, 1, Some(4), false));
        assert!(owns_conversation_state(true, 2, 2, Some(3), false));
        assert!(owns_conversation_state(true, 2, 2, Some(4), false));
        assert!(!owns_conversation_state(true, 2, 2, Some(4), true));
        assert!(owns_conversation_state(true, 2, 2, Some(5), true));
        assert!(!owns_conversation_state(true, 2, 2, Some(1), false));
        assert!(!owns_conversation_state(true, 2, 2, None, false));
        assert!(!owns_conversation_state(false, 1, 1, Some(5), true));
    }

    /// A menu cancel enters the guest's scope only when the UI has no other scope.
    #[test]
    fn end_scope_belongs_to_the_last_setup() {
        assert_eq!(end_scope(0, 0, true, 3), 0);
        assert_eq!(end_scope(1, 0, true, 3), 0);
        assert_eq!(end_scope(2, 2, true, 3), 1);
        assert_eq!(end_scope(3, 0, true, 3), 2);
        assert_eq!(end_scope(2, 3, true, 3), 3);
        assert_eq!(end_scope(2, 0, false, 3), 0);
        assert_eq!(end_scope(4, 0, true, 3), 0);
    }

    /// Standing up is blocked only for the conversation's owner (or an unowned/unarmed busy manager).
    #[test]
    fn blocks_stand_respects_owner_and_state() {
        // Idle or unreadable never blocks any slot.
        assert!(!blocks_stand_decision(true, 1, 1, true, 1));
        assert!(!blocks_stand_decision(true, 2, 2, true, 1));
        assert!(!blocks_stand_decision(false, 0, 1, true, 1));
        assert!(!blocks_stand_decision(true, 2, 2, false, 6));
        // Slot 2 owns conversation (active speech state 4 and suspended menu state 6): blocks 2 only.
        assert!(!blocks_stand_decision(true, 2, 1, true, 4));
        assert!(blocks_stand_decision(true, 2, 2, true, 4));
        assert!(!blocks_stand_decision(true, 2, 3, true, 4));
        assert!(!blocks_stand_decision(true, 2, 1, true, 6));
        assert!(blocks_stand_decision(true, 2, 2, true, 6));
        assert!(!blocks_stand_decision(true, 2, 3, true, 6));
        // Slot 1 owns conversation: blocks 1 only.
        assert!(blocks_stand_decision(true, 1, 1, true, 5));
        assert!(!blocks_stand_decision(true, 1, 2, true, 5));
        assert!(blocks_stand_decision(true, 1, 1, true, 6));
        assert!(!blocks_stand_decision(true, 1, 2, true, 6));
        // Unowned or unarmed busy conversation blocks conservatively as stock X4 does.
        assert!(blocks_stand_decision(true, 0, 1, true, 5));
        assert!(blocks_stand_decision(true, 0, 2, true, 5));
        assert!(blocks_stand_decision(false, 2, 1, true, 5));
        assert!(blocks_stand_decision(false, 1, 2, true, 5));
    }
}
