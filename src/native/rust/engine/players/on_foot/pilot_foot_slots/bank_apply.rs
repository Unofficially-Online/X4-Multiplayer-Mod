//! Slot k's walking bank in X4's live bank: the swap at its scope's entry and exit, and X4's bank start after a
//! stand-up.
use x4::data::walking_bank;

use super::state::slot;
use super::types::{BANK_START, bank_byte_is_slots};
use super::{armed, at, base, moves};

/// The live bank and slot k's store swap every byte that is slot k's (pslot_enter / pslot_leave call it;
/// pfslot_bank_exchange). Nothing before arming, outside 2..N or without the base.
pub fn exchange(k: u32) {
    if !armed() || !moves(k) || base().is_null() {
        return;
    }
    let live = at(walking_bank::global::INSTANCE.rva);
    let walk = slot(k);
    let mut store = walk.bank.get();
    for (i, stored) in store.iter_mut().enumerate() {
        if bank_byte_is_slots(i) {
            let byte = live.offset(i).load_plain::<u8>();
            live.offset(i).store_plain(*stored);
            *stored = byte;
        }
    }
    walk.bank.set(store);
}

/// X4's bank start after a stand-up, on the live bank (slot k's inside its scope): the fields X4's first update
/// zeroes, each by its own RVA, the last forward press -1.0, then FIRST_PERSON = `active` (pfslot_bank_start).
pub fn start(active: u8) {
    for (field, size) in &BANK_START {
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

#[cfg(test)]
mod tests {
    use x4::data::walking_bank;

    use super::{BANK_START, bank_byte_is_slots};
    use crate::players::on_foot::pilot_foot::bank_compute;

    /// BANK_START in pilot_foot and pilot_foot_slots must stay identical and never overlap client-local
    /// CONTEXTS_REQUESTED or SEAT_COUNT bytes.
    #[test]
    fn bank_start_matches_pilot_foot_and_preserves_client_local_bytes() {
        assert_eq!(BANK_START.len(), bank_compute::BANK_START.len());
        let base = walking_bank::global::INSTANCE.rva as usize;
        for (&(a, a_size), &(b, b_size)) in BANK_START.iter().zip(bank_compute::BANK_START.iter()) {
            assert_eq!(a.rva, b.rva);
            assert_eq!(a_size, b_size);
            let start = a.rva as usize - base;
            for offset in start..start + a_size {
                assert!(bank_byte_is_slots(offset));
            }
        }
        assert!(bank_byte_is_slots(walking_bank::global::FIRST_PERSON.rva as usize - base));
        assert!(!bank_byte_is_slots(walking_bank::global::CONTEXTS_REQUESTED.rva as usize - base));
        let seat = walking_bank::global::SEAT_COUNT.rva as usize - base;
        for offset in seat..seat + 4 {
            assert!(!bank_byte_is_slots(offset));
        }
    }
}
