//! X4MP_SECTOR_SPEEDS (default `2`, `stations`): a sector that keeps its objects' places published keeps their speeds
//! published too.
//!
//! X4 publishes an object's place and speed into its two view banks, one a step, and the simulation reads them there: a
//! gun takes its target's speed from the bank of the step it looks in (U::Component's published velocity, 0x3dee20 and
//! 0x3df3f0, called from 48 places). In a zone near a player everything is asked for in every step. For the rest of a player's
//! sector X4's request says parent, children, place, 0x40, and no speed: the places there are of this step, the speeds
//! of the last time an object asked for itself. It does so for two builds, one for each bank, when it gets a parent or
//! loses its flight controller. A ship that changes its speed about then leaves the new one in one bank, in both or in
//! none, by the build the request ended with, and that was not the same on every client: in a game of two, seven guns
//! aimed at such a ship for 2,300 steps with 1,677 m/s in every second step on one client and 1,844 m/s in all of them on
//! the other.
//!
//! Here a sector's lasting request for places asks for speeds as well, before X4 reads it. A speed that nobody asked for
//! is still marked in both banks, so the next build of each has it. 0: X4's own; 1: such requests are counted; 2: they
//! ask. The same value on every client.
//!
//! X4MP_SECTOR_SPEEDS_SOON=1, a test, on one client: there an object's own request ends one build sooner, in the sectors
//! above only. That client's banks then hold other speeds than the others' unless the sector asks for them.
//!
//! The row tells two PCs apart (`ss_*`): `ss_aims`, the guns' aims at something; `ss_aims_old`, those at a speed older than its
//! place, 0 with 2; `ss_sum`, made of every aim's gun, step and target's speed. While both are the same on all PCs, so was
//! every published speed a gun aimed with; the first row with another `ss_sum` is where one was not.
//! Not covered: sectors without such a request (places and speeds are old there alike), X4MP_PIPE_VIEW=2 for the test.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::sector;
use x4::lockstep::mix;
use x4::{Cell, Row, gate, image};

use super::walk::{entries, ld, st};
use super::{UNREAD, asks, read, x4_needs as n};

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_SPEEDS";
/// The test's.
const SOON: &CStr = c"X4MP_SECTOR_SPEEDS_SOON";
/// The switch: a sector asks for speeds.
const ON: u32 = 2;
/// Nested builds above a sector's (galaxy, cluster).
const SECTOR_DEPTH: i64 = 2;
/// Above that of an object in a zone.
const OBJECT_DEPTH: i64 = 4;
/// Request and view flag: the place.
const PLACE: u32 = 8;
/// Request and view flag: the speed.
const SPEED: u32 = 0x10;
/// Requests of one list looked at.
const REQUESTS: usize = 16;

/// The switch, read once.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// The test's.
static SOONER: AtomicU32 = AtomicU32::new(UNREAD);
/// The sector whose build runs keeps its places published (frame thread).
static KEEPS: Cell<bool> = Cell::new(false);
/// Requests that got the speed; with 1: that lack it, a step each.
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// Objects' requests the test ended sooner.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Aims; those whose target's speed was older than its place; the sum of what all aimed with.
static AIMS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// A request that keeps places published: for the place, and a lasting one.
fn keeps(flags: u32, interval: f64) -> bool {
    flags & PLACE != 0 && interval >= 0.0
}

/// The requests of `list`: whether one keeps places published, and how many of those lack the speed; they get it when
/// `give`.
fn look(list: usize, give: bool) -> (bool, u64) {
    let (first, count) = entries(list);
    let (mut kept, mut lacking) = (false, 0);
    for entry in (0..count.min(REQUESTS)).map(|k| first + k * n::ENTRY_SIZE) {
        let flags = ld::<u32>(entry + n::ENTRY_FLAGS);
        if !keeps(flags, ld::<f64>(entry + n::ENTRY_INTERVAL)) {
            continue;
        }
        kept = true;
        if flags & SPEED == 0 {
            lacking += 1;
            if give {
                st::<u32>(entry + n::ENTRY_FLAGS, flags | SPEED);
            }
        }
    }
    (kept, lacking)
}

