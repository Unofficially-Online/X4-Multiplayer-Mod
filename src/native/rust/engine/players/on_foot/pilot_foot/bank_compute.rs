//! The walking bank's hash for the tick's receipt: the bank without this client's own bytes, then X4's player's
//! first-person flag, plus deterministic canonicalization of the bank at install / walking start.
use x4::data::{player, walking_bank};
use x4::facts::Global;

use super::state::STATE;
use super::types::{FootState, HASH_DOMAIN, HASH_PRIME, NEGATIVE_ZERO_BITS};
use super::{at, base, canonical_player};
use crate::perf::sector_owner::compared;

/// The bank's size in bytes.
pub const BANK_BYTES: usize = walking_bank::proposed::SIZE as usize;

/// The walking bank's non-local fields X4 zeroes on a FIRST_PERSON reset (0xd7d6c0 / 0xd7cdb0), each by its
/// own RVA so client-local CONTEXTS_REQUESTED and SEAT_COUNT stay untouched.
pub static BANK_START: [(Global, usize); 12] = [
    (walking_bank::global::INSTANCE, 8),
    (walking_bank::global::LOOK_YAW, 4),
    (walking_bank::proposed::global::PITCH_TRIPLE_HEAD, 8),
    (walking_bank::global::LOOK_PITCH, 4),
    (walking_bank::proposed::global::THIRD_TRIPLE_HEAD, 8),
    (walking_bank::proposed::global::THIRD_TRIPLE_TAIL, 4),
    (walking_bank::proposed::global::WALK_TRIPLE_HEAD, 8),
    (walking_bank::proposed::global::WALK_TRIPLE_TAIL, 4),
    (walking_bank::proposed::global::HELD_STATE_BYTES_LOW, 4),
    (walking_bank::proposed::global::HELD_STATE_BYTES_MIDDLE, 8),
    (walking_bank::proposed::global::HELD_STATE_BYTES_HIGH, 4),
    (walking_bank::proposed::global::HELD_STATE_BYTE_END, 1),
];

/// The bank's bytes; None when unreadable or before arming.
pub fn bank_read() -> Option<[u8; BANK_BYTES]> {
    if base().is_null() {
        return None;
    }
    let mut bank = [0u8; BANK_BYTES];
    if !at(walking_bank::global::INSTANCE.rva).read_into(&mut bank) {
        return None;
    }
    Some(bank)
}

/// The bank's offset of one of its globals.
fn bank_offset(rva: u32) -> usize {
    (rva - walking_bank::global::INSTANCE.rva) as usize
}

/// This client's own bytes cleared: the seat count and its own context requests (K1).
pub fn bank_clear_own(bank: &mut [u8; BANK_BYTES]) {
    let counter = bank_offset(walking_bank::global::SEAT_COUNT.rva);
    bank[counter..counter + 4].fill(0);
    bank[bank_offset(walking_bank::global::CONTEXTS_REQUESTED.rva)] = 0;
}

/// Reset the non-local bytes of a walking bank copy to X4's clean start state with `FIRST_PERSON = active`,
/// preserving client-local CONTEXTS_REQUESTED and SEAT_COUNT.
#[cfg(test)]
pub fn canonicalize_bank_bytes(bank: &mut [u8; BANK_BYTES], active: u8) {
    for &(field, size) in &BANK_START {
        let offset = bank_offset(field.rva);
        bank[offset..offset + size].fill(0);
    }
    let tap = bank_offset(walking_bank::global::LAST_FORWARD_PRESS.rva);
    bank[tap..tap + 8].copy_from_slice(&(-1.0f64).to_le_bytes());
    bank[bank_offset(walking_bank::global::FIRST_PERSON.rva)] = active;
}

/// Canonicalize X4's live walking bank and canonical player's FIRST_PERSON_CONTROLS byte to `active`
/// without calling X4's context callback (preserving client-local K1 bytes and input +0x9063).
pub fn canonicalize(active: u8) {
    if bank_read().is_some() {
        for &(field, size) in &BANK_START {
            let address = at(field.rva);
            match size {
                8 => address.store_plain::<u64>(0),
                4 => address.store_plain::<u32>(0),
                _ => address.store_plain::<u8>(0),
            }
        }
        at(walking_bank::global::LAST_FORWARD_PRESS.rva).store_plain::<f64>(-1.0);
        at(walking_bank::global::FIRST_PERSON.rva).store_plain::<u8>(active);
    }
    if let Some(player_object) = canonical_player()
        && player_object.offset(player::proposed::FIRST_PERSON_CONTROLS).read::<u8>().is_some()
    {
        player_object.offset(player::proposed::FIRST_PERSON_CONTROLS).store_plain::<u8>(active);
    }
}

