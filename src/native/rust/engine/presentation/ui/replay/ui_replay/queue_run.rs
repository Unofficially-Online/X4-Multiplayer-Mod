//! The queue editor's apply (C's queue.h): one queue event of a slot runs in the probe's frame on every client;
//! a create's apply records the index X4 gave (an alias), and the slot's later events captured before it applied
//! take the real index. Every client derives the same aliases from the same events.
use x4::{Ordering, Row};

use super::state::STATE;
use super::types::{ARGS, PILOT_SLOTS, Q_ALIASES, Q_PENDING, QueueAlias, REF, answer};
use super::{c_api, natives_apply, refs_encode, ships_check};

/// What a queue event did on this client (the answer of uirep_queue_run).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ran {
    /// X4 ran it (1).
    Called,
    /// Nothing ran, the same everywhere: the controllable is gone or a slot ship (0).
    Skipped,
    /// Stop: the event does not decode or the references differ (-1).
    Stop,
}

/// The queue editor's state cleared (uirep_queue_reset; the arming).
pub fn reset() {
    let orders = &STATE.orders;
    orders.aliases.set([QueueAlias::EMPTY; Q_ALIASES]);
    orders.alias_count.set(0);
    orders.pending_ctl.set([0; Q_PENDING]);
    orders.pending_seq.set([0; Q_PENDING]);
    orders.captured_creates.set(0);
    orders.applied.set([0; PILOT_SLOTS]);
    for counter in
        [&orders.captured, &orders.calls, &orders.mapped, &orders.moved, &orders.creates, &orders.skipped]
    {
        counter.store(0, Ordering::SeqCst);
    }
}

/// The index an event of `slot` meant: the real one of a create it could not have seen applied (uirep_q_map).
pub fn map_index(slot: u32, ctl: u64, index: u32, seen: u32) -> u32 {
    let count = STATE.orders.alias_count.get();
    let mut i = count;
    while i > 0 && count - (i - 1) <= Q_ALIASES as u32 {
        i -= 1;
        let alias = STATE.orders.aliases.get()[i as usize % Q_ALIASES];
        if alias.slot == slot && alias.ctl == ctl && alias.predicted == index && seen < alias.seq {
            if alias.real != index {
                STATE.orders.mapped.fetch_add(1, Ordering::SeqCst);
            }
            return alias.real;
        }
    }
    index
}

/// The four bytes at `at` as a little-endian word.
fn word_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

/// The eight bytes at `at` as a little-endian number.
fn number_at(data: &[u8], at: usize) -> u64 {
    u64::from(word_at(data, at)) | u64::from(word_at(data, at + 4)) << 32
}

/// A reference on this client: (runtime ID, resolved), resolved false when gone; Err when the identities differ
/// (uirep_resolve: 1, 0, -1).
fn resolve(reference: &[u8; REF]) -> Result<(u64, bool), ()> {
    let (runtime, check) = refs_encode::get_ref(reference);
    if natives_apply::living(runtime).is_null() {
        return Ok((runtime, false));
    }
    if refs_encode::check_of(runtime) == check { Ok((runtime, true)) } else { Err(()) }
}

