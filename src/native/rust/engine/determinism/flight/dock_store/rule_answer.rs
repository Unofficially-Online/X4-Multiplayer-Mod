//! The rule X4 calls at the nine calls: X4's own answer first, then "no" for a ship a player keeps (C: dks_rule).
use core::ffi::c_void;

use x4::{Address, Ordering};

use super::c_api;
use super::keeper_find::keeper;
use super::state::{Refusal, STATE};
use crate::perf::sector_owner;

/// X4's arguments after the container and the ship: three flags passed through.
pub type Flags = [u8; 3];

/// X4's answer for (container, ship, flags), then 0 when a player keeps the ship (observe: X4's answer, counted). Where a sector has
/// an owner, the answer for a dead ship is that of every PC (`sector_owner::is_stored`).
pub fn answer(pick: bool, container: *mut c_void, ship: *mut c_void, flags: Flags) -> u8 {
    let may = c_api::may(container, ship, flags);
    STATE.calls.fetch_add(1, Ordering::SeqCst);
    let ship = Address::new(ship as usize);
    let holder = Address::new(container as usize);
    let is_asked = !ship.is_null() && !holder.is_null();
    let may = if is_asked { sector_owner::is_stored(holder, ship, may != 0).into() } else { may };
    if may == 0 || STATE.installed.get() == 0 || ship.is_null() {
        return may;
    }
    STATE.allowed.fetch_add(1, Ordering::SeqCst);
    let Some((slot, why)) = keeper(ship, pick) else {
        return may;
    };
    STATE.refused[why as usize].fetch_add(1, Ordering::SeqCst);
    STATE.slots[slot as usize].fetch_add(1, Ordering::SeqCst);
    let last = Refusal { why, slot, tick: c_api::stats_issued() };
    STATE.last.set(last);
    if STATE.first.get().slot == 0 {
        STATE.first.set(last);
    }
    if STATE.observe.get() != 0 { may } else { 0 }
}
