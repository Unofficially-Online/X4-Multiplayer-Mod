//! A SHIP WITH A PLAYER IN IT THAT LANDS OR STARTS WHERE THE PLAYER IS ALONE, does so in every PC's world, not only in what
//! scripts are told of it. In a sector one PC works out for all, X4 docks a ship and lets it go on that PC alone. Everybody
//! else's lie as told by the sector's next turn (`own_snap/zone_of.h`), and by the rule `near` there is none before the
//! sector is handed over. A player's ship the turns and the pieces leave alone, for its own PC knows better, and what the
//! places of the players' ships do (`pilot_places`) puts a copy that is free into its pilot's dock, and leaves one that lies
//! in a dock where it is.
//! MEASURED (docks10-alone, docks10-rocks, docks09-land1): player 1 sat in the ship in its dock on both PCs and took off
//! alone, in his own sector. In the other PC's world the ship lay in the dock for good (docks10-rocks: past step 3,242),
//! X4 gave its copy of him no controls, and the check of the players' state parted in the start's step, 1,500 and 1,504.
//! When that ship was handed over, what his hands had found nobody at the helm there (`sown_he_failed` 0 | 1).
//!
//! So behind the record that says it (`landed`, `records::LANDED`), in its step and on every PC, the ship goes out of the dock
//! it lies in here and into the dock or the zone it was told in, at once, with the calls X4 has for a ship that makes room:
//! the dock's books are X4's own, and X4 gives its player the controls with the start and takes them with the landing. For
//! player 2 to 8 that is ours as ever (`pilot_foot_slots`), in the next pass. On its own PC the ship was there when it was
//! told, and may have gone on since, so there nothing is done (`moves`).
//! The step check does not say whether player 1's ship lies in a dock while they are apart (`pilot_foot`, the check's part `W`),
//! and his flight control stays as it was replayed last, on every PC, whichever step gives him his controls there
//! (`pilot_stock/c_kept_space.h pstk_adopts`).
//! No script hears X4 say it: they heard the owner's. The random word is as it was before (`local::written`).
//! `sown_mo` counts the records about such ships, and `_passed` those that came behind a later one (`landed::is_passed`): both
//! are the same on every PC. Each PC's own: `_out` and `_in`, ships that
//! went out of a dock and into one here, `_failed`, those that could not: the goal is 0, and `_flight`, how often player 1
//! got controls whose flight control was on already.
//! Not covered: another player's ship lies in that dock here, or one that is being built. It stays, and so does ours.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row};

use super::events::count;
use super::{Decides, berths, hangs, jumps, pieces};
use crate::players::missions::mission_owners;

/// Records about a ship with a player in it: the same on every PC.
static ALL: AtomicU64 = AtomicU64::new(0);
/// Records about landings that came behind a later one of the same ship, and so did nothing: the same on every PC.
pub(super) static PASSED: AtomicU64 = AtomicU64::new(0);
/// Ships that went out of a dock here,
static OUT: AtomicU64 = AtomicU64::new(0);
/// into one,
static IN: AtomicU64 = AtomicU64::new(0);
/// and those that are not where they were told.
static FAILED: AtomicU64 = AtomicU64::new(0);
/// Player 1 got controls here whose flight control was on before and stays so.
static FLIGHT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ALL, &PASSED, &OUT, &IN, &FAILED, &FLIGHT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What became of a ship that lay in a dock before or not, and does or does not now; `did`: as `pieces::Doors::moors`, None:
/// it was not asked. How many went out, how many in, how many failed.
pub(super) const fn became(did: Option<i32>, [was_in, is_in]: [bool; 2]) -> [bool; 3] {
    match did {
        Some(0) => [false; 3],
        Some(1..) => [was_in, is_in, false],
        Some(_) | None => [false, false, true],
    }
}

/// A ship with a player in it goes where it was told in the world of a PC that does not work its sector out. The one that
/// `decides` told it, and flies it on: what is told is as old as the line is long.
pub(super) fn moves(decides: Decides) -> bool {
    decides == Decides::Elsewhere
}

/// Every PC in the same step: the live `ship`, whose key is `key`, was told to hang on what has the key `place` now, in a
/// sector for which `who` decides.
pub(super) fn goes(ship: Address, key: u64, place: u64, who: Decides) {
    if !jumps::is_their_ship(ship) {
        return;
    }
    count(&ALL);
    if !moves(who) {
        return;
    }
    let is_in = || {
        let parent = hangs::parent_of(ship);
        !parent.is_null() && berths::is_dock(parent)
    };
    let was_in = is_in();
    // X4 asks for its player's ship, and that is player 1's: not the one of the player whose picture is drawn here.
    let did = mission_owners::as_player(1, || pieces::moors(key, place)).flatten();
    for (is, counter) in became(did, [was_in, is_in()]).into_iter().zip([&OUT, &IN, &FAILED]) {
        counter.fetch_add(is.into(), Relaxed);
    }
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_mo", ALL.load(Relaxed));
    row.u64("sown_mo_passed", PASSED.load(Relaxed));
    row.u64("sown_mo_out", OUT.load(Relaxed));
    row.u64("sown_mo_in", IN.load(Relaxed));
    row.u64("sown_mo_failed", FAILED.load(Relaxed));
    row.u64("sown_mo_flight", FLIGHT.load(Relaxed));
}

/// What players/input/pilot_stock/c_kept_space.h tells.
mod to_c {
    x4::c_api_function! { [] x4sown keeps_flight() = super::count(&super::FLIGHT) }
}
