//! WHAT FINDS NO ROOM IN A TURN. A turn has room for 1,024 keys of what is gone and for 512 zones the others have to make. What
//! found none was never told: its owner took it for told. Now the owner's next turn tells it (session/own_snap/turn.h,
//! `own_snap_owes_gone`, `own_snap_owes_zones`).
//! MEASURED (s4-0557b-22-far, kit 0557b, with room for 64): X4 made 91 zones of a rock field in 13,585, the turn of 13,686 told
//! 64 and that of 13,736 none. The other 27 stood on the owner's PC alone. The net at the opening ended them, X4 gave their
//! cells new ones 44 steps apart on the two PCs, and the game parted in 13,761.
//! MEASURED (b1-0557b-seta, with room for 256): the turn of 4fa79 in 5,254 had its list of what is gone full. Zones stand last in
//! it, so those the owner no longer had stayed on the other PC, two of them for 2,200 steps and more. 22 things were unlike when
//! the sector was looked at before its opening, and it stayed shut to the end of the game.
//! `sown_us_later`: how many went into the next turn, the owner's own number; above 0 this stands. `sown_us_never` must stay 0:
//! so many had no room in the last turn before a hand-over, and behind it there is no next one. `sown_us_last`: the last four of
//! those turns: step, sector, things gone, zones.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, gate};

use super::lasts::Lasts;
use super::turns;

/// See above: `sown_us_later`,
static LATER: AtomicU64 = AtomicU64::new(0);
/// `sown_us_never`,
static NEVER: AtomicU64 = AtomicU64::new(0);
/// `sown_us_last`.
static LAST: Lasts<4, 4> = Lasts::new();

/// Nothing of it is left: a new session.
pub(super) fn forget() {
    LATER.store(0, Relaxed);
    NEVER.store(0, Relaxed);
    LAST.clear();
}

/// The turn of `sector` that has just gone had no room for so many keys of what is `gone` and so many `zones`.
fn unsaid(sector: u64, gone: u32, zones: u32) {
    let counter = if turns::is_the_last(sector) { &NEVER } else { &LATER };
    counter.fetch_add(u64::from(gone) + u64::from(zones), Relaxed);
    LAST.add([gate::tick(), sector, gone.into(), zones.into()]);
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_us_later", LATER.load(Relaxed));
    row.u64("sown_us_never", NEVER.load(Relaxed));
    LAST.field(row, "sown_us_last");
}

/// What C tells of a turn (session/own_snap/turn.h).
mod to_c {
    x4::c_api_function! { [] x4sown unsaid(sector: u64, gone: u32, zones: u32) = super::unsaid(sector, gone, zones) }
}
