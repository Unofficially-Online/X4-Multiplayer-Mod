//! WHICH ROCKS OF A FIELD THE SCRIPTS OF ALL PCs FIND: all that stand in a sector nobody has for itself, and none in one with an owner.
//! A search every PC makes leaves out what has a number of this PC's own (`looks::leaves_out`): a ship made under an owner has
//! one on every PC, so all leave it out. A ROCK OF A FIELD NEED NOT. Each PC makes the rocks near the players it sees there, and
//! again when somebody comes back. So one that stood on the owner's PC since before the sector had an owner keeps its shared
//! number there, and the PC whose player came later has the same rock at the same place with a number of its own.
//! MEASURED (row194-0570-pieces, kit 0570, both logs and saves): the sector of the field 7c579 was everybody's when a scout looked for
//! rocks around itself. Of the eleven rocks of that sector with a shared number on player 1's PC and one of its own on player
//! 2's, its list had nine on player 1's and none on player 2's. It took the last of its list, flew to another rock on each PC, and the
//! game parted in 6,215. All 82 rocks of the sector stood on both PCs at the same places with the same codes, and no other thing
//! of 435,000 in the two saves had a shared number on one PC alone.
//!
//! WHAT IS DONE. A rock that goes by its place (`strewn`) has one name on every PC, whatever number it has. When a sector opens the
//! rocks there are alike, and from then on every PC makes and puts away the same ones. So there a search finds each of them,
//! as X4 alone does. While a sector has an owner the others have only the rocks near their own players, so there none is
//! found, with a shared number neither: a script of that sector's own finds them on its owner's PC (`told::is_outside`).
//! Nor right behind an opening (`strewn::has_just_opened`): one PC may have made some there that the other makes only now.
//! A rock X4 rolled no way to lie for has no such name: it goes by its number, as before.
//!
//! In `PERF_SINCE`. The same on every PC: `sown_fx_many`, rocks of fields such searches found, and `sown_fx_sum`, made of their
//! names and of the steps. Each PC's own: `sown_fx_own`, those of them with a number of this PC's own, UNLIKE ON TWO PCs THIS WAS
//! NEEDED; `sown_fx_out`, rocks left out for the owner of their sector.
//! Not covered: a rock without such a name that stood on the owner's PC all the time has a shared number there alone. And a rock
//! that came with the save has its old name on one PC, where the other made it anew by its place: both find it, but the list is
//! in the order of the names, and another one may be its last.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate, lockstep};

use super::events::count;
use super::{Decides, decides, local, region_things, strewn};
use crate::determinism::creation::world_created;

/// Rocks of fields the searches of all PCs found,
static MANY: AtomicU64 = AtomicU64::new(0);
/// made of their names and of the steps,
static SUM: AtomicU64 = AtomicU64::new(0);
/// those of them with a number of this PC's own.
static OWN: AtomicU64 = AtomicU64::new(0);
/// Rocks left out for the owner of their sector.
static OUT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&MANY, &SUM, &OWN, &OUT].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What a search of a script all PCs run does with a thing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Finds {
    /// It is no rock of a field: it goes by its number.
    ByNumber,
    /// The script gets it, on every PC.
    Rock,
    /// No PC's script gets it.
    None,
}

/// See above: the live `thing` with the key `key`, 0: none.
pub(super) fn finds(thing: Address, key: u64) -> Finds {
    let by_place = world_created::is_by_place(key);
    if !by_place && !(region_things::is_rock(thing) && region_things::has_source(thing)) {
        return Finds::ByNumber;
    }
    let sector = local::sector_key(thing.value());
    of_a_rock(by_place, decides(sector) == Decides::Everyone, || strewn::has_just_opened(sector))
}

/// The same for a rock of a field: it goes `by_place`; its sector is everybody's, or has just opened.
pub(super) fn of_a_rock(
    by_place: bool,
    is_everybodys: bool,
    has_just_opened: impl FnOnce() -> bool,
) -> Finds {
    match (is_everybodys, by_place) {
        (false, _) => Finds::None,
        (true, true) if has_just_opened() => Finds::None,
        (true, true) => Finds::Rock,
        (true, false) => Finds::ByNumber,
    }
}

/// A script all PCs run gets the rock with the key `key`, whose number is this PC's own or not.
pub(super) fn found(key: u64, is_own: bool) {
    count(&MANY);
    // Whatever the order of the list is.
    SUM.fetch_add(lockstep::mix(key ^ gate::tick()), Relaxed);
    OWN.fetch_add(is_own.into(), Relaxed);
}

/// It does not get one.
pub(super) fn left_out() {
    count(&OUT);
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_fx_many", MANY.load(Relaxed));
    row.hex_u64("sown_fx_sum", SUM.load(Relaxed));
    row.u64("sown_fx_own", OWN.load(Relaxed));
    row.u64("sown_fx_out", OUT.load(Relaxed));
}
