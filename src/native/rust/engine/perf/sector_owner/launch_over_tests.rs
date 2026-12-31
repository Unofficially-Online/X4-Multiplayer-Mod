//! What a launch leaves on a ship is over, and nothing else is: with a list of our own.
extern crate std;

use std::boxed::Box;

use x4::Address;
use x4::data::envelope_profile::proposed as profile;
use x4::data::influence_list::NEXT_SWEEP;

use super::launch_over::{LASTS, over, swept};
use super::spaces::{ABOVE, BEFORE, BEHIND, COUNT, FIRST, NUMBER, WHOSE};

/// What X4 calls how long a launch lasts here, and what it calls something else.
const LAUNCH: usize = 0x1000;
/// See `LAUNCH`.
const OTHER: usize = 0x2000;
/// How many influences a list here has.
const MANY: usize = 5;

/// A ship's list with its influences, each with how long it lasts, as X4 keeps them.
#[repr(C)]
struct List {
    head: [u64; 10],
    nodes: [[u64; 6]; MANY],
    influences: [[u64; 2]; MANY],
    lasts: [[u64; 12]; MANY],
}

impl List {
    /// These influences, one behind the other: the kind, and what X4 calls how long it lasts.
    fn new(all: [(u64, usize); MANY]) -> Box<Self> {
        let words = [[u64::MAX; 12]; MANY];
        let mut own =
            Box::new(Self { head: [0; 10], nodes: [[0; 6]; MANY], influences: [[0; 2]; MANY], lasts: words });
        let at = |place: &[u64]| place.as_ptr() as u64;
        let head = at(&own.head);
        for (i, (kind, is)) in all.into_iter().enumerate() {
            own.lasts[i][0] = is as u64;
            own.influences[i][LASTS / 8] = at(&own.lasts[i]);
            let influence = at(&own.influences[i]);
            let node = &mut own.nodes[i];
            node[WHOSE / 8] = 0xdead_0000_0000 | kind; // only the lower half is the kind
            node[NUMBER / 8] = influence;
        }
        for i in 0..MANY {
            own.nodes[i][ABOVE / 8] = if i == 0 { head } else { at(&own.nodes[i - 1]) };
            own.nodes[i][BEHIND / 8] = if i + 1 == MANY { 0 } else { at(&own.nodes[i + 1]) };
        }
        // Each hangs to the right of the one before it, so the last one's way up ends at the list.
        let root = at(&own.nodes[0]);
        [own.head[BEFORE / 8], own.head[FIRST / 8]] = [root; 2];
        own.head[COUNT / 8] = MANY as u64;
        own
    }

    fn at(&self) -> Address {
        Address::new(self.head.as_ptr() as usize)
    }

    /// Every time of the one at `i` is 0, and nothing holds it.
    fn is_over(&self, i: usize) -> bool {
        let times = [profile::START, profile::WAITS, profile::RISES, profile::STAYS, profile::FALLS];
        times.iter().all(|&at| self.lasts[i][at / 8] == 0) && self.lasts[i][profile::IS_HELD / 8] & 0xff == 0
    }
}

/// THE FAULT: launched here a moment ago, and long ago on its owner's PC. The three of the launch are over; less thrust of
/// another cause and what keeps the ship from travelling last as long as before.
#[test]
fn a_launch_is_over_and_nothing_else() {
    let all = [(0xc, LAUNCH), (0xd, LAUNCH), (0xd, OTHER), (0xe, LAUNCH), (0x13, LAUNCH)];
    let own = List::new(all);
    assert_eq!(over(own.at(), Address::new(LAUNCH)), 3);
    assert_eq!([0, 1, 2, 3, 4].map(|i| own.is_over(i)), [true, true, false, true, false]);
    for i in [2, 4] {
        assert!(own.lasts[i][1..].iter().all(|&word| word == u64::MAX));
    }
    // Between the times nothing is touched: the values it goes from and to.
    assert_eq!([own.lasts[0][1], own.lasts[0][2], own.lasts[0][4]], [u64::MAX; 3]);
}

/// A ship without one is left alone.
#[test]
fn nothing_of_a_launch_is_nothing_to_end() {
    let own = List::new([(0xc, OTHER), (0xd, OTHER), (0xe, OTHER), (0x12, OTHER), (0x13, OTHER)]);
    assert_eq!(over(own.at(), Address::new(LAUNCH)), 0);
    let mut empty = List::new([(0xc, LAUNCH); MANY]);
    empty.head[FIRST / 8] = empty.at().value() as u64;
    empty.head[COUNT / 8] = 0;
    assert_eq!(over(empty.at(), Address::new(LAUNCH)), 0);
}

/// X4 looks at once, and the next time when it would have, whatever it has set.
#[test]
fn the_next_look_is_when_it_was() {
    let own = List::new([(0xc, LAUNCH); MANY]);
    let next = own.at().offset(NEXT_SWEEP);
    next.store_plain::<f64>(612.5);
    let mut seen = None;
    swept(own.at(), |list| {
        seen = Some(list.offset(NEXT_SWEEP).load_plain::<f64>());
        list.offset(NEXT_SWEEP).store_plain::<f64>(999.0);
    });
    assert_eq!((seen, next.load_plain::<f64>()), (Some(0.0), 612.5));
}
