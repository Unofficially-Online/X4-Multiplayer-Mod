//! An MD start action may only queue a request. Match the next unowned start to the frame that queued it.
use x4::c::Opaque;
use x4::hook::Code;
use x4::{Address, os};

use super::c_api;
use super::state::{STATE, bump, clear};
use super::types::MD_PENDING;
use super::waiting_talks;

/// An active secondary frame wins over a pending mark. A queued mark is valid through its last tick.
fn select(slot: u32, slots: u32, pending: u32, tick: u64, now: u64) -> u32 {
    if !(2..=slots).contains(&slot) && pending != 0 && now <= tick.wrapping_add(MD_PENDING) {
        pending
    } else {
        slot
    }
}

/// The player of the talk that begins, 0 nobody, and the name one of ours was kept under. With the waiting talks kept:
/// one of ours is its own player's (one that is nobody's stays nobody's), any other the player's whose frame runs.
pub fn owner(slot: u32) -> (u32, Option<u32>) {
    let slots = c_api::player_slots();
    let marked = select(slot, slots, STATE.pending.get(), STATE.pending_tick.get(), c_api::issued());
    let framed = if (2..=slots).contains(&slot) { slot } else { 0 };
    let before = if (2..=slots).contains(&marked) { marked } else { 0 };
    if waiting_talks::on() {
        let named = waiting_talks::begin(waiting_talks::manager(), before);
        return (named.unwrap_or(framed), named);
    }
    (before, None)
}

/// X4 executes the action exactly once. Only a changed request vector updates or clears the mark.
pub fn execute(action: Opaque, state: Opaque, frame: Opaque) -> u64 {
    let manager = waiting_talks::manager();
    let line = waiting_talks::before(manager);
    let end = c_api::queue_end(manager);
    let original = STATE.start_original.get().expect("cvo_start_original");
    let result = original(action, state, frame);
    if STATE.armed.get() == 0 || manager.is_null() || os::thread_id() != c_api::ui_thread() {
        return result;
    }
    let slot = c_api::show_slot();
    waiting_talks::queue(&line, manager, slot);
    if c_api::queue_end(manager) != end {
        mark(slot);
    }
    result
}

/// A request that a script made has gone into the queue: it is the player's in `slot`.
fn mark(slot: u32) {
    let valid = (2..=c_api::player_slots()).contains(&slot);
    STATE.pending.set(if valid { slot } else { 0 });
    STATE.pending_tick.set(c_api::issued());
    if valid {
        bump(&STATE.md_queued);
    }
}

/// Shared sectors put a talk that was told to every PC into X4's line by themselves (perf::sector_owner::talks): they have
/// the line noted before it.
pub fn told() {
    let manager = if STATE.armed.get() != 0 { waiting_talks::manager() } else { Address::NULL };
    waiting_talks::note(manager);
}

/// The told talk has gone into the queue: it is the player's in `slot`.
pub fn queued(slot: u32) {
    if STATE.armed.get() == 0 {
        return;
    }
    waiting_talks::queue_noted(waiting_talks::manager(), slot);
    mark(slot);
}

/// Install only if the Execute slot still holds the pinned function. Frame attribution works independently.
pub fn arm() {
    STATE.manager.set(c_api::manager_native().as_c_fn());
    STATE.pending.set(0);
    STATE.pending_tick.set(0);
    clear(&STATE.md_queued);
    waiting_talks::reset(waiting_talks::asked());
    let at = c_api::image_base();
    if c_api::start_pins(at) != 0 {
        install(at);
    }
}

/// Replace the observed slot with the action wrapper.
pub fn install(at: Address) -> bool {
    let original = c_api::start_word(at);
    STATE.start_original.set(original.as_c_fn());
    if !c_api::entry_swap(c_api::start_entry(at), original, c_api::start_hook()) {
        return false;
    }
    STATE.start_installed.set(1);
    true
}

/// A changed slot is a session failure when the optional action was installed.
pub fn intact(at: Address) -> bool {
    STATE.start_installed.get() == 0 || c_api::start_word(at) == c_api::start_hook()
}

/// Restore the original only while the slot is ours. Any pending request expires at stop.
pub fn restore(at: Address) {
    if STATE.start_installed.get() != 0 {
        let original = STATE.start_original.get().map_or(Address::new(0), |f| Code::of(f).address());
        if c_api::entry_swap(c_api::start_entry(at), c_api::start_hook(), original) {
            STATE.start_installed.set(0);
        }
    }
    STATE.pending.set(0);
    waiting_talks::reset(false);
}

/// The action and the start need not run in the same frame.
#[cfg(test)]
mod tests {
    use super::*;

    /// The current frame takes precedence. Older marks cannot reassign a later conversation.
    #[test]
    fn pending_window() {
        assert_eq!(select(0, 8, 2, 100, 100 + MD_PENDING), 2);
        assert_eq!(select(0, 8, 2, 100, 101 + MD_PENDING), 0);
        assert_eq!(select(3, 8, 2, 100, 100), 3);
        assert_eq!(select(1, 8, 2, 100, 100), 2);
        assert_eq!(select(0, 8, 0, 100, 100), 0);
    }
}
