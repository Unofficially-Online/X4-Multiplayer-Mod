//! The permit parser: `NGGO|5|<token>|<slot>|<T>|<source or ->|<epoch>|<start>:<lag>:<pilot>|<mask>[~E.N.H]|<blob 1>|
//! ...|<blob N>`. Malformed or out-of-range fields are ignored (0); the checks then run in C's order, which decides
//! which stop a bad permit gives (102, 56, 193, 232, 190, 194, 114, 103).
use crate::core::net::wire::PERMIT_MAX;

use super::c_api::{
    STOP_AHEAD, STOP_CONFLICT, STOP_RATE_REFUSED, clients, decode_decimal, join_unsealed_ok, mark_permit_time,
    own_slot, permit_blobs, rate_field, rate_note, replay_on, report_blob, report_holds,
};
use super::copies_resolve::{confirm, copy_row, text_of};
use super::entries_set::{adopt, refuse};
use super::heads_encode::{encode_head, usable};
use super::schedule_resolve::entry;
use super::state::STATE;
use super::types::{
    ENTRIES, EPOCH_MAX, Entry, HEAD_BYTES, KMAX_MAX, PILOT_MAX, PREFIX_BYTES, RING, RateEntry,
    STOP_DROPPED, STOP_FORWARD, STOP_OWN_PROPOSAL, STOP_PLAN,
};

/// The own proposal a permit's own slot is checked against.
#[derive(Clone, Copy)]
pub enum OwnProposal {
    /// A gap permit carries no inputs: the empty text.
    Empty,
    /// Journal replay: wire's gate_proposal_any (any proposal passes).
    Any,
    /// The report sealed in this lookahead ring slot.
    Sealed(usize),
}

/// The fields of a permit's head, parsed.
struct Fields {
    /// The tick it permits.
    tick: u64,
    /// The proposal tick it carries (0 for a gap).
    source: u64,
    /// The epoch it names.
    epoch: u64,
    /// The entry of that epoch.
    start: u64,
    /// The entry's lag.
    lag: u64,
    /// The entry's pilot delay.
    pilot: u64,
    /// The drop mask.
    mask: u32,
    /// A gap permit (`-` for the source).
    gap: bool,
    /// The step-rate entry it carried.
    rate: RateEntry,
    /// The offset of the '|' before blob 1: the canonical prefix ends there.
    at: usize,
}

/// Reads one permit (C's adapt_permit_receive; None = NULL): 0 held, an identical copy, or ignored; else the stop
/// reason.
pub fn receive_permit(reply: Option<&[u8]>, completed: u64) -> u32 {
    let mut head = [0u8; HEAD_BYTES];
    let h = encode_head("NGGO", &mut head);
    let Some(reply) = reply else {
        return 0;
    };
    let Some(head) = usable(&head, h) else {
        return 0;
    };
    if reply.len() >= PERMIT_MAX as usize || reply.len() <= head.len() || reply[..head.len()] != *head {
        return 0;
    }
    let Some(fields) = decode_fields(reply, head.len()) else {
        return 0;
    };
    check_permit(reply, &fields, completed)
}

/// Parses the fields after the head (the first half of C's adapt_permit_receive): None when anything is malformed
/// or out of range.
fn decode_fields(reply: &[u8], mut at: usize) -> Option<Fields> {
    let length = reply.len();
    let mut tick = 0;
    at += some_digits(decode_decimal(&reply[at..], &mut tick))?;
    at = after(reply, at, b'|')?;
    let mut source = 0;
    let mut gap = false;
    if at < length && reply[at] == b'-' {
        gap = true;
        at += 1;
    } else {
        at += some_digits(decode_decimal(&reply[at..], &mut source))?;
    }
    let (mut epoch, mut start, mut lag, mut pilot) = (0, 0, 0, 0);
    at = after(reply, at, b'|')?;
    at += some_digits(decode_decimal(&reply[at..], &mut epoch))?;
    at = after(reply, at, b'|')?;
    at += some_digits(decode_decimal(&reply[at..], &mut start))?;
    at = after(reply, at, b':')?;
    at += some_digits(decode_decimal(&reply[at..], &mut lag))?;
    at = after(reply, at, b':')?;
    at += some_digits(decode_decimal(&reply[at..], &mut pilot))?;
    at = after(reply, at, b'|')?;
    let mask = decode_hex2(&reply[at..])?;
    at += 2;
    let mut rate = RateEntry::default();
    let rate_n = usize::try_from(rate_field(&reply[at..], &mut rate)).ok()?; // ~E.N.H after the mask
    at += rate_n;
    if at >= length || reply[at] != b'|' || !fields_in_bounds(lag, pilot, epoch) {
        return None;
    }
    Some(Fields { tick, source, epoch, start, lag, pilot, mask, gap, rate, at })
}