/// One queue event of slot `slot` in the probe's frame, on every client (uirep_queue_run); `what` gets its
/// line for the probe's log.
pub fn run(slot: u32, data: &[u8], what: &mut Row<'_>) -> Ran {
    let spec = if data.is_empty() { None } else { c_api::queue_spec(u32::from(data[0])) };
    let Some((spec, returns)) = spec.filter(|_| {
        slot >= 1 && slot as usize <= PILOT_SLOTS && c_api::queue_length(data) as usize == data.len()
    }) else {
        what.word("decode");
        return Ran::Stop;
    };
    let mut args = [0u64; ARGS];
    let mut ctl = 0u64;
    let seen = u32::from(data[1]) | u32::from(data[2]) << 8;
    let mut predicted = 0u32;
    let mut at = 3;
    let mut gone = false;
    let mut order_gone = false;
    for (i, &letter) in spec.iter().enumerate() {
        match letter {
            b'I' => {
                let reference: &[u8; REF] = data[at..at + REF].try_into().expect("reference");
                at += REF;
                let Ok((runtime, resolved)) = resolve(reference) else {
                    what.word("ref_mismatch");
                    return Ran::Stop;
                };
                if !resolved {
                    gone = true;
                }
                args[i] = runtime;
                if i == 0 {
                    ctl = runtime;
                }
            }
            b'q' => {
                let index = word_at(data, at);
                at += 4;
                args[i] = u64::from(map_index(slot, ctl, index, seen));
            }
            b'o' => {
                let (place, number) = (word_at(data, at), number_at(data, at + 4));
                at += 12;
                let now = match number {
                    0 => Some(map_index(slot, ctl, place, seen)).filter(|&place| place != 0),
                    number => c_api::order_place(ctl, place, number),
                };
                order_gone |= now.is_none();
                args[i] = u64::from(now.unwrap_or(0));
            }
            b'u' => {
                args[i] = u64::from(word_at(data, at));
                at += 4;
            }
            b'p' => {
                args[i] = u64::from(c_api::point_number(slot, word_at(data, at)));
                at += 4;
            }
            b'b' => {
                args[i] = u64::from(data[at]);
                at += 1;
            }
            b's' => {
                let length = usize::from(data[at]);
                at += 1;
                args[i] = c_api::keep_string(i, &data[at..at + length]);
                at += length;
            }
            _ => args[i] = 0, // k: the call itself
        }
    }
    if returns == answer::ORDER {
        predicted = word_at(data, at);
    }
    let name = c_api::hook_name(u32::from(data[0]));
    let mut result = 0u64;
    let refused = if gone {
        Some("gone")
    } else if order_gone {
        Some("order_gone")
    } else if c_api::points_closed(u32::from(data[0]), slot) {
        Some("own_points")
    } else if ships_check::slot_ship_for(ctl, slot) {
        Some("slot_ship")
    } else if ships_check::friends_ship(ctl, slot) {
        Some("friends_ship")
    } else {
        None
    };
    if refused.is_none() {
        result = c_api::forward(u32::from(data[0]), &args);
        STATE.orders.calls.fetch_add(1, Ordering::SeqCst);
        c_api::command_note(slot, ctl);
    } else {
        STATE.orders.skipped.fetch_add(1, Ordering::SeqCst);
    }
    if returns == answer::ORDER && predicted != 0 {
        // numbered on every client alike, whether it ran or not
        number_create(slot, ctl, predicted, if refused.is_some() { 0 } else { result as u32 });
    }
    if let Some(why) = refused {
        what.word_ctext(name).word(why);
    } else if returns == answer::VOID {
        what.word_ctext(name);
    } else if returns == answer::ORDER {
        what.key_join_ctext(name, "").append_uint(result as u32).append_text("/").append_uint(predicted);
    } else {
        what.key_join_ctext(name, "").append_uint((result & 0xff) as u32);
    }
    if refused.is_some() { Ran::Skipped } else { Ran::Called }
}

/// A create's alias: the index it was predicted at and the one X4 gave (0: it did not run), numbered by the
/// slot's applied creates.
fn number_create(slot: u32, ctl: u64, predicted: u32, real: u32) {
    let count = STATE.orders.alias_count.get();
    STATE.orders.alias_count.set(count.wrapping_add(1));
    let applied = STATE.orders.applied.get()[slot as usize - 1].wrapping_add(1);
    STATE.orders.applied.set_at(slot as usize - 1, applied);
    let alias = QueueAlias { slot, pad: 0, ctl, predicted, real, seq: applied, tail: 0, name: 0 };
    STATE.orders.aliases.set_at(count as usize % Q_ALIASES, alias);
    STATE.orders.creates.fetch_add(1, Ordering::SeqCst);
    if real != predicted {
        STATE.orders.moved.fetch_add(1, Ordering::SeqCst);
    }
}
