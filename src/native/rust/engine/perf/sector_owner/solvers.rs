//! THE MOTION SOLVER OF A PLAYER'S CONTROLLER GOES IN WITH THE SHIP. Every piece and every turn told it, and it was written only
//! where a game can be joined: in all others a player's own ship was otherwise in every look at it, however often it was put.
//! The work is done in session/own_snap/solvers_of.h, which has the measurements; here is what it says of it.
//! BUT NO TURN AND NO PIECE TELLS IT. They are some steps old when they are taken in, and every PC works a ship out that a player
//! steers by hand: its owner went on from its own solver, and the others from the old one. So `sown_pv_turns` is 0 on every PC, and
//! `sown_pv_left` counts how often it was left out, of a look too: each PC's own number, above 0 where one looks at such a ship.
//! AND ONE THAT AN AUTOPILOT HAS HERE ALONE GOES. Nothing told that a ship's owner has none, so it stayed, the next look found the
//! ship otherwise in it, and no put could change that.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

/// Solvers that were taken in with a ship that crossed or was put once more, on every PC the same;
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// of these, those that were others here: this PC's own number, and what the fault was made of.
static OTHER: AtomicU64 = AtomicU64::new(0);
/// Those that were told and not taken in, for the ship has no such controller here: 0.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Those taken in with a sector's turn: 0, for none is told,
static TURNS: AtomicU64 = AtomicU64::new(0);
/// and those that were not: 0.
static TURNS_REFUSED: AtomicU64 = AtomicU64::new(0);
/// Solvers of autopilots that went, for the ship's owner has none: each PC's own number,
static ENDED: AtomicU64 = AtomicU64::new(0);
/// and those that could not, for X4's function is not the one we know: 0.
static STAY: AtomicU64 = AtomicU64::new(0);
/// Solvers that a turn, a piece or a look at a sector left out: each PC's own number.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Solvers in a look that said this PC's player has a pad in hand, which was left out: each PC's own number.
static PADS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TAKEN, &OTHER, &REFUSED, &TURNS, &TURNS_REFUSED, &ENDED, &STAY, &LEFT, &PADS]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// What one state counts for, of a ship that `crosses` or is put once more, or of a sector's turn: `other` solvers were others
/// here, `same` were as told, `refused` were not taken in. In the order of the counters above.
pub(super) const fn counts(crosses: bool, other: u64, same: u64, refused: u64) -> [u64; 5] {
    let taken = other + same;
    if crosses { [taken, other, refused, 0, 0] } else { [0, 0, 0, taken, refused] }
}

/// One state was taken in.
fn put(crosses: bool, other: u64, same: u64, refused: u64) {
    let all = [&TAKEN, &OTHER, &REFUSED, &TURNS, &TURNS_REFUSED];
    for (own, more) in all.into_iter().zip(counts(crosses, other, same, refused)) {
        own.fetch_add(more, Relaxed);
    }
}

/// Behind a ship that crossed or was put once more: so many solvers its owner has not went, and so many `stay`.
fn end(ended: u64, stay: u64) {
    ENDED.fetch_add(ended, Relaxed);
    STAY.fetch_add(stay, Relaxed);
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pv_taken", TAKEN.load(Relaxed));
    row.u64("sown_pv_other", OTHER.load(Relaxed));
    row.u64("sown_pv_refused", REFUSED.load(Relaxed));
    row.u64("sown_pv_turns", TURNS.load(Relaxed));
    row.u64("sown_pv_turns_refused", TURNS_REFUSED.load(Relaxed));
    row.u64("sown_pv_left", LEFT.load(Relaxed));
    row.u64("sown_pv_ended", ENDED.load(Relaxed));
    row.u64("sown_pv_stay", STAY.load(Relaxed));
    row.u64("sown_pv_pads", PADS.load(Relaxed));
}

/// Behind a state that was taken in (session/own_snap/solvers_of.h).
mod to_c {
    x4::c_api_function! {
        [] x4sown solvers_put(crosses: i32, other: u64, same: u64, refused: u64) =
            super::put(crosses != 0, other, same, refused)
    }
    x4::c_api_function! {
        [] x4sown solvers_ended(ended: u64, stay: u64) = super::end(ended, stay)
    }
    x4::c_api_function! {
        [] x4sown solvers_left(left_out: u64) = { super::LEFT.fetch_add(left_out, super::Relaxed); }
    }
    x4::c_api_function! {
        [] x4sown solvers_pads(left_out: u64) = { super::PADS.fetch_add(left_out, super::Relaxed); }
    }
}
