//! Replayed calls of a slot (ui_missions, ui_replay, ui_build, conversation_owner): inside slot k's scope and
//! faction for the call; every per-call state is reset at its end.
use x4::CText;

use super::c_api;
use super::faction_apply::{faction_enter, faction_leave};
use super::state::{STATE, count};
use super::types::SLOTS_U32;

/// If presentation is open, pause it before entering a simulation scope and put it back on refusal.
pub fn begin(k: u32, why: CText) -> Option<bool> {
    let paused = c_api::presentation_open() != 0
        && c_api::scope_slot() == 0
        && c_api::slot_frame_thread() != 0
        && c_api::presentation_pause() != 0;
    if paused {
        count(&STATE.counts.pres_paused);
    }
    entered(paused, c_api::slot_scope_begin(k, why) != 0, resume)
}

/// A failed entry restores presentation immediately. A successful one transfers that duty to leave.
fn entered(paused: bool, ok: bool, restore: impl FnOnce()) -> Option<bool> {
    if !ok && paused {
        restore();
    }
    ok.then_some(paused)
}

/// Reopen this client's presentation after the scope has closed, even on a failed leave.
pub fn resume() {
    let c = &STATE.counts;
    count(if c_api::presentation_resume() != 0 { &c.pres_resumed } else { &c.pres_resume_failed });
}

/// A replayed call of slot k: true inside slot k's scope now (call_leave after the call), false refused
/// (mpp_call_enter).
pub fn call_enter(k: u32) -> bool {
    if c_api::armed() == 0
        || !(2..=SLOTS_U32).contains(&k)
        || c_api::slot_player(k).is_null()
        || c_api::scope_slot() != 0
        || c_api::reentry_clear() == 0
    {
        count(&STATE.counts.call_refused);
        return false;
    }
    let Some(lent) = begin(k, CText::of(c"mission_call")) else {
        count(&STATE.counts.call_refused);
        return false;
    };
    STATE.call_lent.set(lent);
    faction_enter(k);
    count(&STATE.counts.calls);
    true
}

/// The call is over: its scope and faction close, and every per-call state is reset (mpp_call_leave).
pub fn call_leave(k: u32) -> bool {
    STATE.generating.set(0);
    STATE.depth.set(0);
    STATE.story_slot.set(0);
    STATE.story_key.set(0);
    STATE.story_missed.set(0);
    faction_leave(k); // the call's own; a frame's inside it closed with that frame
    let left = c_api::scope_slot() == k && c_api::slot_leave(k) != 0;
    if STATE.call_lent.get() {
        STATE.call_lent.set(false);
        resume();
    }
    if !left {
        count(&STATE.counts.leave_failed);
        return false;
    }
    true
}

/// The presentation duty must survive a successful entry and unwind immediately on refusal.
#[cfg(test)]
mod tests {
    use super::entered;

    /// Exercise both outcomes with and without an outstanding pause.
    #[test]
    fn restore_once_on_failed_entry() {
        for paused in [false, true] {
            let mut restored = 0;
            assert_eq!(entered(paused, true, || restored += 1), Some(paused));
            assert_eq!(restored, 0);
            assert_eq!(entered(paused, false, || restored += 1), None);
            assert_eq!(restored, i32::from(paused));
        }
    }
}
