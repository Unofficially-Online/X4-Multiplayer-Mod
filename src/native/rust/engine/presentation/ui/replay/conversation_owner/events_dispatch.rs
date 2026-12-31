//! One conversation event to one listener, inside the owner's scope with the generation open: MD's conversation
//! cues then see that player, and the instances they make are that player's. X4 calls it on the UI thread
//! through the four event vtables' dispatch slot (the wrappers cvo_dispatch_0..3).
use x4::c::Opaque;
use x4::os;

use super::c_api;
use super::state::{STATE, bump};
use super::types::{ENDED, FINISHED, GRACE};

/// The slot whose event is opening a menu, or zero outside a delivery.
pub fn event_slot() -> u32 {
    if STATE.armed.get() != 0 { STATE.event_slot.get() } else { 0 }
}

/// A player can claim an unowned start, never a later event or an existing conversation. Player 1 is only named
/// when the waiting talks are kept.
fn assignable(event: usize, owner: u32, slot: u32, slots: u32) -> bool {
    event == 0 && owner == 0 && (1..=slots).contains(&slot)
}

/// The owner is known before the started event enters the scope that delivers it.
fn take_md(i: usize) {
    if STATE.armed.get() == 0 || i != 0 || os::thread_id() != c_api::ui_thread() {
        return;
    }
    // Asked although somebody holds the talk: with the waiting talks kept this one has left the line.
    let (k, named) = super::starts_queue::owner(c_api::show_slot());
    let handed = super::waiting_talks::handed(named).is_some();
    if handed {
        bump(&STATE.waits_handed);
    }
    if super::waiting_talks::followed(named) {
        // Nobody's stays nobody's; the finished event of the one before came before this one.
        bump(&STATE.waits_followed);
        STATE.owner.set(0);
        STATE.owner_left_idle.set(0);
        STATE.alone.set(0);
    }
    if assignable(i, if handed { 0 } else { STATE.owner.get() }, k, c_api::player_slots()) {
        STATE.owner.set(k);
        STATE.owner_tick.set(c_api::issued());
        STATE.owner_left_idle.set(0);
        STATE.owner_grace.set(GRACE);
        STATE.alone.set(0);
        STATE.pending.set(0);
        bump(&STATE.md_taken);
    }
    STATE.waits_runs.set(true);
}

/// Event `i` dispatched in its owner's scope; X4's dispatch answers (cvo_dispatch).
pub fn dispatch(i: usize, event: Opaque, listener: Opaque, source: Opaque, time: f64) -> u64 {
    take_md(i);
    let armed = STATE.armed.get() != 0;
    let mut k = if armed { STATE.owner.get() } else { 0 };
    let mut entered = false;
    let mut opened = false;
    let ended = STATE.ended.get();
    // The ended one: X4 delivers its finished event a pass late.
    if armed
        && STATE.ends_on.get() != 0
        && i == FINISHED
        && ended != 0
        && c_api::issued() <= STATE.ended_tick.get().wrapping_add(ENDED)
    {
        k = ended;
        bump(&STATE.ended_dispatches);
    }
    bump(&STATE.dispatches);
    if k >= 2 && os::thread_id() == c_api::ui_thread() {
        let scope = c_api::scope_slot();
        if scope == k {
            bump(&STATE.inside);
            if !c_api::missions_generating() {
                opened = c_api::missions_generate(k);
            }
        } else if scope == 0 && c_api::missions_enter(k) {
            entered = true;
            bump(&STATE.scoped);
            c_api::missions_generate(k);
        } else {
            bump(&STATE.unscoped);
        }
    }
    let original = STATE.original.get()[i].expect("cvo_original");
    let previous = STATE.event_slot.get();
    if os::thread_id() == c_api::ui_thread() {
        STATE.event_slot.set(if k <= c_api::player_slots() { k } else { 0 });
    }
    let result = original(event, listener, source, time);
    STATE.event_slot.set(previous);
    if entered {
        if !c_api::missions_leave(k) {
            bump(&STATE.leave_failed);
        }
    } else if opened {
        c_api::missions_generate(0);
    }
    result
}

/// Ownership never migrates just because a new script frame is running.
#[cfg(test)]
mod tests {
    use super::assignable;

    /// The started event is index zero; nobody is no player.
    #[test]
    fn only_unowned_starts() {
        assert!(assignable(0, 0, 2, 8));
        assert!(assignable(0, 0, 8, 8));
        assert!(assignable(0, 0, 1, 8));
        assert!(!assignable(0, 0, 0, 8));
        assert!(!assignable(0, 0, 9, 8));
        assert!(!assignable(1, 0, 2, 8));
        assert!(!assignable(0, 3, 2, 8));
    }
}
