//! The scripts of ships and stations, by whose they are. X4 keeps them in one list, some fifty thousand in a late save, and
//! to find those of one ship was a walk over all of them: 1 to 2 ms each time (MEASURED, 0491-far-first: 18 of 2,342 samples
//! of the frame thread for some hundred pieces of news).
//! X4 puts a new script behind the last one and moves none, so what was made since the last question lies between the end of
//! the list and the first script known here (`Listed::catch_up`). One that ended is known by X4's registry, which no longer
//! has it under its number (`Reads::lives`); it is dropped when its ship is asked for next. A ship's scripts are held newest
//! first, and the oldest that fits is the answer, as it is in X4's order. A ship without one here has none: X4 writes whose
//! a script is when it makes or loads it, and nobody's when it is over, but never another ship's (READING: 0x10631b0,
//! 0x1063750, 0x1066e10). One that is over still stands here under its ship: who asks looks at the script itself again.
//! Compared, X4's list is asked behind this one: `sown_ls_missed`, those only the list had, must be none.
//! Until 0506 there was room for 32,768, and the busy save has more: it never answered, and all went the long way
//! (MEASURED, cost-compare-0503: 210 questions, none answered here; 161 of them had no answer in X4's list either).
//! `sown_ls_out` counts the questions it can not take; they go through X4's list.
//! Asked on the frame thread, between two steps, when no script runs.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::ai_script_context;
use x4::{Address, Cell, Row, image, lockstep, registry};

use super::events::count;
use super::less;

/// The scripts of the busy save (MEASURED in an autosave of it).
const BUSY: usize = 48_483;
/// The scripts held at most.
const ROOM: usize = 1 << 17;
const _: () = assert!(ROOM > 2 * BUSY, "a late save's scripts and those that ended since must have room");
/// The beginnings of the ships' chains.
const HEADS: usize = 1 << 14;
/// New scripts taken in at once; more, and all are read anew.
const NEW: usize = 512;
/// No entry.
const NONE: u32 = 0;

/// What is read of X4's scripts. Each is an address, 0 for none.
pub(super) trait Reads {
    /// The first and the last script of the list.
    fn ends(&self) -> [usize; 2];
    /// The scripts before and behind `script`.
    fn beside(&self, script: usize) -> [usize; 2];
    /// The number of `script` and the ship or station it belongs to.
    fn of(&self, script: usize) -> (u64, usize);
    /// X4 still has `script` under the number `id`.
    fn lives(&self, script: usize, id: u64) -> bool;
}

/// One script.
#[derive(Clone, Copy)]
struct Entry {
    /// Where it is,
    script: usize,
    /// its number,
    id: u64,
    /// and whose it is.
    entity: usize,
}

/// The scripts by whose they are. An entry's place is one more than its index, so that 0 is none.
pub(super) struct Listed<const ROOM: usize, const HEADS: usize> {
    /// The entries,
    entries: [Cell<Entry>; ROOM],
    /// the next one in the same chain, or of those that are free,
    next: [Cell<u32>; ROOM],
    /// and where the chains begin.
    heads: [Cell<u32>; HEADS],
    /// The first entry that is free again,
    free: Cell<u32>,
    /// and how many were ever used.
    used: Cell<usize>,
    /// It can not be used: X4 has more scripts than there is room, or one without a number.
    is_out: Cell<bool>,
}

impl<const ROOM: usize, const HEADS: usize> Listed<ROOM, HEADS> {
    /// None are known.
    pub(super) const fn new() -> Self {
        assert!(ROOM < u32::MAX as usize && HEADS.is_power_of_two());
        Self {
            entries: [const { Cell::new(Entry { script: 0, id: 0, entity: 0 }) }; ROOM],
            next: [const { Cell::new(NONE) }; ROOM],
            heads: [const { Cell::new(NONE) }; HEADS],
            free: Cell::new(NONE),
            used: Cell::new(0),
            is_out: Cell::new(false),
        }
    }

    /// Forget all of them.
    pub(super) fn clear(&self) {
        self.heads.iter().for_each(|head| head.set(NONE));
        self.free.set(NONE);
        self.used.set(0);
        self.is_out.set(false);
    }

    /// The chain of `entity`.
    fn chain(entity: usize) -> usize {
        lockstep::mix(entity as u64) as usize & (HEADS - 1)
    }

    /// The index of the entry at `place`, which is not `NONE`.
    fn at(place: u32) -> usize {
        place as usize - 1
    }

    /// The entries of the chain of `entity`, by their places, the newest first.
    fn places(&self, entity: usize) -> impl Iterator<Item = u32> {
        let some = |place: u32| Some(place).filter(|&place| place != NONE);
        let first = some(self.heads[Self::chain(entity)].get());
        core::iter::successors(first, move |&place| some(self.next[Self::at(place)].get()))
    }

    /// `own` is known.
    fn has(&self, own: Entry) -> bool {
        let is = |held: Entry| (held.script, held.id) == (own.script, own.id);
        self.places(own.entity).any(|place| is(self.entries[Self::at(place)].get()))
    }

    /// `own` is the newest of all. False: there is no room.
    fn put(&self, own: Entry) -> bool {
        let place = match self.free.get() {
            NONE if self.used.get() == ROOM => return false,
            NONE => {
                self.used.set(self.used.get() + 1);
                self.used.get() as u32
            }
            free => {
                self.free.set(self.next[Self::at(free)].get());
                free
            }
        };
        let head = &self.heads[Self::chain(own.entity)];
        self.entries[Self::at(place)].set(own);
        self.next[Self::at(place)].set(head.get());
        head.set(place);
        true
    }