/// Permit numeric bounds: lag up to KMAX_MAX + 1 (25 for 120 Hz WAN), pilot <= PILOT_MAX, epoch <= EPOCH_MAX.
fn fields_in_bounds(lag: u64, pilot: u64, epoch: u64) -> bool {
    lag <= u64::from(KMAX_MAX) + 1 && pilot <= u64::from(PILOT_MAX) && epoch <= u64::from(EPOCH_MAX)
}

/// The position after the separator `c` at `at` (C's `at >= length || reply[at++] != c` refusal).
fn after(reply: &[u8], at: usize, c: u8) -> Option<usize> {
    (at < reply.len() && reply[at] == c).then_some(at + 1)
}

/// The digits a decimal used, None for none.
fn some_digits(n: usize) -> Option<usize> {
    (n != 0).then_some(n)
}

/// Exactly two lowercase hex digits at the start of `text` (C's adapt_hex2).
fn decode_hex2(text: &[u8]) -> Option<u32> {
    if text.len() < 2 {
        return None;
    }
    let mut value = 0;
    for &c in &text[..2] {
        value = value * 16
            + match c {
                b'0'..=b'9' => u32::from(c - b'0'),
                b'a'..=b'f' => u32::from(c - b'a') + 10,
                _ => return None,
            };
    }
    Some(value)
}

/// The checks after the parse (the second half of C's adapt_permit_receive), in C's order.
fn check_permit(reply: &[u8], f: &Fields, completed: u64) -> u32 {
    let run_slot = (f.tick % RING as u64) as usize;
    let late = f.tick <= completed && STATE.forward.get() != 0 && run_waits(run_slot, f.tick); // checked below
    if f.tick <= completed && !late {
        STATE.stale.bump();
        return 0;
    }
    if !late && f.tick - completed > 1 + u64::from(STATE.kmax.get()) {
        refuse(c"ahead");
        return STOP_AHEAD;
    }
    let mut own = OwnProposal::Empty;
    let report_slot = (f.source % RING as u64) as usize;
    if !f.gap {
        if join_unsealed_ok(f.source) {
            if f.source >= f.tick || f.tick - f.source > u64::from(STATE.kmax.get()) + 1 {
                refuse(c"source_window");
                return STOP_AHEAD;
            }
            own = OwnProposal::Any;
        } else {
            if f.source >= f.tick
                || f.source > completed
                || f.tick - f.source > u64::from(STATE.kmax.get()) + 1
                || !report_holds(report_slot, f.source)
            {
                refuse(c"source_window");
                return STOP_AHEAD;
            }
            own = if replay_on() { OwnProposal::Any } else { OwnProposal::Sealed(report_slot) };
        }
    }
    if f.at >= PREFIX_BYTES {
        return 0;
    }
    let ok = permit_blobs(reply, &reply[..f.at], own_slot(), clients(), own);
    if ok < 0 {
        refuse(c"own_proposal");
        return STOP_OWN_PROPOSAL;
    }
    if ok > 0 && replay_on() && !f.gap {
        let own_index = (own_slot().wrapping_sub(1)) as usize;
        let sealed = report_blob(report_slot);
        let differs = STATE.scratch.with_mut(|scratch| {
            let parsed = text_of(&scratch[own_index]);
            parsed.len() != sealed.len() || parsed.iter().zip(sealed).any(|(&a, &b)| a as u8 != b)
        });
        if differs {
            STATE.replay_own.bump();
        }
    }
    if ok == 0 {
        return 0;
    }
    check_inputs(f, completed, late.then_some(run_slot))
}

/// Whether the run slot waits for the permit of `tick` (a tick run on copies).
fn run_waits(slot: usize, tick: u64) -> bool {
    STATE.runs.with_mut(|runs| runs[slot].used != 0 && runs[slot].tick == tick)
}

/// The mask, inputs, rate and schedule checks, then the late check (`late_run`: the run slot of a tick run on
/// copies) or the hold (C's order).
fn check_inputs(f: &Fields, completed: u64, late_run: Option<usize>) -> u32 {
    let clients = clients();
    if f.mask.wrapping_shr(clients) != 0 {
        return 0;
    }
    if f.mask.wrapping_shr(own_slot().wrapping_sub(1)) & 1 != 0 {
        refuse(c"dropped");
        return STOP_DROPPED;
    }
    for i in 0..clients {
        if STATE.scratch.at2(i as usize, 0) != 0 && (f.gap || f.mask.wrapping_shr(i) & 1 != 0) {
            refuse(if f.gap { c"gap_inputs" } else { c"dropped_inputs" });
            return STOP_AHEAD;
        }
    }
    // The rate entry, also on a tick run on forwarded copies: its first carrier may come after that tick.
    if rate_note(&f.rate, completed) != 0 {
        refuse(c"tick_rate");
        return STOP_RATE_REFUSED;
    }
    let e = Entry { start: f.start, lag: f.lag as u32, pilot: f.pilot as u32 };
    let epoch = STATE.epoch.get();
    if f.epoch == 0 || f.epoch > u64::from(epoch) + 1 {
        refuse(c"epoch");
        return STOP_PLAN;
    }
    if f.epoch == u64::from(epoch) + 1 {
        let reason = adopt(&e, completed);
        if reason != 0 {
            return reason;
        }
    } else if u64::from(epoch) - f.epoch < u64::from(ENTRIES) && entry(f.epoch as u32 - 1) != e {
        refuse(c"entry_copy");
        return STOP_PLAN;
    }
    if let Some(run_slot) = late_run {
        return check_run(run_slot, f, clients);
    }
    hold(f, &e, completed, clients)
}

