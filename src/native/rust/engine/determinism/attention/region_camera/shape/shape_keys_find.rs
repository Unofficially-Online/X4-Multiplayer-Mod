//! The aligned object keys (C's rc_shape_record_ok, rc_shape_record_key, rc_shape_key_first): one key per body
//! record of an object, recorded once in an insert-only open-addressed table. Asked on X4's MoveWorker / physics
//! threads by the refresh stub and by the join's shape hold.
use x4::lockstep::mix;
use x4::{Address, Ordering};

use super::super::state::SHAPE_KEY_TABLE;
use super::super::types::SHAPE_KEYS;

/// An object's pair of body record pointers (+0x260 and +0x268; no fact names them).
const BODY_RECORDS: usize = 0x260;
/// A body record's holder pointer.
const RECORD_HOLDER: usize = 0x20;
/// The lowest user address a record may have.
const USER_LOW: usize = 0x10000;
/// The end of the user address range.
const USER_END: usize = 0x7fff_ffff_0000;
/// The record's `which` when the holder is neither record's.
const OTHER_RECORD: u64 = 2;

/// A body record pointer of the +0x260 / +0x268 pair: aligned and in the user address range.
pub fn record_ok(record: Address) -> bool {
    let p = record.value();
    (USER_LOW..USER_END).contains(&p) && p & 7 == 0
}

/// The table key of one body record of an object: the object key and the record (0: the holder of the +0x260
/// record, 1: of +0x268, 2: another), mixed; never 0 (an empty slot).
pub fn record_key(key: u64, owner: Address, holder: Address) -> u64 {
    let mut which = OTHER_RECORD;
    if !owner.is_null()
        && let Some(records) = owner.offset(BODY_RECORDS).read::<[usize; 2]>()
    {
        for (i, record) in (0u64..).zip(records) {
            if which != OTHER_RECORD {
                break;
            }
            let record = Address::new(record);
            if record_ok(record) && record.offset(RECORD_HOLDER).read::<usize>() == Some(holder.value()) {
                which = i;
            }
        }
    }
    let k = mix(key.wrapping_mul(4).wrapping_add(which));
    if k != 0 { k } else { 1 }
}

/// 1 when the key is new (now recorded), 0 when seen, -1 when the table is full (half its slots probed). A look
/// first: a slot once filled keeps its key, so only an empty one needs the exchange.
pub fn key_first(key: u64) -> i32 {
    let mask = SHAPE_KEYS - 1;
    // C's (unsigned)(lockstep_mix(key) & (RC_SHAPE_KEYS - 1)): the low 18 bits.
    let mut h = (mix(key) & mask as u64) as usize;
    for _ in 0..SHAPE_KEYS / 2 {
        // C's InterlockedCompareExchange64(&rc_shape_keys[h], key, 0): the bits of the key as a LONG64.
        let mut seen = SHAPE_KEY_TABLE[h].load(Ordering::SeqCst);
        if seen == 0 {
            match SHAPE_KEY_TABLE[h].compare_exchange(
                0,
                key.cast_signed(),
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => return 1,
                Err(other) => seen = other,
            }
        }
        if seen.cast_unsigned() == key {
            return 0;
        }
        h = (h + 1) & mask;
    }
    -1
}
