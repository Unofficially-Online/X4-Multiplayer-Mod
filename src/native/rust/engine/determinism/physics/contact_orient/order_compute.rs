//! The portable order of a contact pair, on X4's simulation and Jolt job threads through the stubs: each body's
//! rank and key (its owner's portable ID, else the owner's runtime ID, else its BodyID), the carry X4's compare
//! would leave, the counters and the agree digest (C: corient_hash, corient_body, corient_cf).
use x4::data::component::RUNTIME_ID;
use x4::data::destructible::PHYSICS_RECORDS;
use x4::data::jolt_body::proposed::{ID, USER_DATA};
use x4::data::physics_body_record::proposed::OWNER;
use x4::image::rva900_of;
use x4::{Address, Ordering};

use super::c_api;
use super::state::STATE;
use super::types::{CACHE_SITE, ON, RANK_BODY_ID, RANK_PORTABLE, RANK_RUNTIME, REVERSE, SITES};

/// FNV-1a's offset basis.
const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a's prime.
const FNV_PRIME: u64 = 0x0100_0000_01b3;
/// `which` of a body without an owner.
const WHICH_NONE: u8 = 3;
/// `which` of a body whose record is not one of its owner's two.
const WHICH_OTHER: u8 = 2;

/// FNV-1a of `bytes` from `hash` (C's corient_hash).
pub fn hash(hash: u64, bytes: &[u8]) -> u64 {
    let mut hash = hash;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// A body's place in the order: its rank, its key and which record of its owner it is (C's corient_body).
pub fn rank_body(body: Address) -> (u32, u64, u8) {
    let record =
        (!body.is_null()).then(|| body.offset(USER_DATA).read::<usize>()).flatten().filter(|r| *r != 0);
    let owner = record.and_then(|r| Address::new(r).offset(OWNER.offset).read::<usize>()).filter(|o| *o != 0);
    let runtime =
        owner.and_then(|o| Address::new(o).offset(RUNTIME_ID.offset).read::<u64>()).filter(|r| *r != 0);
    if let (Some(record), Some(owner), Some(runtime)) = (record, owner, runtime) {
        let owner = Address::new(owner);
        let records = owner.offset(PHYSICS_RECORDS).read::<[usize; 2]>();
        let mine = records.filter(|pair| record == pair[0] || record == pair[1]);
        let which = match mine {
            Some(pair) if record == pair[0] => 0,
            Some(_) => 1,
            None => WHICH_OTHER,
        };
        let key = if mine.is_some() { c_api::owner_key(runtime) } else { 0 };
        if key != 0 {
            return (RANK_PORTABLE, key, which);
        }
        let vtable = owner.read::<usize>().unwrap_or(0);
        STATE.last_owner.swap(runtime as i64, Ordering::SeqCst);
        let base = x4::image::base() as usize;
        let vtable_rva = if vtable >= base { rva900_of(Address::new(vtable)) as i64 } else { 0 };
        STATE.last_vtable.swap(vtable_rva, Ordering::SeqCst);
        return (RANK_RUNTIME, runtime, which);
    }
    let id = if body.is_null() { 0 } else { body.offset(ID).read::<u32>().unwrap_or(0) };
    (RANK_BODY_ID, u64::from(id), WHICH_NONE)
}

/// Why `rank_body` finds no owner for the live `body`: 1 it has no record, 2 its record names none, 4 the owner has no number.
pub fn why_ownerless(body: Address) -> i64 {
    let named = |from: Address, at: usize| from.offset(at).read::<usize>().filter(|value| *value != 0);
    let Some(record) = named(body, USER_DATA) else { return 1 };
    if named(Address::new(record), OWNER.offset).is_none() { 2 } else { 4 }
}

/// The carry X4's compare at `site` would leave for x.ID < y.ID: in the portable order when ON, reversed when
/// REVERSE, else X4's; an unreadable pair is counted as a failure and answered as X4's (C's corient_cf).
pub fn carry(x: Address, y: Address, site: u32) -> bool {
    let ix =
        if x.is_null() || y.is_null() || site as usize >= SITES { None } else { x.offset(ID).read::<u32>() };
    let iy = ix.and_then(|_| y.offset(ID).read::<u32>());
    let (Some(ix), Some(iy)) = (ix, iy) else {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        return false; // C answers ix < iy with iy still 0
    };
    let native = ix < iy;
    let (rx, kx, wx) = rank_body(x);
    let (ry, ky, wy) = rank_body(y);
    let less = if rx != ry {
        rx < ry // a portable owner first, then a runtime-keyed one, then an ownerless body
    } else if rx == RANK_BODY_ID {
        native // two ownerless bodies: their BodyIDs, as before
    } else if kx != ky {
        kx < ky
    } else if wx != wy {
        wx < wy
    } else {
        native // one owner's other records: their BodyIDs
    };
    let i = site as usize;
    STATE.calls[i].fetch_add(1, Ordering::SeqCst);
    if less != native {
        STATE.flips[i].fetch_add(1, Ordering::SeqCst);
    }
    if rx == RANK_RUNTIME || ry == RANK_RUNTIME {
        STATE.unkeyed.fetch_add(1, Ordering::SeqCst);
    }
    if rx == RANK_BODY_ID || ry == RANK_BODY_ID {
        STATE.bodyid.fetch_add(1, Ordering::SeqCst);
        if rx == ry {
            STATE.nobodys.fetch_add(1, Ordering::SeqCst);
            STATE.nobodys_why.fetch_or(why_ownerless(x) | why_ownerless(y), Ordering::SeqCst);
        }
    } else if site == CACHE_SITE {
        let tick = c_api::stats_issued();
        let (k1, k2) = if less { (kx, ky) } else { (ky, kx) };
        let (w1, w2) = if less { (wx, wy) } else { (wy, wx) };
        let agree = u8::from(less == native);
        let mut h = FNV_BASIS;
        h = hash(h, &tick.to_le_bytes());
        h = hash(h, &k1.to_le_bytes());
        h = hash(h, &[w1]);
        h = hash(h, &k2.to_le_bytes());
        h = hash(h, &[w2]);
        h = hash(h, &[agree]);
        STATE.agree.fetch_add(h as i64, Ordering::SeqCst);
    }
    match STATE.mode.get() {
        ON => less,
        REVERSE => !less,
        _ => native,
    }
}
