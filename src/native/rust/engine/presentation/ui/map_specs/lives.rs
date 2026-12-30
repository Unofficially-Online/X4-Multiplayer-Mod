//! X4MP_REQUEST_LIVES (default `1`, `stations`): what one request for X4's published copies asks for is built twice, once
//! for each copy, whatever is merged into it.
//!
//! X4 publishes places, parents and children into two banks, one a step. A request for one time (kind 7, interval -1)
//! goes up by a half with each build and is taken off at the second. X4 keeps one entry a kind: another request of the
//! kind on the same thing is merged into the first one, and the whole entry begins anew, so that EVERYTHING the first one
//! asked for is built once more. When a part of the picture goes from a zone (an effect, on the PC alone whose player
//! saw it), X4 asks for the zone's parts there. Between the two builds of a request for places this gave the ships of
//! the zone one more place on that PC, a step later, and where nobody asked any more they stood there: the radar and
//! `cansee` read the copies, the same ship at two places on two PCs.
//!
//! Here a request merged between the two builds is remembered with its own flags; behind the next build, the second one
//! of the older request, the entry keeps these alone. 0: as X4 has it, for a test. The same value on every client.
//! In the MAP_SPECS row, a PC's own numbers: `lives` the switch, `lives_cut` entries whose older flags were taken out in
//! time, `lives_places` of them those that asked for places, `lives_ended` things or entries that were gone by then,
//! `lives_full` merges there was no room for (0).
//! History: docs/native/history/map_specs.md
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::component;
use x4::{Address, Row, registry};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_REQUEST_LIVES";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The kind of a request for one time (its flags stand at the thing too, in `PENDING_CACHE_FLAGS`).
const ONE_TIME: u32 = 7;
/// The flag that asks for places.
const PLACES: u32 = 8;
/// Merges remembered at one time, at most.
const ROOM: usize = 256;
/// A list's room, at `component::CACHE_SPECIFICATIONS`; at `INSIDE` its entries lie in itself.
const LIST_ROOM: usize = 0x80;
/// The room of a list that holds its entries itself.
const INSIDE: u64 = 4;
/// How many entries it has.
const LIST_COUNT: usize = 0x88;
/// An entry's bytes: kind, flags, class, a mark, interval, when last.
const ENTRY: usize = 0x20;
/// An entry's flags.
const FLAGS: usize = 0x4;
/// An entry's interval: -1 not built yet, -0.5 built once.
const INTERVAL: usize = 0x10;

/// A merge that is remembered: a thing whose entry holds flags older than its interval.
struct Merge {
    /// The thing; 0: a free place.
    thing: AtomicUsize,
    /// Its runtime ID.
    id: AtomicU64,
    /// What was asked for since its entry was built the first time.
    fresh: AtomicU32,
}

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The merges remembered (written by any thread that asks, ended by the frame thread).
static MERGES: [Merge; ROOM] =
    [const { Merge { thing: AtomicUsize::new(0), id: AtomicU64::new(0), fresh: AtomicU32::new(0) } }; ROOM];
/// How many places of `MERGES` are taken.
static WAITING: AtomicU32 = AtomicU32::new(0);
/// Entries whose older flags were taken out.
static CUT: AtomicU64 = AtomicU64::new(0);
/// Of them those that asked for places.
static CUT_PLACES: AtomicU64 = AtomicU64::new(0);
/// Things or entries that were gone.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Merges there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Whether the switch is on.
fn is_on() -> bool {
    if SWITCHED.load(Relaxed) == UNREAD {
        let mut text = [0; 2];
        let is_one = switches::setting(SWITCH, &mut text) == 1 && text[0] == b'1';
        SWITCHED.store(is_one.into(), Relaxed);
    }
    SWITCHED.load(Relaxed) == 1
}

