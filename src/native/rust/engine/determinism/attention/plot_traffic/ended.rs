//! A traffic object that has an end is left to fly home when a build storage gets a place (frame thread, in a step).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::mass_traffic_object::proposed::RESTART;
use x4::{Address, Cell, Row, gate, image, lockstep};

use super::{ENDED, TELL, in_step, mode};
use crate::determinism::attention::traffic_rows;

/// X4's `TELL`: the zone's traffic, the component's number, its place in the zone, where its last place goes (0:
/// nowhere), whether a small move is none. It answers whether it was a move.
pub(super) type Tell = extern "C" fn(Address, u64, Address, Address, u8) -> u8;

/// [traffic object]: the game time from which it starts nothing more and goes with its last craft (a double).
const END: usize = 0xe0;
/// At or below this an object has no end (X4's own comparison, 0x831440).
const ENDLESS: f64 = -0.9999;
/// Objects of one zone that are looked at.
const MOST: usize = 128;

/// What happened (the status row): `COUNT_NAMES`.
static COUNTS: [AtomicU64; COUNT_NAMES.len()] = [const { AtomicU64::new(0) }; COUNT_NAMES.len()];
/// Their names: X4's words about a place; the objects with an end that were not laid anew for them; the most of these at
/// one word; the step of the last such word; words outside a step or on another thread.
const COUNT_NAMES: [&str; 5] = ["pt_told", "pt_spared", "pt_most", "pt_step", "pt_other"];
/// X4's words.
const TOLD: usize = 0;
/// Objects that were not laid anew.
const SPARED: usize = 1;
/// The most of them at one word.
const HIGHEST: usize = 2;
/// The last step with such a word.
const STEP: usize = 3;
/// Words X4 got without a look.
const OTHER: usize = 4;
/// Every word and what it spared, in one number: the same on every client.
static HASH: Cell<u64> = Cell::new(0);

/// The object has an end.
fn has_end(object: Address) -> bool {
    object.offset(END).read::<f64>().is_some_and(|end| end > ENDLESS)
}

/// X4's next pass switches the object off and on.
fn marked(object: Address) -> bool {
    object.offset(RESTART).read::<u8>().is_some_and(|mark| mark != 0)
}

/// Objects that have an end and no mark yet.
struct Leaving {
    /// They, in the zone's order.
    objects: [Address; MOST],
    /// How many.
    count: usize,
}

impl Leaving {
    /// None.
    const fn new() -> Self {
        Self { objects: [Address::NULL; MOST], count: 0 }
    }

    /// `object` is one of them, if it is.
    fn see(&mut self, object: Address) {
        if has_end(object)
            && !marked(object)
            && let Some(room) = self.objects.get_mut(self.count)
        {
            *room = object;
            self.count += 1;
        }
    }

    /// How many have a mark now; with `spare` it is taken from them.
    fn spare(&self, spare: bool) -> u64 {
        let mut found = 0;
        for &object in self.objects[..self.count].iter().filter(|&&object| marked(object)) {
            found += 1;
            if spare {
                object.offset(RESTART).store_plain(0u8);
            }
        }
        found
    }
}

/// In the place of X4's three calls: X4's word, then the marks it set on objects with an end are gone again. The pass
/// does not run beside us (the gate waited for the last one before this step's orders).
pub(super) extern "C" fn tell(network: Address, component: u64, at: Address, last: Address, small: u8) -> u8 {
    let Some(own) = image::address(TELL).as_c_fn::<Tell>() else { return 0 };
    if !in_step() {
        COUNTS[OTHER].fetch_add(1, Relaxed);
        return own(network, component, at, last, small);
    }
    let mut leaving = Leaving::new();
    traffic_rows::each_object(network, |object| leaving.see(object));
    let answer = own(network, component, at, last, small);
    let spared = leaving.spare(mode() >= ENDED);
    let now = gate::tick();
    COUNTS[TOLD].fetch_add(1, Relaxed);
    if spared != 0 {
        COUNTS[SPARED].fetch_add(spared, Relaxed);
        COUNTS[HIGHEST].fetch_max(spared, Relaxed);
        COUNTS[STEP].store(now, Relaxed);
    }
    HASH.set(lockstep::mix(HASH.get() ^ lockstep::mix(now) ^ spared));
    answer
}

/// Nothing happened yet (a session begins).
pub(super) fn forget() {
    HASH.set(0);
    COUNTS.iter().for_each(|count| count.store(0, Relaxed));
}

/// The status row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in COUNT_NAMES.into_iter().zip(&COUNTS) {
        row.u64(name, count.load(Relaxed));
    }
    row.hex64("pt_hash", HASH.get());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A traffic object of X4 as far as we read it: with this end, and marked or not.
    fn object(end: f64, mark: bool) -> [u64; RESTART / 8 + 1] {
        let mut object = [0; RESTART / 8 + 1];
        object[END / 8] = end.to_bits();
        object[RESTART / 8] = u64::from(mark) << (RESTART % 8 * 8);
        object
    }

    /// Its address.
    fn at(object: &mut [u64; RESTART / 8 + 1]) -> Address {
        Address::new(object.as_mut_ptr() as usize)
    }

    /// X4 writes -1 for no end; an end may still lie ahead.
    #[test]
    fn who_has_an_end() {
        let ends = [-1.0, ENDLESS, 0.0, 248.9];
        assert_eq!(ends.map(|end| has_end(at(&mut object(end, false)))), [false, false, true, true]);
        assert!(!has_end(Address::NULL));
    }

    /// X4's word marks all; only those with an end that had no mark before lose it again, and nobody while we count.
    #[test]
    fn only_new_marks_on_objects_with_an_end_go() {
        let mut zone = [object(-1.0, false), object(90.0, false), object(95.0, true), object(99.0, false)];
        let zone = zone.each_mut().map(at);
        let mut leaving = Leaving::new();
        zone.into_iter().for_each(|object| leaving.see(object));
        assert_eq!(leaving.spare(true), 0);
        zone.into_iter().for_each(|object| object.offset(RESTART).store_plain(1u8));
        assert_eq!(leaving.spare(false), 2);
        assert_eq!(zone.map(marked), [true; 4]);
        assert_eq!(leaving.spare(true), 2);
        assert_eq!(zone.map(marked), [true, false, true, false]);
    }

    /// More objects than there is room for: the others stay X4's.
    #[test]
    fn a_full_zone() {
        let mut one = object(5.0, false);
        let one = at(&mut one);
        let mut leaving = Leaving::new();
        (0..=MOST).for_each(|_| leaving.see(one));
        assert_eq!(leaving.count, MOST);
    }
}
