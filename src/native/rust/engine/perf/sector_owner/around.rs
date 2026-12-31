//! IN WHICH ORDER A SHIP GOES THROUGH WHAT IS AROUND IT. X4 gives way to the things of a list, one after the other, and adds
//! up what each one asks for: another order is another sum in the last figures, and from then on another way (READING).
//! X4 has the list in the order of the numbers it gave the things. A thing made while its sector had an owner keeps a number
//! of each PC's own for good (`leave::only_here`), given in the order in which that PC made or was told them. So behind a
//! hand-back two such things near one ship could stand the other way round on two PCs, while each of them was the same.
//! So in a session whose sectors have owners every list X4 makes is put in the order of the keys all PCs share, right after
//! it was made (`battle_avoid`'s place at X4's two calls), on every PC and for every ship: a PC cannot know which numbers
//! another one has of its own. X4 makes a list anew only when the ship's radar has looked again.
//! A thing without a key stands first, in X4's order (`sown_od_unnamed`).
//! What the same numbers order elsewhere is not looked at here: scripts have their own order (find_order), and so do contacts
//! of bodies (contact_orient).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, os};

use super::leave;
use super::pieces::us_since;
use crate::perf::battle_avoid::{self, AvoidanceContact};

/// Lists that were put in order,
static LISTS: AtomicU64 = AtomicU64::new(0);
/// those with two or more things that have a number of this PC's own,
static OWN: AtomicU64 = AtomicU64::new(0);
/// those in which such numbers and the keys had another order: here two PCs could have parted.
static TURNED: AtomicU64 = AtomicU64::new(0);
/// Things without a key.
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// Microseconds of all together, on all threads.
static US: AtomicU64 = AtomicU64::new(0);

/// What was seen in one list.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct Seen {
    /// Things with a number of this PC's own.
    pub(super) own: u64,
    /// Their numbers and their keys have another order.
    pub(super) turned: bool,
    /// Things without a key.
    pub(super) unnamed: u64,
}

/// Another session begins.
pub(super) fn forget() {
    [&LISTS, &OWN, &TURNED, &UNNAMED, &US].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The lists are put in order: sectors have owners in this session.
pub(crate) fn wanted() -> bool {
    super::requested()
}

/// X4 has just made this list, on any thread of its pathing pass.
pub(crate) fn made(list: &mut [AvoidanceContact]) {
    if list.len() < 2 {
        return;
    }
    let from = os::performance_counter();
    let seen = put_in_order(list, |id| (leave::key_by_all(id).unwrap_or(0), leave::only_here(id)));
    LISTS.fetch_add(1, Relaxed);
    OWN.fetch_add((seen.own > 1).into(), Relaxed);
    TURNED.fetch_add(seen.turned.into(), Relaxed);
    UNNAMED.fetch_add(seen.unnamed, Relaxed);
    US.fetch_add(us_since(from), Relaxed);
}

/// Put `list` in the order of the keys; `of` says a number's key, 0 for none, and whether it is this PC's own.
pub(super) fn put_in_order(list: &mut [AvoidanceContact], of: impl Fn(u64) -> (u64, bool)) -> Seen {
    let mut seen = Seen::default();
    let mut last = 0;
    for thing in list.iter_mut() {
        let (key, is_own) = of(thing.id);
        seen.unnamed += u64::from(key == 0);
        if is_own && key != 0 {
            seen.own += 1;
            seen.turned |= key < last;
            last = key;
        }
        thing.set_note(key);
    }
    list.sort_unstable_by_key(|thing| (thing.note(), thing.id));
    list.iter_mut().for_each(|thing| thing.set_note(0));
    seen
}

/// The part of the `PERF_UNLIKE` row: each PC's own numbers. `sown_od_armed` is 1 on every PC: with another number that
/// PC alone goes through its lists in X4's order.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_od_armed", if wanted() { battle_avoid::calls() } else { 0 });
    row.u64("sown_od_lists", LISTS.load(Relaxed));
    row.u64("sown_od_own", OWN.load(Relaxed));
    row.u64("sown_od_turned", TURNED.load(Relaxed));
    row.u64("sown_od_unnamed", UNNAMED.load(Relaxed));
    row.u64("sown_od_us", US.load(Relaxed));
}
