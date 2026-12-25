//! A permit too large for one packet comes in parts:
//! `NGPART|5|<token>|<slot>|<T>|<part>|<parts>|<bytes>|<crc32>|<text>`, the permit's own text cut every PART_TEXT
//! bytes (tools/dev/native_gate_adaptive.py permit_parts). The joined text goes through receive_permit like a
//! permit that came whole, so parts never decide which inputs a tick gets. Parts are kept by tick; malformed
//! ones are ignored; a lost one comes again with the report's resend.
use x4::Cell;

use super::c_api::{completed_tick, decode_decimal};
use super::heads_encode::{encode_head, usable};
use super::permits_decode::receive_permit;
use super::state::STATE;
use super::types::{HEAD_BYTES, PART_TEXT, PARTS_BYTES, PARTS_RING, Parts};

/// The permits still coming in parts, slot tick % PARTS_RING (receive_part; main thread, reset on the UI thread).
static JOINING: Cell<[Parts; PARTS_RING as usize]> = Cell::new([Parts::EMPTY; PARTS_RING as usize]);

/// The fields of one part, checked against each other.
struct Part<'a> {
    /// The tick the permit is for.
    tick: u64,
    /// Which part this is.
    part: usize,
    /// How many there are.
    parts: usize,
    /// Bytes of the whole permit.
    total: usize,
    /// The CRC-32 of the whole permit.
    check: u32,
    /// This part's bytes.
    text: &'a [u8],
}

/// Forgets every part (adapt_reset).
pub fn reset() {
    JOINING.fill(Parts::EMPTY);
}

/// Keeps one NGPART datagram; with the last missing one the permit is read: 0 to go on, else the stop reason.
pub fn receive_part(reply: &[u8]) -> u32 {
    let mut head = [0u8; HEAD_BYTES];
    let h = encode_head("NGPART", &mut head);
    let Some(head) = usable(&head, h) else {
        return 0;
    };
    if reply.len() <= head.len() || reply[..head.len()] != *head {
        return 0;
    }
    let Some(part) = decode_part(&reply[head.len()..]) else {
        return 0;
    };
    let mut whole = [0u8; PARTS_BYTES + 1]; // the text and the 0 every datagram has after it
    if !join(&part, &mut whole) {
        return 0;
    }
    if crc32(&whole[..part.total]) != part.check {
        return 0;
    }
    STATE.parts_joined.bump();
    receive_permit(Some(&whole[..part.total]), completed_tick())
}

/// Copies the part into its permit; true when that was the last missing one: the text is in `whole` and the ring
/// slot is free again. Parts of another text of the same tick, or of a newer tick, start the slot anew; an older
/// tick's wait for their resend.
fn join(part: &Part<'_>, whole: &mut [u8; PARTS_BYTES + 1]) -> bool {
    STATE.parts_received.bump();
    let slot = (part.tick % u64::from(PARTS_RING)) as usize;
    JOINING.with_mut(|rows| {
        let row = &mut rows[slot];
        if part.tick < row.tick {
            return false;
        }
        if row.tick != part.tick || row.total as usize != part.total || row.check != part.check {
            row.tick = part.tick;
            row.total = part.total as u32;
            row.check = part.check;
            row.have = 0;
        }
        let from = part.part * PART_TEXT;
        row.text[from..from + part.text.len()].copy_from_slice(part.text);
        row.have |= 1 << part.part;
        if row.have != (1 << part.parts) - 1 {
            return false;
        }
        whole[..part.total].copy_from_slice(&row.text[..part.total]);
        *row = Parts::EMPTY;
        true
    })
}

/// Parses `<T>|<part>|<parts>|<bytes>|<crc32>|<text>`: None when malformed, too large, or cut in another way.
fn decode_part(fields: &[u8]) -> Option<Part<'_>> {
    let mut at = 0;
    let mut numbers = [0u64; 4];
    for number in &mut numbers {
        let digits = decode_decimal(&fields[at..], number);
        if digits == 0 || fields.get(at + digits) != Some(&b'|') {
            return None;
        }
        at += digits + 1;
    }
    let check = decode_hex8(fields.get(at..at + 8)?)?;
    if fields.get(at + 8) != Some(&b'|') {
        return None;
    }
    check_part(numbers, check, &fields[at + 9..])
}

/// The numbers `<T>, <part>, <parts>, <bytes>` against the text: None unless the relay's own cut gives them.
fn check_part([tick, part, parts, total]: [u64; 4], check: u32, text: &[u8]) -> Option<Part<'_>> {
    let total = usize::try_from(total).ok().filter(|&n| n > 0 && n <= PARTS_BYTES)?;
    let parts = usize::try_from(parts).ok().filter(|&n| n == total.div_ceil(PART_TEXT))?;
    let part = usize::try_from(part).ok().filter(|&n| n < parts)?;
    let size = PART_TEXT.min(total - part * PART_TEXT);
    (tick != 0 && text.len() == size).then_some(Part { tick, part, parts, total, check, text })
}

