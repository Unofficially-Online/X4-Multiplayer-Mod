//! Which ships every PC works out by itself in the pass that runs, for what is kept of their updates
//! (`pipe_path/update_marks`). In a sector with an owner a ship is each PC's own between two turns, by design, and so it is in
//! one that is handed over, until it is nobody's; and one in no sector, between two of them, may come out of such a one.
//! Where they are is written down right before a pass is released, on the frame thread, as `paused` does it: what a record
//! changes while the pass runs counts for the next one, on every PC.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::data::sector;
use x4::{Address, image};

use super::plan::NAMED_MAX;
use super::{Decides, PLAN, decides, leave, local, owner_now, paused, requested};
use crate::perf::pipe_path::update_marks;

/// Where the sectors with an owner are in memory, in rising order: for the pass that runs, or is released next.
static OWNED: [AtomicUsize; NAMED_MAX] = [const { AtomicUsize::new(0) }; NAMED_MAX];
/// How many.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// X4's functions of a sector: what tells one. 0: none is known by it yet.
static SECTORS: AtomicUsize = AtomicUsize::new(0);

/// Another session begins.
pub(super) fn forget() {
    COUNT.store(0, Relaxed);
    SECTORS.store(0, Relaxed);
}

/// The frame thread, right before a pass is released: no other thread works for it.
pub(super) fn before_pass() {
    if !requested() || !update_marks::stands() {
        return;
    }
    let (mut all, mut count) = ([0; NAMED_MAX], 0);
    let named = (0..PLAN.count()).filter_map(|place| PLAN.named(place)).map(|(key, _)| key);
    for (to, own) in all.iter_mut().zip(named.filter(|&key| owner_now(key) != 0).filter_map(leave::here)) {
        *to = own.value();
        count += 1;
    }
    all[..count].sort_unstable();
    OWNED.iter().zip(&all[..count]).for_each(|(to, &own)| to.store(own, Relaxed));
    COUNT.store(count, Relaxed); // the release is behind this
    let rva = sector::global::VTABLE.rva;
    SECTORS.store(if image::mapped(rva) { image::address(rva).value() } else { 0 }, Relaxed);
}

/// Any thread of a pass: every PC works out the live `ship` by itself. True for each in a game whose sectors have no owners.
#[inline]
pub(crate) fn has(ship: Address) -> bool {
    !requested() || is_nobodys(&OWNED[..COUNT.load(Relaxed)], paused::sector_of(ship, SECTORS.load(Relaxed)))
}

/// Between two passes, and where a script works: every PC works out the place of the live `thing` by itself. True for each in a
/// game whose sectors have no owners.
pub(crate) fn is(thing: Address) -> bool {
    !requested() || decides(local::sector_key(thing.value())) == Decides::Everyone
}

/// The sector at `own` (0: none) is not among `owned`, which rise.
pub(super) fn is_nobodys(owned: &[AtomicUsize], own: usize) -> bool {
    own != 0 && !paused::has(owned, own)
}
