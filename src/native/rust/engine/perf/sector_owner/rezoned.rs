//! HOW NEAR A PLAYER IS TO WHAT HAS NO NEARNESS OF ITS OWN AND COMES INTO ANOTHER ZONE: a wreck behind a tug, a crate that drifts.
//! X4 gives such a thing the nearness of what it is in (`Kind::Inherits`), and so did the list (`attention::level_of`): in space that
//! is its zone, for which the owner tells a level. That is the same everywhere as long as the thing is in the same zone on every PC.
//! What drifts is, for it stays where its owner told (`zones::hangs_as_told`), but only on the others: at its owner it goes on from
//! zone to zone, and no turn tells it before the next one. And what hangs on a rope X4 takes from zone to zone on every PC by
//! itself, in other steps on each, for a rope is none of the three ways to move an owner tells (READING).
//! MEASURED, two games: a script every PC runs asked how near somebody is to a wreck in tow and heard 7 (in view) on PC 1 and 5
//! (in the sector) on PC 2, with every told level alike (scan215-share-0558, step 4,947, the tow of the tug 1709b3;
//! oneway-owned-0557b, step 4,061). Nothing came of it: the script goes on from 9 only.
//!
//! So in the step in which X4 hangs such a thing into another zone (`leaves`):
//! - its owner tells its level, and from the told word on it has a place in the list on every PC, as a ship has. Each change goes
//!   the way a ship's does then (`attention::worked_out`, `raised`, `sweep`), and it comes along over a border (`attention::enters`);
//! - until that word is here scripts get what its old zone has, on a PC where it is in another one by now (`old_zone`): that is what
//!   the PCs have on which it did not move yet.
//! X4 has the thing where it wants it: only what a script hears is another.
//!
//! `sown_rz_known`: questions of scripts all PCs run about such a thing that the list answered, the same on every PC;
//! `sown_rz_else`: questions to which the zone it is in here has another answer, each PC's own: above 0 this was needed.
//! `sown_rz_left`: things that came into another zone before anything was told of them, each PC's own; `sown_rz_full`: those there was
//! no room for, must be none.
//! Not covered: a thing made since the sector has an owner, in a zone that is another one on each PC from the start; and an old zone
//! that is gone on one PC before the word is here.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, registry};

use super::attention::{self, Kind, kind_of, parent_of, runtime_of};
use super::events::count;
use super::{Decides, leave, local};

/// Things that wait for their owner's word at most.
const ROOM: usize = 256;

/// The runtime ID of a thing, the key of its sector, the runtime ID of the zone it was in.
type Moved = (u64, u64, u64);

/// Things that came into another zone here and of which nothing is told yet.
static MOVED: List<ROOM> = List::new();

/// Those there were,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// those without a place,
static FULL: AtomicU64 = AtomicU64::new(0);
/// questions the list answered,
static KNOWN: AtomicU64 = AtomicU64::new(0);
/// and those to which the zone here has another answer.
static ELSE: AtomicU64 = AtomicU64::new(0);

/// Such a list, on the frame thread.
pub(super) struct List<const N: usize> {
    /// Each once.
    all: [Cell<Moved>; N],
    /// How many.
    used: AtomicUsize,
}

impl<const N: usize> List<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0, 0)) }; N], used: AtomicUsize::new(0) }
    }

    /// Those in use.
    fn used(&self) -> &[Cell<Moved>] {
        &self.all[..self.used.load(Relaxed).min(N)]
    }

    /// The zone the thing `runtime` in the sector `sector` was in when it was in the same one everywhere.
    pub(super) fn zone_of(&self, runtime: u64, sector: u64) -> Option<u64> {
        self.used().iter().map(Cell::get).find(|own| (own.0, own.1) == (runtime, sector)).map(|own| own.2)
    }

    /// The thing leaves its zone. One that did so before keeps the first. Some(false): there is no room; None: it is known.
    pub(super) fn leaves(&self, moved: Moved) -> Option<bool> {
        if self.zone_of(moved.0, moved.1).is_some() {
            return None;
        }
        self.stay(|own| own.0 != moved.0); // it was in another sector
        let at = self.used.load(Relaxed);
        let Some(place) = self.all.get(at) else { return Some(false) };
        place.set(moved);
        self.used.store(at + 1, Relaxed);
        Some(true)
    }

    /// Only those `stays` names stay, in their order.
    pub(super) fn stay(&self, stays: impl Fn(Moved) -> bool) {
        let mut left = 0;
        for at in 0..self.used().len() {
            let own = self.all[at].get();
            if stays(own) {
                self.all[left].set(own);
                left += 1;
            }
        }
        self.used.store(left, Relaxed);
    }
}

/// Another session begins.
pub(super) fn forget() {
    MOVED.stay(|_| false);
    [&LEFT, &FULL, &KNOWN, &ELSE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// X4 is about to hang the live thing at `own` into another zone of its sector `sector`, for which this PC decides as `who` says.
pub(super) fn leaves(own: Address, sector: u64, who: Decides) {
    if who == Decides::Everyone || !attention::is_on() || kind_of(own) != Kind::Inherits {
        return;
    }
    let runtime = runtime_of(own);
    let Some(zone) = parent_of(own).filter(|&up| attention::is_space(up)) else { return };
    if attention::of(runtime, sector).is_some() || leave::key_told(runtime).is_none() {
        return; // the list has it, or nobody else does: a missile
    }
    if MOVED.used().len() == ROOM {
        MOVED.stay(|own| registry::find(own.0).is_some());
    }
    match MOVED.leaves((runtime, sector, runtime_of(zone))) {
        Some(true) => count(&LEFT),
        Some(false) => count(&FULL),
        None => {}
    }
    if who == Decides::Here {
        attention::due(runtime);
    }
}

/// For scripts the thing `runtime` in the sector `sector` is still in this zone. None: it is where it is.
pub(super) fn old_zone(runtime: u64, sector: u64) -> Option<Address> {
    MOVED.zone_of(runtime, sector).and_then(registry::find).map(Address::of)
}

/// Every PC in the same step: the list has the thing `runtime` from now on.
pub(super) fn is_told(runtime: u64) {
    if !MOVED.used().is_empty() {
        MOVED.stay(|own| own.0 != runtime);
    }
}

/// Every PC in the same step: nothing is told of the sector `sector` any longer, or all of it begins anew.
pub(super) fn ends(sector: u64) {
    MOVED.stay(|own| own.1 != sector);
}

/// The live thing at `own` has no nearness of its own, is in space by itself, and the list has it.
pub(super) fn is_listed(own: Address) -> bool {
    parent_of(own).is_some_and(attention::is_space) // not so for most of what X4 looks at
        && kind_of(own) == Kind::Inherits
        && attention::of(runtime_of(own), local::sector_key(own.value())).is_some()
}

/// A script every PC runs asked how near somebody is to the live thing at `own` in the sector `sector` with an owner, and hears
/// `level`.
pub(super) fn asked(own: Address, sector: u64, level: i32) {
    if kind_of(own) != Kind::Inherits {
        return;
    }
    if attention::of(runtime_of(own), sector).is_some() {
        count(&KNOWN);
    }
    if attention::by_its_place(own, sector) != level {
        count(&ELSE);
    }
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_rz_known", KNOWN.load(Relaxed)).u64("sown_rz_else", ELSE.load(Relaxed));
    row.u64("sown_rz_left", LEFT.load(Relaxed)).u64("sown_rz_full", FULL.load(Relaxed));
}
