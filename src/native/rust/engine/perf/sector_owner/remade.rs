//! WHAT IS MADE ANEW BETWEEN THE TELLING AND THE OPENING. The owner of a sector tells whom its radars know (`knew`), by the keys all
//! PCs share. Each PC keeps that by its own runtime IDs, for X4 knows a contact by nothing else, and puts it in when the sector is
//! handed over and again when it opens, up to some hundred steps later. In between a PC may make one of these things anew: a rock
//! had gone back into its field there, for nobody looked on (`strewn`), and a record of the owner brings it back
//! (`region_things`). It has its key again, and another runtime ID. So the radars of that PC knew one that is no more, and at the first look
//! behind the opening the rock was news to them, there alone: each pilot who hears of news acts on it, and until that look his
//! autopilot did not give way to it.
//! MEASURED (ten-0585-13-walk, kit 0585, the sector 18653, both PCs): 1. The opening of 6,661: 25 radars had one new contact more on PC 2.
//! That the lists put in were the same (`sown_rw_put`, `sown_rw_sum`) shows nothing of it, for these numbers are made of the
//! keys. `sown_rw_news_sum` names the one: the rock ffffff7bcd2939c6, by its runtime ID 1db19d on PC 1 and 1e730e7 on PC 2, which
//! made one rock between the telling and the opening. 2. The opening of 13,535: 25 radars had six more on PC 2, and it had made six
//! rocks in between. (That it was these six: INFERENCE.)
//!
//! So each thing told of is noted with the runtime ID it had then, and before the lists are put in every one of them that has another
//! one now gets it in all lists of its sector, at the place where X4 looks for it.
//!
//! In `PERF_SINCE`. Each PC's own: `sown_rw_remade`, things that had another runtime ID by then, above 0 THIS CURE HAS DONE SOMETHING;
//! `sown_rw_renewed`, contacts that got it; `sown_rw_remade_last`, the last ones, the step and the key. The same on every PC:
//! `sown_rw_gone` and `sown_rw_gone_sum`, things told of that are not there any longer when the sector opens; unlike, one PC
//! lacks something the others have. `sown_rw_unnoted` must stay 0: things there was no room for.
//! Not covered: what is made anew behind the opening, before a radar has looked.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate, lockstep};

use super::events::count;
use super::lasts::Lasts;
use super::{knew, leave};

/// Things of all sectors that wait to open, at most.
const ROOM: usize = 4 * knew::THINGS;

/// A thing the radars of a sector were told of.
#[derive(Clone, Copy)]
struct Thing {
    /// The sector's place in the plan,
    place: usize,
    /// the thing's key,
    key: u64,
    /// and the runtime ID the lists have it by; 0: it was not here yet.
    runtime: u64,
}

/// All of them.
pub(super) struct Things<const T: usize> {
    all: [Cell<Thing>; T],
    used: Cell<usize>,
}

impl<const T: usize> Things<T> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new(Thing { place: 0, key: 0, runtime: 0 }) }; T], used: Cell::new(0) }
    }

    /// The radars of the sector at `place` are told of `things`, each with its key and runtime ID. How many find no room.
    pub(super) fn add(&self, place: usize, things: impl Iterator<Item = (u64, u64)>) -> usize {
        let mut unnoted = 0;
        for (key, runtime) in things {
            let used = self.used.get();
            if let Some(to) = self.all.get(used) {
                to.set(Thing { place, key, runtime });
                self.used.set(used + 1);
            } else {
                unnoted += 1;
            }
        }
        unnoted
    }

    /// Those of the sector at `place`.
    fn of(&self, place: usize) -> impl Iterator<Item = &Cell<Thing>> {
        self.all[..self.used.get()].iter().filter(move |own| own.get().place == place)
    }

    /// Each thing of the sector at `place` that has another runtime ID now, by `runtime_of` (0: it is not here), than the lists have it
    /// by goes to `is_new`: its key, the one from before and the one of now. One that was not here is in no list by an ID.
    pub(super) fn renew(
        &self,
        place: usize,
        mut runtime_of: impl FnMut(u64) -> u64,
        mut is_new: impl FnMut(u64, u64, u64),
    ) {
        for own in self.of(place) {
            let Thing { key, runtime: old, .. } = own.get();
            let new = runtime_of(key);
            if new == 0 || new == old {
                continue;
            }
            own.set(Thing { runtime: new, ..own.get() });
            if old != 0 {
                is_new(key, old, new);
            }
        }
    }

    /// The sector at `place` opens: its things have gone from here. The keys of those that are not here by `runtime_of` go to `gone`.
    pub(super) fn end(
        &self,
        place: usize,
        mut runtime_of: impl FnMut(u64) -> u64,
        mut gone: impl FnMut(u64),
    ) {
        self.of(place).map(|own| own.get().key).filter(|&key| runtime_of(key) == 0).for_each(&mut gone);
        let mut left = 0;
        for at in 0..self.used.get() {
            let own = self.all[at].get();
            if own.place != place {
                self.all[left].set(own);
                left += 1;
            }
        }
        self.used.set(left);
    }
}

static THINGS: Things<ROOM> = Things::new();

static REMADE: AtomicU64 = AtomicU64::new(0);
static RENEWED: AtomicU64 = AtomicU64::new(0);
static LAST: Lasts<2, 8> = Lasts::new();
static GONE: AtomicU64 = AtomicU64::new(0);
static GONE_SUM: AtomicU64 = AtomicU64::new(0);
static UNNOTED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    THINGS.used.set(0);
    LAST.clear();
    [&REMADE, &RENEWED, &GONE, &GONE_SUM, &UNNOTED].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC, in the step the owner's record comes: the radars of the sector at `place` are told of `things`, keys and runtime IDs.
pub(super) fn told(place: usize, things: impl Iterator<Item = (u64, u64)>) {
    UNNOTED.fetch_add(THINGS.add(place, things) as u64, Relaxed);
}

/// Every PC, in the step the sector at `place` is handed over or opens, before its radars get their lists: `renews` puts a new
/// runtime ID in the place of an old one in them, and says in how many.
pub(super) fn renew(place: usize, renews: impl Fn(u64, u64) -> usize) {
    THINGS.renew(place, leave::runtime_of, |key, old, new| {
        count(&REMADE);
        LAST.add([gate::tick(), key]);
        RENEWED.fetch_add(renews(old, new) as u64, Relaxed);
    });
}

/// Every PC, in the step the sector at `place` opens, behind its radars.
pub(super) fn opens(place: usize) {
    THINGS.end(place, leave::runtime_of, |key| {
        count(&GONE);
        GONE_SUM.fetch_add(lockstep::mix(key), Relaxed);
    });
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_rw_remade", REMADE.load(Relaxed));
    row.u64("sown_rw_renewed", RENEWED.load(Relaxed));
    LAST.field(row, "sown_rw_remade_last");
    row.u64("sown_rw_gone", GONE.load(Relaxed));
    row.hex_u64("sown_rw_gone_sum", GONE_SUM.load(Relaxed));
    row.u64("sown_rw_unnoted", UNNOTED.load(Relaxed));
}