    /// Take in what X4 made since the last time. False: it can not be used now.
    pub(super) fn catch_up(&self, x4: &impl Reads) -> bool {
        if self.is_out.get() {
            return false;
        }
        let entry = |script: usize| {
            let (id, entity) = x4.of(script);
            Entry { script, id, entity }
        };
        let mut new = [0usize; NEW];
        let mut count = 0;
        let mut at = x4.ends()[1];
        while at != 0 && !self.has(entry(at)) {
            if count == NEW {
                return self.read_all(x4);
            }
            new[count] = at;
            count += 1;
            at = x4.beside(at)[0];
        }
        if at == 0 && self.used.get() != 0 {
            return self.read_all(x4); // none that was known is left: what the rest is worth is not known either
        }
        let is_in = new[..count].iter().rev().all(|&script| {
            let own = entry(script);
            own.id != 0 && self.put(own)
        });
        is_in || self.read_all(x4)
    }

    /// Take in all of X4's scripts, and forget those that ended. False: it can not be used.
    fn read_all(&self, x4: &impl Reads) -> bool {
        self.clear();
        count(&ANEW);
        let next = |script: usize| Some(script).filter(|&script| script != 0);
        let all = core::iter::successors(next(x4.ends()[0]), |&script| next(x4.beside(script)[1]));
        for script in all {
            let (id, entity) = x4.of(script);
            if id == 0 || !self.put(Entry { script, id, entity }) {
                self.is_out.set(true);
                return false;
            }
        }
        true
    }

    /// The oldest script of `entity` that `fits`; those of its chain that ended are dropped.
    pub(super) fn find(&self, x4: &impl Reads, entity: usize, fits: impl Fn(usize) -> bool) -> Option<usize> {
        let mut before = NONE;
        let mut place = self.heads[Self::chain(entity)].get();
        let mut found = None;
        while place != NONE {
            let at = Self::at(place);
            let (own, next) = (self.entries[at].get(), self.next[at].get());
            if own.entity == entity && !x4.lives(own.script, own.id) {
                match before {
                    NONE => self.heads[Self::chain(entity)].set(next),
                    before => self.next[Self::at(before)].set(next),
                }
                self.next[at].set(self.free.get());
                self.free.set(place);
            } else {
                if own.entity == entity && fits(own.script) {
                    found = Some(own.script);
                }
                before = place;
            }
            place = next;
        }
        found
    }
}

/// This PC's.
static LISTED: Listed<ROOM, HEADS> = Listed::new();
/// Times all scripts were read,
static ANEW: AtomicU64 = AtomicU64::new(0);
/// questions,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// those with an answer from here,
static FOUND: AtomicU64 = AtomicU64::new(0);
/// those it could not take, because X4 has more scripts than there is room for or one without a number,
static OUT: AtomicU64 = AtomicU64::new(0);
/// and, only where it is compared, scripts X4's list had and this one had not: see the head.
static MISSED: AtomicU64 = AtomicU64::new(0);

/// X4's own.
struct X4s;

impl Reads for X4s {
    fn ends(&self) -> [usize; 2] {
        use ai_script_context::global::{LIST_HEAD, LIST_TAIL};
        [LIST_HEAD, LIST_TAIL].map(|end| image::address(end.rva).read::<usize>().unwrap_or(0))
    }

    fn beside(&self, script: usize) -> [usize; 2] {
        [ai_script_context::LIST_PREV, ai_script_context::LIST_NEXT]
            .map(|at| Address::new(script).offset(at).read::<usize>().unwrap_or(0))
    }

    fn of(&self, script: usize) -> (u64, usize) {
        let own = Address::new(script);
        let id = own.offset(ai_script_context::ID).read::<u64>().unwrap_or(0);
        (id, own.offset(ai_script_context::ENTITY).read::<usize>().unwrap_or(0))
    }

    fn lives(&self, script: usize, id: u64) -> bool {
        let own = registry::map().and_then(|map| registry::find_in(map, id, 0)).map(Address::of);
        own == Some(Address::new(script))
    }
}

/// Another session begins.
pub(super) fn forget() {
    LISTED.clear();
    [&ANEW, &ASKED, &FOUND, &OUT, &MISSED].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The first script in X4's list that belongs to `entity` and `fits`; `in_all` goes through the whole list, for when this
/// one can not be used.
pub(super) fn first_of(
    entity: Address,
    fits: impl Fn(&Address) -> bool,
    in_all: impl FnOnce() -> Option<Address>,
) -> Option<Address> {
    count(&ASKED);
    if !LISTED.catch_up(&X4s) {
        count(&OUT);
        return in_all();
    }
    let own = LISTED.find(&X4s, entity.value(), |script| fits(&Address::new(script))).map(Address::new);
    if own.is_some() {
        count(&FOUND);
    } else if less::compares() && in_all().is_some() {
        count(&MISSED);
    }
    own
}

/// The part of the `PERF_NEWER` row: how many scripts are held, those that ended and were not asked for since among them.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_ls_out", OUT.load(Relaxed)).u64("sown_ls_held", LISTED.used.get() as u64);
}

/// Add this file's counters to their row: each PC's own.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ls_asked", ASKED.load(Relaxed));
    row.u64("sown_ls_found", FOUND.load(Relaxed));
    row.u64("sown_ls_missed", MISSED.load(Relaxed));
    row.u64("sown_ls_anew", ANEW.load(Relaxed));
}
