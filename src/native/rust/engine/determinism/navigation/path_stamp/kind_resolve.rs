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
