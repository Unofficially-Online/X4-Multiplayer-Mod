//! Taking a tick's inputs: the held permit, checked against this client's copy of the schedule, or (forwarding)
//! the forwarded copies before the permit comes. The inputs go to the gate's blob_inputs; the cursor moves on.
use super::c_api::{
    clients, completed_tick, copy_input, own_proposal_empty, pilot_drop_note, set_source, set_source_set,
    set_window_k,
};
use super::copies_resolve::{confirm, in_ring, ready_on_copies};
use super::entries_set::refuse;
use super::schedule_resolve::{is_quiet, lag_of, next_source};
use super::state::STATE;
use super::types::{FWD_RING, RING, STOP_PLAN, STOP_QUIET, STOP_SOURCE};

/// Whether the permit slot holds the permit of `tick`.
fn permit_held(slot: usize, tick: u64) -> bool {
    STATE.permits.with_mut(|permits| permits[slot].used != 0 && permits[slot].tick == tick)
}

/// Takes the inputs of `tick` (C's adapt_take): 1 taken, 0 not held, else the stop reason + 1.
pub fn take(tick: u64) -> u32 {
    let slot = (tick % RING as u64) as usize;
    if !in_ring(tick) {
        return 0;
    }
    if !permit_held(slot, tick) && ready_on_copies(tick, None) != 0 {
        return take_copies(slot, tick); // no permit yet: the forwarded copies
    }
    if !permit_held(slot, tick) {
        return 0;
    }
    if STATE.epoch.get() == 0 {
        refuse(c"no_plan");
        return STOP_PLAN + 1;
    }
    let cursor = STATE.cursor.get();
    let apply = cursor.wrapping_add(u64::from(lag_of(cursor)));
    let (gap, source, mask) = STATE.permits.with_mut(|permits| {
        let p = &permits[slot];
        (p.gap, p.source, p.mask)
    });
    if apply < tick || core::ffi::c_int::from(apply == tick) == gap || (gap == 0 && source != cursor) {
        refuse(c"source");
        return STOP_SOURCE + 1;
    }
    let dropped = STATE.dropped_mask.get();
    if (mask & dropped) != dropped {
        refuse(c"mask");
        return STOP_SOURCE + 1;
    }
    STATE.dropped_mask.set(mask);
    for i in 0..clients() {
        let blob = STATE.permits.with_mut(|permits| permits[slot].blobs[i as usize]);
        copy_input(i, &blob);
    }
    if gap != 0 {
        set_source_set(0);
        STATE.gaps.bump();
    } else {
        let mask = STATE.dropped_mask.get();
        if mask != 0 {
            pilot_drop_note(mask, cursor); // a dropped slot's rows stop with this proposal tick
        }
        advance_cursor(cursor);
    }
    STATE.permits.with_mut(|permits| permits[slot].used = 0);
    confirm(tick);
    1
}

/// Runs `tick` on the forwarded copies (the first branch of C's adapt_take): 1.
fn take_copies(slot: usize, tick: u64) -> u32 {
    ready_on_copies(tick, Some(slot));
    let cursor = STATE.cursor.get();
    let mask = STATE.dropped_mask.get();
    STATE.runs.with_mut(|runs| {
        let r = &mut runs[slot];
        r.tick = tick;
        r.source = cursor;
        r.mask = mask;
        r.used = 1;
    });
    let gap = ready_on_copies(tick, None) == 2;
    STATE.runs.with_mut(|runs| runs[slot].gap = core::ffi::c_int::from(gap));
    for i in 0..clients() {
        let blob = STATE.runs.with_mut(|runs| runs[slot].blobs[i as usize]);
        copy_input(i, &blob);
    }
    if gap {
        set_source_set(0);
        STATE.gaps.bump();
        STATE.copy_runs.bump();
        return 1;
    }
    STATE.copies.with_mut(|all| all[(cursor % u64::from(FWD_RING)) as usize].used = 0);
    advance_cursor(cursor);
    STATE.copy_runs.bump();
    1
}

/// The inputs of proposal tick `cursor` were taken: the source for s.inputs_tick, the window of them (hit claims
/// reconstruct the source as T-1-k) and the next non-quiet proposal tick.
fn advance_cursor(cursor: u64) {
    set_source(cursor);
    set_source_set(1);
    set_window_k(lag_of(cursor).wrapping_sub(1));
    STATE.cursor.set(next_source(cursor));
}

/// Whether `tick` can be taken now: its permit, or forwarded copies it can run on (C's adapt_held).
pub fn held(tick: u64) -> bool {
    let inputs = permit_held((tick % RING as u64) as usize, tick) || ready_on_copies(tick, None) != 0;
    inputs && in_ring(tick)
}

/// A proposal at a quiet tick stops the session before it is sealed (C's adapt_quiet_check): STOP_QUIET or 0.
pub fn quiet_check() -> u32 {
    if STATE.epoch.get() != 0 && !own_proposal_empty() && is_quiet(completed_tick()) {
        refuse(c"quiet_input");
        return STOP_QUIET;
    }
    0
}
