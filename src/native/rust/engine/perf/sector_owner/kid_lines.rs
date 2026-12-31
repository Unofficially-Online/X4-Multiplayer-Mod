//! WHICH OBJECT HAS ITS PARTS IN ANOTHER ORDER ON ONE PC, for the log of a test (check=true). Nothing is done about it.
//! `sown_ki_parts` is one number for all lists of parts that stay, of all that is in a sector that opens (`kids`), so it says that
//! one is in another order and not whose. MEASURED (row 311, order311-0587-loop3, three PCs): 364 opened in 2,764 with 5,507 things
//! on each, every ship alike, and the number of the order was unlike on PC 2 alone; the word files were of other sectors.
//! So each object with two or more such children has a line when its sector opens: `o` and its key, and those children in the order
//! they stand, each with the list it is in; `IN_LINE` of them in a line, whose number stands above the key (`LINES`).
//! `sown_ko_lines`: how many, each PC's own; `sown_ko_full`: objects there was no room for in the step, goal 0.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::asks;
use super::events::count;

/// The letter of the lines,
const LETTER: u8 = b'o';
/// so many children have one (`asks::LONG`),
pub(super) const IN_LINE: usize = asks::LONG;
/// and where its number stands in the key.
pub(super) const LINES: u32 = 48;
/// Lines of one step at most: other lines wait for the log, too (`asks::WAITING`),
const MOST: u64 = asks::WAITING as u64 / 2;
/// and children in them (`asks::MORE`).
pub(super) const NAMED: u64 = asks::MORE as u64 * 7 / 8;

/// See the head.
static WRITTEN: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);
/// The lines and children of the step so far.
static USED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Another session begins.
pub(super) fn forget() {
    [&WRITTEN, &FULL, &USED[0], &USED[1]].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Each PC's own.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_ko_lines", WRITTEN.load(Relaxed)).u64("sown_ko_full", FULL.load(Relaxed));
}

/// Every PC: a sector is about to be told of.
pub(super) fn begins() {
    USED.iter().for_each(|own| own.store(0, Relaxed));
}

/// The lines and children there are behind an object with so many `children` more; None: there is no room for it.
pub(super) fn behind(used: [u64; 2], children: usize) -> Option<[u64; 2]> {
    let next = [used[0] + children.div_ceil(IN_LINE) as u64, used[1] + children as u64];
    (next[0] <= MOST && next[1] <= NAMED).then_some(next)
}

/// The object with this `key` has the `children` that stay, each with the number of its list, in this order.
pub(super) fn tell(key: u64, children: impl Iterator<Item = (u64, u64)> + Clone) {
    let many = children.clone().count();
    if many < 2 || !asks::wanted() {
        return;
    }
    let Some(next) = behind([USED[0].load(Relaxed), USED[1].load(Relaxed)], many) else {
        return count(&FULL);
    };
    USED.iter().zip(next).for_each(|(own, next)| own.store(next, Relaxed));
    let mut all = children.peekable();
    let mut line = 0;
    while all.peek().is_some() {
        asks::of_things(LETTER, key ^ line << LINES, |write| {
            all.by_ref().take(IN_LINE).for_each(|(child, list)| write(child, list));
        });
        count(&WRITTEN);
        line += 1;
    }
}