/// Hash a walking bank copy (without this client's own bytes) and optional canonical player first-person byte.
pub fn bank_hash_of(mut bank: [u8; BANK_BYTES], player_first_person: Option<u8>) -> u64 {
    bank_clear_own(&mut bank);
    // The two look values: a negative zero is a zero (a menu on slot 1's client passes -0.0).
    for look in [walking_bank::global::LOOK_YAW.rva, walking_bank::global::LOOK_PITCH.rva] {
        let at_look = bank_offset(look);
        let bits = u32::from_le_bytes(bank[at_look..at_look + 4].try_into().expect("four bytes"));
        if bits == NEGATIVE_ZERO_BITS {
            bank[at_look..at_look + 4].fill(0);
        }
    }
    let mut hash = HASH_DOMAIN;
    for byte in bank {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(HASH_PRIME);
    }
    if let Some(flag) = player_first_person {
        hash ^= u64::from(flag);
        hash = hash.wrapping_mul(HASH_PRIME);
    }
    hash | 1
}

/// The walking bank's hash without this client's own bytes, then the player's first-person flag; 0 unreadable
/// (pfoot_bank_hash).
pub fn bank_hash() -> u64 {
    let Some(bank) = bank_read() else { return 0 };
    let player_flag = canonical_player()
        .and_then(|player_object| player_object.offset(player::proposed::FIRST_PERSON_CONTROLS).read::<u8>());
    bank_hash_of(bank, player_flag)
}

/// The state the receipt names: where one PC alone moves slot 1 (`apart`), its ship lands and starts there some steps before
/// it does on the others (perf/sector_owner/moors.rs), so in its seat is in its seat, in a dock or not.
fn told_state(state: FootState, apart: bool) -> FootState {
    if apart && state == FootState::DOCKED { FootState::SEATED } else { state }
}

/// The tick's receipt part after the replay: hashed while slot 1 walks or its context is on (pfoot_frame).
pub fn frame() {
    let state = told_state(STATE.state.get(), compared::is_apart(1));
    let on = STATE.on.is_set();
    let flag = (state.value() & 3) | if on { 4 } else { 0 } | if state == FootState::POST { 8 } else { 0 };
    STATE.frame_flag.set(flag as u8);
    STATE.frame_hash.set(if on || state != FootState::SEATED { bank_hash() } else { 0 });
}

#[cfg(test)]
mod tests {
    use x4::data::walking_bank;

    use super::{
        BANK_BYTES, FootState, bank_clear_own, bank_hash_of, bank_offset, canonicalize_bank_bytes, told_state,
    };

    /// THE FAULT: player 1 took off alone, and until the other PC heard of it the check had docked there and seated here. Who
    /// is out of the seat is told as ever, and in a world all PCs share so is the dock.
    #[test]
    fn a_dock_is_not_told_where_one_pc_moves_the_player() {
        let all =
            [FootState::SEATED, FootState::LEAVING, FootState::WALKING, FootState::DOCKED, FootState::POST];
        assert!(all.iter().all(|&own| told_state(own, false) == own));
        assert_eq!(all.map(|own| told_state(own, true)), [all[0], all[1], all[2], all[0], all[4]]);
    }

