//! The receipt: after a tick's replay, every walker's bank and its FPC's pose hashed (the same on every client); the
//! live bank's hash for the slot scopes.
use x4::Row;
use x4::data::walking_bank;
use x4::guard::{self, Filter};

use super::c_api;
use super::state::slot;
use super::types::{
    BANK_BYTES, FIRST_SLOT, FNV_BASIS, LAST_SLOT, POSE_FLOATS, POSE_MARK, Pose, RECEIPT_DOMAIN,
};
use super::types::{bank_byte_is_slots, fold};
use super::{armed, base};
use crate::perf::sector_owner::compared;

/// The swapped bytes of the live bank as they are now (the canonical bank outside a scope; pfslot_bank_hash_live):
/// each byte by its own RVA, as C reads it.
pub fn bank_hash_live() -> u64 {
    let mut hash = FNV_BASIS;
    if base().is_null() {
        return hash;
    }
    for i in 0..BANK_BYTES {
        if bank_byte_is_slots(i) {
            let rva = walking_bank::global::INSTANCE.rva + i as u32;
            hash = fold(hash, x4::image::address_in(base(), rva).load_plain::<u8>());
        }
    }
    hash
}

/// The pose's floats that are not a row's fourth lane, byte by byte into `hash`.
fn fold_pose(mut hash: u64, pose: &Pose) -> u64 {
    for (i, value) in pose.floats.iter().enumerate().take(POSE_FLOATS) {
        if i & 3 != 3 {
            for byte in value.to_bits().to_le_bytes() {
                hash = fold(hash, byte);
            }
        }
    }
    hash
}

/// After this tick's replay: each walking slot's bank and its FPC's pose, the receipt's hash and its two halves
/// (pfslot_frame), but the bank alone where one PC works out the slot's place (`compared`). A fault in X4's pose leaves
/// every byte 0xff.
pub fn frame() {
    let mut now = 0.0;
    if !armed() || c_api::time_now(&mut now) == 0 {
        return;
    }
    for k in FIRST_SLOT..=LAST_SLOT {
        let walk = slot(k);
        walk.frame_state.set(walk.walking.get() as u8);
        walk.frame_hash.set(0);
        walk.frame_bank.set(0);
        walk.frame_pose.set(0);
        if walk.walking.get() == 0 {
            continue;
        }
        let mut hash = RECEIPT_DOMAIN.wrapping_add(u64::from(k));
        let bank = walk.bank.get();
        for (i, byte) in bank.iter().enumerate() {
            if bank_byte_is_slots(i) {
                hash = fold(hash, *byte);
            }
        }
        walk.frame_bank.set(hash); // the bank alone: which half parts when a receipt does
        let mut pose = Pose::ZERO;
        if guard::catch(Filter::AccessViolation, || c_api::pose_at(walk.fpc.get(), &mut pose, now, 1))
            .is_err()
        {
            pose.floats = [f32::from_bits(u32::MAX); POSE_FLOATS];
        }
        hash = fold_pose(hash, &pose);
        walk.frame_pose.set(fold_pose(RECEIPT_DOMAIN ^ POSE_MARK, &pose));
        walk.frame_hash.set(if compared::is_apart(k) { walk.frame_bank.get() } else { hash } | 1);
    }
}

/// The receipt's text "|W<k>:<state>:<hash16>" per slot in the mask, one snprintf each; 0 when a piece does not fit
/// (the whole text dropped; pfslot_frame_text).
pub fn frame_text(row: &mut Row<'_>, capacity: usize) -> i32 {
    for k in FIRST_SLOT..=LAST_SLOT {
        if (c_api::slot_mask() >> (k - 1)) & 1 == 0 {
            continue;
        }
        let walk = slot(k);
        row.append_text("|W").append_uint(k).append_text(":").append_uint(u32::from(walk.frame_state.get()));
        row.append_text(":").append_hex64(walk.frame_hash.get());
        if row.len() >= capacity {
            return 0;
        }
    }
    row.len() as i32
}
