//! How what drifts is put in order, written and read again, and the number a look has of it (`adrift`). What is read of a
//! thing and set is C's (session/own_snap/tests/test_own_snap_scope.h, test_own_snap_drifts), and no test has X4's objects.
extern crate std;

use std::vec::Vec;

use core::cell::Cell as Now;

use x4::Cell;

use super::adrift::{
    Adrift, IN, Look, NO_LOOK, add, apart, behind, in_order, is_load, is_piece, is_wreck, keep, lay,
    number_of, place_of, put_one, read, rope_name, without,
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

/// The wreck of ten-0585-19-mods, 11,216: here it hangs in the zone 0x36, its owner has it in 0xb5. It was left as it was in seven
/// rounds, and the sector opened with it at another level of nearness on each PC.
#[test]
fn what_hangs_in_another_zone_goes_into_its_owners_first() {
    let mut told = thing(0x8003_b2ae_2038_817e, 1.0);
    told[IN] = 0xb5;
    let (zone, moves) = (Now::new(0x36), Now::new(false));
    let set = |own: &Adrift| match zone.get() == own[IN] {
        true => (!moves.replace(true)).into(),
        false => -1,
    };
    let goes = |[key, to]: [u64; 2]| {
        assert_eq!([key, to], [told[0], 0xb5]);
        zone.replace(to) != to
    };
    assert_eq!(put_one(&told, set, goes), (1, true));
    assert!(zone.get() == 0xb5 && moves.get());
    // In the next round nothing is asked of a zone.
    assert_eq!(put_one(&told, set, |_| unreachable!()), (0, false));
    // One that is not here, or whose zone is not, stays odd, and is asked for once.
    zone.set(0x36);
    assert_eq!(put_one(&told, set, |_| false), (-1, false));
    assert_eq!(put_one(&told, |_| -1, |_| true), (-1, true));
}

/// The owner's list leaves out the load another player's PC tells, and keeps the order of the others.
#[test]
fn a_load_on_a_players_rope_is_not_in_the_owners_list() {
    let mut load = thing(2, 0.0);
    load[6] = 0x400 << 32;
    let all: Vec<_> = [thing(1, 0.0), load, thing(3, 0.0)].into_iter().map(Cell::new).collect();
    assert!(is_load(&load));
    let count = without(&all, |own| is_load(own));
    let keys: Vec<_> = all[..count].iter().map(|own| own.get()[0]).collect();
    assert_eq!(keys, [1, 3]);
    assert_eq!(without(&all[..count], |_| false), 2);
}

/// Its name is no key, no station's name and no name of a sector's hulls, and it turns over as it was turned.
#[test]
fn a_load_is_asked_for_by_a_name_of_its_own() {
    let key = 0x8003_b2ae_2038_817e;
    let name = rope_name(key);
    assert!([key, super::forts::name_of(key), super::wounds::name_of(key)].iter().all(|&own| own != name));
    assert_eq!(rope_name(name), key);
}

/// The owner's list is put first, and the load another player's PC tells behind it, in one step. On this PC that load still moves
/// otherwise when the list has been put: the number of the list is the same on both PCs all the same.
#[test]
fn a_piece_has_the_number_of_what_it_told() {
    let number = |load: f32| {
        let world = [thing(1, 4.0), thing(2, load), thing(3, 5.0)];
        let read = |key: u64| world.iter().copied().find(|own| own[0] == key);
        let list: Vec<_> = [thing(1, 0.0), thing(3, 0.0), thing(9, 0.0)].into_iter().map(Cell::new).collect();
        let count = behind(&list, read);
        assert_eq!(count, 2, "9 is not here");
        number_of(&list[..count].iter().map(Cell::get).collect::<Vec<_>>())
    };
    assert_eq!(number(7.0), number(-7.0));
    assert_eq!(
        number(7.0),
        number_of(&[thing(1, 4.0), thing(3, 5.0)]),
        "as they move now, not as they were told"
    );
}

/// Each PC makes the rocks of a field for its own player's view: one that is here or not changes nothing in the number of a put.
/// A wreck that is not here does.
#[test]
fn a_fields_rock_is_in_no_number_of_a_put() {
    const ROCK: u64 = 0xffff_ff6f_2007_3bc7;
    const WRECK: u64 = 0x8003_b2ae_2038_817e;
    let number = |here: &[u64]| {
        let read = |key: u64| here.contains(&key).then(|| thing(key, 4.0));
        let list: Vec<_> = [1, WRECK, ROCK].map(|key| Cell::new(thing(key, 0.0))).into();
        let count = behind(&list, read);
        number_of(&list[..count].iter().map(Cell::get).collect::<Vec<_>>())
    };
    assert_eq!(number(&[1, WRECK, ROCK]), number(&[1, WRECK]));
    assert_ne!(number(&[1, WRECK, ROCK]), number(&[1, ROCK]));
}
