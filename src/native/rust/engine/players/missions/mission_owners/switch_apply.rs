//! Switching to an owner's scope: an owned cue's frame inside another slot's scope leaves that scope for its
//! owner's, and enters it again at its end.
use x4::CText;

use super::c_api;
use super::faction_apply::{faction_enter, faction_leave};
use super::state::{STATE, count};
use super::switch_rows_write;
use super::types::{FRAME_OUTER_SHIFT, FRAME_SLOT_BITS, FRAME_SWITCH_FACTION, SLOTS_U32};

/// Why slot j's scope may not be left for a frame of slot k's (k 1: no scope after it), None when it may.
fn refusal(j: u32, k: u32) -> Option<&'static core::ffi::CStr> {
    if STATE.switch_on.get() == 0 {
        Some(c"off")
    } else if !(2..=SLOTS_U32).contains(&j) || j == k {
        Some(c"scope")
    } else if c_api::slot_player(j).is_null() {
        Some(c"scope_player")
    } else if c_api::presentation_open() != 0 {
        Some(c"presentation")
    } else if c_api::slot_frame_thread() == 0 {
        Some(c"thread")
    } else if k >= 2 && (k > SLOTS_U32 || c_api::slot_player(k).is_null() || c_api::slot_length(k) == 0) {
        Some(c"owner_player")
    } else {
        None
    }
}

/// Suspend slot j's open faction on a cross-slot switch so the inner frame does not run under slot j's company.
fn suspend_outer_faction(j: u32, open: u32, leave: impl FnOnce(u32)) -> u32 {
    if j != 0 && open == j {
        leave(j);
        FRAME_SWITCH_FACTION
    } else {
        0
    }
}

/// Re-enter slot j's faction when returning from a cross-slot switch that suspended it.
fn restore_outer_faction(code: u32, j: u32, enter: impl FnOnce(u32) -> bool) {
    if code & FRAME_SWITCH_FACTION != 0 {
        let _ = enter(j);
    }
}

/// Leave slot j's scope (and its open faction, if any) for a frame of slot k's; Some(flag) when left (mpp_switch_out).
pub fn switch_out(j: u32, k: u32) -> Option<u32> {
    if let Some(why) = refusal(j, k) {
        count(&STATE.counts.switch_refused);
        switch_rows_write::log_row(k, j, CText::of(why));
        return None;
    }
    // Refused, or left with a mismatch (counted there): back in j as it was.
    if c_api::slot_switch_leave(j) == 0 {
        if c_api::scope_slot() == 0 && c_api::slot_switch_enter(j) == 0 {
            count(&STATE.counts.switch_back_fails);
        }
        count(&STATE.counts.switch_refused);
        switch_rows_write::log_row(k, j, CText::of(c"leave"));
        return None;
    }
    let sw_faction = suspend_outer_faction(j, STATE.faction_open.get(), faction_leave);
    count(&STATE.counts.switched);
    switch_rows_write::log_row(k, j, CText::of(c"switched"));
    Some(sw_faction)
}

/// The frame ends: the scope (and outer faction, if any) it left is entered again (mpp_switch_back).
pub fn switch_back(code: u32) {
    let j = (code >> FRAME_OUTER_SHIFT) & FRAME_SLOT_BITS;
    if j != 0 && c_api::scope_slot() == 0 && c_api::slot_switch_enter(j) != 0 {
        restore_outer_faction(code, j, faction_enter);
        return;
    }
    count(&STATE.counts.switch_back_fails);
}

/// Cross-slot switches must suspend and restore an outer split-company faction, and stay a no-op when none is open.
#[cfg(test)]
mod tests {
    use super::{FRAME_OUTER_SHIFT, FRAME_SWITCH_FACTION, restore_outer_faction, suspend_outer_faction};

    /// Leaving slot 2 with slot 2's faction open suspends it and marks the frame code for restoration.
    #[test]
    fn suspends_and_restores_matching_outer_faction() {
        let mut left = 0u32;
        let flag = suspend_outer_faction(2, 2, |slot| left = slot);
        assert_eq!(left, 2);
        assert_eq!(flag, FRAME_SWITCH_FACTION);
        let mut entered = 0u32;
        restore_outer_faction((2 << FRAME_OUTER_SHIFT) | flag, 2, |slot| {
            entered = slot;
            true
        });
        assert_eq!(entered, 2);
    }

    /// Co-op mode (no open faction) or a mismatched open faction must not touch faction state.
    #[test]
    fn leaves_unopened_or_other_faction_alone() {
        for (j, open) in [(2, 0), (2, 3), (0, 0)] {
            let mut left = 0u32;
            let flag = suspend_outer_faction(j, open, |slot| left = slot);
            assert_eq!(left, 0);
            assert_eq!(flag, 0);
            let mut entered = 0u32;
            restore_outer_faction((j << FRAME_OUTER_SHIFT) | flag, j, |slot| {
                entered = slot;
                true
            });
            assert_eq!(entered, 0);
        }
    }
}
