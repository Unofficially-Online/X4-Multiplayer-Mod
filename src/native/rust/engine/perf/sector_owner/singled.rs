//! WHAT ONE PC ALONE HAS IN A SECTOR THAT IS HANDED OVER IS NAMED BY ONE LOOK.
//! A look at a sector (`equal`) has one number for each of 64 groups of all that is in no ship. Where such a number was otherwise a
//! closer look went through the things of the group, but through 1,024 at most, the lowest groups first, and what it found was asked
//! for, told or ended by a whole turn. Then came the next round. In a sector with stations a group has some 400 things.
//! MEASURED (row 147, s4-0557b-13-walk, sector 18653): player 2's PC had made some ten rocks alone in 6,354 to 6,367, before the first
//! look. The last lone thing of the five looks that followed lies in group 2, 18, 27, 52 and 60, so each look came some groups further
//! up; the sector was held 618 steps, and opened as unlike when its rounds were over.
//! So each list has some cells more. Each thing stands in one cell of each of three tables, and a cell has two numbers: the keys of
//! all in it, one laid over the other, and a sum of numbers made of them. What both PCs have falls out when the owner takes the one
//! list from the other. A cell with one thing left says its key, and by the sign of the sum whose it is. Taken out of its other
//! cells it leaves more of these with one thing alone, until nothing is left. So up to `MOST` things are named by the first look,
//! whatever else is in the sector, and no closer look goes through things. When something is left over, there were more, and
//! the closer looks go through their groups as before.
//! Both lists are made in the same step (`equal::list`), and the owner compares only those of one look.
//! In `PERF_YOUNG`, the owner's own: `sown_na_named`, things named so: above 0 this stands. `sown_na_over`, lists of a PC with more
//! than could be named. A list has some 8 KB for it, and fewer where there are few things.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, lockstep};

use super::equal::{Made, THING, ZONE};

/// Each thing stands in one cell of each of so many tables,
const TABLES: usize = 3;
/// and so many cells has one.
const EACH: usize = 128;
/// All of them.
const CELLS: usize = TABLES * EACH;
/// What the cells go by in a list. No key is this: one of a save is smaller, one of this session has its highest bit.
const NAMES: u64 = 1 << 39;
/// So many things one look names, at most: what three tables of this size can hold, but for a few.
pub(super) const MOST: usize = 250;
/// The random word's domain, "X4LSINGL".
const DOMAIN: u64 = 0x5834_4c53_494e_474c;

/// Things that were named,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// and lists with more than could be.
static OVER: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&NAMED, &OVER].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// A thing one PC alone has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Alone {
    /// Its key,
    pub(super) key: u64,
    /// `ZONE` or `THING`,
    pub(super) parts: u64,
    /// and that the first of the two has it.
    pub(super) is_first: bool,
}

impl Alone {
    /// No thing.
    pub(super) const NONE: Self = Self { key: 0, parts: 0, is_first: false };
}

/// The number of the thing `key` in the sum of a cell. One of each kind, so that a cell says which it is.
fn number(key: u64, parts: u64) -> u32 {
    (lockstep::mix(key ^ DOMAIN ^ parts) >> u32::BITS) as u32
}

/// The cells of the thing `key`, one of each table.
fn cells_of(key: u64) -> [usize; TABLES] {
    let word = lockstep::mix(lockstep::mix(key ^ DOMAIN)) as usize;
    core::array::from_fn(|table| table * EACH + word / EACH.pow(table as u32) % EACH)
}

/// The cells of a list, or of what two lists have otherwise.
pub(super) struct Cells {
    /// The keys in each, one laid over the other,
    keys: [u64; CELLS],
    /// and the sum of their numbers.
    sums: [u32; CELLS],
}

impl Cells {
    /// Those of an empty sector.
    pub(super) const fn new() -> Self {
        Self { keys: [0; CELLS], sums: [0; CELLS] }
    }

    /// The thing `key` is there, too.
    pub(super) fn adds(&mut self, key: u64, parts: u64) {
        self.changes(key, number(key, parts));
    }

    /// The key goes into its cells or out of them, and `by` onto their sums.
    fn changes(&mut self, key: u64, by: u32) {
        for at in cells_of(key) {
            self.keys[at] ^= key;
            self.sums[at] = self.sums[at].wrapping_add(by);
        }
    }

    /// As a list has them: those with something in them.
    pub(super) fn made(&self) -> impl Iterator<Item = Made> + '_ {
        let all = (NAMES..).zip(self.keys.iter().zip(&self.sums));
        let made = all.map(|(of, (&parts, &sum))| Made { of, sum, parts });
        made.filter(|own| own.sum != 0 || own.parts != 0)
    }

    /// The one thing that is left in the cell `at`. None: there is none, or more.
    fn one_in(&self, at: usize) -> Option<Alone> {
        let (key, sum) = (self.keys[at], self.sums[at]);
        if !cells_of(key).contains(&at) {
            return None;
        }
        [THING, ZONE].into_iter().find_map(|parts| {
            let own = number(key, parts);
            let is_first = sum == own;
            (is_first || sum == own.wrapping_neg()).then_some(Alone { key, parts, is_first })
        })
    }

    /// Nothing is left.
    fn is_empty(&self) -> bool {
        self.keys.iter().all(|&own| own == 0) && self.sums.iter().all(|&own| own == 0)
    }
}

/// This number of a list is a cell's.
pub(super) fn is_cell(of: u64) -> bool {
    (NAMES..NAMES + CELLS as u64).contains(&of)
}

/// The things that one of two PCs alone has, by the lists of both, into `room`: how many. None: there are more than can be named.
pub(super) fn named(
    first: impl Iterator<Item = Made>,
    other: impl Iterator<Item = Made>,
    room: &mut [Alone; MOST],
) -> Option<usize> {
    let mut left = Cells::new();
    for own in first.filter(|own| is_cell(own.of)) {
        let at = (own.of - NAMES) as usize;
        left.keys[at] ^= own.parts;
        left.sums[at] = left.sums[at].wrapping_add(own.sum);
    }
    for own in other.filter(|own| is_cell(own.of)) {
        let at = (own.of - NAMES) as usize;
        left.keys[at] ^= own.parts;
        left.sums[at] = left.sums[at].wrapping_sub(own.sum);
    }
    let mut count = 0;
    loop {
        let before = count;
        for at in 0..CELLS {
            let Some(own) = left.one_in(at) else { continue };
            *room.get_mut(count)? = own;
            count += 1;
            let by = number(own.key, own.parts);
            left.changes(own.key, if own.is_first { by.wrapping_neg() } else { by });
        }
        if count == before {
            return left.is_empty().then_some(count);
        }
    }
}

/// The owner has compared one list: so many things were `named` by it, or, None, groups of things are otherwise and it named none.
pub(super) fn counts(named: Option<usize>) {
    match named {
        Some(count) => NAMED.fetch_add(count as u64, Relaxed),
        None => OVER.fetch_add(1, Relaxed),
    };
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_na_named", NAMED.load(Relaxed)).u64("sown_na_over", OVER.load(Relaxed));
}
