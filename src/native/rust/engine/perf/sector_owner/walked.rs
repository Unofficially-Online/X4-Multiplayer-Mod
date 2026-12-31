//! Which ships everybody's walk moves, for the log of a test (`asks`). The walk goes over the ships that lie in no owned sector,
//! the same ones in the same step on every PC. MEASURED (hl96-loop, hl99-loop, hl01-loop): it moved some ships one step longer
//! on one PC, two to three in a minute, and nothing in the log said which. A hundred steps later X4 looked at a ship one step
//! apart, a script followed, and out of step they were. So each ship that comes to the walk (`+`) or leaves it (`-`) has its
//! step in the log, and beside it each change of a ship's or a place's level outside the owned sectors (`^`, `attention`).
use x4::Cell;

use super::asks;

/// Ships that are compared, at most: as many as one walk lists.
const SHIPS: usize = 4096;

/// A list of keys, sorted.
struct Keys {
    /// They.
    all: [Cell<u64>; SHIPS],
    /// How many; `NONE`: nobody has listed any.
    count: Cell<usize>,
}

/// See `Keys::count`.
const NONE: usize = usize::MAX;

/// Those of the last step, and those of this one, in turn.
static KEYS: [Keys; 2] = [const { Keys { all: [const { Cell::new(0) }; SHIPS], count: Cell::new(NONE) } }; 2];

/// Another session begins.
pub(super) fn forget() {
    KEYS.iter().for_each(|own| own.count.set(NONE));
}

/// The keys that are in only one of two sorted lists, each with whether it is the `new` one.
pub(super) fn changes(old: &[Cell<u64>], new: &[Cell<u64>], mut tell: impl FnMut(u64, bool)) {
    let (mut old, mut new) = (old.iter().map(Cell::get).peekable(), new.iter().map(Cell::get).peekable());
    loop {
        match (old.peek().copied(), new.peek().copied()) {
            (None, None) => return,
            (Some(left), came) if came.is_none_or(|came| left < came) => {
                tell(left, false);
                old.next();
            }
            (left, Some(came)) if left != Some(came) => {
                tell(came, true);
                new.next();
            }
            _ => {
                old.next();
                new.next();
            }
        }
    }
}

/// Every PC, each step: everybody's walk moves the `ships`, by their keys.
pub(crate) fn by_all(ships: impl Iterator<Item = u64>) {
    if !asks::wanted() {
        return;
    }
    let [last, now] = &KEYS;
    let mut count = 0;
    for (place, key) in now.all.iter().zip(ships) {
        place.set(key);
        count += 1;
    }
    let keys = x4::c::slice_mut(now.all.as_ptr().cast::<u64>().cast_mut(), count);
    keys.sort_unstable();
    if last.count.get() != NONE {
        changes(&last.all[..last.count.get()], &now.all[..count], |key, has_come| {
            asks::listed(if has_come { b'+' } else { b'-' }, key, 0);
        });
    }
    last.all[..count].iter().zip(&now.all).for_each(|(last, now)| last.set(now.get()));
    last.count.set(count);
}
