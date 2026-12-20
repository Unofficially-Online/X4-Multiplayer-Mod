//! hash_ok: a pin's bytes against its expected SHA-256, for every module. A pin inside the image is checked
//! against the running build's hash for it; bytes under another module's code patch are read as X4's original
//! ones (fp_patch_view), so pins pass in either arming order; a pass keeps its bytes (the kept-pass table,
//! C's state under hash_kept_lock), and a later check of equal bytes passes without hashing again.
use x4::Address;
use x4::CText;
use x4::c::c_char;
use x4::crt::CBlock;

use super::digest_compute::{hex32, pin_digest};
use super::types::{HASH_KEPT_BYTES, HASH_KEPT_PROBES, HASH_KEPT_SLOTS, HASH_KEPT_TOTAL, HashKept};
use super::{c_api, originals_restore, pins_turn};

/// Largest overlapping pin copied on the stack to avoid per-check C heap traffic.
const STACK_VIEW_BYTES: usize = 2048;

/// The slot mask (HASH_KEPT_SLOTS - 1).
const SLOT_MASK: u32 = HASH_KEPT_SLOTS as u32 - 1;

/// C's hash_kept_slot: the first slot an address and length probe.
fn kept_slot(at: Address, length: u32) -> u32 {
    let x = (at.value() as u64 ^ (u64::from(length) << 48)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (x >> 52) as u32 & SLOT_MASK
}

/// A kept record's expected hash up to its 0 equals `expected` (C's strcmp).
fn kept_text_is(record: &HashKept, expected: &[u8]) -> bool {
    expected.len() < record.expected.len()
        && record.expected[expected.len()] == 0
        && record.expected[..expected.len()].iter().zip(expected).all(|(&a, &b)| a as u8 == b)
}

/// C's hash_kept_match: the bytes equal a kept copy that hashed to `expected` at `at` (shared lock).
fn kept_match(at: Address, bytes: &[u8], expected: &[u8]) -> bool {
    let length = bytes.len() as u32;
    c_api::hash_kept_lock.with_shared(|| {
        let mut slot = kept_slot(at, length);
        for _ in 0..HASH_KEPT_PROBES {
            let record = c_api::kept_at(slot);
            if record.bytes.is_null() {
                return false;
            }
            if record.data == at && record.length == length && kept_text_is(&record, expected) {
                return c_api::bytes_at(record.bytes, length) == bytes;
            }
            slot = (slot + 1) & SLOT_MASK;
        }
        false
    })
}

/// C's hash_kept_add: a passing pin's bytes copied into the first free slot of its probe run; a copy not
/// kept (kept already, no free slot, total full) is freed and counted in hash_kept_full, as C counts it.
fn kept_add(at: Address, bytes: &[u8], expected: &[u8]) {
    let length = bytes.len() as u32;
    if length == 0 || length > HASH_KEPT_BYTES || expected.len() != 64 {
        return;
    }
    let Some(copy) = CBlock::<u8>::allocate(bytes.len()) else {
        return;
    };
    copy.with_mut(|room| room[..bytes.len()].copy_from_slice(bytes));
    let kept = c_api::hash_kept_lock.with_exclusive(|| {
        let mut slot = kept_slot(at, length);
        for _ in 0..HASH_KEPT_PROBES {
            let record = c_api::kept_at(slot);
            if !record.bytes.is_null() {
                if record.data == at && record.length == length && kept_text_is(&record, expected) {
                    return false; // kept already
                }
                slot = (slot + 1) & SLOT_MASK;
                continue;
            }
            let total = c_api::hash_kept_bytes.get();
            if total + u64::from(length) > HASH_KEPT_TOTAL {
                return false;
            }
            let mut text: [c_char; 65] = [0; 65];
            for (to, &from) in text.iter_mut().zip(expected) {
                *to = from as c_char;
            }
            let entry = HashKept {
                data: at,
                bytes: c_api::block_address(copy),
                length,
                expected: text,
                pad: record.pad,
            };
            c_api::kept_store(slot, entry);
            c_api::hash_kept_bytes.set(total + u64::from(length));
            return true;
        }
        false
    });
    if !kept {
        copy.free();
        c_api::count(&c_api::hash_kept_full);
    }
}

/// The running build's hash for `length` bytes at `data` (C's x4_pin_sha for an image pin, x4_pin_sha_copy
/// for a module's own copy; the 9.00 hash when no build row has it).
fn expected_here(data: Address, length: u32, expected: CText) -> CText {
    let build = c_api::build();
    let image = c_api::image_base();
    if build == 0 {
        return expected;
    }
    let end = image.value() + c_api::image_size() as usize;
    if !image.is_null() && data.value() >= image.value() && data.value() < end {
        c_api::pin_sha(data.value() - image.value(), length, expected)
    } else {
        c_api::pin_sha_copy(length, expected)
    }
}

/// C's hash_ok: checks `length` bytes at `data` against `expected` (fails on NULL).
/// Inside frame checks with cut 3 (`pins_turn`), passing pins answer from their last full pass in turns.
pub fn hash_ok(data: Address, length: u32, expected: CText) -> bool {
    let turn = pins_turn::turn_of(data, length, expected.as_ptr() as usize);
    if turn.is_some_and(pins_turn::answered) {
        return true;
    }
    let ok = hash_ok_full(data, length, expected);
    if let Some(turn) = turn {
        pins_turn::checked(turn, ok);
    }
    ok
}

/// Check `bytes` against the kept-pass cache first, falling back to SHA-256 on miss.
fn check_bytes(data: Address, bytes: &[u8], expected: Option<&[u8]>) -> bool {
    if expected.is_some_and(|text| kept_match(data, bytes, text)) {
        c_api::count(&c_api::hash_kept_hits);
        return true;
    }
    c_api::count(&c_api::hash_hashed);
    match (pin_digest(bytes), expected) {
        (Some(raw), Some(text)) if hex32(&raw)[..64] == *text => {
            kept_add(data, bytes, text);
            true
        }
        _ => false,
    }
}

/// hash_ok's full check.
fn hash_ok_full(data: Address, length: u32, expected: CText) -> bool {
    c_api::count(&c_api::hash_calls);
    let expected = c_api::text(expected_here(data, length, expected));
    if !c_api::patch_overlaps(data, length) {
        return check_bytes(data, c_api::bytes_at(data, length), expected);
    }
    let len = length as usize;
    if len <= STACK_VIEW_BYTES {
        let mut stack = [0u8; STACK_VIEW_BYTES];
        let slice = &mut stack[..len];
        slice.copy_from_slice(c_api::bytes_at(data, length));
        originals_restore::patch_view(data, slice);
        return check_bytes(data, slice, expected);
    }
    let Some(view) = CBlock::<u8>::allocate(len) else {
        return false;
    };
    c_api::patch_view(data, view, length);
    let ok = check_bytes(data, c_api::block_bytes(view, length), expected);
    view.free();
    ok
}
