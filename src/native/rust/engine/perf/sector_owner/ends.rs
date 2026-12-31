//! THE END OF A PILOT'S SCRIPTS TAKES NOTHING FROM WHAT HIS SHIP WAS JUST TOLD TO DO.
//! A ship that crosses is put on every PC as its owner has it, then the scripts of its people end, and then it changes its
//! sector (`leave::Leaving::cross`; `leave::stays` for one that stays where it is). X4's scripts clean up when they end. What
//! they tell the ship's autopilot is struck (`hushed`), but the end of a flight also stops the ship's boost, at once, and the
//! end of a wait sets its weapons back. Only the owner's scripts are at work, so this happened on one PC alone, behind the
//! state all PCs had been told, and X4 works out from the engines what the ship can fly and how far it takes to stop.
//! MEASURED (kit 0511): a80a5 in docks11-lift, step 6,049, and 83601 in near11-calloff, step 3,083, crossed with a boost on that
//! had ended on one PC; the parts 'agent' and 'param' were not the same from there on, and the ships flew apart.
//! So what the engines, the weapons and the ship do is noted before the scripts end, and what does something else behind that
//! does it again (session/own_snap/ends_of.h). Nobody sees less by it: X4 alone lets a ship that changes its sector boost on.
//! `sown_en_ships` is the same on every PC. `_boosts` and `_others` (weapons, and what a ship has left) are each PC's own:
//! where one is above 0 on one PC, this was needed. `_lost` must be 0.
//! Not covered: what the end of a script does to something else than its ship: a reserved place, an order's parameters, a
//! collision switched on again.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row};

use super::events::count;
use super::pieces;

/// Ships whose people's scripts ended right behind what they were told.
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// Engines that did something else by then, and do again what they were told,
static BOOSTS: AtomicU64 = AtomicU64::new(0);
/// and weapons and ships.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// Ships of which this could not be noted, or not be put back. Must be none.
static LOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SHIPS, &BOOSTS, &OTHERS, &LOST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What C says it put back: engines, and from bit 32 on the others. None: it could not.
pub(super) fn of(found: i64) -> Option<[u64; 2]> {
    let found = u64::try_from(found).ok()?;
    Some([found & u64::from(u32::MAX), found >> 32])
}

/// Every PC in the same step: `ends` stops the scripts of the people of `ship`, and the ship does what it did all the same.
pub(super) fn beside<R>(ship: Address, ends: impl FnOnce() -> R) -> R {
    let noted = pieces::ends(ship, false);
    let done = ends();
    let Some(noted) = noted else {
        return done; // no ship crosses in this session
    };
    count(&SHIPS);
    let put = if noted < 0 { None } else { pieces::ends(ship, true).and_then(of) };
    match put {
        Some([engines, others]) => {
            BOOSTS.fetch_add(engines, Relaxed);
            OTHERS.fetch_add(others, Relaxed);
        }
        None => count(&LOST),
    }
    done
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_en_ships", SHIPS.load(Relaxed));
    row.u64("sown_en_boosts", BOOSTS.load(Relaxed));
    row.u64("sown_en_others", OTHERS.load(Relaxed));
    row.u64("sown_en_lost", LOST.load(Relaxed));
}
