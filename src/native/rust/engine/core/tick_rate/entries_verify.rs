//! A permit's entry against the entries held (receive time, the main thread).
use core::ffi::c_uint;

use x4::CText;

use super::c_api::{tick_hz, tick_hz_valid};
use super::state::{STATE, held, hold};
use super::types::{Entry, RING, STOP_REASON};

/// Stops the session with `why` (TRATE_STOP_REASON).
fn stop(why: CText) -> c_uint {
    STATE.why.set(why);
    STOP_REASON
}

/// Checks a permit's entry (`completed`: the last step this client ran): 0 when held or adopted, else the stop
/// reason with `why` set (C's trate_note).
pub fn note(entry: &Entry, completed: u64) -> c_uint {
    if entry.epoch == 0 {
        return 0;
    }
    if STATE.armed.get() == 0 {
        return stop(CText::of(c"not_armed"));
    }
    if !tick_hz_valid(entry.hz)
        || entry.hz < STATE.min_hz.get()
        || entry.hz > STATE.max_hz.get()
        || entry.start == 0
    {
        return stop(CText::of(c"entry_invalid"));
    }
    STATE.entries_seen.bump();
    if entry.epoch <= STATE.epoch.get() && STATE.fresh.get() == 0 {
        return check_copy(entry);
    }
    if STATE.fresh.get() != 0 {
        STATE.fresh.set(0);
        if entry.start <= completed {
            // In force at the joiner's first step: it must be the rate its package holds.
            if entry.hz != tick_hz() {
                return stop(CText::of(c"join_rate"));
            }
            hold(*entry);
            STATE.epoch.set(entry.epoch);
            STATE.pending.set(0);
            return 0;
        }
    } else {
        if entry.epoch != STATE.epoch.get().wrapping_add(1) {
            return stop(CText::of(c"epoch"));
        }
        if STATE.pending.get() != 0 {
            return stop(CText::of(c"in_flight"));
        }
        if entry.start <= completed {
            return stop(CText::of(c"entry_late"));
        }
    }
    hold(*entry);
    STATE.epoch.set(entry.epoch);
    STATE.pending.set(1);
    0
}

/// An older permit's copy of an entry already held: equal to the ring's, or the stop (the ring keeps RING epochs).
fn check_copy(entry: &Entry) -> c_uint {
    if STATE.epoch.get() - entry.epoch < RING as u64 {
        let kept = held(entry.epoch);
        if kept.epoch != entry.epoch {
            return 0; // a joiner never held it (its first entry was a later one)
        }
        if kept.start != entry.start || kept.hz != entry.hz {
            return stop(CText::of(c"entry_copy"));
        }
        STATE.copies.bump();
    }
    0
}

/// Hot-join (X4MJ JOIN_SEC_ADAPT): snapshot live dynamic tick-rate state at save tick T (C's trate_join_snapshot).
pub fn join_snapshot(epoch: &mut u64, start: &mut u64, hz: &mut c_uint, armed: &mut i32, pending: &mut i32) {
    let ep = STATE.epoch.get();
    *armed = i32::from(STATE.armed.get() != 0);
    *pending = i32::from(STATE.pending.get() != 0);
    *hz = tick_hz();
    *epoch = ep;
    *start = if ep != 0 { held(ep).start } else { 0 };
}

/// Hot-join admission: restore live dynamic tick-rate epoch at save tick T (C's trate_join_adopt).
pub fn join_adopt(epoch: u64, start: u64, hz: c_uint, pending: i32) -> bool {
    if STATE.armed.get() == 0 || !tick_hz_valid(hz) || hz < STATE.min_hz.get() || hz > STATE.max_hz.get() {
        return false;
    }
    if epoch == 0 {
        STATE.epoch.set(0);
        STATE.pending.set(0);
        STATE.fresh.set(0);
        return true;
    }
    if start == 0 {
        return false;
    }
    STATE.pending.set(0);
    STATE.fresh.set(0);
    // A change on its way: `hz` is step T's rate, not the one it brings. Every permit up to its step
    // carries it whole, and it is taken from there as the others took it.
    if pending != 0 {
        STATE.epoch.set(epoch - 1);
        return true;
    }
    hold(Entry { epoch, start, hz });
    STATE.epoch.set(epoch);
    true
}
