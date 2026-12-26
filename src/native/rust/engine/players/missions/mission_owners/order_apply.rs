//! The order in which missions were active. X4 numbers every change of the active place (the mission's number, the next
//! one in the manager; all 0 when nothing is active), and a script's remove_mission activate="previous" takes the
//! mission with the highest. A course takes the place on its player's client alone, in the Guidance script's frame, so
//! such a frame leaves the numbers as it found them and a mission made in it has none: the simulation's choice is the
//! same on every client, and never a course. SIMULATION-AFFECTING. Frame thread.
use x4::Address;
use x4::data::{mission_entry, mission_manager};

use super::active_apply::{cue_of_module, mission_id_at, missions_of};
use super::c_api::{self, MISSION_ENTRY_BYTES, sample_u32};
use super::slot1_active_apply::frame_is_guidance;
use super::state::{STATE, count};
use super::types::{FRAME_ORDER, ORDER_MAX};

/// Where the mission at index i keeps its number.
fn number_at(begin: Address, i: usize) -> Address {
    begin.offset(i * MISSION_ENTRY_BYTES + mission_entry::ACTIVE_NUMBER)
}

/// The missions of now; None when unreadable or too many.
fn missions(m: Address) -> Option<(Address, usize)> {
    missions_of(m).filter(|&(_, n)| n <= ORDER_MAX)
}

/// The number a mission had among those kept, from place `next` on, and the place behind it: X4 appends new missions
/// and keeps the others' order. A mission that was not there has none.
fn number_of(id: u64, next: usize, kept: usize, at: impl Fn(usize) -> (u64, u32)) -> (u32, usize) {
    match (next..kept).find(|&j| at(j).0 == id) {
        Some(j) => (at(j).1, j + 1),
        None => (0, next),
    }
}

/// Every mission's number and the manager's next one, kept; None when one is unreadable.
fn keep(m: Address) -> Option<()> {
    let (begin, n) = missions(m)?;
    STATE.order_next.set(sample_u32(m.offset(mission_manager::ACTIVE_NEXT))?);
    for i in 0..n {
        STATE.order.set_at(i, (mission_id_at(begin, i)?, sample_u32(number_at(begin, i))?));
    }
    STATE.order_count.set(n);
    Some(())
}

/// Every mission's number and the manager's next one, given back; None when one is unreadable.
fn give_back(m: Address) -> Option<()> {
    let (begin, n) = missions(m)?;
    let mut next = 0;
    for i in 0..n {
        let id = mission_id_at(begin, i)?;
        let now = sample_u32(number_at(begin, i))?;
        let (number, behind) = number_of(id, next, STATE.order_count.get(), |j| STATE.order.at(j));
        next = behind;
        if now != number {
            number_at(begin, i).store_plain::<u32>(number);
            count(&STATE.counts.order_back);
        }
    }
    m.offset(mission_manager::ACTIVE_NEXT).store_plain::<u32>(STATE.order_next.get());
    Some(())
}

/// An MD frame begins: FRAME_ORDER when it is the Guidance script's, and leave is owed (mpp_order_enter).
pub fn enter(cue: Address) -> u32 {
    if c_api::armed() == 0
        || STATE.order_open.get() != 0
        || c_api::slot_frame_thread() == 0
        || !(frame_is_guidance() || (!cue.is_null() && cue_of_module(cue, b"Guidance")))
    {
        return 0;
    }
    let m = c_api::mission_manager();
    if m.is_null() {
        return 0;
    }
    if keep(m).is_none() {
        count(&STATE.counts.order_left);
        return 0;
    }
    STATE.order_open.set(1);
    FRAME_ORDER
}

/// ...and ends (mpp_order_leave).
pub fn leave() {
    if STATE.order_open.get() == 0 {
        return;
    }
    STATE.order_open.set(0);
    let m = c_api::mission_manager();
    if m.is_null() || give_back(m).is_none() {
        count(&STATE.counts.order_left);
    }
}

#[cfg(test)]
mod tests {
    use super::number_of;

    #[test]
    fn a_guidance_frame_leaves_the_order_as_it_was() {
        // Kept: missions 81 (number 4), 83 (7), 82 (none). The course 84 was made in the frame, 83 went in it.
        let kept = [(81, 4), (83, 7), (82, 0)];
        let at = |j: usize| kept[j];
        let (first, next) = number_of(81, 0, 3, at);
        assert_eq!((first, next), (4, 1));
        let (second, next) = number_of(82, next, 3, at);
        assert_eq!((second, next), (0, 3));
        assert_eq!(number_of(84, next, 3, at), (0, 3));
        // The course alone went (it was the last): the others keep theirs.
        assert_eq!(number_of(83, 1, 3, at), (7, 2));
    }
}
