//! Whether the view cache followed (frame thread): some steps after a ship got another parent, both banks must hold it.
//!
//! X4 reads a ship's zone and sector from the view cache in many places of a step, and publishes a ship far from every
//! player only when its parent changes. So one publishing that is missed on one client stays wrong for long. The counts
//! are the same on every client as long as the caches are; the ships whose cache stayed behind are named.
//! The same look goes to a ship X4 was asked for (`super::watch`): whether the asking did it. They count for themselves.
//!
//! WHERE SECTORS HAVE OWNERS the caches are not the same on every client. MEASURED: in all of 6 such games other ships stayed
//! behind on one PC than on the other, in 8 without owners the same ones did. Whatever asks a cache for a zone or a sector then
//! gets another answer: the way of a trade's drones did (sector_owner's `copied`), and 145 of X4's functions read them. So in
//! such a game X4 is asked for a ship that stayed behind, on the PC where it did, and what lasted for good lasts some ten
//! steps. In every other game nothing changes.
//! `vc_all_looked`, `_behind`, `_hash`, `_last`: the same numbers of the ships in sectors every PC works out. They are the same
//! on every PC, or the row names the ship.
use x4::data::component;
use x4::{Address, Cell, Row, lockstep, registry};

use super::answer::key_of;
use crate::perf::sector_owner;

/// The steps X4 has to publish a new parent in both banks.
const AFTER: u64 = 8;
/// The most ships waited for (`AFTER` steps of arrivals).
const KEPT: usize = 4096;
/// The most ships named in one row.
const NAMED: usize = 4;

/// A change: its step, the ship's runtime ID, the new parent's address, and whether it is none, but X4 was asked for the ship.
type Change = (u64, u64, usize, bool);
/// A ship whose cache stayed behind: the step, the ship, its parent, the two banks' (keys the same everywhere).
type Behind = [u64; 5];

/// The changes waited for, the oldest at `FIRST`.
static WAITING: Cell<[Change; KEPT]> = Cell::new([(0, 0, 0, false); KEPT]);
/// Changes ever looked at.
static FIRST: Cell<u64> = Cell::new(0);
/// Changes ever noted.
static NOTED: Cell<u64> = Cell::new(0);
/// Changes that found no place.
static LOST: Cell<u64> = Cell::new(0);
/// Ships that still had that parent when looked at.
static LOOKED: Cell<u64> = Cell::new(0);
/// Of them, those with another parent in a bank.
static BEHIND: Cell<u64> = Cell::new(0);
/// Ships X4 was asked for that still had that parent when looked at.
static ASKED: Cell<u64> = Cell::new(0);
/// Of them, those with another parent in a bank: must be 0.
static LEFT: Cell<u64> = Cell::new(0);
/// Every look in one number.
static HASH: Cell<u64> = Cell::new(0);
/// The last of those behind or left, the newest at `(BEHIND + LEFT - 1) % NAMED`.
static LAST: Cell<[Behind; NAMED]> = Cell::new([[0; 5]; NAMED]);
/// The ships in sectors every PC works out: looked at, behind, every look in one number.
static ALL: Cell<[u64; 3]> = Cell::new([0; 3]);
/// The last of them behind, the newest at `(ALL[1] - 1) % NAMED`.
static ALL_LAST: Cell<[Behind; NAMED]> = Cell::new([[0; 5]; NAMED]);

/// The ship with this runtime ID has got the parent at `parent` in step `step`.
pub(super) fn note(step: u64, runtime: u64, parent: usize) {
    keep((step, runtime, parent, false));
}

/// X4 was asked in step `step` for the ship with this runtime ID, which has the parent at `parent`.
pub(super) fn watch(step: u64, runtime: u64, parent: usize) {
    keep((step, runtime, parent, true));
}

/// `change` has its turn.
fn keep(change: Change) {
    let n = NOTED.get();
    if n - FIRST.get() == KEPT as u64 {
        LOST.set(LOST.get() + 1);
        return;
    }
    WAITING.set_at(n as usize % KEPT, change);
    NOTED.set(n + 1);
}

/// The next change that is `AFTER` steps old at step `now`.
fn next(now: u64) -> Option<Change> {
    let first = FIRST.get();
    if first == NOTED.get() {
        return None;
    }
    let change = WAITING.at(first as usize % KEPT);
    (now >= change.0 + AFTER).then(|| {
        FIRST.set(first + 1);
        change
    })
}

/// The parents in the ship's two banks.
fn banks(ship: Address) -> [usize; 2] {
    [0, 1].map(|bank| {
        ship.offset(component::VIEW_CACHE + bank * component::VIEW_CACHE_STRIDE).load_plain::<usize>()
    })
}

