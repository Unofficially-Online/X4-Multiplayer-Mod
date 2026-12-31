//! Whom the radars of a sector see, by name, for the log of a test (check=true). `pending` makes one number of them all: when
//! two PCs are not alike there, it says how many sights are otherwise and not whose. MEASURED (loop3-0550f, 1,904): 29 sights
//! fewer on the PC that had owned the sector, with all its 4,466 things alike, and no log had a name (row 76).
//! So each thing that is seen gets a number made of who sees it, and each radar one made of whom it sees. What is otherwise
//! stands there with its key, on both sides.
use x4::c::slice_mut;
use x4::{Cell, lockstep};

use super::asks;
use super::knew::{SLOTS, THINGS, Things};

/// Things by their keys, each with a number made of others.
pub(super) struct Tally<const T: usize, const S: usize> {
    /// Which row is a thing's,
    places: Things<T, S>,
    /// and the rows: its key, and that number.
    rows: [Cell<(u64, u64)>; T],
}

impl<const T: usize, const S: usize> Tally<T, S> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { places: Things::new(), rows: [const { Cell::new((0, 0)) }; T] }
    }

    /// None any longer.
    pub(super) fn clear(&self) {
        self.places.clear();
    }

    /// One more, `other`, goes into the number of the thing with this key. Without a place it is left out.
    pub(super) fn add(&self, key: u64, other: u64) {
        let is_new = self.places.number(key).is_none();
        self.places.add(key, || Some(key));
        let Some(row) = self.places.number(key).and_then(|at| self.rows.get(at)) else { return };
        let (_, before) = if is_new { (key, 0) } else { row.get() };
        row.set((key, before.wrapping_add(lockstep::mix(other))));
    }

    /// Each with its number, by key, the same on every PC. Behind this only `clear` makes sense: the rows have moved.
    pub(super) fn each(&self, mut found: impl FnMut(u64, u64)) {
        let used = self.places.keys().len();
        let all = slice_mut(self.rows[..used].as_ptr().cast::<(u64, u64)>().cast_mut(), used);
        all.sort_unstable();
        all.iter().for_each(|&(key, number)| found(key, number));
    }
}

/// What the radars of the sector that is read now see,
static SEEN: Tally<THINGS, SLOTS> = Tally::new();
/// and those radars.
static RADARS: Tally<THINGS, SLOTS> = Tally::new();

/// Another sector is read.
pub(super) fn begins() {
    SEEN.clear();
    RADARS.clear();
}

/// The radar of the thing `looker` sees `other`; None: only this PC has it, and all of those are one, 0.
pub(super) fn add(looker: Option<u64>, other: Option<u64>) {
    let [looker, other] = [looker, other].map(|key| key.unwrap_or(0));
    SEEN.add(other, looker);
    RADARS.add(looker, other);
}

/// That was all of the sector with this key: lines `S` of who is seen and `L` of who looks.
pub(super) fn ends(sector: u64) {
    SEEN.each(|key, number| asks::in_parts(b'S', sector, key, number));
    RADARS.each(|key, number| asks::in_parts(b'L', sector, key, number));
}