/// The entry for one time in `thing`'s list.
fn entry_of(thing: Address) -> Option<Address> {
    let list = thing.offset(component::CACHE_SPECIFICATIONS).load_plain::<Address>();
    if list.is_null() {
        return None;
    }
    let is_inside = list.offset(LIST_ROOM).load_plain::<u64>() == INSIDE;
    let entries = if is_inside { list } else { list.load_plain::<Address>() };
    let count = list.offset(LIST_COUNT).load_plain::<u64>() as usize;
    (0..count).map(|n| entries.offset(n * ENTRY)).find(|entry| entry.load_plain::<u32>() == ONE_TIME)
}

/// A request is about to be merged into, or added to, the list of `thing` (the thread that asks, before X4's own work).
pub fn asking(thing: Address, kind: u32, flags: u32, interval: f64) {
    if kind != ONE_TIME || interval >= 0.0 || thing.is_null() || !is_on() {
        return;
    }
    let id = thing.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    if WAITING.load(Acquire) != 0
        && let Some(merge) = MERGES
            .iter()
            .find(|merge| merge.thing.load(Acquire) == thing.value() && merge.id.load(Relaxed) == id)
    {
        merge.fresh.fetch_or(flags, AcqRel);
        return;
    }
    let Some(entry) = entry_of(thing) else { return };
    let is_half = (-0.5..0.0).contains(&entry.offset(INTERVAL).load_plain::<f64>());
    if !is_half || id == 0 || entry.offset(FLAGS).load_plain::<u32>() & !flags == 0 {
        return;
    }
    let is_free = |merge: &&Merge| merge.thing.compare_exchange(0, thing.value(), AcqRel, Relaxed).is_ok();
    let Some(merge) = MERGES.iter().find(is_free) else {
        FULL.fetch_add(1, Relaxed);
        return;
    };
    merge.id.store(id, Relaxed);
    merge.fresh.store(flags, Release);
    WAITING.fetch_add(1, AcqRel);
}

/// What a build did to a thing with a remembered merge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Built {
    /// It was not built since.
    NotYet,
    /// Its entry is gone.
    Gone,
    /// The older flags are out; whether they asked for places.
    Cut(bool),
}

/// Behind a build: `thing`'s entry keeps what was asked for since its first build alone, if this was its second.
fn settle(thing: Address, fresh: u32) -> Built {
    let Some(entry) = entry_of(thing) else { return Built::Gone };
    let interval = entry.offset(INTERVAL).load_plain::<f64>();
    if interval < -0.5 {
        return Built::NotYet;
    }
    if interval >= 0.0 {
        return Built::Gone;
    }
    let flags = entry.offset(FLAGS);
    let held = flags.load_plain::<u32>();
    flags.store_plain::<u32>(held & fresh);
    let pending = thing.offset(component::PENDING_CACHE_FLAGS);
    pending.store_plain::<u32>(pending.load_plain::<u32>() & fresh);
    Built::Cut(held & !fresh & PLACES != 0)
}

/// An outer build is over, its helpers too (frame thread).
pub fn built() {
    if WAITING.load(Acquire) == 0 {
        return;
    }
    for merge in &MERGES {
        let thing = merge.thing.load(Acquire);
        if thing == 0 {
            continue;
        }
        let is_there =
            registry::find(merge.id.load(Relaxed)).is_some_and(|found| found.address().value() == thing);
        let built =
            if is_there { settle(Address::new(thing), merge.fresh.load(Acquire)) } else { Built::Gone };
        match built {
            Built::NotYet => continue,
            Built::Gone => ENDED.fetch_add(1, Relaxed),
            Built::Cut(is_places) => {
                CUT_PLACES.fetch_add(is_places.into(), Relaxed);
                CUT.fetch_add(1, Relaxed)
            }
        };
        merge.thing.store(0, Release);
        WAITING.fetch_sub(1, AcqRel);
    }
}

/// The module's fields in the MAP_SPECS row.
pub fn fields(row: &mut Row) {
    row.uint("lives", is_on().into());
    row.u64("lives_cut", CUT.load(Relaxed));
    row.u64("lives_places", CUT_PLACES.load(Relaxed));
    row.u64("lives_ended", ENDED.load(Relaxed));
    row.u64("lives_full", FULL.load(Relaxed));
}

#[cfg(test)]
mod lives_tests;
