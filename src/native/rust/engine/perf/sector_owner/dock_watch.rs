//! HOW EACH DOCK OF A SECTOR IS SET WHEN IT OPENS, AND WHO GETS ONE IN THE STEPS BEHIND IT, for the log of a test (check=true).
//! Nothing is done about it (row 452).
//! MEASURED (loop3k-places-0591, three PCs): a sector opened in 9,013. The sum of all docks (`docks=` of SECTOR_OWNER_SUMS) was
//! unlike on one PC alone, which had owned it up to 8,174, and every other number alike: nobody was promised a dock, and nobody
//! waited for one. In 9,015 a bay went to a ship from the store beside it on that PC, and to one from outside on the other two, and
//! the game parted in 9,027. What `books` says of a store that is a ship's own fits that; no game has shown it yet, and there it
//! would have a line of `k`. In 16 games of these kits, that one with them, `docks=` was unlike
//! at 6 of 2,918 openings, in four sectors: each time on the PC whose own the sector had been, up to that opening or once before.
//! The sum says that a dock is set otherwise, and neither which one nor how.
//!
//! So behind the closing of the books in the step of an opening (`books::close_late`), and after each of `STEPS` steps:
//! - `k` and the sector's key: each dock that is not at rest, and later each that is set otherwise than a step before. Its key, and
//!   behind it what `Set::word` makes of it. If it belongs to somebody else than before, that ship's key a second time, a 1 far
//!   before it (`WHOSE`), with the last 16 bits of the dock's key; the dock's own key there says that it is nobody's now.
//!   A dock with a ship that is being built can be that ship's on the old owner's PC alone (MEASURED in saves), so the first bit
//!   of its line may be unlike; that this does no harm is INFERENCE;
//! - `j` and a station's or ship's key: who waits there, when its lists are others than a step before: each one's key, with the
//!   number of the list in the first of four digits (1: wants in, 2: wants out, 3: is to come up) and its place there behind it;
//! - `q` and a ship's key, for a script that asks a station to let it in: the station's key and X4's answer, 2 it has a dock, 3 it
//!   waits, more than that: no. The step has them in the order they were asked in.
//! In `PERF_NOW`, each PC's own: `sown_dt_docks`, docks that were looked at behind openings, `sown_dt_unlike_rest`, those of them that
//! were not at rest in the step of the opening, and `sown_dt_full`, docks and stations there was no room for, goal 0.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::docking_bay;
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::attention::runtime_of;
use super::events::count;
use super::{Decides, asks, berths, books, decides, leave, local, pilot};

/// The letters of the lines: docks,
const DOCKS_OF: u8 = b'k';
/// who waits,
const WAITING_AT: u8 = b'j';
/// and who asks to be let in.
const ASKS: u8 = b'q';
/// See the head: above all bits a key needs.
pub(super) const WHOSE: u64 = 1 << 60;
/// So many steps behind an opening somebody looks,
pub(super) const STEPS: u64 = 48;
/// and at so many docks,
const DOCKS: usize = 4096;
/// and stations or ships others can dock at.
const PLACES: usize = 2048;

/// How a dock is set, as X4 keeps it and as X4 itself says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Set {
    /// What it is about to do (`books::STATE`).
    pub(super) state: u32,
    /// See the names of `word`.
    pub(super) marks: [bool; 8],
    /// The events of `books::OF_A_DOCK` that wait for it.
    pub(super) events: [bool; 4],
    /// It belongs to somebody while a ship lies in it: right for a dock with that ship, and never for a store.
    pub(super) tied: bool,
}

/// Of `Set::marks`: it may let its ship down,
const MAY_STORE: usize = 0;
/// it is shut,
const SHUT: usize = 1;
/// kept for somebody for some time,
const KEPT: usize = 2;
/// a store of many ships,
const STORE: usize = 3;
/// a ship is being built in it, or a wreck lies there,
const BUILT: usize = 4;
/// somebody lies in it,
const LIES: usize = 5;
/// it belongs to somebody who does not,
const PROMISED: usize = 6;
/// and X4 has it for free.
const FREE: usize = 7;

