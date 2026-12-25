//! The focus rule (C: pilot_stock/focus_keys.h): two windows on one PC: keyboard and mouse only reach the window
//! with the focus, a pad may reach both. A control that engages is recorded only with the focus (a release
//! always, so nothing stays held); scripted input does not come through here.
//! What X4 hands over counts as in X4 alone, unless another X4 is in front (`takes`). The cursor is not handed over, it is
//! read behind another window too, so it asks for the focus itself (`focused`).
use core::sync::atomic::Ordering::Relaxed;

use x4::os::{self, Front};

use super::state::STATE;
use super::types::{KIND_ACTION, KIND_RANGE, KIND_STATE};

/// The cursor and the aim are this client's; a test forces it (pstk_focus_forced: 1 focused, -1 not, 0 the real
/// window) (C: pstk_focused).
pub fn focused() -> bool {
    let forced = STATE.focus_forced.get();
    if forced != 0 {
        return forced > 0;
    }
    os::front_window() == Front::Ours
}

/// A control of this kind that engages, just handed over by X4, counts (C: pstk_takes).
pub fn takes(kind: u32) -> bool {
    let forced = STATE.focus_forced.get();
    if forced != 0 {
        return forced > 0;
    }
    let front = os::front_window();
    if front != Front::Ours && front != Front::OtherX4 {
        let is_range = kind == u32::from(KIND_RANGE);
        let counter = if is_range { &STATE.front_ranges } else { &STATE.front_other };
        counter.fetch_add(1, Relaxed);
    }
    front != Front::OtherX4
}

/// X4's primary and secondary fire states and ranges (C: pstk_is_fire).
pub fn is_fire(kind: u32, id: i32) -> bool {
    if kind == u32::from(KIND_STATE) {
        return matches!(id, 0x18 | 0x19 | 0x30 | 0x31);
    }
    kind == u32::from(KIND_RANGE) && (0x11..=0x14).contains(&id)
}

/// Whether a value engages its control: an action, a state on, a range off zero; a release always runs (C:
/// pstk_engages).
pub fn engages(kind: u32, value: u32) -> bool {
    if kind == u32::from(KIND_ACTION) {
        return true;
    }
    if kind == u32::from(KIND_RANGE) {
        return f32::from_bits(value) != 0.0;
    }
    value != 0
}
