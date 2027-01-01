//! Tests of what hangs on a ship when its sector opens, with a list of our own.
extern crate std;

use std::boxed::Box;

use x4::Address;
use x4::data::continuous_profile::proposed as plain;
use x4::data::envelope_profile::proposed as envelope;

use super::influences::Hangs;
use super::launch_over::LASTS;
use super::spaces::{ABOVE, BEFORE, BEHIND, COUNT, FIRST, NUMBER, WHOSE};

/// What X4 calls how long an influence lasts here: an envelope, a plain one, and something else.
const ENVELOPE: usize = 0x1000;
const PLAIN: usize = 0x2000;
const OTHER: usize = 0x3000;
/// How many influences a list here has.
const MANY: usize = 4;

/// A ship's list with its influences, each with how long it lasts, as X4 keeps them.
#[repr(C)]
struct List {
    head: [u64; 10],
    nodes: [[u64; 6]; MANY],
    influences: [[u64; 3]; MANY],
    lasts: [[u64; 12]; MANY],
}

impl List {
    /// These influences, one behind the other: the kind, and what X4 calls how long it lasts.
    fn new(all: [(u64, usize); MANY]) -> Box<Self> {
        let mut own = Box::new(Self {
            head: [0; 10],
            nodes: [[0; 6]; MANY],
            influences: [[0; 3]; MANY],
            lasts: [[7; 12]; MANY],
        });
        let at = |place: &[u64]| place.as_ptr() as u64;
        let head = at(&own.head);
        for (i, (kind, is)) in all.into_iter().enumerate() {
            own.lasts[i][0] = is as u64;
            own.influences[i][LASTS / 8] = at(&own.lasts[i]);
            own.nodes[i][WHOSE / 8] = 0xdead_0000_0000 | kind; // only the lower half is the kind
            own.nodes[i][NUMBER / 8] = at(&own.influences[i]);
        }
        for i in 0..MANY {
            own.nodes[i][ABOVE / 8] = if i == 0 { head } else { at(&own.nodes[i - 1]) };
            own.nodes[i][BEHIND / 8] = if i + 1 == MANY { 0 } else { at(&own.nodes[i + 1]) };
        }
        let root = at(&own.nodes[0]);
        [own.head[BEFORE / 8], own.head[FIRST / 8]] = [root; 2];
        own.head[COUNT / 8] = MANY as u64;
        own
    }

    fn hangs(&self) -> Hangs {
        let list = Address::new(self.head.as_ptr() as usize);
        Hangs::of(list, [ENVELOPE, PLAIN].map(Address::new))
    }
}

/// What a launch has left is counted for itself, what keeps a ship from travelling not at all, and all else by its kind.
#[test]
fn a_launch_and_all_else_are_counted_apart() {
    let own = List::new([(0x2, PLAIN), (0xc, ENVELOPE), (0xd, PLAIN), (0x13, PLAIN)]).hangs();
    assert_eq!((own.all, own.push), (2, 1));
    assert_eq!(own.kinds, 1 << 0x2 | 1 << 0xd);
    assert!(own.sum != 0 && own.push_sum != 0);
    let none = List::new([(0x13, PLAIN); MANY]).hangs();
    assert_eq!(none, Hangs::default());
}

/// Two PCs that hung the same on a ship, one behind the other or the other way round, have the same number.
#[test]
fn the_order_they_hang_in_is_all_the_same() {
    let mut one = List::new([(0xc, PLAIN), (0xc, PLAIN), (0x2, ENVELOPE), (0x9, OTHER)]);
    let mut other = List::new([(0xc, PLAIN), (0xc, PLAIN), (0x2, ENVELOPE), (0x9, OTHER)]);
    one.lasts[0][plain::START / 8] = 612.5f64.to_bits();
    assert_ne!(one.hangs().sum, other.hangs().sum);
    other.lasts[1][plain::START / 8] = 612.5f64.to_bits();
    assert_eq!(one.hangs(), other.hangs());
}

/// When it began, how long it lasts, what it is worth and what was given with it: each makes another number.
#[test]
fn each_part_of_an_influence_makes_another_number() {
    let new = || List::new([(0x9, PLAIN), (0x2, ENVELOPE), (0xc, ENVELOPE), (0x5, OTHER)]);
    let before = new().hangs();
    for at in [plain::VALUE, plain::START, plain::LENGTH] {
        let mut own = new();
        own.lasts[0][at / 8] = 9;
        assert_ne!(own.hangs().sum, before.sum, "{at:#x}");
        assert_eq!(own.hangs().push_sum, before.push_sum);
    }
    let parts = [0x10, 0x20, envelope::START, envelope::WAITS, envelope::RISES, envelope::STAYS];
    for at in parts.into_iter().chain([envelope::FALLS]) {
        let mut own = new();
        own.lasts[2][at / 8] = 9;
        assert_ne!(own.hangs().push_sum, before.push_sum, "{at:#x}");
        assert_eq!(own.hangs().sum, before.sum);
    }
    let mut own = new();
    own.influences[3][2] = 1;
    assert_ne!(own.hangs().sum, before.sum);
    // X4 writes four bytes where eight have room, and never looks at the others.
    let mut own = new();
    own.influences[3][2] = 1 << 32;
    own.lasts[0][plain::VALUE / 8] |= 1 << 40;
    assert_eq!(own.hangs(), before);
}