/// Eight lowercase hex digits.
fn decode_hex8(text: &[u8]) -> Option<u32> {
    let mut value = 0;
    for &c in text {
        let digit = match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => return None,
        };
        value = value * 16 + u32::from(digit);
    }
    Some(value)
}

/// The CRC-32 of zlib (reflected, polynomial EDB88320); at most 4,096 bytes for a permit in parts.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::{PART_TEXT, PARTS_BYTES, PARTS_RING, Part, check_part, crc32, decode_hex8, join, reset};

    /// A permit's text of `n` bytes that differs from byte to byte and from seed to seed.
    fn permit(n: usize, seed: usize) -> Vec<u8> {
        (0..n).map(|i| b'0' + ((i * 7 + i / 10 + seed) % 10) as u8).collect()
    }

    /// Part `part` of the text as the relay cuts it (permit_parts).
    fn cut(tick: u64, part: usize, text: &[u8]) -> Option<Part<'_>> {
        let from = part * PART_TEXT;
        let numbers = [tick, part as u64, text.len().div_ceil(PART_TEXT) as u64, text.len() as u64];
        check_part(numbers, crc32(text), &text[from..text.len().min(from + PART_TEXT)])
    }

    /// Keeps one part: the whole text when it was the last missing one.
    fn give(tick: u64, part: usize, text: &[u8]) -> Option<Vec<u8>> {
        let part = cut(tick, part, text).expect("a good part");
        let mut whole = [0u8; PARTS_BYTES + 1];
        let done = join(&part, &mut whole);
        done.then(|| whole[..part.total].to_vec())
    }

    /// The checksum is zlib's, as the relay's: the standard's check value.
    #[test]
    fn the_checksum_is_the_one_of_zlib() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    /// Every size a permit in parts can have, its parts in any order and some twice, gives the same text once.
    #[test]
    fn parts_in_any_order_give_the_text_once() {
        for n in [1, PART_TEXT, PART_TEXT + 1, 2461, 2 * PART_TEXT, 3938, PARTS_BYTES] {
            let text = permit(n, 0);
            let parts = n.div_ceil(PART_TEXT);
            for first in 0..parts {
                reset();
                for step in 0..parts {
                    let part = (first + step) % parts;
                    if step + 1 < parts {
                        assert_eq!(give(90, part, &text), None);
                        assert_eq!(give(90, part, &text), None); // the same one twice
                    } else {
                        assert_eq!(give(90, part, &text).as_deref(), Some(&text[..]));
                    }
                }
            }
        }
        reset();
    }

    /// Two ticks at once stay apart; another text of a tick starts anew; an old tick never takes a newer one's
    /// place.
    #[test]
    fn ticks_and_texts_are_never_mixed() {
        reset();
        let (a, b, c) = (permit(2000, 1), permit(2000, 2), permit(2000, 3));
        assert_eq!(give(7, 0, &a), None);
        assert_eq!(give(8, 1, &b), None);
        assert_eq!(give(8, 0, &b).as_deref(), Some(&b[..]));
        assert_eq!(give(7, 1, &c), None); // another text of tick 7: the first part of `a` is gone
        assert_eq!(give(7, 0, &c).as_deref(), Some(&c[..]));
        let newer = 7 + u64::from(PARTS_RING);
        assert_eq!(give(newer, 0, &a), None);
        assert_eq!(give(7, 0, &b), None); // ignored
        assert_eq!(give(7, 1, &b), None);
        assert_eq!(give(newer, 1, &a).as_deref(), Some(&a[..]));
        reset();
    }

    /// Numbers that the relay's own cut does not give are refused (the parsing: core/net/tests/test_adaptive.h).
    #[test]
    fn parts_cut_in_another_way_are_refused() {
        let text = permit(2000, 0);
        let end = &text[PART_TEXT..];
        let good = |numbers| check_part(numbers, 0, end).is_some();
        assert!(good([90, 1, 2, 2000]));
        assert!(!good([0, 1, 2, 2000])); // no permit has tick 0
        assert!(!good([90, 0, 2, 2000])); // the first part is longer
        assert!(!good([90, 2, 2, 2000])); // no such part
        assert!(!good([90, 1, 3, 2000]));
        assert!(!good([90, 1, 2, 1999])); // a byte too many
        assert!(!good([90, 1, 2, 2001])); // a byte short
        assert!(!good([90, 0, 0, 0]));
        assert!(!good([90, 1, 5, PARTS_BYTES as u64 + 1]));
        assert!(!good([90, 1, 2, u64::MAX]));
        assert!(!good([90, u64::MAX, 2, 2000]));
    }

    /// The checksum field: eight lowercase hex digits.
    #[test]
    fn the_checksum_field_is_lowercase_hex() {
        assert_eq!(decode_hex8(b"cbf43926"), Some(0xCBF4_3926));
        assert_eq!(decode_hex8(b"cbf4392G"), None);
        assert_eq!(decode_hex8(b"CBF43926"), None);
    }
}