/// A tick run on forwarded copies: its permit must name the same source and inputs, or the session stops.
fn check_run(slot: usize, f: &Fields, clients: u32) -> u32 {
    let same = STATE.runs.with_mut(|runs| {
        let ran = &runs[slot];
        let mut same = (ran.gap != 0) == f.gap && (f.gap || ran.source == f.source) && ran.mask == f.mask;
        STATE.scratch.with_mut(|scratch| {
            let mut i = 0;
            while same && i < clients as usize {
                same = text_of(&ran.blobs[i]) == text_of(&scratch[i]);
                i += 1;
            }
        });
        same
    });
    if !same {
        refuse(c"forward_differs");
        return STOP_FORWARD;
    }
    STATE.runs.with_mut(|runs| runs[slot].used = 0);
    STATE.copies_checked.bump();
    confirm(f.tick);
    0
}

/// A copy of a held permit must be identical; a new one is held (tick, used, gap, source, epoch, mask, entry, blobs).
fn hold(f: &Fields, e: &Entry, completed: u64, clients: u32) -> u32 {
    let slot = (f.tick % RING as u64) as usize;
    let source = if f.gap { 0 } else { f.source };
    let held = STATE.permits.with_mut(|permits| {
        let p = &permits[slot];
        if p.used == 0 || p.tick != f.tick {
            return None;
        }
        let mut same = (p.gap != 0) == f.gap
            && p.source == source
            && p.epoch == f.epoch as u32
            && p.mask == f.mask
            && p.entry == *e;
        STATE.scratch.with_mut(|scratch| {
            let mut i = 0;
            while same && i < clients as usize {
                same = text_of(&p.blobs[i]) == text_of(&scratch[i]);
                i += 1;
            }
        });
        Some(same)
    });
    match held {
        Some(false) => {
            refuse(c"conflict");
            return STOP_CONFLICT;
        }
        Some(true) => {
            STATE.duplicates.bump();
            return 0;
        }
        None => {}
    }
    STATE.permits.with_mut(|permits| {
        STATE.scratch.with_mut(|scratch| {
            let p = &mut permits[slot];
            p.tick = f.tick;
            p.used = 1;
            p.gap = c_int_of(f.gap);
            p.source = source;
            p.epoch = f.epoch as u32;
            p.mask = f.mask;
            p.entry = *e;
            for (blob, parsed) in p.blobs.iter_mut().zip(scratch.iter()).take(clients as usize) {
                copy_row(blob, parsed);
            }
        })
    });
    if !f.gap {
        mark_permit_time(f.source);
    }
    if f.tick - completed > STATE.ahead_max_ticks.get() {
        STATE.ahead_max_ticks.set(f.tick - completed);
    }
    0
}

/// C's 0/1 of a condition, kept strictly 0/1 (take compares it with a bool).
fn c_int_of(condition: bool) -> core::ffi::c_int {
    core::ffi::c_int::from(condition)
}

#[cfg(test)]
mod tests {
    use super::{EPOCH_MAX, KMAX_MAX, PILOT_MAX, fields_in_bounds};

    /// Protocol 5 permits with 70–120 Hz lag (14..=KMAX_MAX+1) pass bounds while lag > KMAX_MAX+1 is rejected.
    #[test]
    fn high_hz_lag_decodes_up_to_kmax_plus_one() {
        assert!(fields_in_bounds(13, 13, 6));
        assert!(fields_in_bounds(14, 14, 7));
        assert!(fields_in_bounds(u64::from(KMAX_MAX) + 1, u64::from(PILOT_MAX), u64::from(EPOCH_MAX)));
        assert!(!fields_in_bounds(u64::from(KMAX_MAX) + 2, 14, 7));
        assert!(!fields_in_bounds(14, u64::from(PILOT_MAX) + 1, 7));
        assert!(!fields_in_bounds(14, 14, u64::from(EPOCH_MAX) + 1));
    }
}
