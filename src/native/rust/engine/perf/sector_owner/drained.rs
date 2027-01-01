//! SHIELDS WHOSE GENERATORS ARE ALL SHOT DOWN keep what they had and when they were hit last, each PC its own, and neither a turn
//! nor a put tells it. A ship that crosses or is put once more has nothing in them from then on, on every PC. The work is done in
//! session/own_snap/drained_of.h, which has the measurements.
//!
//! `sown_dz_put`: groups that had something and have nothing since. Each PC's own; above 0 it says that this stands. It was 0 in
//! every game until 31 Dec, for until then the work was never done.
//! `sown_dz_loose`: groups with a generator that works, to which no part of the ship points any more, and which were not written
//! down as full: they are since, on every PC. Each PC's own, too. `X4MP_LOOSE_SHIELDS=0`: they stay as they are.
//! `sown_dz_last`: the ship of the last one of either.
//!
//! A look at a hand-over takes a group by its name, not by the number X4 gave the name on this PC (session/own_snap/sums.h, row 81).
//! `sown_dz_named`: groups with something missing that the looks here counted so; `sown_dz_unnamed`: those whose name could not be
//! read, goal 0. Each PC's own, for not every PC reads the same ships as often.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

static PUT: AtomicU64 = AtomicU64::new(0);
static LOOSE: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static NAMED: AtomicU64 = AtomicU64::new(0);
static UNNAMED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&PUT, &LOOSE, &LAST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// In the ships of one state `put` groups were emptied and `loose` ones filled, the last one in the ship `last`.
fn emptied(put: u64, loose: u64, last: u64) {
    if put + loose != 0 {
        PUT.fetch_add(put, Relaxed);
        LOOSE.fetch_add(loose, Relaxed);
        LAST.store(last, Relaxed);
    }
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_dz_put", PUT.load(Relaxed)).u64("sown_dz_loose", LOOSE.load(Relaxed));
    row.hex_u64("sown_dz_last", LAST.load(Relaxed));
    row.u64("sown_dz_named", NAMED.load(Relaxed)).u64("sown_dz_unnamed", UNNAMED.load(Relaxed));
}

/// The looks counted `named` groups by their names since the start, and `unnamed` without one.
fn counted(named: u64, unnamed: u64) {
    NAMED.store(named, Relaxed);
    UNNAMED.store(unnamed, Relaxed);
}

/// Behind a state that was taken in (session/own_snap/drained_of.h), and behind the sums of a ship (sums.h).
mod to_c {
    x4::c_api_function! { [] x4sown drained_put(put: u64, loose: u64, last: u64) = super::emptied(put, loose, last) }
    x4::c_api_function! { [] x4sown shields_named(named: u64, unnamed: u64) = super::counted(named, unnamed) }
}
