//! How what drifts is put in order, written and read again, and the number a look has of it (`adrift`). What is read of a
//! thing and set is C's (session/own_snap/tests/test_own_snap_scope.h, test_own_snap_drifts), and no test has X4's objects.
extern crate std;

use std::vec::Vec;

use x4::Cell;

use super::adrift::{
    Adrift, Look, NO_LOOK, add, apart, in_order, is_load, is_piece, is_wreck, keep, lay, number_of, place_of,
    read,
};

/// The two rocks of test-words-rocks33 behind the opening of 2,991.
const LARGE: u64 = 0xffff_ff46_530a_b7dc;
const SMALL: u64 = 0xffff_ffb9_e60e_def3;

/// The thing with this `key`, at this speed by x.
fn thing(key: u64, speed: f32) -> Adrift {
    let mut own = [0; 15];
    own[0] = key;
    own[3] = speed.to_bits().into();
    own[14] = 7;
    own
}

/// Each PC has its bodies in an order of its own, and some things have two: the number is the same all the same.
#[test]
fn the_order_of_the_bodies_says_nothing() {
    let [large, small] = [thing(LARGE, 0.03), thing(SMALL, -6.7378)];
    let mut one = [small, large, small];
    let mut other = [large, small];
    assert_eq!(in_order(&mut one), [large, small]);
    assert_eq!(number_of(in_order(&mut one)), number_of(in_order(&mut other)));
    assert_eq!(in_order(&mut []), [[0; 15]; 0]);
}

/// The speed of the small rock on the two PCs: this is what no look had seen.
#[test]
fn another_speed_is_another_number() {
    let of = |speed| number_of(&[thing(LARGE, 0.03), thing(SMALL, speed)]);
    assert_ne!(of(-6.7378), of(-6.7505));
    // One thing fewer, and none: never the number of something that could not be read.
    let numbers = [of(-6.7378), number_of(&[thing(LARGE, 0.03)]), number_of(&[])];
    assert!(numbers.iter().all(|&own| own != 0));
    assert!(numbers[0] != numbers[1] && numbers[1] != numbers[2]);
}

/// The wreck of rocks41-orered: what moves it and its mark share a word, and one that lies elsewhere is another number.
#[test]
fn a_wreck_is_one_by_its_mark() {
    let mut wreck = thing(0xffff_ffb9_e60e_def4, 14.6624);
    wreck[6] = 0x0100_0000_1234;
    assert!(is_wreck(&wreck) && !is_wreck(&thing(SMALL, -6.7378)));
    // It turns on while it slows down: another mark. And one of a ship that lives.
    assert!(![1u64, 0x200].iter().any(|own| is_wreck(&[own << 32; 15])));
    let mut lain = wreck;
    lain[9] = 1;
    assert_ne!(number_of(&[wreck]), number_of(&[lain]));
}

/// The load of s4-0557b-13-walk, the wreck of a ship on a tug's rope: it has both marks, and what lies alone has not this one.
#[test]
fn a_load_is_one_by_its_mark() {
    let mut load = thing(0xa7c07, -185.24);
    load[6] = 0x0500_02b9_6cc8;
    assert!(is_load(&load) && is_wreck(&load) && !is_load(&thing(SMALL, -6.7378)));
    // One that lives and is towed, and a wreck that nobody tows.
    assert!([0x600u64, 0x100].map(|own| is_load(&[own << 32; 15])) == [true, false]);
}

#[test]
fn a_piece_is_read_as_it_was_written() {
    let all = [thing(LARGE, 0.03), thing(SMALL, -6.7378)];
    let mut room = [0; 16 + 2 * 120];
    assert_eq!(lay(&mut room, 0x18653, &all), Some(room.len()));
    let (key, things) = read(&room).unwrap();
    assert_eq!((key, things.collect::<Vec<_>>()), (0x18653, all.to_vec()));
    assert_eq!(lay(&mut room[..255], 0x18653, &all), None);
    // A sector in which nothing drifts at its owner has a piece, too. A cut one, a ship's and a station's are none.
    let mut empty = [0; 16];
    assert_eq!(lay(&mut empty, 0x18653, &[]), Some(16));
    assert!(is_piece(&empty) && !is_piece(&empty[..15]));
    assert!(!is_piece(&room[..room.len() - 8]) && !is_piece(&[]));
    empty[0] ^= 1;
    assert!(!is_piece(&empty));
}

#[test]
fn more_than_there_is_room_for_is_said() {
    let all = [const { Cell::new([0; 15]) }; 2];
    let used = [1, 2, 3].iter().try_fold(0, |used, &key| add(&all, used, thing(key, 0.0)));
    assert_eq!(used, None);
    assert_eq!(add(&all, 1, thing(9, 0.0)), Some(2));
    assert_eq!(all[1].get()[0], 9);
}

/// Each sector has its own last look; a fifth one takes the place of the oldest, and what hangs on a rope is not kept.
#[test]
fn the_last_look_at_a_sector_is_kept() {
    let last = [const { Cell::new(NO_LOOK) }; 2];
    let seen = [const { [const { Cell::new([0; 15]) }; 3] }; 2];
    let mut load = thing(7, 1.0);
    load[6] = 0x400 << 32;
    keep(&last, &seen, 0x98fcb, 1_210, &[thing(SMALL, 1.0), load, thing(LARGE, 2.0)]);
    assert_eq!(last[0].get(), Look { key: 0x98fcb, tick: 1_210, used: 2 });
    assert_eq!([seen[0][0].get()[0], seen[0][1].get()[0]], [SMALL, LARGE]);
    keep(&last, &seen, 0x98fcb, 1_218, &[thing(LARGE, 2.0)]);
    assert_eq!(last[0].get(), Look { key: 0x98fcb, tick: 1_218, used: 1 });
    keep(&last, &seen, 5, 1_219, &[]);
    assert_eq!([place_of(&last, 5), place_of(&last, 0x98fcb), place_of(&last, 6)], [1, 0, 0]);
    // More than there is room for: the first ones, and no word behind them.
    keep(&last, &seen, 6, 1_220, &[thing(1, 0.0), thing(2, 0.0), thing(3, 0.0), thing(4, 0.0)]);
    assert_eq!(last[0].get().used, 3);
}

/// How far a thing went back is told in millimetres; the fourth number and its turn are no way.
#[test]
fn the_way_back_is_in_millimetres() {
    let at = |own: [f32; 8]| own.map(f32::to_bits);
    let one = at([1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    let other = at([1.0, 2.25, 3.0, 9.0, 1.0, 0.0, 0.0, 0.0]);
    assert_eq!([apart(&one, &one), apart(&one, &other)], [0, 250]);
}
