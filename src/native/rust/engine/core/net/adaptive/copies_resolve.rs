//! Forwarding: how far past F (the newest confirmed tick) a tick may run on the relay's forwarded copies, whether
//! a tick can run on them now and with which inputs, and F's advance as permits confirm ticks.
use core::ffi::{c_char, c_int};

use super::c_api::{clients, own_slot, report_blob, report_holds};
use super::reports_write::newest_k;
use super::schedule_resolve::{is_quiet, lag_of, next_source};
use super::state::STATE;
use super::types::{FWD_RING, RING, Run};

/// Where one slot's input for a tick run on copies comes from.
#[derive(Clone, Copy)]
enum Input {
    /// This client's own sealed report.
    Own,
    /// A dropped slot: the empty text.
    Dropped,
    /// The relay's forwarded copy.
    Copy,
}

/// Marks `tick` confirmed and moves F over every confirmed tick after it (C's adapt_confirm).
pub fn confirm(tick: u64) {
    if tick <= STATE.final_tick.get() {
        return;
    }
    STATE.confirmed.set_at((tick % RING as u64) as usize, tick.wrapping_add(1));
    loop {
        let last = STATE.final_tick.get();
        if STATE.confirmed.at((last.wrapping_add(1) % RING as u64) as usize) != last.wrapping_add(2) {
            break;
        }
        STATE.final_tick.set(last.wrapping_add(1));
    }
}

/// m: how far past F a tick may run on copies (C's adapt_fwd_window; the relay takes reports that far past its
/// newest permit). 0 without forwarding, before the plan, or after a change while the pilot delay does not follow.
pub fn window() -> u64 {
    let epoch = STATE.epoch.get();
    if STATE.forward.get() == 0 || epoch == 0 || (epoch != 1 && STATE.follows.get() == 0) {
        return 0;
    }
    u64::from(STATE.forward_top.get()).saturating_sub(newest_k()) // the rings hold k+1+m reports
}

/// The proposal tick whose report brings the permit of a tick run on copies (a gap's: the one before its cursor; C's
/// adapt_brought_by).
pub fn brought_by(ran: &Run) -> u64 {
    if ran.gap != 0 { ran.source.wrapping_sub(1) } else { ran.source }
}

/// The first step a report does not free: the relay frees every one before its next source's own.
fn frees_to(tick: u64) -> u64 {
    let source = next_source(tick);
    source.wrapping_add(u64::from(lag_of(source)))
}

/// Forwarding: the oldest report still needed (C's adapt_oldest_needed). It brings the permit of F+1 (again, when lost),
/// and this client checks it against that report.
pub fn oldest_needed() -> u64 {
    // The quiet ticks before it free no permit, so none tells that the relay has their reports, and it takes no later
    // one without them. An F+1 that has not run: any delay reaches back kmax at most (the newest two entries say less:
    // a third may be known while steps of the first delay still wait), and the first report from there on that frees it
    // is the one: every report sent again goes to all the others too.
    let last = STATE.final_tick.get();
    let next = last.wrapping_add(1);
    let ran = STATE.runs.with_mut(|runs| {
        let ran = &runs[(next % RING as u64) as usize];
        (ran.used != 0 && ran.tick == next).then(|| brought_by(ran))
    });
    let mut tick = ran.unwrap_or_else(|| {
        let mut tick = last.saturating_sub(u64::from(STATE.kmax.get()));
        while tick < last && frees_to(tick) <= next {
            tick += 1;
        }
        tick
    });
    while tick != 0 && is_quiet(tick - 1) {
        tick -= 1;
    }
    tick
}

/// Whether `tick`, once run, leaves that report in the ring (C's adapt_in_ring): a tick further on waits, its own
/// permit held or not.
pub fn in_ring(tick: u64) -> bool {
    if STATE.forward.get() == 0 || STATE.epoch.get() == 0 || tick < oldest_needed().wrapping_add(RING as u64)
    {
        return true;
    }
    STATE.ring_waits.bump();
    false
}

/// Whether tick `want` can run on copies now (C's adapt_fwd_ready): 1, 2 for a gap of the schedule (no inputs), or
/// 0. With `out_run`, the inputs in slot order are written into that run slot's blobs as C writes `out`.
pub fn ready_on_copies(want: u64, out_run: Option<usize>) -> c_int {
    let m = window();
    let c = STATE.cursor.get();
    if m == 0 || want > STATE.final_tick.get().wrapping_add(m) {
        return 0;
    }
    let apply = c.wrapping_add(u64::from(lag_of(c)));
    if apply > want && STATE.epoch.get() > 1 && want > 1 && c != 0 {
        if let Some(run) = out_run {
            for i in 0..clients() as usize {
                STATE.runs.with_mut(|runs| runs[run].blobs[i][0] = 0);
            }
        }
        return 2;
    }
    if apply != want {
        return 0;
    }
    let report = (c % RING as u64) as usize;
    let copies = (c % u64::from(FWD_RING)) as usize;
    if !report_holds(report, c) {
        return 0;
    }
    let mut i: u32 = 0;
    while i < clients() {
        let input = if i + 1 == own_slot() {
            Input::Own
        } else if STATE.dropped_mask.get().wrapping_shr(i) & 1 != 0 {
            Input::Dropped
        } else if copy_held(copies, c, i) {
            Input::Copy
        } else {
            return 0;
        };
        if let Some(run) = out_run {
            write_input(run, i as usize, input, report, copies);
        }
        i += 1;
    }
    1
}

/// Whether the copies slot holds slot i+1's copy of proposal tick c.
fn copy_held(copies: usize, c: u64, i: u32) -> bool {
    STATE.copies.with_mut(|all| {
        let f = &all[copies];
        f.used != 0 && f.source == c && f.have.wrapping_shr(i) & 1 != 0
    })
}

/// Writes slot i's input into the run slot `run` (C's memcpy of strlen + 1 bytes).
fn write_input(run: usize, i: usize, input: Input, report: usize, copies: usize) {
    match input {
        Input::Own => {
            let blob = report_blob(report);
            STATE.runs.with_mut(|runs| copy_bytes(&mut runs[run].blobs[i], blob));
        }
        Input::Dropped => STATE.runs.with_mut(|runs| runs[run].blobs[i][0] = 0),
        Input::Copy => STATE.copies.with_mut(|all| {
            STATE.runs.with_mut(|runs| copy_row(&mut runs[run].blobs[i], &all[copies].blobs[i]))
        }),
    }
}

/// Copies `text` and its 0 into the start of `to` (C's memcpy of strlen + 1 bytes); the rest of `to` is left.
pub fn copy_bytes(to: &mut [c_char], text: &[u8]) {
    for (byte, &from) in to.iter_mut().zip(text) {
        *byte = from as c_char;
    }
    to[text.len()] = 0;
}

/// Copies a 0-terminated row into the start of `to`, its 0 included (C's memcpy of strlen + 1 bytes).
pub fn copy_row(to: &mut [c_char], from: &[c_char]) {
    let length = text_of(from).len();
    to[..=length].copy_from_slice(&from[..=length]);
}

/// The text of a 0-terminated row, without its 0.
pub fn text_of(row: &[c_char]) -> &[c_char] {
    let end = row.iter().position(|&c| c == 0).unwrap_or(row.len());
    &row[..end]
}
