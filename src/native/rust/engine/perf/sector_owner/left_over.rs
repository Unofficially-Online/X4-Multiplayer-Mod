//! WHAT OF A SHIP IS OTHERWISE WHEN IT WAS PUT AND IS READ AGAIN, for the log of a test (check=true). Nothing is done about it.
//! A look tells of a ship one number and two bits of each of its parts (`equal`). Two parts that are not the same have the same two
//! bits one time in four, and the halts of a player's ship go into the bits of its engines. MEASURED (aimed526-0595w7, sector
//! 98fcb, both logs, row 81): player 1's own ship was otherwise in all eight rounds, in the first by its shield groups and its
//! engines, in the second by the groups, and in six more by no part the bits show; the sector opened loud. The sums of the whole
//! sector 45 steps later had the shield groups and the halts otherwise, and no row says which group, or what it has.
//!
//! So each ship that is read in a look within `AFTER` steps behind a put of it has a line `r` and its key: each part that is not
//! 0, by its place in `own_snap_ships_sum`, and the last 16 bits of it, and as 20 the halts of a player's ship, if it has any
//! (`fought::with_halts`); and for the first eight of its shield groups that are not full a line `'`: the key, `s`, which of them
//! it is, its name, then eight numbers: the container that has it, the ship or the station it is of, what it has and since when
//! (two doubles of X4's), what it may have, how many generators it has, and twice 0.
//! Two PCs have the same lines, or the first that is not says what the put did not bring over, or what changed behind it.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::{Cell, gate};

use super::asks::{self, NAMED};

/// C's part (session/own_snap/sums.h): each part of the ships read last, and how many parts there are,
pub(super) type PartsFn = extern "C" fn(*mut u64) -> u32;
/// and the shield group `which` of them; 0: there is none.
pub(super) type ShieldsFn = extern "C" fn(u32, *mut u64) -> u32;

/// The number of a ship without a halt, and the place of that number in the line, behind all parts.
pub(super) const NO_HALT: u32 = 1;
const HALTS: u64 = PARTS_MAX as u64;
/// The letters of the lines.
const PARTS: u8 = b'r';
const SHIELD: u8 = b'\'';
/// So many parts C may have.
const PARTS_MAX: usize = 32;
/// What C says of a group: see the head, the name behind the first two.
const WORDS: usize = 7;
/// Where that name is.
const NAME: usize = 2;
/// So many steps behind a put a ship has such lines.
const AFTER: u64 = 200;
/// So many ships that were put are known.
const KNOWN: usize = 256;

/// The ships that were put, and in which step;
static SHIPS: [Cell<(u64, u64)>; KNOWN] = [const { Cell::new((0, 0)) }; KNOWN];
/// how many there have been.
static MANY: AtomicUsize = AtomicUsize::new(0);

/// Another session begins.
pub(super) fn forget() {
    SHIPS.iter().for_each(|own| own.set((0, 0)));
    MANY.store(0, Relaxed);
}

/// Every PC: the ship with this key was put in this step, or its record came and could not be put here.
pub(super) fn put(key: u64) {
    if asks::wanted() {
        SHIPS[MANY.fetch_add(1, Relaxed) % KNOWN].set((key, gate::tick()));
    }
}

/// It was put not long before step `tick`, and a test's log is written.
pub(super) fn was_put(key: u64, tick: u64) -> bool {
    asks::wanted() && is_late(&SHIPS, key, tick)
}

/// `key` is among `ships` with a step no more than `AFTER` before `tick`.
pub(super) fn is_late(ships: &[Cell<(u64, u64)>], key: u64, tick: u64) -> bool {
    ships
        .iter()
        .map(Cell::get)
        .any(|(own, step)| own == key && key != 0 && tick.saturating_sub(step) <= AFTER)
}

/// The ship with this key has just been read, and its halts are this number: its lines.
pub(super) fn read(key: u64, halts: u32, parts: PartsFn, shields: ShieldsFn) {
    let mut all = [0; PARTS_MAX];
    let many = (parts(all.as_mut_ptr()) as usize).min(PARTS_MAX);
    asks::of_things(PARTS, key, |write| {
        (0..).zip(&all[..many]).filter(|(_, own)| **own != 0).for_each(|(place, &own)| write(place, own));
        if halts != NO_HALT {
            write(HALTS, halts.into());
        }
    });
    for which in 0.. {
        let mut words = [0; WORDS];
        if shields(which, words.as_mut_ptr()) == 0 {
            break;
        }
        let (name, words) = line_of(&words);
        asks::of_words(SHIELD, key, which, name, words, NAMED);
    }
}

/// The name of a group, and the eight numbers of its line.
pub(super) fn line_of(words: &[u64; WORDS]) -> (u64, [u64; NAMED]) {
    let mut line = [0; NAMED];
    let others = (0..).zip(words).filter(|&(place, _)| place != NAME).map(|(_, &own)| own);
    line.iter_mut().zip(others).for_each(|(to, own)| *to = own);
    (words[NAME], line)
}
