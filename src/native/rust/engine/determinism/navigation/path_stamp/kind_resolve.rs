//! What X4's refresh would do with one controller (C: pstamp_kind): its own tests, in its order.
use x4::Address;
use x4::data::{navigation_controller, pathing_state};

use super::state::STATE;
use super::types::{ENTRY_BYTES, Kind};

/// The bank's pathing state of a controller (NULL when its state slots are not set up).
pub fn bank_state(controller: Address, bank: u32) -> Address {
    let state = controller.offset(navigation_controller::STATE_SLOTS).load_plain::<Address>();
    if state.is_null() { state } else { state.offset(bank as usize * pathing_state::BANK_SIZE as usize) }
}

/// The bank's transition entry of a controller (NULL when its entries are not set up).
pub fn bank_entry(controller: Address, bank: u32) -> Address {
    let entries = controller.offset(navigation_controller::TRANSITIONS).load_plain::<Address>();
    if entries.is_null() { entries } else { entries.offset(bank as usize * ENTRY_BYTES) }
}

/// The kind of controller `c` at time `now`, read bank `bank`, pre-resolved `(state, entry)` bank pointers,
/// and pre-loaded ETA `limit` (skips re-loading `STATE_SLOTS` and `TRANSITIONS` from `c`).
#[inline(always)]
pub fn kind_of_with_ptrs(
    c: Address,
    now: f64,
    bank: u32,
    state: Address,
    entry: Address,
    limit: f64,
) -> Kind {
    if c.offset(navigation_controller::REFRESHED_BANK).load_plain::<u32>() == bank {
        return Kind::Current;
    }
    let held = c.offset(navigation_controller::proposed::REFRESH_TIME).load_plain::<f64>();
    if now.partial_cmp(&held) != Some(core::cmp::Ordering::Greater) {
        return Kind::Stale;
    }
    if state.is_null() || entry.is_null() {
        return Kind::Event;
    }
    let pending = entry.load_plain::<u64>();
    let eta = state.offset(pathing_state::APPROACHING_WAYPOINT_TIME).load_plain::<f64>();
    let plain = pending == 0
        && limit >= eta
        && !(state.offset(pathing_state::ARRIVED).load_plain::<u8>() != 0
            && state.offset(pathing_state::NOTIFIED.offset).load_plain::<u8>() == 0);
    if plain { Kind::Plain } else { Kind::Event }
}

/// The kind of controller `c` at time `now`, read bank `bank` and pre-loaded ETA `limit`.
#[inline(always)]
pub fn kind_of_with_limit(c: Address, now: f64, bank: u32, limit: f64) -> Kind {
    if c.offset(navigation_controller::REFRESHED_BANK).load_plain::<u32>() == bank {
        return Kind::Current;
    }
    let held = c.offset(navigation_controller::proposed::REFRESH_TIME).load_plain::<f64>();
    if now.partial_cmp(&held) != Some(core::cmp::Ordering::Greater) {
        return Kind::Stale;
    }
    let state = c.offset(navigation_controller::STATE_SLOTS).load_plain::<Address>();
    let entries = c.offset(navigation_controller::TRANSITIONS).load_plain::<Address>();
    if state.is_null() || entries.is_null() {
        return Kind::Event;
    }
    let state = state.offset(bank as usize * pathing_state::BANK_SIZE as usize);
    let pending = entries.offset(bank as usize * ENTRY_BYTES).load_plain::<u64>();
    let eta = state.offset(pathing_state::APPROACHING_WAYPOINT_TIME).load_plain::<f64>();
    let plain = pending == 0
        && limit >= eta
        && !(state.offset(pathing_state::ARRIVED).load_plain::<u8>() != 0
            && state.offset(pathing_state::NOTIFIED.offset).load_plain::<u8>() == 0);
    if plain { Kind::Plain } else { Kind::Event }
}

/// The kind of controller `c` at time `now` and read bank `bank`; a NaN takes the branch X4's comisd takes, and a
/// controller whose pointers are not set up goes to X4's refresh.
pub fn kind_of(c: Address, now: f64, bank: u32) -> Kind {
    kind_of_with_limit(c, now, bank, STATE.switches.limit.get())
}

#[cfg(test)]
mod tests {
    use x4::Address;
    use x4::data::{navigation_controller, pathing_state};

