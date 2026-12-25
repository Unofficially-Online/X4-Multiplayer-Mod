//! Whether the view cache followed (frame thread): some steps after a ship got another parent, both banks must hold it.
//!
//! X4 reads a ship's zone and sector from the view cache in many places of a step, and publishes a ship far from every
//! player only when its parent changes. So one publishing that is missed on one client stays wrong for long. The counts
//! are the same on every client as long as the caches are; the ships whose cache stayed behind are named.
use x4::data::component;
use x4::{Address, Cell, Row, lockstep, registry};

use super::answer::key_of;

/// The steps X4 has to publish a new parent in both banks.
const AFTER: u64 = 8;
/// The most ships waited for (`AFTER` steps of arrivals).
const KEPT: usize = 4096;
/// The most ships named in one row.
const NAMED: usize = 4;

/// A change: its step, the ship's runtime ID, the new parent's address.
type Change = (u64, u64, usize);
/// A ship whose cache stayed behind: the step, the ship, its parent, the two banks' (keys the same everywhere).
type Behind = [u64; 5];

/// The changes waited for, the oldest at `FIRST`.
static WAITING: Cell<[Change; KEPT]> = Cell::new([(0, 0, 0); KEPT]);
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
/// Every look in one number.
static HASH: Cell<u64> = Cell::new(0);
/// The last of those behind, the newest at `(BEHIND - 1) % NAMED`.
static LAST: Cell<[Behind; NAMED]> = Cell::new([[0; 5]; NAMED]);

/// The ship with this runtime ID has got the parent at `parent` in step `step`.
pub(super) fn note(step: u64, runtime: u64, parent: usize) {
    let n = NOTED.get();
    if n - FIRST.get() == KEPT as u64 {
        LOST.set(LOST.get() + 1);
        return;
    }
    WAITING.set_at(n as usize % KEPT, (step, runtime, parent));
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
    LOOKED.set(LOOKED.get() + 1);
    HASH.set(lockstep::mix(HASH.get() ^ lockstep::seed(now, ship, u64::from(behind), 0, 0, 0)));
}

/// Step `now` begins: the ships whose turn it is. One that has another parent by now has a later change of its own.
pub(super) fn step_begin(now: u64) {
    while let Some((_, runtime, parent)) = next(now) {
        let Some(ship) = registry::find(runtime).map(Address::of) else { continue };
        if parent == 0 || ship.offset(component::PARENT.offset).load_plain::<usize>() != parent {
            continue;
        }
        let (held, key) = (banks(ship), key_of(ship.value()));
        let behind = held != [parent; 2];
        count(now, key, behind);
        if behind {
            let n = BEHIND.get();
            // X4 counts a bank's parent, so it is alive and has a key
            let [first, second] = held.map(key_of);
            LAST.set_at(n as usize % NAMED, [now, key, key_of(parent), first, second]);
            BEHIND.set(n + 1);
        }
    }
}

/// Nothing is known (a session begins).
pub(super) fn forget() {
    [&FIRST, &NOTED, &LOST, &LOOKED, &BEHIND, &HASH].into_iter().for_each(|count| count.set(0));
    LAST.set([[0; 5]; NAMED]);
}

/// The status row's fields; `vc_last`: the last ships behind, `step:ship:parent:bank 0:bank 1`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("vc_noted", NOTED.get())
        .u64("vc_looked", LOOKED.get())
        .u64("vc_behind", BEHIND.get())
        .u64("vc_lost", LOST.get())
        .hex64("vc_hash", HASH.get())
        .key("vc_last");
    super::answer::list(row, &LAST.get());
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
        assert_eq!(next(10 + AFTER), Some((10, 0xa, 0x100)));
        assert!(next(10 + AFTER).is_none());
        assert_eq!(next(500), Some((11, 0xb, 0x200)));
        assert!(next(500).is_none());
        for ship in 0..=KEPT as u64 {
            note(600, ship, 0x300);
        }
        assert_eq!((LOST.get(), NOTED.get() - FIRST.get()), (1, KEPT as u64));
        assert_eq!(next(700), Some((600, 0, 0x300)));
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
    }
}
