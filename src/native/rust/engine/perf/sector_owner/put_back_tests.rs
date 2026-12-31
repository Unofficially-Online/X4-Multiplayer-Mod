//! Tests of what puts a body exactly where its thing is.
use x4::Address;
use x4::data::{jolt_body, physics_body_record};

use super::put_back::{by, halves, is_far, number, word};

/// A body's place and a record's words.
type Words = [u32; 32];

/// The turn of the ship 5261f as player 1's PC had its body, and as player 2's made it anew (gate30-ap-c, step 2,640).
const OLD: [u32; 4] = [0xbe1c_6e74, 0xbe4a_16ff, 0xbd85_a292, 0x3f77_55fa];
const NEW: [u32; 4] = [0xbe1c_6e68, 0xbe4a_16f6, 0xbd85_a29b, 0x3f77_55fb];
/// Where it stood, on both; the fourth says nothing.
const AT: [u32; 4] = [0x46df_e599, 0xc555_5c02, 0xc6f0_593d, 0];

fn at_of(own: &mut Words) -> Address {
    Address::new(own.as_mut_ptr().expose_provenance())
}

/// A body that stands at `AT`, turned like that.
fn body(turn: [u32; 4]) -> Words {
    let mut own = [0; 32];
    own[..4].copy_from_slice(&AT);
    own[jolt_body::proposed::ROTATION / 4..][..4].copy_from_slice(&turn);
    own
}

/// The place of a body that stands at `AT`, turned like that.
fn place(turn: [u32; 4]) -> [u32; 8] {
    let mut own = [0; 8];
    own[..4].copy_from_slice(&AT);
    own[4..].copy_from_slice(&turn);
    own
}

/// X4's write-back (0xbfb00): the notes of the pushes go, and a body goes to its thing's `turn` only if it is far from it.
fn x4_puts_back(record: Address, body: Address, turn: [u32; 4]) {
    record.offset(physics_body_record::VELOCITY_DELTAS).store_plain([0_u32; 8]);
    if is_far(&body.load_plain(), &place(turn)) {
        body.store_plain(place(turn));
    }
}

/// gate30-ap-c: the PC that had the ship near all along and the one that made its body anew have the same body behind it, which X4
/// by itself never brings about.
#[test]
fn a_body_at_rest_stands_alike_on_both() {
    let after = [OLD, NEW].map(|turn| {
        let (mut own, mut record) = (body(turn), [7_u32; 32]);
        let (at, noted) = (at_of(&mut own), at_of(&mut record));
        x4_puts_back(noted, at, NEW);
        assert_eq!(own, body(turn), "X4 leaves it alone");
        noted.store_plain([7_u32; 32]);
        let (before, now) = by(noted, at, |noted| x4_puts_back(noted, at, NEW));
        assert_eq!((before, record), (place(turn), [7; 32]), "the notes of the pushes stay");
        now
    });
    assert_eq!(after, [Some(place(NEW)); 2]);
}

/// A body X4 leaves alone whatever is asked has what it had, not a turn that is none.
#[test]
fn a_body_x4_leaves_alone_keeps_its_place() {
    let (mut own, mut record) = (body(OLD), [0_u32; 32]);
    let (at, noted) = (at_of(&mut own), at_of(&mut record));
    assert_eq!(by(noted, at, |_| ()), (place(OLD), None));
    assert_eq!(own, body(OLD));
}

/// A ship that flies straight, seen at another moment than X4's own step, stands elsewhere and is turned as it was.
#[test]
fn a_ship_that_flies_straight_is_far_off_too() {
    let moved = |by: f32| {
        let mut own = place(OLD);
        own[2] = (f32::from_bits(own[2]) + by).to_bits();
        own
    };
    assert!(is_far(&place(OLD), &moved(3.0)));
    assert!(!is_far(&place(OLD), &moved(0.02)), "some last digits, that far out");
}

/// The two turns of that game are nearer than X4 looks; the same turn with all signs changed is not, and neither is none.
#[test]
fn x4_leaves_a_millionth_alone() {
    assert!(!is_far(&place(OLD), &place(NEW)));
    assert!(is_far(&place(OLD), &place(OLD.map(|word| word ^ 1 << 31))));
    assert!(is_far(&place(OLD), &place([0; 4])));
}

/// The number tells the two turns apart, and two things; the fourth of a place says nothing.
#[test]
fn the_number_tells_places_apart() {
    let own = place(OLD);
    let mut same = own;
    same[3] = 1;
    assert_eq!(number(1, &own), number(1, &same));
    assert_ne!(number(1, &own), number(1, &place(NEW)));
    assert_ne!(number(1, &own), number(2, &own));
}

#[test]
fn a_tests_line_says_which_body_stands_elsewhere_and_who_tells_of_it() {
    const KEY: u64 = 0x5261f;
    let [old, new] = [OLD, NEW].map(|turn| word(KEY, &place(turn), [false; 3]));
    assert_ne!(old >> 4, new >> 4); // turned by some last digits
    assert_ne!(old >> 4, word(KEY + 1, &place(OLD), [false; 3]) >> 4);
    let kinds = [[true, false, false], [false, true, false], [false, false, true], [true; 3]];
    assert_eq!(kinds.map(|is| word(KEY, &place(OLD), is) & 0xf), [1, 2, 4, 7]);
    assert!(kinds.into_iter().all(|is| word(KEY, &place(OLD), is) >> 4 == old >> 4));
}

/// The line `E` gives each of the seven numbers back whole, and what the ship hangs in.
#[test]
fn a_tests_line_has_all_of_where_a_crossing_ship_stands() {
    let own = place(OLD);
    let said = halves(&own, 7);
    let whole = |at: usize| (said[at * 2] << 16 | said[at * 2 + 1]) as u32;
    assert_eq!([0, 1, 2, 3, 4, 5, 6].map(whole), [0, 1, 2, 4, 5, 6, 7].map(|at: usize| own[at]));
    let other = halves(&own, 8);
    assert!(said[..14] == other[..14] && said[14] != other[14] && said.iter().all(|&own| own <= 0xffff));
}
