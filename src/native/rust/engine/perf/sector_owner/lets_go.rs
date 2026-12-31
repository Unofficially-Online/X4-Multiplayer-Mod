//! A SHIP THAT HAS LEFT ITS DOCK AT ITS OWNER LETS GO OF IT HERE, also in the station a player walks in. A turn, a crossing and a
//! look's put have X4 let such a ship out (session/own_snap/docks_of.h). Until row 81 was cured none of them did it in that one
//! station: C took it for the ship the player was in, and all ships in its docks for the player's.
//! SO DOES WHAT LIES IN THE SHIP A PLAYER IS IN: a fighter in its dock, a laser tower that comes up through its bay. All that was
//! the player's, too, and no other PC let it out before the sector opened (row 116, lays67-near: four towers, 950 steps and more).
//! `sown_lo_aboard`, each PC's own, counts those: above 0 THIS CURE HAS DONE SOMETHING, on a PC that does not own the sector.
//! Each PC's own: `sown_lo_left`, ships that let go here; `sown_lo_beside`, of these the ones out of a dock of a station a
//! player walks in: THE CURE HAS DONE SOMETHING when it is above 0; `sown_lo_stuck`, those X4 did not let go. 0 is expected.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

/// See above: `sown_lo_left`,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// `sown_lo_beside`
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// `sown_lo_stuck`
static STUCK: AtomicU64 = AtomicU64::new(0);
/// and `sown_lo_aboard`.
static ABOARD: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&LEFT, &BESIDE, &STUCK, &ABOARD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What one ship adds to the four: whether it `did` let go, whether its dock `is_beside` a player who walks, and whether it
/// `is_aboard` the ship a player is in.
pub(super) const fn adds(did: bool, is_beside: bool, is_aboard: bool) -> [u64; 4] {
    [did as u64, (did && is_beside) as u64, !did as u64, (did && is_aboard) as u64]
}

/// A ship was to let go of its dock.
fn lets_go(did: i32, is_beside: i32, is_aboard: i32) {
    let [left, beside, stuck, aboard] = adds(did != 0, is_beside != 0, is_aboard != 0);
    LEFT.fetch_add(left, Relaxed);
    BESIDE.fetch_add(beside, Relaxed);
    STUCK.fetch_add(stuck, Relaxed);
    ABOARD.fetch_add(aboard, Relaxed);
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_lo_left", LEFT.load(Relaxed));
    row.u64("sown_lo_beside", BESIDE.load(Relaxed));
    row.u64("sown_lo_stuck", STUCK.load(Relaxed));
}

/// The part of the row for the newest numbers.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_lo_aboard", ABOARD.load(Relaxed));
}

/// Behind X4's answer (session/own_snap/docks_of.h).
mod to_c {
    x4::c_api_function! {
        [] x4sown lets_go(did: i32, is_beside: i32, is_aboard: i32) = super::lets_go(did, is_beside, is_aboard)
    }
}
