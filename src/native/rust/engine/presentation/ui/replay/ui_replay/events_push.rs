//! The capture: whether a call is this client's own UI, and this client's event queue (C's ui_replay/capture.h).
use x4::{Ordering, os};

use super::c_api;
use super::refusals_note;
use super::state::STATE;
use super::types::{EVENT_FIT, QUEUE, op};
use super::ui_scope::{self, Fence};
use crate::determinism::attention::view_points::c_api as view;

/// Whether this call runs in a client-local phase: the UI thread inside the UI's move, a presentation dispatch, the
/// presentation scope or a render slot, and not inside the claims' damage (C's uirep_local_phase).
pub fn local_phase() -> bool {
    if os::thread_id() != c_api::ui_thread() {
        return false;
    }
    let local = ui_scope::decide(Fence::Replay, c_api::ui_scope_open, |inside| {
        inside || view::dispatch_depth() > 0 || view::presentation_open() != 0 || view::render_in_slot() != 0
    });
    if !local {
        return false;
    }
    if c_api::hit_apply_depth() != 0 {
        // the claims' damage: the simulation's (determinism/physics/hit_native)
        c_api::hit_apply_stock_bump();
        return false;
    }
    true
}

/// Whether a captured call becomes an event now: not replaying, not stopped, a local phase (C's uirep_capture_now).
pub fn capture_now() -> bool {
    STATE.replaying.load(Ordering::SeqCst) == 0 && STATE.stopped.get() == 0 && local_phase()
}

/// Whether this client's slot may send events in this step: its input is live (`push` refuses, and says so, else).
pub(crate) fn is_live() -> bool {
    let issued = c_api::stats_issued();
    let start = c_api::capture_start();
    c_api::armed() && c_api::capturing() && start != 0 && issued >= start && issued <= c_api::pilot_stop()
}

/// gate.ui_replay_mute(slot, first): while a mod's Lua answers a script that `slot`'s PC answers for all, what it calls
/// here is taken and goes nowhere (0: no longer; -1: this PC gives the answer, and before its window opens its calls
/// wait). How many calls were taken so far, or made by the answer: a mod's next word waits for those. `first`: the answer
/// has run already, and this is the number of the first rule it made: the creates here are told that one and the next.
pub fn mute(slot: i32, first: u32) -> u32 {
    STATE.muted.set(slot);
    STATE.made.set(first);
    STATE.muted_calls.get()
}

/// The slot alone, for one call in the middle of an answer: the one before. The rules' numbers go on.
pub fn mute_slot(slot: i32) -> i32 {
    let was = STATE.muted.get();
    STATE.muted.set(slot);
    was
}

/// The slot whose PC gives the answer that is being given here too; 0: this PC speaks for itself.
pub fn answerer() -> u32 {
    u32::try_from(STATE.muted.get()).unwrap_or(0)
}

/// A create in an answer another PC gives: the number of the rule it made there; 0: that answer has not run yet.
pub fn take_made() -> u32 {
    let number = STATE.made.get();
    STATE.muted_creates.bump();
    STATE.made.set(if number > 0 { number.wrapping_add(1) } else { 0 });
    number
}

/// Rules made in calls taken here so far.
pub fn mute_creates() -> u32 {
    STATE.muted_creates.get()
}

/// Before this client's window opens, the stock capture's start (C's uirep_early).
pub(super) fn is_early() -> bool {
    let start = c_api::capture_start();
    start == 0 || c_api::stats_issued() < start
}

/// Queue one event of this client's slot, in call order (C's uirep_push); false = refused, nothing queued. Before the
/// window a mod's answer to the scripts (mute -1) waits in the queue: the mod says it once, at the load, and believes it
/// done.
pub fn push(code: u32, data: &[u8]) -> bool {
    if STATE.muted.get() > 0 {
        // another PC gives this answer: X4's script hears that one
        STATE.muted_calls.set(STATE.muted_calls.get().wrapping_add(1));
        return true;
    }
    c_api::build_before_push(code);
    // the capture window: from the stock capture's start to the pilot's stop (read only when asked, as C)
    let live = || {
        if is_early() { STATE.muted.get() != 0 } else { c_api::stats_issued() <= c_api::pilot_stop() }
    };
    let why = if !c_api::armed() || !c_api::capturing() {
        Some(c"not_capturing")
    } else if data.len() > EVENT_FIT {
        Some(c"too_long")
    } else if !live() {
        Some(c"not_live")
    } else {
        None
    };
    // a selection's order held for its batch (presentation/ui/menus/ui_bulk)
    let why = match why {
        None => match c_api::bulk_hold_push(code, data) {
            held if held > 0 => {
                STATE.captured.fetch_add(1, Ordering::SeqCst);
                return true;
            }
            held if held < 0 => Some(c"bulk_full"),
            _ => None,
        },
        refused => refused,
    };
    let why = match why {
        None if STATE.queue_count.get() as usize >= QUEUE => Some(c"queue_full"),
        other => other,
    };
    if let Some(why) = why {
        refusals_note::note(refusals_note::op_name(code), x4::CText::of(why));
        return false;
    }
    let at = queue_index(STATE.queue_head.get(), STATE.queue_count.get() as usize);
    let mut event = STATE.queue.at(at);
    event.op = code as u8;
    event.length = data.len() as u8;
    event.data[..data.len()].copy_from_slice(data);
    STATE.queue.set_at(at, event);
    STATE.queue_count.bump();
    STATE.captured.fetch_add(1, Ordering::SeqCst);
    if STATE.muted.get() < 0 && code != op::LUA_GLOBAL {
        STATE.muted_calls.set(STATE.muted_calls.get().wrapping_add(1));
    }
    true
}

/// Physical position of a pending input relative to the next call to send.
pub fn queue_index(head: u32, offset: usize) -> usize {
    (head as usize + offset) % QUEUE
}

/// A long selection may start anywhere in the ring and drain across many sections.
#[cfg(test)]
mod queue_tests {
    use super::*;

    /// The old limit must neither wrap early nor overwrite the first unsent event.
    #[test]
    fn span_full_selection() {
        assert_eq!(QUEUE, 8192);
        let mut seen = [false; QUEUE];
        let head = u32::try_from(QUEUE - 31).expect("the ring head fits its storage");
        for i in 0..seen.len() {
            let index = queue_index(head, i);
            assert!(!seen[index]);
            seen[index] = true;
        }
        assert_eq!(queue_index(head, 2048), 2017);
        assert_eq!(queue_index(head, seen.len()), QUEUE - 31);
    }
}