/// The test: an object's own request in `list` ends with this build; false: there is none, or it does already.
fn end_sooner(list: usize) -> bool {
    let (first, count) = entries(list);
    (0..count.min(REQUESTS)).map(|k| first + k * n::ENTRY_SIZE).any(|entry| {
        let two = ld::<i32>(entry) == n::KIND_CLEARS_PENDING && ld::<f64>(entry + n::ENTRY_INTERVAL) < -0.5;
        if two {
            st::<f64>(entry + n::ENTRY_INTERVAL, -0.5);
        }
        two
    })
}

/// X4's build of `component` begins below `depth` others (frame thread), its own requests not read yet.
pub(crate) fn before(component: usize, depth: i64) {
    if depth == 0 && asks::on() {
        asks::root(component);
    }
    if (depth == OBJECT_DEPTH || depth == OBJECT_DEPTH - 1) && asks::on() {
        asks::note(component, ld::<usize>(component + n::SPEC_LIST), KEEPS.get());
    }
    if depth != SECTOR_DEPTH && (depth != OBJECT_DEPTH || !KEEPS.get()) {
        return;
    }
    let (mode, soon) = (read(&MODE, SWITCH, 2, 0), read(&SOONER, SOON, 1, 0) == 1);
    if mode == 0 && !soon {
        return;
    }
    let list = ld::<usize>(component + n::SPEC_LIST);
    if depth == OBJECT_DEPTH {
        if soon && list != 0 && end_sooner(list) {
            ENDED.fetch_add(1, Relaxed);
        }
        return;
    }
    let is_sector = list != 0 && ld::<usize>(component) == image::p(sector::global::VTABLE.rva) as usize;
    let (kept, lacking) = if is_sector { look(list, mode == ON) } else { (false, 0) };
    KEEPS.set(kept);
    if lacking != 0 {
        GIVEN.fetch_add(lacking, Relaxed);
    }
}

/// A gun aims at an object whose view in the bank it reads is at `view` (any thread); `word`: the gun and the speed there.
pub(crate) fn aimed(view: usize, word: u64) {
    AIMS[0].fetch_add(1, Relaxed);
    if ld::<u32>(view + n::VIEW_DIRTY) & (PLACE | SPEED) == SPEED {
        AIMS[1].fetch_add(1, Relaxed);
    }
    AIMS[2].fetch_add(told(word, gate::tick()), Relaxed); // helpers aim in any order: a sum is the same in each
}

/// What an aim adds to the sum in step `tick`.
fn told(word: u64, tick: u64) -> u64 {
    mix(word ^ mix(tick))
}

