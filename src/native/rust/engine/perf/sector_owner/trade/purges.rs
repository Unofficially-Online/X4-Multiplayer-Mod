//! A deal whose goods have come stands until its owner says that it is over. X4 marks such a deal, and a second later an event
//! takes it away with its booking (0x40fc20), unless one of the two in it still has an order about it: then the deal stands
//! until that order ends. In a sector with an owner the orders are the owner's; what the others have is a copy, and it may
//! have lost the order already: the list of a player's ship leaves out one that ends (`orders::shown`), and an order whose
//! goods are under way is not made anew at a hand-over (`orders::fate`). There the event took the deal away alone. What its
//! owner told of it came some steps later, and the scripts of the missions, which are the same on every PC, found nothing.
//! MEASURED (near26-save, step 6,423): a trader and a station of the player's, the deal's goods there in 6,395 on both PCs,
//! X4's event in 6,418 on both; the word that it was done was heard in 6,423, on PC 1 with the deal, on PC 2 without, and two
//! of the player's cues ran on PC 1 alone. near30-save parted in the same way (10,450). plain20-load had some 50 ends of
//! deals only one PC still had something to end for: mostly harmless, for nobody's script asked.
//! So where another PC decides for the ship in a deal, X4's event leaves the deal alone: its owner's `END` takes it away, in
//! the same step on every PC. And an owner whose own ship has no order about it either tells that end, where X4 would
//! take the deal away at once: it stands until its record, as one whose order has ended does. What missions are to hear of
//! it goes before that (`travel::say_over`).
//! Its owner may leave the game before it says so, or the sector change hands. When no other PC decides for the ship any
//! longer, the deal waits `PATIENCE` steps more for a word that is on its way, the same on every PC. Then the ship's new
//! owner tells the end, or in a sector that is everybody's X4's event is made up for (`go`); neither where the ship has
//! got an order about it by then, for that ends it.
//! `sown_pg_waits` counts what stays here for its owner's word, `sown_pg_told` the ends an owner told in X4's place: each PC's
//! own, and in a long game above 0. `sown_pg_open` are those of the first that still wait: a few, and back at 0 when
//! nobody trades. `sown_pg_left` had to do without that word: 0, unless a player left. `sown_td_heard_gone` 0 is the sign
//! that nobody asked in vain.
//! Not covered: how late this frees what a station has booked for a deal like that: the steps an `END` is on its way.
//! A save for a resync that is made while one waits keeps it without order and event, as it did where the order alone was
//! left out (`saves`): the goods have come, so little or nothing is booked for it any longer.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate};

use super::deal::{self, Trade};
use super::pairs::Pairs;
use super::sites::{self, Site};
use super::{ENDS, name, over};
use crate::perf::sector_owner::events::count;
use crate::perf::sector_owner::{Decides, decides, local, pilot};

/// Deals that wait for their owner's word and are kept in mind, at most: more than ever end in a minute.
const OPEN_MAX: usize = 256;
/// Steps a deal waits for its owner's word when that PC no longer decides for the ship: more than any record takes
/// (MEASURED: 75 at most).
pub(super) const PATIENCE: u64 = 200;

/// They: the name, the number here.
static OPEN: Pairs<OPEN_MAX> = Pairs::new();
/// Those of them whose ship is no other PC's any longer: the step that was seen in, the number here.
static LEFT: Pairs<OPEN_MAX> = Pairs::new();
/// See `sown_pg_waits`,
static WAITS: AtomicU64 = AtomicU64::new(0);
/// `sown_pg_told`
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and `sown_pg_left`.
static ALONE: AtomicU64 = AtomicU64::new(0);

/// What becomes of a deal when X4's event comes for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Purge {
    /// X4 looks for the order and does as ever.
    X4s,
    /// It stays, for another PC tells its end.
    Waits,
    /// This PC tells it.
    Told,
}

/// See `Purge`. `lies`: who decides for the ship in the deal, None: no ship is in it. `has_name`: all PCs know the deal.
/// `has_order`: one of the two in it has an order about it here.
pub(super) const fn purge(lies: Option<Decides>, has_name: bool, has_order: bool) -> Purge {
    match lies {
        Some(Decides::Elsewhere) if has_name && !has_order => Purge::Waits,
        Some(Decides::Here) if has_name && !has_order => Purge::Told,
        _ => Purge::X4s,
    }
}

