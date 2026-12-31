//! A player's ship that is told while the place it goes to is still being handed over.
//! WHAT THIS IS FOR. A ship with a player aboard that wants to go into a sector another PC works out waits at the gate
//! (`borders`) until that sector flies on every PC and all are level (`flies::lets_in`). Only then was the ship told, and what is
//! told needs a whole trip over the line. MEASURED (near19-shot, test-meets-0518, five meetings): the ship came in 24 to 29
//! steps behind the one in which all were level. In near19-shot these were 24 of the 119 steps player 2 waited, and in none of
//! them was anything left to do.
//! WHAT IT DOES. The ship's PC tells it before that (`is_ripe`), and the record says for which sector it is and which players are
//! aboard. When the record's turn comes and the sector does not let them in yet, every PC lays it aside, the same one in the
//! same step (`waits`). It is done in the first step in which the sector lets them in (`due`): first of all records of that
//! step, as if it had been told then. So nobody comes in earlier than before, whatever the line does, and the worlds have the
//! same reason to be alike.
//! WHEN IT IS TOLD. What the ship does between its telling and its going is as if it had not been (`pieces`), so not as early as
//! possible. The step in which the scripts of the sector's last people ended is the same on every PC (`have_ended`). From there
//! on the owner waits until what these ends told is done, and that is one trip of a small record, as the one is in which
//! this ship said that it waits. Then he reads the sector's last turn, and its trip is about as long as this ship's. So
//! the ship is told that many steps behind the ends. When the sector is handed over already and the others make up for the steps
//! they missed, it is told at once.
//! NOT DONE HERE. One that waits for a view (`near::is_unseen`) is told as before, and so is one whose sector has no people. A
//! jump out of a place that is everybody's needs no record (`jumps`): it goes one step behind that one, MEASURED.
//! TWO PLAYERS WHO GO INTO EACH OTHER'S SECTOR AT ONE TIME stood at their gates for good without it (READING, share-audit): a
//! sector is not told over while a ship in it wants to leave and is not told yet (`travel`), and either ship was told only when
//! the other one's sector was told over. So a hand-over never waits for a ship that lies aside.
//! THE COUNTERS. `sown_mw_ahead`: ships this PC told so. The same on every PC: `sown_mw_kept`, those that lay aside; `_in`, those
//! that went in from there; `_steps` and `_longest`, how long they lay, all together and at most. The first above 0 says that this
//! stands. Goal 0, on every PC alike: `_lost`, those there was no room for, which went in at once, and `_left`, those whose
//! player left the session meanwhile.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate};

use super::events::count;
use super::pieces::{self, Waiting};
use super::plan::NAMED_MAX;
use super::records::{self, Numbers, Record};
use super::{PLAN, arrivals, borders, flies, jumps, travel};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// Behind so many steps the ends of a sector's people say nothing any more: that hand-over was called off, or is long over.
const LATEST: u64 = 200;

/// A ship that said it waits for a sector (`borders`). The same on every PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Said {
    /// Its key, 0: there is none,
    pub(super) ship: u64,
    /// the sector's,
    pub(super) sector: u64,
    /// and how many steps that record needed.
    pub(super) trip: u64,
}

impl Said {
    /// None.
    pub(super) const NONE: Self = Self { ship: 0, sector: 0, trip: 0 };
}

/// Those that said so, one for each player.
static SAID: [Cell<Said>; PLAYERS_MAX] = [const { Cell::new(Said::NONE) }; PLAYERS_MAX];
/// The step in which the scripts of the last people ended, by the sector's place in the plan; 0: never. The same on every PC.
static ENDED: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// Those that lie aside, and since which step. The same on every PC.
static ASIDE: [Cell<Option<(u64, Waiting)>>; PLAYERS_MAX] = [const { Cell::new(None) }; PLAYERS_MAX];

