//! The queue editor's capture (family queue): the map's order rows, hooked here or wrapped by the Lua core,
//! become Lua-run events applied in call order in the probe's frame on every client (C's queue.h). A create
//! answers at once with a predicted index: the queue's length + 1 + this client's creates still in flight.
use x4::{CText, Ordering};

use super::state::STATE;
use super::types::{ARGS, EVENT_MAX, REF, STRING_MAX, answer, hook, op};
use super::{c_api, events_push, refs_encode, refusals_note, ships_check};

/// The creates this client applied of its own slot (uirep_q_own_applied).
pub fn own_applied() -> u32 {
    let slot = c_api::capture_slot();
    if slot >= 1 && slot as usize <= STATE.orders.applied.get().len() {
        STATE.orders.applied.get()[slot as usize - 1]
    } else {
        0
    }
}

/// This client's creates on `ctl` still in flight (uirep_q_pending_of).
fn pending_of(ctl: u64) -> u32 {
    let applied = own_applied();
    let controls = STATE.orders.pending_ctl.get();
    let seqs = STATE.orders.pending_seq.get();
    controls.iter().zip(seqs.iter()).filter(|&(&control, &seq)| control == ctl && seq > applied).count()
        as u32
}

/// The queue's length X4 has for `ctl` (GetNumOrders; the tests' stand-in first).
fn num_orders(ctl: u64) -> u32 {
    match STATE.orders.num_orders_test.get() {
        Some(test) => test(ctl),
        None => c_api::x4_num_orders(ctl),
    }
}

/// The argument places a spec names, and where its check-only flag sits (uirep_spec_checkonly).
fn check_only_at(spec: &[u8]) -> Option<usize> {
    spec.iter().position(|&letter| letter == b'k')
}

/// The menu's own question to X4 (check only), with the points as X4 has them (uirep_queue_ask).
fn ask(hook_index: u32, spec: &[u8], args: &mut [u64; ARGS]) -> u64 {
    if let Some(i) = spec.iter().position(|&letter| letter == b'p') {
        args[i] = u64::from(c_api::point_number(c_api::capture_slot(), args[i] as u32));
    }
    c_api::forward(hook_index, args)
}

/// One hooked queue editor call (uirep_queue_call): captured as an event of this client's slot with the
/// answer the call gives at once, or passed to X4 as it is (no capture now, a query, no spec).
pub fn call(hook_index: u32, args: &mut [u64; ARGS]) -> u64 {
    let spec = c_api::queue_spec(hook_index);
    let Some((spec, returns)) = spec.filter(|_| events_push::capture_now()) else {
        STATE.passed.fetch_add(1, Ordering::SeqCst);
        return c_api::forward(hook_index, args);
    };
    let check_only = check_only_at(spec);
    if let Some(k) = check_only
        && args[k] & 0xff != 0
    {
        return ask(hook_index, spec, args); // a query changes nothing
    }
    let mut data = [0u8; EVENT_MAX];
    let mut n = 0;
    let mut why: Option<&'static CText> = None;
    let seen = own_applied();
    let mut predicted = 0u32;
    data[n] = hook_index as u8;
    data[n + 1] = seen as u8;
    data[n + 2] = (seen >> 8) as u8;
    n += 3;
    if c_api::points_closed(hook_index, c_api::capture_slot()) {
        why = Some(&OWN_POINTS);
    }
    for (i, &letter) in spec.iter().enumerate() {
        if why.is_some() {
            break;
        }
        match letter {
            b'I' => {
                if args[i] == 0
                    || c_api::component_of(args[i]).is_null()
                    || refs_encode::check_of(args[i]) == 0
                {
                    why = Some(&UNMAPPED);
                } else if ships_check::slot_ship_for(args[i], c_api::capture_slot()) {
                    why = Some(&SLOT_SHIP); // flown by a player: no queue (the Lua side alike)
                } else {
                    let place: &mut [u8; REF] = (&mut data[n..n + REF]).try_into().expect("reference");
                    refs_encode::put_ref(place, args[i]);
                    n += REF;
                }
            }
            b'q' | b'o' => {
                if args[i] > 0xffff_ffff {
                    why = Some(&INDEX);
                } else {
                    data[n..n + 4].copy_from_slice(&(args[i] as u32).to_le_bytes());
                    n += 4;
                    if letter == b'o' {
                        // 0: an order made in this same breath, known by its predicted place
                        let number = c_api::order_number(args[0], args[i] as u32);
                        data[n..n + 8].copy_from_slice(&number.to_le_bytes());
                        n += 8;
                    }
                }
            }
            b'u' | b'p' => {
                // a uint32_t argument: the register's upper half is not part of it; a point as the menu counts it: whose
                // band it is in, the apply knows from the slot
                data[n..n + 4].copy_from_slice(&(args[i] as u32).to_le_bytes());
                n += 4;
            }
            b'b' => {
                data[n] = args[i] as u8;
                n += 1;
            }
            b's' => match c_api::arg_text(args[i], STRING_MAX + 1) {
                Some(text) if text.len() <= STRING_MAX => {
                    data[n] = text.len() as u8;
                    data[n + 1..n + 1 + text.len()].copy_from_slice(text);
                    n += 1 + text.len();
                }
                _ => why = Some(&STRING),
            },
            _ => {} // k
        }
    }
    if seen > 0xffff {
        why = Some(&SEEN);
    }
    if why.is_none() && returns == answer::ORDER {
        // the planned default order is not in the queue: 0
        let planned_default = hook_index == hook::CREATE3 && args[2] & 0xff != 0;
        predicted = if planned_default {
            0
        } else {
            num_orders(args[0]).wrapping_add(1).wrapping_add(pending_of(args[0]))
        };
        data[n..n + 4].copy_from_slice(&predicted.to_le_bytes());
        n += 4;
    }
    if let Some(why) = why {
        refusals_note::note(c_api::hook_name(hook_index), *why);
        return 0;
    }
    if !events_push::push(op::QUEUE, &data[..n]) {
        return 0;
    }
    STATE.orders.captured.fetch_add(1, Ordering::SeqCst);
    if returns == answer::ORDER {
        if predicted != 0 {
            let seq = STATE.orders.captured_creates.get().wrapping_add(1);
            STATE.orders.captured_creates.set(seq);
            let place = seq as usize % STATE.orders.pending_ctl.get().len();
            STATE.orders.pending_ctl.set_at(place, args[0]);
            STATE.orders.pending_seq.set_at(place, seq);
        }
        return u64::from(predicted);
    }
    if returns == answer::PREDICT
        && let Some(k) = check_only
    {
        args[k] = 1;
        return ask(hook_index, spec, args);
    }
    u64::from(returns == answer::ONE)
}

/// The refusal reasons (C's literals).
static UNMAPPED: CText = CText::of(c"unmapped");
/// A player's ship or one a player holds a post on.
static SLOT_SHIP: CText = CText::of(c"slot_ship");
/// A coordination point while the players have companies of their own.
static OWN_POINTS: CText = CText::of(c"own_points");
/// An index wider than 32 bits.
static INDEX: CText = CText::of(c"index");
/// A text argument missing or too long.
static STRING: CText = CText::of(c"string");
/// The applied creates no longer fit the event's 16 bits.
static SEEN: CText = CText::of(c"seen");