impl Set {
    /// Of the live `dock`, and the ship it belongs to, null: nobody.
    fn of(dock: Address) -> (Self, Address) {
        let [lies, whose] = [berths::LIES, berths::BELONGS].map(|which| berths::of(which, dock));
        let is_set = |at: usize| dock.offset(at).load_plain::<u8>() != 0;
        let marks = [
            is_set(books::MAY_STORE),
            is_set(docking_bay::BYTE_2C5),
            berths::is_kept(dock),
            books::is_store(dock),
            berths::is_built_in(dock),
            !lies.is_null(),
            !whose.is_null() && lies.is_null(),
            berths::is_free(dock),
        ];
        let state = dock.offset(books::STATE).load_plain::<u32>();
        let events = books::OF_A_DOCK.map(|kind| books::due(dock, kind).is_some());
        (Self { state, marks, events, tied: !whose.is_null() && !lies.is_null() }, whose)
    }

    /// As every PC leaves a dock behind the closing of the books: about to do nothing, open, kept for nobody and promised to
    /// nobody, and a ship in it may go down later. A store is no ship's own.
    pub(super) fn is_at_rest(self) -> bool {
        let is = |mark: usize| self.marks[mark];
        let goes_on = self.events[..3].contains(&true);
        self.state == books::RESTS
            && !(is(SHUT) || is(KEPT) || is(BUILT) || is(PROMISED) || goes_on || is(STORE) && self.tied)
            && is(MAY_STORE) == (is(STORE) || !is(LIES))
    }

    /// The four digits of a line: what it is about to do in the last three bits, the marks above it, the events above these, and
    /// in the first bit whether it is the own of somebody while a ship lies in it.
    pub(super) fn word(self) -> u16 {
        let marks = self.marks.into_iter().chain(self.events).chain([self.tied]);
        marks.zip(3..).fold(self.state.min(7) as u16, |all, (is, at)| all | u16::from(is) << at)
    }
}

/// What is looked at: the sector, the runtime ID, and what was found there last: a dock's word and whom it belongs to, or one number
/// of who waits.
#[derive(Clone, Copy)]
struct Seen {
    sector: u64,
    runtime: u64,
    last: (u16, u64),
}

impl Seen {
    const NONE: Self = Self { sector: 0, runtime: 0, last: (0, 0) };
}