    /// Variant A (stale global across in-place resync): clients starting with FIRST_PERSON=0 vs 1 converge
    /// to identical non-local walking bank bytes and identical bank_hash after canonicalization.
    #[test]
    fn canonicalize_eliminates_stale_first_person_desync() {
        let mut slot1 = [0u8; BANK_BYTES];
        let mut slot2 = [0u8; BANK_BYTES];
        let fp = bank_offset(walking_bank::global::FIRST_PERSON.rva);
        let req = bank_offset(walking_bank::global::CONTEXTS_REQUESTED.rva);
        let seat = bank_offset(walking_bank::global::SEAT_COUNT.rva);
        let tap = bank_offset(walking_bank::global::LAST_FORWARD_PRESS.rva);
        let yaw = bank_offset(walking_bank::global::LOOK_YAW.rva);

        // Slot 1 has clean 0; Slot 2 has stale FIRST_PERSON=1, stale tap time, and different local K1 bytes.
        slot1[fp] = 0;
        slot1[req] = 1;
        slot1[seat..seat + 4].copy_from_slice(&0u32.to_le_bytes());
        slot1[tap..tap + 8].copy_from_slice(&(-1.0f64).to_le_bytes());

        slot2[fp] = 1;
        slot2[req] = 0;
        slot2[seat..seat + 4].copy_from_slice(&2u32.to_le_bytes());
        slot2[tap..tap + 8].copy_from_slice(&12.5f64.to_le_bytes());
        slot2[yaw..yaw + 4].copy_from_slice(&0.25f32.to_le_bytes());

        assert_ne!(bank_hash_of(slot1, Some(0)), bank_hash_of(slot2, Some(0)));

        canonicalize_bank_bytes(&mut slot1, 0);
        canonicalize_bank_bytes(&mut slot2, 0);

        // Client-local bytes are preserved on each client.
        assert_eq!(slot1[req], 1);
        assert_eq!(slot1[seat..seat + 4], 0u32.to_le_bytes());
        assert_eq!(slot2[req], 0);
        assert_eq!(slot2[seat..seat + 4], 2u32.to_le_bytes());

        // Non-local bytes and bank hashes are 100% bit-identical.
        assert_eq!(slot1[fp], 0);
        assert_eq!(slot2[fp], 0);
        assert_eq!(slot1[tap..tap + 8], (-1.0f64).to_le_bytes());
        assert_eq!(slot2[tap..tap + 8], (-1.0f64).to_le_bytes());
        assert_eq!(bank_hash_of(slot1, Some(0)), bank_hash_of(slot2, Some(0)));

        let mut cmp1 = slot1;
        let mut cmp2 = slot2;
        bank_clear_own(&mut cmp1);
        bank_clear_own(&mut cmp2);
        assert_eq!(cmp1, cmp2);
    }

    /// Variant B (pre-window focus asymmetry): focused client (FIRST_PERSON=1, FIRST_PERSON_CONTROLS=1) vs
    /// unfocused client (0, 0) converge to identical hashes at canonicalize(0) and after replay(1).
    #[test]
    fn canonicalize_resolves_pre_window_focus_asymmetry() {
        let mut focused = [0u8; BANK_BYTES];
        let mut unfocused = [0u8; BANK_BYTES];
        let fp = bank_offset(walking_bank::global::FIRST_PERSON.rva);
        let held_mid = bank_offset(walking_bank::proposed::global::HELD_STATE_BYTES_MIDDLE.rva);

        focused[fp] = 1;
        focused[held_mid] = 1;
        let mut focused_player_fp = 1u8;
        let mut unfocused_player_fp = 0u8;

        assert_ne!(
            bank_hash_of(focused, Some(focused_player_fp)),
            bank_hash_of(unfocused, Some(unfocused_player_fp))
        );

        // Canonicalization at install() resets both to match STATE.on == 0.
        canonicalize_bank_bytes(&mut focused, 0);
        canonicalize_bank_bytes(&mut unfocused, 0);
        focused_player_fp = 0;
        unfocused_player_fp = 0;
        let hash_off = bank_hash_of(focused, Some(focused_player_fp));
        assert_eq!(hash_off, bank_hash_of(unfocused, Some(unfocused_player_fp)));

        // Replayed initial SPACE / CONTEXT_FIRST_PERSON / 1 edge turns both to 1 identically.
        canonicalize_bank_bytes(&mut focused, 1);
        canonicalize_bank_bytes(&mut unfocused, 1);
        focused_player_fp = 1;
        unfocused_player_fp = 1;
        let hash_on = bank_hash_of(focused, Some(focused_player_fp));
        assert_eq!(hash_on, bank_hash_of(unfocused, Some(unfocused_player_fp)));
        assert_ne!(hash_off, hash_on);
    }
}
