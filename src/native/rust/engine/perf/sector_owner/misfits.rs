//! A THING THAT STAYS OTHERWISE. A turn writes what its owner told of a thing into this PC's copy of it, but only where both have
//! the same shape: a copy with a part that is a wreck here and whole there is refused (`health_shape` in the row
//! SECTOR_OWNER_TURN), and the ship it belongs to with it. Mostly that is over with the next turn, for the part's death or its
//! being built is on its way. When it stays, the copy flies on by itself, asks other things of X4 and takes shared numbers the
//! owner does not take, and nobody says so.
//!
//! MEASURED: recorded game X1 on 0536, ship e462c: refused in seven turns in a row from step 24,656 on, and the PCs parted at
//! 35,513. In 884 logs of other sharing games it was one turn at a time, two in a row in four of them, and more only behind
//! a parting of the PCs that was known already.
//!
//! So a sector whose turns have had something refused for its shape `STAYS` times in a row is lost: this PC is out of step
//! (`leave::lost_by_part`), as after an unequal comparison, and the host's Resync puts it right.
//!
//! Each PC's own: `sown_mf_turns`, turns with something refused; `sown_mf_most`, the most in a row; `sown_mf_lost`, the times a
//! sector was lost by it, goal 0; `sown_mf_sector`, the first one of these.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::PLAN;
use super::events::count;
use super::plan::NAMED_MAX;

/// So many turns in a row are no part on its way any more.
pub(super) const STAYS: u32 = 4;

/// By the place of a sector in the plan: how many of its last turns in a row had something refused.
static IN_A_ROW: [AtomicU32; NAMED_MAX] = [const { AtomicU32::new(0) }; NAMED_MAX];
/// Turns that had;
static TURNS: AtomicU64 = AtomicU64::new(0);
/// the most in a row;
static MOST: AtomicU64 = AtomicU64::new(0);
/// the times a sector had `STAYS`,
static LOST: AtomicU64 = AtomicU64::new(0);
/// and the first of them.
static FIRST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    IN_A_ROW.iter().for_each(|own| own.store(0, Relaxed));
    [&TURNS, &MOST, &LOST, &FIRST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// From now on somebody else decides for the sector at `place`: what its last owner told is no row with what the next one tells.
pub(super) fn begins(place: usize) {
    IN_A_ROW[place].store(0, Relaxed);
}

/// What went wrong. More than 0: out of step.
pub(super) fn lost() -> u64 {
    LOST.load(Relaxed)
}

/// A sector had `before` turns in a row with something refused, and the next one has `refused`: how many now, and whether
/// this one makes it lost.
pub(super) const fn after(before: u32, refused: u32) -> (u32, bool) {
    if refused == 0 { (0, false) } else { (before.saturating_add(1), before == STAYS - 1) }
}

/// A turn of `sector` is written here to its last part, and `refused` things of it have another shape here.
fn turn(sector: u64, refused: u32) {
    let Some(place) = PLAN.place_of(sector) else {
        return;
    };
    let (now, is_lost) = after(IN_A_ROW[place].load(Relaxed), refused);
    IN_A_ROW[place].store(now, Relaxed);
    if now != 0 {
        count(&TURNS);
        MOST.fetch_max(now.into(), Relaxed);
    }
    if is_lost {
        if lost() == 0 {
            FIRST.store(sector, Relaxed);
        }
        count(&LOST);
    }
}

/// Add this file's counters to their row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_mf_turns", TURNS.load(Relaxed)).u64("sown_mf_most", MOST.load(Relaxed));
    row.u64("sown_mf_lost", lost()).hex_u64("sown_mf_sector", FIRST.load(Relaxed));
}

/// What C calls (session/own_snap/turn.h).
mod c {
    x4::c_api_function! { [] x4sown misfits(sector: u64, refused: u32) = super::turn(sector, refused) }
}