/// The sectors that opened, each with its step; no key: none.
static OPEN: [Cell<(u64, u64)>; 16] = [const { Cell::new((0, 0)) }; 16];
/// The docks in them, and how many,
static ALL: [Cell<Seen>; DOCKS] = [const { Cell::new(Seen::NONE) }; DOCKS];
static USED: AtomicUsize = AtomicUsize::new(0);
/// and what they can be of.
static STATIONS: [Cell<Seen>; PLACES] = [const { Cell::new(Seen::NONE) }; PLACES];
static STATIONS_USED: AtomicUsize = AtomicUsize::new(0);
/// See the head.
static LOOKED: AtomicU64 = AtomicU64::new(0);
static UNLIKE_REST: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    OPEN.iter().for_each(|own| own.set((0, 0)));
    [&USED, &STATIONS_USED].into_iter().for_each(|own| own.store(0, Relaxed));
    [&LOOKED, &UNLIKE_REST, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Nobody looks at what is in `sector` any longer.
fn leave_alone(sector: u64) {
    OPEN.iter().filter(|own| own.get().0 == sector).for_each(|own| own.set((0, 0)));
    for (all, used) in [(&ALL[..], &USED), (&STATIONS[..], &STATIONS_USED)] {
        let mut kept = 0;
        for at in 0..used.load(Relaxed) {
            let own = all[at].get();
            if own.sector != sector {
                all[kept].set(own);
                kept += 1;
            }
        }
        used.store(kept, Relaxed);
    }
}

/// One more in `all`. False: there is no room.
fn put(all: &[Cell<Seen>], used: &AtomicUsize, own: Seen) {
    let at = used.load(Relaxed);
    match all.get(at) {
        Some(place) => {
            place.set(own);
            used.store(at + 1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// The key of the live `object`; 0: only this PC has it, or there is none.
fn named(object: Address) -> u64 {
    if object.is_null() { 0 } else { leave::key_by_all(runtime_of(object)).unwrap_or(0) }
}

/// Every PC, in the step the sector `sector` opens in, behind the closing of its books: `all` are the runtime IDs of what is in it.
pub(super) fn opens(sector: u64, all: &[Cell<u64>]) {
    if !asks::wanted() {
        return;
    }
    leave_alone(sector);
    let Some(place) = OPEN.iter().find(|own| own.get().0 == 0) else { return count(&FULL) };
    place.set((sector, gate::tick()));
    for own in all {
        let runtime = own.get();
        let Some(object) = registry::find(runtime).map(Address::of) else { continue };
        let seen = Seen { sector, runtime, ..Seen::NONE };
        if berths::is_dock(object) {
            put(&ALL, &USED, seen);
        } else if pilot::has_posts(object) {
            put(&STATIONS, &STATIONS_USED, seen);
        }
    }
    asks::of_things(DOCKS_OF, sector, |write| {
        for own in ALL[..USED.load(Relaxed)].iter().filter(|own| own.get().sector == sector) {
            let Some(dock) = registry::find(own.get().runtime).map(Address::of) else { continue };
            let (set, whose) = Set::of(dock);
            count(&LOOKED);
            own.set(Seen { last: (set.word(), named(whose)), ..own.get() });
            if !set.is_at_rest() {
                count(&UNLIKE_REST);
                write(named(dock), set.word().into());
            }
        }
    });
}

/// What a line has of the dock with this `key` that was `last` and is `now`: nothing if that is the same.
pub(super) fn told(key: u64, last: (u16, u64), now: (u16, u64)) -> impl Iterator<Item = (u64, u16)> {
    let whose = if now.1 == 0 { key } else { now.1 };
    let set = (last.0 != now.0).then_some((key, now.0));
    let belongs = (last.1 != now.1).then_some((WHOSE | whose, key as u16));
    set.into_iter().chain(belongs)
}

/// The number of the one at `place` of the list `list`, the first one is 1.
pub(super) fn place_of(list: usize, place: usize) -> u16 {
    ((list + 1) << 12 | place.min(0xfff)) as u16
}

/// Behind each step.
pub(super) fn go(tick: u64) {
    for own in &OPEN {
        let (sector, since) = own.get();
        if sector == 0 || tick <= since {
            continue; // it has been looked at in this step
        }
        if tick > since + STEPS || decides(sector) != Decides::Everyone {
            leave_alone(sector);
            continue;
        }
        docks_of(sector);
        STATIONS[..STATIONS_USED.load(Relaxed)]
            .iter()
            .filter(|own| own.get().sector == sector)
            .for_each(waits_at);
    }
}

/// See `go`: the docks of `sector`.
fn docks_of(sector: u64) {
    asks::of_things(DOCKS_OF, sector, |write| {
        for own in ALL[..USED.load(Relaxed)].iter().filter(|own| own.get().sector == sector) {
            let Some(dock) = registry::find(own.get().runtime).map(Address::of) else { continue };
            let (set, whose) = Set::of(dock);
            let now = (set.word(), named(whose));
            told(named(dock), own.get().last, now).for_each(|(name, word)| write(name, word.into()));
            own.set(Seen { last: now, ..own.get() });
        }
    });
}

/// Who waits at the station of `own`.
fn waits_at(own: &Cell<Seen>) {
    let Some(station) = registry::find(own.get().runtime).map(Address::of) else { return };
    let all = || {
        let lists = books::LISTS.into_iter().enumerate();
        lists.flat_map(move |(list, (at, _))| {
            books::waiting(station.offset(at))
                .enumerate()
                .map(move |(place, ship)| (ship, place_of(list, place)))
        })
    };
    let now = all().fold(0, |sum, (ship, place)| lockstep::seed(sum, ship, place.into(), 0, 0, 0));
    if now != own.get().last.1 {
        own.set(Seen { last: (0, now), ..own.get() });
        asks::of_things(WAITING_AT, named(station), |write| {
            all().for_each(|(ship, place)| write(leave::key_by_all(ship).unwrap_or(0), place.into()));
        });
    }
}

/// A script's `ship` has asked `station` to let it in, and X4 gave `answer`.
pub(super) fn asked(ship: Address, station: Address, answer: usize) {
    let is_watched = || {
        let sector = local::sector_key(ship.value());
        OPEN.iter().any(|own| own.get().0 != 0 && own.get().0 == sector)
    };
    if asks::wanted() && !ship.is_null() && is_watched() {
        asks::of_things(ASKS, named(ship), |write| write(named(station), answer as u64 & 0xff));
    }
}

/// The part of the `PERF_NOW` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_dt_docks", LOOKED.load(Relaxed));
    row.u64("sown_dt_unlike_rest", UNLIKE_REST.load(Relaxed));
    row.u64("sown_dt_full", FULL.load(Relaxed));
}
