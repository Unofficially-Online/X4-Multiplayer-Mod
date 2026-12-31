//! Taking a place out of the map of gates, X4's way and the direct one.
//!
//! For a search X4 puts the start and the end into its map, each with connections at the end of the row, and takes
//! them out again afterwards. The row closes up; then X4 walks the whole index and drops the entries of every
//! connection number the row no longer has. Those entries can be found directly: they stand under the two ends the
//! connection of that number had when it was made. These are noted at a search's first taking out, while the row is
//! still as it was made.
//!
//! The direct way (`direct`) lets X4 close the row up, takes the place's own entry and those of its connections out by
//! X4's own function, in the order X4 meets them, and so leaves the map byte for byte as X4 does. Is one entry not
//! where it should be, X4's whole function does the work: it finds the row closed up already and does the rest.
//! With the switch at 1 X4 does the work and the direct way's entries are held against what it took (`compared`).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, os};

use super::index::{self, Tree};
use super::sites::TakingOut;
use super::{add, all};

/// So many of the last connections are noted: a search makes a few dozen.
const LAST: usize = 256;

/// The map whose last connections are noted; 0: none.
static MAP: Cell<usize> = Cell::new(0);
/// How many connections it had after the last taking out.
static LEFT: Cell<usize> = Cell::new(0);
/// The first noted.
static FIRST: Cell<usize> = Cell::new(0);
/// The ends, from `FIRST` on.
static ENDS: Cell<[[u64; 2]; LAST]> = Cell::new([[0; 2]; LAST]);

/// Takings out: X4's way, the direct one.
static BACK: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Their time, ns.
static SPENT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Entries in the index at each, as many as X4 walks.
static WALKED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The direct way: entries it took, or would have taken; takings out where that was not exactly what X4 took, then
/// those where X4 took it in another order (both must be 0); those left to X4.
static DIRECT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// An entry the direct way takes: the end it stands under, its connection's number, where it is.
type Entry = (u64, usize, usize);
/// Room for the entries of all noted connections.
type Entries = [Entry; 2 * LAST];

/// A search begins: what was noted is over.
pub(super) fn begin() {
    MAP.set(0);
}

/// Notes the ends of the last of `count` connections, unless they are known from this search.
fn note(map: usize, count: usize) {
    if MAP.get() == map && LEFT.get() == count {
        return;
    }
    let first = count.saturating_sub(LAST);
    (first..count).for_each(|i| ENDS.set_at(i - first, index::ends(map, i)));
    MAP.set(map);
    FIRST.set(first);
}

/// The entries of connections `left` to `count` in the tree's order; `None`: not all are where they should be.
fn find(tree: Tree, left: usize, count: usize, room: &mut Entries) -> Option<&[Entry]> {
    if left < FIRST.get() || tree.len() != 2 * count {
        return None;
    }
    let mut found = 0;
    for number in left..count {
        let [one, other] = ENDS.at(number - FIRST.get());
        if one == other {
            return None;
        }
        for end in [one, other] {
            *room.get_mut(found)? = (end, number, tree.find(end, number)?);
            found += 1;
        }
    }
    let found = room.get_mut(..found)?;
    found.sort_unstable();
    Some(found)
}

/// A taking out of column `way` that began at `began`.
fn count_one(way: usize, walked: usize, began: u64) {
    add(&SPENT[way], os::now_ns().saturating_sub(began));
    add(&BACK[way], 1);
    add(&WALKED[way], walked as u64);
}

/// X4 takes `place` out of `map`.
pub(super) fn counted(x4: &TakingOut, map: usize, place: u64) {
    let walked = index::of(map).len();
    let began = os::now_ns();
    (x4.whole)(map, place);
    count_one(0, walked, began);
}

/// X4 takes `place` out of `map`; the direct way is held against it.
pub(super) fn compared(x4: &TakingOut, map: usize, place: u64) {
    let (tree, count) = (index::of(map), index::links(map));
    note(map, count);
    let touched = (0..count).filter(|&i| index::ends(map, i).contains(&place)).count();
    let mut room = [(0, 0, 0); 2 * LAST];
    let found = find(tree, count - touched, count, &mut room);
    counted(x4, map, place);
    let left = index::links(map);
    LEFT.set(left);
    let Some(found) = found else {
        add(&DIRECT[3], 1);
        return;
    };
    let gone = |&(_, _, entry): &Entry| index::is_out(entry);
    let same = left == count - touched && tree.len() == 2 * left && found.iter().all(gone);
    add(&DIRECT[0], found.len() as u64);
    add(&DIRECT[1], u64::from(!same));
    // X4 puts what it takes out in front of the free ones: the last one stands first.
    let in_order = tree.free().zip(found.iter().rev()).all(|(free, &(_, _, entry))| free == entry);
    add(&DIRECT[2], u64::from(!in_order));
}

/// `place` out of `map` the direct way.
pub(super) fn direct(x4: &TakingOut, map: usize, place: u64) {
    let began = os::now_ns();
    let (tree, count) = (index::of(map), index::links(map));
    note(map, count);
    (x4.close_up)(index::row(map), core::ptr::from_ref(&place) as usize);
    let left = index::links(map);
    LEFT.set(left);
    let mut room = [(0, 0, 0); 2 * LAST];
    if let Some(found) = find(tree, left, count, &mut room) {
        let places = index::places(map);
        if let Some(entry) = places.under(place) {
            places.take_out(entry, x4.unlink);
        }
        found.iter().for_each(|&(_, _, entry)| tree.take_out(entry, x4.unlink));
        add(&DIRECT[0], found.len() as u64);
    } else {
        (x4.whole)(map, place);
        add(&DIRECT[3], 1);
    }
    count_one(1, 2 * count, began);
}

/// The row's part.
pub(super) fn fields(row: &mut Row<'_>) {
    all(row, "pty_back", &BACK, 1);
    all(row, "pty_back_us", &SPENT, 1000);
    all(row, "pty_walked", &WALKED, 1);
    for (name, number) in ["pty_found", "pty_wrong", "pty_order", "pty_left"].iter().zip(&DIRECT) {
        row.u64(name, number.load(Relaxed));
    }
}

#[cfg(test)]
mod tests;
