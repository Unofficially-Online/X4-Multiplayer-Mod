//! The activity starts and stops X4 runs (StartPlayerActivity, StopPlayerActivity and the action handler all end in
//! the two hooked functions): slot k's scope goes to the adapter, a local phase becomes an event, anything else
//! runs; the diagnostics rows of the last starts and stops with their callers (C's ui_replay/travel.h).
use core::ffi::c_char;

use x4::guard::{self, Filter, FrameWalk};
use x4::{Address, CText, Ordering, Row, os};

use super::state::STATE;
use super::types::{
    ACT_FRAMES, ACT_ROWS, ACTIVITY_MAX, ACTIVITY_SCAN_LONG, ACTIVITY_SCAN_MODE, ACTIVITY_SETA,
    ACTIVITY_TRAVEL, op,
};
use super::{activities_adapt, c_api, events_push, refusals_note, routes_walk};
use crate::perf::sector_owner::menu_word;

/// Whether slot `slot` may start (or stop) `activity` (C's uirep_activity_valid).
pub fn activity_valid(slot: u32, activity: i32, stop: bool) -> bool {
    if activity == ACTIVITY_TRAVEL {
        return true;
    }
    // SETA starts only with session/seta (every player asks, the gate sets one speed); else nobody's
    if activity == ACTIVITY_SETA && !stop && !c_api::seta_armed() {
        return false;
    }
    // slots 2+: the adapter has travel, the long-range scan with scan_long, the scan mode with scan_mode, SETA
    // with seta
    if slot >= 2 {
        return (activity == ACTIVITY_SCAN_LONG && c_api::scan_long_armed())
            || (activity == ACTIVITY_SCAN_MODE && c_api::scan_mode_armed())
            || (activity == ACTIVITY_SETA && c_api::seta_armed());
    }
    activity >= if stop { 0 } else { 1 } && activity <= ACTIVITY_MAX
}

/// Note a start or stop and the image return addresses above it in the diagnostics ring (C's uirep_act_note).
#[inline(always)]
pub fn act_note(kind: c_char, code: u32, activity: i32) {
    let travel = &STATE.travel;
    let at = (travel.act_head.get() % ACT_ROWS as u32) as usize;
    travel.act_head.set(travel.act_head.get().wrapping_add(1));
    let mut row = travel.act_rows.at(at);
    row.tick = c_api::stats_issued();
    row.kind = kind;
    row.what = code.wrapping_mul(16).wrapping_add((activity & 15) as u32);
    row.scope = c_api::scope_slot();
    row.count = 0;
    travel.act_rows.set_at(at, row);
    let base = c_api::pnat_base();
    if base.is_null() {
        return;
    }
    // the walk starts in this function's frame (C's RtlCaptureContext here); a fault ends it with no frames
    let walk = FrameWalk::here();
    let listed = guard::catch(Filter::AccessViolation, move || {
        let mut frames = [0u32; ACT_FRAMES];
        let count = routes_walk::unwind(walk, base, &mut frames);
        (count, frames)
    });
    if let Ok((count, frames)) = listed {
        row.frames[..count].copy_from_slice(&frames[..count]);
        row.count = count as u32;
        travel.act_rows.set_at(at, row);
    }
}

/// The diagnostics rows as text: " act=tick:kind:what:scope:frame,frame;..." (C's uirep_act_text); 0 when it did
/// not fit.
pub fn act_text(row: &mut Row<'_>, capacity: usize) -> i32 {
    let travel = &STATE.travel;
    let head = travel.act_head.get();
    let first = head.saturating_sub(ACT_ROWS as u32);
    let mut i = first;
    while i < head && row.len() < capacity {
        let act = travel.act_rows.at((i % ACT_ROWS as u32) as usize);
        row.append_text(if i == first { " act=" } else { ";" });
        row.append_u64(act.tick).append_text(":").append_char(act.kind as u8).append_text(":");
        row.append_hex(act.what).append_text(":").append_uint(act.scope).append_text(":");
        let mut j = 0;
        while j < act.count as usize && j < ACT_FRAMES && row.len() < capacity {
            row.append_text(if j != 0 { "," } else { "" }).append_hex(act.frames[j]);
            j += 1;
        }
        i += 1;
    }
    let n = row.len();
    if n > 0 && n < capacity { n as i32 } else { 0 }
}

/// A start or stop of this client's own UI: an event of its slot, or a refusal (C's uirep_activity_capture).
fn activity_capture(code: u32, activity: i32, flag: u8) {
    act_note(b'c' as c_char, code, activity);
    if !activity_valid(c_api::own_slot(), activity, code == op::ACTIVITY_STOP) {
        refusals_note::note(refusals_note::op_name(code), CText::of(c"activity"));
        return;
    }
    if code == op::ACTIVITY_START && activity == ACTIVITY_SETA && c_api::seta_start_kept() {
        return; // sector loading on: X4 refuses the start for something in this PC's world
    }
    if activity == ACTIVITY_TRAVEL {
        menu_word::pressed(code == op::ACTIVITY_START);
    }
    events_push::push(code, &[activity as u8, u8::from(flag != 0)]);
}

/// The scope slot (2..N) when this runs inside one on the UI thread (C's uirep_scope_of_thread).
fn scope_of_thread() -> Option<u32> {
    let k = c_api::scope_slot();
    (k >= 2 && os::thread_id() == c_api::ui_thread()).then_some(k)
}

/// X4's activity start (the hook's body; C's uirep_activity_start).
pub fn activity_start(owner: Address, activity: i32, flag: u8) {
    if let Some(k) = scope_of_thread() {
        activities_adapt::adapter_start(k, activity);
        return;
    }
    if events_push::capture_now() {
        activity_capture(op::ACTIVITY_START, activity, flag);
        return;
    }
    if STATE.replaying.load(Ordering::SeqCst) == 0 {
        act_note(b's' as c_char, op::ACTIVITY_START, activity);
    }
    STATE.passed.fetch_add(1, Ordering::SeqCst);
    c_api::x4_activity_start(owner, activity, flag);
}

/// X4's activity stop (the hook's body; C's uirep_activity_stop).
pub fn activity_stop(owner: Address, activity: i32, flag: u8) {
    if let Some(k) = scope_of_thread() {
        activities_adapt::adapter_stop(k, activity);
        return;
    }
    if events_push::capture_now() {
        activity_capture(op::ACTIVITY_STOP, activity, flag);
        return;
    }
    if STATE.replaying.load(Ordering::SeqCst) == 0 {
        act_note(b's' as c_char, op::ACTIVITY_STOP, activity);
    }
    STATE.passed.fetch_add(1, Ordering::SeqCst);
    c_api::x4_activity_stop(owner, activity, flag);
}
