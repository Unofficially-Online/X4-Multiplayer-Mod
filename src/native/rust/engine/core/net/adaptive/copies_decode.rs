//! The relay's forwarded copies: `NGFWD|5|<token>|<own slot>|<from>|<source>|<blob>`, another client's proposal of
//! tick <source>, kept by proposal tick until a tick runs on it. Malformed or out-of-window copies are ignored.
//! With peer-to-peer paths the same fields come direct too (NGDIR, directs_read.rs): the first copy is kept; the
//! relay's copy wins over a different direct one while no tick ran on it (counted, never a stop).
use super::c_api::{blob_span, clients, decode_decimal, own_slot};
use super::copies_resolve::{copy_bytes, text_of};
use super::entries_set::refuse;
use super::heads_encode::{encode_head, usable};
use super::state::STATE;
use super::types::{FWD_RING, HEAD_BYTES, STOP_FORWARD_TWICE};

/// What a copy does beside the one held for its slot and proposal tick.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keep {
    /// None held: this copy is kept.
    First,
    /// The same bytes again (either path).
    Same,
    /// The relay's copy differs from a held direct one: the relay's replaces it (counted).
    RelayWins,
    /// A direct copy differs from the held one: the held one stays (counted).
    DirectLoses,
    /// Two of the relay's copies differ: stop 115, as without direct paths.
    Twice,
}

/// The keep rule: `held` (a copy is held, `held_direct` when it came direct), `same` bytes, `direct` (this copy).
pub fn keep_rule(held: bool, held_direct: bool, same: bool, direct: bool) -> Keep {
    match (held, same, direct, held_direct) {
        (false, _, _, _) => Keep::First,
        (true, true, _, _) => Keep::Same,
        (true, false, true, _) => Keep::DirectLoses,
        (true, false, false, true) => Keep::RelayWins,
        (true, false, false, false) => Keep::Twice,
    }
}

/// Reads one NGFWD datagram (C's adapt_fwd_receive): 0 kept or ignored, else the stop reason.
pub fn receive_copy(reply: &[u8]) -> u32 {
    let length = reply.len();
    let mut head = [0u8; HEAD_BYTES];
    let h = encode_head("NGFWD", &mut head);
    let Some(head) = usable(&head, h) else {
        return 0;
    };
    if length <= head.len() || reply[..head.len()] != *head {
        return 0;
    }
    take_copy(&reply[head.len()..], false)
}

/// The fields `<from>|<source>|<blob>` of a direct copy (NGDIR; its head and sender address already checked).
pub fn receive_direct(fields: &[u8]) -> u32 {
    take_copy(fields, true)
}

/// Parses `<from>|<source>|<blob>` and keeps the copy (relay's or `direct`): 0, or STOP_FORWARD_TWICE.
fn take_copy(fields: &[u8], direct: bool) -> u32 {
    let length = fields.len();
    let mut at = 0;
    let mut from = 0;
    let n = decode_decimal(fields, &mut from);
    if n == 0 {
        return 0;
    }
    at += n;
    let mut source = 0;
    if at >= length || fields[at] != b'|' {
        return 0;
    }
    at += 1;
    let n = decode_decimal(&fields[at..], &mut source);
    if n == 0 {
        return 0;
    }
    at += n;
    if at >= length || fields[at] != b'|' {
        return 0;
    }
    at += 1;
    let blob = &fields[at..];
    if STATE.forward.get() == 0
        || from == 0
        || from > u64::from(clients())
        || from == u64::from(own_slot())
        || !blob_span(blob)
    {
        return 0;
    }
    if !in_window(source, STATE.cursor.get()) {
        STATE.copies_stale.bump();
        return 0;
    }
    keep_copy(source, (from - 1) as usize, blob, direct)
}

/// Whether a copy of proposal tick `source` fits the ring now: not before the cursor (its tick ran or was carried;
/// a copy sent again, by either path, is stale), not FWD_RING or more past it.
pub fn in_window(source: u64, cursor: u64) -> bool {
    source >= cursor && source < cursor.wrapping_add(u64::from(FWD_RING))
}

/// Keeps slot from+1's copy of `source` (index `from` = slot-1), or checks it against the one held (keep_rule): 0,
/// or STOP_FORWARD_TWICE when two of the relay's copies differ.
fn keep_copy(source: u64, from: usize, blob: &[u8], direct: bool) -> u32 {
    let slot = (source % u64::from(FWD_RING)) as usize;
    let bit = 1u32 << from;
    let keep = STATE.copies.with_mut(|all| {
        let f = &mut all[slot];
        if f.used == 0 || f.source != source {
            f.used = 1;
            f.source = source;
            f.have = 0;
            STATE.p2p_direct_bits.set_at(slot, 0);
        }
        let held = f.have & bit != 0;
        let same = held && {
            let kept = text_of(&f.blobs[from]);
            kept.len() == blob.len() && kept.iter().zip(blob).all(|(&a, &b)| a as u8 == b)
        };
        let keep = keep_rule(held, STATE.p2p_direct_bits.at(slot) & bit != 0, same, direct);
        if keep == Keep::First || keep == Keep::RelayWins {
            copy_bytes(&mut f.blobs[from], blob);
            f.have |= bit;
            let bits = STATE.p2p_direct_bits.at(slot) & !bit;
            STATE.p2p_direct_bits.set_at(slot, if direct { bits | bit } else { bits });
        }
        keep
    });
    count(keep, direct)
}

/// Counts what keep_copy did: 0, or STOP_FORWARD_TWICE for two different copies from the relay.
fn count(keep: Keep, direct: bool) -> u32 {
    match keep {
        Keep::Twice => {
            refuse(c"forward_twice");
            return STOP_FORWARD_TWICE;
        }
        Keep::Same if !direct && STATE.p2p.get() == 0 => STATE.copy_duplicates.bump(),
        Keep::Same => {}
        Keep::RelayWins | Keep::DirectLoses => STATE.p2p_mismatched.bump(),
        Keep::First => {
            STATE.copies_received.bump();
            if direct {
                STATE.p2p_direct_first.bump();
            } else {
                STATE.p2p_relay_first.bump();
            }
        }
    }
    0
}

/// The keep rule over every case: the first copy wins, the relay's wins a difference, two relay copies stop.
#[test]
fn the_first_copy_is_kept_and_the_relays_wins_a_difference() {
    assert_eq!(keep_rule(false, false, false, true), Keep::First);
    assert_eq!(keep_rule(false, false, false, false), Keep::First);
    assert_eq!(keep_rule(true, true, true, false), Keep::Same); // the relay's copy confirms a direct one
    assert_eq!(keep_rule(true, false, true, true), Keep::Same); // a direct copy after the relay's
    assert_eq!(keep_rule(true, true, false, false), Keep::RelayWins); // a mismatched copy: the relay's wins
    assert_eq!(keep_rule(true, false, false, true), Keep::DirectLoses); // a direct one after the relay's: ignored
    assert_eq!(keep_rule(true, true, false, true), Keep::DirectLoses); // a second, different direct copy
    assert_eq!(keep_rule(true, false, false, false), Keep::Twice); // as without direct paths: stop 115
}

/// A copy sent again after its tick ran (a replay, by either path) is stale; one far ahead does not fit the ring.
#[test]
fn replayed_and_far_copies_are_stale() {
    assert!(in_window(40, 40));
    assert!(in_window(40 + u64::from(FWD_RING) - 1, 40));
    assert!(!in_window(39, 40)); // its tick ran: a replayed copy changes nothing
    assert!(!in_window(40 + u64::from(FWD_RING), 40));
}