    use super::{ENTRY_BYTES, Kind, bank_entry, bank_state, kind_of_with_limit, kind_of_with_ptrs};

    /// Pre-resolved `(state, entry)` fast path matches `kind_of_with_limit` across all four `Kind` outcomes.
    #[test]
    fn kind_of_with_ptrs_matches_kind_of_with_limit() {
        let mut ctrl = [0u8; 0x100];
        let mut states = [0u8; 2 * pathing_state::BANK_SIZE as usize];
        let mut entries = [0u8; 2 * ENTRY_BYTES];
        let c = Address::new(ctrl.as_ptr() as usize);
        let limit = -0.9999f64;

        // Wire state/entry pointers.
        ctrl[navigation_controller::STATE_SLOTS..navigation_controller::STATE_SLOTS + 8]
            .copy_from_slice(&(states.as_ptr() as usize).to_le_bytes());
        ctrl[navigation_controller::TRANSITIONS..navigation_controller::TRANSITIONS + 8]
            .copy_from_slice(&(entries.as_ptr() as usize).to_le_bytes());

        for bank in [0u32, 1u32] {
            let st = bank_state(c, bank);
            let en = bank_entry(c, bank);

            // 1. Current (REFRESHED_BANK == bank).
            ctrl[navigation_controller::REFRESHED_BANK..navigation_controller::REFRESHED_BANK + 4]
                .copy_from_slice(&bank.to_le_bytes());
            assert_eq!(kind_of_with_ptrs(c, 10.0, bank, st, en, limit).byte(), Kind::Current.byte());
            assert_eq!(
                kind_of_with_ptrs(c, 10.0, bank, st, en, limit).byte(),
                kind_of_with_limit(c, 10.0, bank, limit).byte()
            );

            // 2. Stale (held >= now).
            let other_bank = 1 - bank;
            ctrl[navigation_controller::REFRESHED_BANK..navigation_controller::REFRESHED_BANK + 4]
                .copy_from_slice(&other_bank.to_le_bytes());
            ctrl[navigation_controller::proposed::REFRESH_TIME
                ..navigation_controller::proposed::REFRESH_TIME + 8]
                .copy_from_slice(&10.0f64.to_le_bytes());
            assert_eq!(kind_of_with_ptrs(c, 10.0, bank, st, en, limit).byte(), Kind::Stale.byte());
            assert_eq!(
                kind_of_with_ptrs(c, 10.0, bank, st, en, limit).byte(),
                kind_of_with_limit(c, 10.0, bank, limit).byte()
            );

            // 3. Plain (now > held, pending == 0, eta <= limit, not unnotified arrived).
            ctrl[navigation_controller::proposed::REFRESH_TIME
                ..navigation_controller::proposed::REFRESH_TIME + 8]
                .copy_from_slice(&9.0f64.to_le_bytes());
            let sb = bank as usize * pathing_state::BANK_SIZE as usize;
            let eb = bank as usize * ENTRY_BYTES;
            entries[eb..eb + 8].copy_from_slice(&0u64.to_le_bytes());
            states[sb + pathing_state::APPROACHING_WAYPOINT_TIME
                ..sb + pathing_state::APPROACHING_WAYPOINT_TIME + 8]
                .copy_from_slice(&(-1.0f64).to_le_bytes());
            states[sb + pathing_state::ARRIVED] = 0;
            states[sb + pathing_state::NOTIFIED.offset] = 0;
            assert_eq!(kind_of_with_ptrs(c, 10.0, bank, st, en, limit).byte(), Kind::Plain.byte());
            assert_eq!(
                kind_of_with_ptrs(c, 10.0, bank, st, en, limit).byte(),
                kind_of_with_limit(c, 10.0, bank, limit).byte()
            );

            // 4. Event (pending != 0).
            entries[eb..eb + 8].copy_from_slice(&1u64.to_le_bytes());
            assert_eq!(kind_of_with_ptrs(c, 10.0, bank, st, en, limit).byte(), Kind::Event.byte());
            assert_eq!(
                kind_of_with_ptrs(c, 10.0, bank, st, en, limit).byte(),
                kind_of_with_limit(c, 10.0, bank, limit).byte()
            );
            entries[eb..eb + 8].copy_from_slice(&0u64.to_le_bytes());
        }
    }
}