/// Ships this PC told ahead,
static AHEAD: AtomicU64 = AtomicU64::new(0);
/// ships that lay aside,
static KEPT: AtomicU64 = AtomicU64::new(0);
/// that went in from there,
static WENT: AtomicU64 = AtomicU64::new(0);
/// the steps they lay, all together
static STEPS: AtomicU64 = AtomicU64::new(0);
/// and at most;
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// those there was no room for,
static LOST: AtomicU64 = AtomicU64::new(0);
/// and those whose player left.
static LEFT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SAID.iter().for_each(|own| own.set(Said::NONE));
    ENDED.iter().for_each(|own| own.store(0, Relaxed));
    ASIDE.iter().for_each(|own| own.set(None));
    [&AHEAD, &KEPT, &WENT, &STEPS, &LONGEST, &LOST, &LEFT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the record's step: a ship of the PC in `slot`, whose key is `ship`, waits for the sector `sector`, and was told so
/// after step `since`.
pub(super) fn said(slot: u32, [ship, sector, since]: [u64; 3]) {
    let trip = gate::tick().saturating_sub(since);
    if let Some(own) = slot.checked_sub(1).and_then(|at| SAID.get(at as usize)) {
        own.set(Said { ship, sector, trip });
    }
}

/// Every PC in the record's step: the scripts of the last people of the sector at `place`, which is handed over, have ended.
pub(super) fn have_ended(place: usize) {
    if let Some(own) = ENDED.get(place) {
        own.store(gate::tick(), Relaxed);
    }
}

/// Every PC in the record's step: the sector at `place` is told over, or its hand-over was called off. The next one has ends of
/// its own, and a ship told by these would lie for all of it, with what its player did meanwhile undone.
pub(super) fn is_over(place: usize) {
    if let Some(own) = ENDED.get(place) {
        own.store(0, Relaxed);
    }
}

/// This PC, after step `now`: its ship `ship`, which said that it waits for the sector `sector`, may be told though it can not go
/// in yet.
pub(super) fn may_be_told([ship, sector]: [u64; 2], now: u64) -> bool {
    let said = SAID.iter().map(Cell::get).find(|said| said.ship == ship && said.sector == sector);
    let ended = PLAN.place_of(sector).and_then(|place| ENDED.get(place)).map_or(0, |own| own.load(Relaxed));
    said.is_some_and(|said| flies::is_so(sector) || is_ripe(ended, said.trip, now))
}

/// So many steps as the `trip` of a small record are over in step `now` since a sector's people `ended` (0: they did not).
pub(super) const fn is_ripe(ended: u64, trip: u64, now: u64) -> bool {
    ended != 0 && now >= ended + trip && now <= ended + trip + LATEST
}

/// This PC tells a ship ahead.
pub(super) fn is_told() {
    count(&AHEAD);
}

/// Every PC in the record's step: the piece of a ship these `numbers` of `slot` name lies aside, for the sector it goes into does
/// not let the players aboard in yet. False: it goes now.
pub(super) fn waits(slot: u32, numbers: &Numbers) -> bool {
    let [sector, slots] = [numbers[pieces::MORE], numbers[pieces::PART]];
    if slots == 0 || !is_shut(sector, slots) {
        return false;
    }
    let free = ASIDE.iter().find(|own| own.get().is_none());
    let Some((free, own)) = free.and_then(|free| Some((free, pieces::lay_aside(slot, numbers)?))) else {
        count(&LOST);
        return false;
    };
    free.set(Some((gate::tick(), own)));
    count(&KEPT);
    true
}

/// One of the players in `slots` (bit slot - 1) may not come into the sector `sector` yet. The same on every PC.
fn is_shut(sector: u64, slots: u64) -> bool {
    jumps::slots_of(slots as u32).any(|slot| borders::waits_for(sector, slot))
}

/// Some lie aside: the room for their pieces is in use, and nobody saves the world.
pub(super) fn has_some() -> bool {
    ASIDE.iter().any(|own| own.get().is_some())
}

/// Every PC, before it does the records of a step: those ships that may go in now, each with who told it, are done as if they had
/// been told for this step (`take`). A player whose ship goes on waiting counts as being there still.
pub(super) fn due() -> impl Iterator<Item = (u32, Record)> {
    ASIDE.iter().filter_map(|own| {
        let (_, waiting) = own.get()?;
        let slot = waiting.slot();
        let [sector, slots] = [waiting.numbers[pieces::MORE], waiting.numbers[pieces::PART]];
        if !travel::is_there(slot) {
            count(&LEFT);
            own.set(None);
            return None;
        }
        if is_shut(sector, slots) {
            jumps::slots_of(slots as u32).for_each(|slot| arrivals::goes_on(slot, sector, gate::tick()));
            return None;
        }
        Some((slot, Record { kind: records::PIECE, numbers: waiting.numbers }))
    })
}

/// Every PC: the piece these `numbers` name lay aside, and is done now. None: it did not.
pub(super) fn take(numbers: &Numbers) -> Option<Waiting> {
    let is_it =
        |own: &&Cell<Option<(u64, Waiting)>>| own.get().is_some_and(|(_, kept)| kept.numbers == *numbers);
    let own = ASIDE.iter().find(is_it)?;
    let (since, waiting) = own.get()?;
    own.set(None);
    let steps = gate::tick().saturating_sub(since);
    count(&WENT);
    STEPS.fetch_add(steps, Relaxed);
    LONGEST.fetch_max(steps, Relaxed);
    Some(waiting)
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_mw_ahead", AHEAD.load(Relaxed));
    row.u64("sown_mw_kept", KEPT.load(Relaxed));
    row.u64("sown_mw_in", WENT.load(Relaxed));
    row.u64("sown_mw_steps", STEPS.load(Relaxed));
    row.u64("sown_mw_longest", LONGEST.load(Relaxed));
    row.u64("sown_mw_lost", LOST.load(Relaxed));
    row.u64("sown_mw_left", LEFT.load(Relaxed));
}
