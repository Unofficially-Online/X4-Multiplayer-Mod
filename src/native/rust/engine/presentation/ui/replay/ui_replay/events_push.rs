//! The capture: whether a call is this client's own UI, and this client's event queue (C's ui_replay/capture.h).
use x4::{Ordering, os};

use super::c_api;
use super::refusals_note;
use super::state::STATE;
use super::types::{EVENT_FIT, QUEUE};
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

/// Queue one event of this client's slot, in call order (C's uirep_push); false = refused, nothing queued.
pub fn push(code: u32, data: &[u8]) -> bool {
    c_api::build_before_push(code);
    // the capture window: from the stock capture's start to the pilot's stop (read only when asked, as C)
    let live = || {
        let issued = c_api::stats_issued();
        c_api::capture_start() != 0 && issued >= c_api::capture_start() && issued <= c_api::pilot_stop()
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