/// One ship was looked at: `behind` when a bank holds another parent.
fn count(now: u64, ship: u64, behind: bool) {
    let [looked, _, hash] = with([LOOKED.get(), 0, HASH.get()], now, ship, behind);
    LOOKED.set(looked);
    HASH.set(hash);
}

/// `counts` (looked at, behind, every look in one number) with one ship more.
fn with(counts: [u64; 3], now: u64, ship: u64, behind: bool) -> [u64; 3] {
    let [looked, all, hash] = counts;
    let hash = lockstep::mix(hash ^ lockstep::seed(now, ship, u64::from(behind), 0, 0, 0));
    [looked + 1, all + u64::from(behind), hash]
}

/// Step `now` begins: the ships whose turn it is. One that has another parent by now has a later change of its own.
pub(super) fn step_begin(now: u64) {
    while let Some((_, runtime, parent, is_asked)) = next(now) {
        let Some(ship) = registry::find(runtime).map(Address::of) else { continue };
        if parent == 0 || ship.offset(component::PARENT.offset).load_plain::<usize>() != parent {
            continue;
        }
        let (held, key) = (banks(ship), key_of(ship.value()));
        let behind = held != [parent; 2];
        let n = BEHIND.get() + LEFT.get();
        if is_asked {
            ASKED.set(ASKED.get() + 1);
            LEFT.set(LEFT.get() + u64::from(behind));
        } else {
            count(now, key, behind);
            BEHIND.set(BEHIND.get() + u64::from(behind));
        }
        let is_all = !is_asked && !sector_owner::has_owner(ship);
        let all = ALL.get();
        if is_all {
            ALL.set(with(all, now, key, behind));
        }
        if behind {
            // X4 counts a bank's parent, so it is alive and has a key
            let [first, second] = held.map(key_of);
            let own = [now, key, key_of(parent), first, second];
            LAST.set_at(n as usize % NAMED, own);
            if is_all {
                ALL_LAST.set_at(all[1] as usize % NAMED, own);
            }
            if !is_asked && sector_owner::copies_anew(ship, Address::new(parent)) {
                watch(now, runtime, parent);
            }
        }
    }
}

/// Nothing is known (a session begins).
pub(super) fn forget() {
    [&FIRST, &NOTED, &LOST, &LOOKED, &BEHIND, &ASKED, &LEFT, &HASH]
        .into_iter()
        .for_each(|count| count.set(0));
    LAST.set([[0; 5]; NAMED]);
    ALL.set([0; 3]);
    ALL_LAST.set([[0; 5]; NAMED]);
}

/// The status row's fields; `vc_last`: the last ships behind, `step:ship:parent:bank 0:bank 1`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("vc_noted", NOTED.get())
        .u64("vc_looked", LOOKED.get())
        .u64("vc_behind", BEHIND.get())
        .u64("vc_lost", LOST.get())
        .u64("vc_asked", ASKED.get())
        .u64("vc_left", LEFT.get())
        .hex64("vc_hash", HASH.get())
        .key("vc_last");
    super::answer::list(row, &LAST.get());
    let [looked, behind, hash] = ALL.get();
    row.u64("vc_all_looked", looked)
        .u64("vc_all_behind", behind)
        .hex64("vc_all_hash", hash)
        .key("vc_all_last");
    super::answer::list(row, &ALL_LAST.get());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A change is looked at once, in its order, when it is old enough; a full list says so.
    #[test]
    fn a_change_has_its_turn() {
        forget();
        assert!(next(100).is_none());
        note(10, 0xa, 0x100);
        note(11, 0xb, 0x200);
        assert!(next(10 + AFTER - 1).is_none());
        assert_eq!(next(10 + AFTER), Some((10, 0xa, 0x100, false)));
        assert!(next(10 + AFTER).is_none());
        assert_eq!(next(500), Some((11, 0xb, 0x200, false)));
        assert!(next(500).is_none());
        watch(501, 0xc, 0x400);
        assert_eq!(next(501 + AFTER), Some((501, 0xc, 0x400, true)));
        for ship in 0..=KEPT as u64 {
            note(600, ship, 0x300);
        }
        assert_eq!((LOST.get(), NOTED.get() - FIRST.get()), (1, KEPT as u64));
        assert_eq!(next(700), Some((600, 0, 0x300, false)));
        forget();
        assert!(next(u64::MAX - AFTER).is_none() && LOST.get() == 0);
    }

    /// The number tells a ship behind from one that is not.
    #[test]
    fn the_number_tells_them_apart() {
        forget();
        count(20, 7, false);
        let good = HASH.get();
        forget();
        count(20, 7, true);
        assert_ne!(good, HASH.get());
        forget();
        let [one, other] = [false, true].map(|behind| with([4, 2, 9], 20, 7, behind));
        assert_eq!([one[0], one[1], other[0], other[1]], [5, 2, 5, 3]);
        assert_ne!(one[2], other[2]);
    }
}
