//! The key of a contact constraint, on the thread that solves its island: the FNV-1a hash of what every client
//! holds alike (the bodies' owners by portable ID, the normal through the inertia scales, the points), written
//! where X4's comparator reads it; the ties X4's sort left (C: iorder_fnv, iorder_pointer_like, iorder_body,
//! iorder_key, iorder_rekey_range, iorder_ties_in).
use x4::Address;
use x4::data::component::RUNTIME_ID;
use x4::data::destructible::PHYSICS_RECORDS;
use x4::data::jolt_body::proposed::{POSITION, ROTATION, USER_DATA};
use x4::data::jolt_contact_constraint::proposed::{
    FNV1A_OFFSET_BASIS, FNV1A_PRIME, HEAD, POINT_COUNT, POINTS as POINTS_AT, SORT_KEY,
};
use x4::data::physics_body_record::proposed::OWNER;

use super::state::STATE;
use super::types::{
    ARRAY, HEAD_HASHED, POINT, POINT_HASHED, POINTS, STRIDE, WHICH_FIRST, WHICH_PLACE, WHICH_PLACE_ALONE,
    WHICH_PLACE_SECOND, WHICH_SECOND,
};

/// FNV-1a of `bytes` from `hash` (C's iorder_fnv).
fn fnv(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(FNV1A_PRIME))
}

/// The qwords of `bytes` that read like a user-space pointer (the high dword 1 .. 0x7fff: two floats would make it
/// a denormal) (C's iorder_pointer_like).
fn pointer_like(bytes: &[u8]) -> u64 {
    bytes
        .chunks_exact(8)
        .filter(|word| {
            let high = u32::from_le_bytes([word[4], word[5], word[6], word[7]]);
            (1..=0x7fff).contains(&high)
        })
        .count() as u64
}

/// The counter `cell` one up, as C's plain `++`.
fn bump(cell: &x4::Cell<u64>, by: u64) {
    cell.set(cell.get().wrapping_add(by));
}

/// The hash of a body's place and turn, the bytes of three and four floats; None when unreadable.
fn place_of(body: Address) -> Option<u64> {
    let at = body.offset(POSITION).read::<[u8; 12]>()?;
    let turn = body.offset(ROTATION).read::<[u8; 16]>()?;
    Some(fnv(fnv(FNV1A_OFFSET_BASIS, &at), &turn))
}

/// A body's part of the key: its owner's portable ID and which of the owner's two records it is, keyed true; else
/// the hash of where it stands and which of the owner's records it is, false: a thing made in this step has no portable ID
/// before the next one begins, and its BodyID is another on every PC. Both records' bodies can stand at one place and touch
/// the same thing; without the record's number their contacts would be ties (C's iorder_body).
fn body_part(body: Address) -> (u64, u8, bool) {
    let owned = (!body.is_null())
        .then(|| body.offset(USER_DATA).read::<usize>())
        .flatten()
        .filter(|record| *record != 0)
        .and_then(|record| {
            let owner = Address::new(record).offset(OWNER.offset).read::<usize>().filter(|o| *o != 0)?;
            let owner = Address::new(owner);
            let runtime = owner.offset(RUNTIME_ID.offset).read::<u64>().filter(|r| *r != 0)?;
            let records = owner.offset(PHYSICS_RECORDS).read::<[usize; 2]>()?;
            Some((record, runtime, records))
        });
    let mut unnamed = WHICH_PLACE_ALONE;
    if let Some((record, runtime, records)) = owned
        && (record == records[0] || record == records[1])
    {
        let is_first = record == records[0];
        let key = STATE.owner_key.get().map_or(0, |owner_key| owner_key(runtime));
        if key != 0 {
            return (key, if is_first { WHICH_FIRST } else { WHICH_SECOND }, true);
        }
        unnamed = if is_first { WHICH_PLACE } else { WHICH_PLACE_SECOND };
    }
    let place = if body.is_null() { None } else { place_of(body) };
    (place.unwrap_or(0), unnamed, false)
}

/// The key of the constraint at `c`: the bodies' parts, the head, the point count and each point's first 24 bytes;
/// 0 when unreadable, never 0 otherwise (C's iorder_key).
fn key_of(c: Address) -> u64 {
    let (Some(bodies), Some(head), Some(count)) = (
        c.read::<[usize; 2]>(),
        c.offset(HEAD).read::<[u8; HEAD_HASHED]>(),
        c.offset(POINT_COUNT).read::<u32>(),
    ) else {
        return 0;
    };
    let mut hash = FNV1A_OFFSET_BASIS;
    for body in bodies {
        let (key, which, keyed) = body_part(Address::new(body));
        if !keyed {
            bump(&STATE.unkeyed, 1);
        }
        hash = fnv(hash, &key.to_le_bytes());
        hash = fnv(hash, &[which]);
    }
    bump(&STATE.pointerish, pointer_like(&head));
    hash = fnv(hash, &head);
    let count = if count == 0 || count > POINTS {
        bump(&STATE.badcount, 1);
        0
    } else {
        count
    };
    hash = fnv(hash, &count.to_le_bytes());
    for k in 0..count as usize {
        let Some(point) = c.offset(POINTS_AT + POINT * k).read::<[u8; POINT_HASHED]>() else {
            return 0;
        };
        bump(&STATE.pointerish, pointer_like(&point));
        hash = fnv(hash, &point);
    }
    if hash == 0 { 1 } else { hash }
}

/// The manager's constraint array; None when unreadable or NULL.
pub fn array_of(manager: Address) -> Option<Address> {
    manager.offset(ARRAY).read::<usize>().filter(|array| *array != 0).map(Address::new)
}

/// The constraint of index slot `at` (C's `array + *i * IORDER_STRIDE`; the index read as C's plain load).
fn constraint_at(array: Address, at: Address) -> Address {
    array.offset(at.load_plain::<u32>() as usize * STRIDE)
}

/// The index slots [begin, end), 4 bytes each.
fn slots(begin: Address, end: Address) -> impl Iterator<Item = Address> {
    (begin.value()..end.value()).step_by(4).map(Address::new)
}

/// The constraints [begin, end) of the manager's array rekeyed; false when one was unreadable (C's
/// iorder_rekey_range).
pub fn rekey_range(begin: Address, end: Address, manager: Address) -> bool {
    if begin.is_null() || end.value() < begin.value() || manager.is_null() {
        return false;
    }
    let Some(array) = array_of(manager) else {
        return false;
    };
    for at in slots(begin, end) {
        let c = constraint_at(array, at);
        let key = key_of(c);
        if key == 0 {
            return false;
        }
        c.offset(SORT_KEY).store_plain::<u64>(key);
    }
    true
}

/// Equal neighbouring keys among the sorted constraints [begin, end) (C's iorder_ties_in).
pub fn ties_in(begin: Address, end: Address, manager: Address) -> u64 {
    let Some(array) = array_of(manager) else {
        return 0;
    };
    let mut ties = 0;
    let mut previous = 0;
    for at in slots(begin, end) {
        let key = constraint_at(array, at).offset(SORT_KEY).read::<u64>().unwrap_or(0);
        if at != begin && key == previous {
            ties += 1;
        }
        previous = key;
    }
    ties
}