/// The status row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    let mode = MODE.load(Relaxed);
    if mode == UNREAD {
        return;
    }
    row.uint("ss_mode", mode).u64("ss_given", GIVEN.load(Relaxed));
    row.u64("ss_aims", AIMS[0].load(Relaxed));
    row.u64("ss_aims_old", AIMS[1].load(Relaxed));
    row.hex64("ss_sum", AIMS[2].load(Relaxed));
    row.u64("ss_test_ended", ENDED.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request list as X4 has it: four places inside, or more behind the first word.
    #[repr(C, align(16))]
    struct List([u64; 18]);
    /// A request: kind and flags, class, interval, last time.
    type Request = [u64; 4];

    /// One request.
    fn request(kind: u32, flags: u32, interval: f64) -> Request {
        [u64::from(kind) | u64::from(flags) << 32, 0x6d, interval.to_bits(), 0]
    }

    /// A list with `requests` inside.
    fn inside(requests: &[Request]) -> List {
        let mut list = List([0; 18]);
        for (k, request) in requests.iter().enumerate() {
            list.0[4 * k..4 * k + 4].copy_from_slice(request);
        }
        list.0[16] = 4;
        list.0[17] = requests.len() as u64;
        list
    }

    /// The address X4 has of it.
    fn at<T>(list: &mut T) -> usize {
        core::ptr::from_mut(list).expose_provenance()
    }

    /// The flags of a request.
    fn flags(request: &[u64]) -> u32 {
        (request[0] >> 32) as u32
    }

    /// A sector's lasting request for places gets the speed once; one that ends by itself, and one for no places, stay.
    #[test]
    fn a_lasting_request_for_places_asks_for_speeds() {
        let mut list = inside(&[
            request(7, 0x19, -1.0),
            request(2, 0x4f, 0.0),
            request(4, 0x20, 0.0),
            request(7, 9, -0.5),
        ]);
        let address = at(&mut list);
        assert_eq!(look(address, false), (true, 1));
        assert_eq!(flags(&list.0[4..]), 0x4f);
        let address = at(&mut list);
        assert_eq!(look(address, true), (true, 1));
        assert_eq!([0, 4, 8, 12].map(|k| flags(&list.0[k..])), [0x19, 0x5f, 0x20, 9]);
        let address = at(&mut list);
        assert_eq!(look(address, true), (true, 0));
    }

    /// A list that grew has its requests elsewhere; a list without a lasting request keeps nothing.
    #[test]
    fn a_grown_list_and_one_that_keeps_nothing() {
        let mut far = [
            request(3, 0x7f, 0.0),
            request(8, 9, 0.5),
            request(2, 0x4f, 0.0),
            request(1, 1, 0.0),
            request(5, 0x4f, 0.0),
        ];
        let mut list = inside(&[]);
        list.0[0] = at(&mut far) as u64;
        list.0[16] = 8;
        list.0[17] = far.len() as u64;
        assert_eq!(look(at(&mut list), true), (true, 3));
        assert_eq!(far.map(|request| flags(&request)), [0x7f, 0x19, 0x5f, 1, 0x5f]);
        let mut list = inside(&[request(7, 0x19, -1.0)]);
        assert_eq!(look(at(&mut list), true), (false, 0));
    }

    /// Two PCs whose helpers aim in another order have one sum; another speed, gun or step gives another.
    #[test]
    fn the_sum_of_the_aims() {
        let sum = |aims: &[(u64, u64)]| {
            aims.iter().fold(0u64, |sum, &(word, tick)| sum.wrapping_add(told(word, tick)))
        };
        assert_eq!(sum(&[(1677, 5), (1844, 5), (9, 6)]), sum(&[(1844, 5), (1677, 5), (9, 6)]));
        assert_ne!(sum(&[(1677, 5)]), sum(&[(1844, 5)]));
        assert_ne!(sum(&[(1677, 5)]), sum(&[(1677, 6)]));
    }

    /// The test ends an object's own request one build sooner, once, and no other request.
    #[test]
    fn the_test_ends_an_objects_own_request() {
        let mut list = inside(&[request(3, 0x7f, -1.0), request(7, 0x19, -1.0)]);
        let address = at(&mut list);
        assert!(end_sooner(address));
        assert!(!end_sooner(address));
        assert_eq!([2, 6].map(|k| f64::from_bits(list.0[k])), [-1.0, -0.5]);
    }

    /// Two clients, a ship that asks for itself for two builds on one and for one on the other, and changes its speed
    /// before the second: X4's rule for a bank (what is asked for and marked is written, and the mark goes). Without the
    /// sector's asking the banks part, with it they are alike and hold the new speed.
    #[test]
    fn banks_that_part_come_together() {
        let banks = |builds: usize, sector: u32| {
            let (mut held, mut marked) = ([1844; 2], [SPEED; 2]);
            for step in 0..4 {
                let speed = if step == 0 { 1844 } else { 1677 };
                if step == 1 {
                    marked = [SPEED; 2];
                }
                let asked = sector | if step < builds { 0x19 } else { 0 };
                let bank = step & 1;
                if asked & marked[bank] != 0 {
                    held[bank] = speed;
                    marked[bank] = 0;
                }
            }
            held
        };
        assert_ne!(banks(2, 0x4f), banks(1, 0x4f));
        assert_eq!(banks(2, 0x4f | SPEED), [1677; 2]);
        assert_eq!(banks(1, 0x4f | SPEED), [1677; 2]);
    }
}