/// What becomes of a deal that waits for its owner's word, behind a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum After {
    /// It waits on.
    Waits,
    /// An order here is about it, and that ends it.
    Ordered,
    /// This PC tells its end.
    Told,
    /// X4's event is made up for, on every PC in this step.
    Purged,
}

/// See `After`. `lies` and `has_order`: see `purge`. `waited`: for how many steps the ship has been no other PC's.
pub(super) const fn after(lies: Option<Decides>, has_order: bool, waited: u64) -> After {
    match lies {
        Some(Decides::Elsewhere) => After::Waits,
        _ if has_order => After::Ordered,
        _ if waited < PATIENCE => After::Waits,
        Some(Decides::Here) => After::Told,
        Some(Decides::Everyone) | None => After::Purged,
    }
}

/// The ship in the deal `trade` with the number `number`, who decides for it, and whether one of the two has an order about
/// it here.
fn about(trade: Trade, number: u64) -> (Option<Address>, Option<Decides>, bool) {
    let sides = || trade.sides().into_iter().flatten();
    let ship = sides().find(|&side| pilot::is_ship(side));
    let lies = ship.map(|ship| decides(local::sector_key(ship.value())));
    (ship, lies, sides().any(|side| deal::has_order(side, number)))
}

/// X4's event came for the running deal `trade` with the number `number`, whose end was not told: it stays all the same.
pub(super) fn stays(trade: Trade, number: u64) -> bool {
    let (ship, lies, has_order) = about(trade, number);
    let own = name(number);
    match (purge(lies, own.is_some(), has_order), own, ship) {
        (Purge::Waits, Some(own), _) => {
            count(&WAITS);
            OPEN.add(own, number, is_here);
            true
        }
        (Purge::Told, _, Some(ship)) => told(ship, number),
        _ => false,
    }
}

/// This PC tells the end of the deal `number` of `ship`. False: it could not.
fn told(ship: Address, number: u64) -> bool {
    over(ship, number);
    let is_told = ENDS.name(number).is_some();
    if is_told {
        count(&TOLD);
    }
    is_told
}

/// The deal `number` still stands on this PC.
fn is_here(number: u64) -> bool {
    Trade::find(number).is_some()
}

/// Every PC behind each step, on the frame thread: go through the deals that wait here.
pub(in crate::perf::sector_owner) fn go() {
    let tick = gate::tick();
    // From the last one on: the last takes the place of one that goes.
    for [_, number] in (0..OPEN.count()).rev().filter_map(|at| OPEN.at(at)) {
        if waits(number, tick) {
            continue;
        }
        OPEN.remove(number);
        LEFT.remove(number);
    }
}

/// The deal `number` waits on behind step `tick`. When it does not, its end is done, told or another's.
fn waits(number: u64, tick: u64) -> bool {
    let Some(trade) = Trade::find(number) else {
        return false;
    };
    let (ship, lies, has_order) = about(trade, number);
    if lies == Some(Decides::Elsewhere) {
        LEFT.remove(number);
    } else if LEFT.name(number).is_none() {
        LEFT.add(tick, number, is_here);
    }
    let waited = LEFT.name(number).map_or(0, |since| tick.saturating_sub(since));
    match after(lies, has_order, waited) {
        After::Waits => return true,
        After::Ordered => return false,
        After::Told => {
            if let Some(ship) = ship {
                told(ship, number);
            }
        }
        After::Purged => {
            if let Some(side) = trade.left() {
                sites::original::<sites::PurgeFn>(Site::Purge)(side, side, 0, number);
            }
        }
    }
    count(&ALONE);
    false
}

/// Another session begins.
pub(super) fn forget() {
    OPEN.clear();
    LEFT.clear();
}

/// Its part of the `PERF_LATEST` row.
pub(in crate::perf::sector_owner) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pg_waits", WAITS.load(Relaxed));
    row.u64("sown_pg_told", TOLD.load(Relaxed));
    let open = (0..OPEN.count()).filter_map(|at| OPEN.at(at)).filter(|&[_, number]| is_here(number));
    row.u64("sown_pg_open", open.count() as u64);
    row.u64("sown_pg_left", ALONE.load(Relaxed));
}
