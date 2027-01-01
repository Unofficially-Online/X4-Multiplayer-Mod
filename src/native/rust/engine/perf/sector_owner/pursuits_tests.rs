//! The legs of a far ship that flies after another.
use super::asks::NAMED;
use super::pursuits::{Lines, Stood, keys_in, made_of, mark, two};

/// A ship has a line when its mark is another one than at its last, each ship by itself, and one too many has none.
#[test]
fn a_line_for_each_new_mark() {
    let lines = Lines::<2>::new();
    assert_eq!(
        [lines.is_new(5, 1), lines.is_new(5, 1), lines.is_new(5, 2)],
        [Some(true), Some(false), Some(true)]
    );
    assert_eq!(
        [lines.is_new(6, 2), lines.is_new(5, 2), lines.is_new(6, 2)],
        [Some(true), Some(false), Some(false)]
    );
    assert_eq!([lines.is_new(7, 2), lines.is_new(6, 3)], [None, Some(true)]);
}

/// A leg is another one by when and where it began and by its length, a ship that stops has a line, and one that goes on along its
/// leg has none.
#[test]
fn what_makes_a_line_another_one() {
    let speed = |own: f32| two(7, own.to_bits().into());
    let own = [1, speed(209.7), 3, 4, two(5, 50), 6, 7, 8];
    let with = |at: usize, word: u64| {
        let mut other = own;
        other[at] = word;
        mark(&other)
    };
    let same = [with(0, 9), with(1, speed(150.0)), with(2, 9), with(3, 9), with(4, two(9, 50)), with(7, 9)];
    assert_eq!(same, [mark(&own); 6]);
    let others = [with(1, speed(0.0)), with(4, two(5, 51)), with(5, 9), with(6, 9)];
    assert!(others.into_iter().all(|other| other != mark(&own)));
    assert_eq!(with(1, speed(-0.0)), with(1, speed(0.0)));
    assert_eq!(own.len(), NAMED);
}

/// A ship stands when a full update leaves it where the last one had it, and the same update asked for again says the same.
#[test]
fn a_ship_that_an_update_leaves_in_its_place_stands() {
    let stood = Stood::<2>::new();
    let steps = [(5, 1, 70), (5, 2, 71), (5, 2, 71), (5, 3, 71), (5, 3, 71), (6, 3, 71), (5, 4, 72)];
    let stands = steps.map(|(key, time, place)| stood.is_standing(key, time, place));
    assert_eq!(stands, [false, false, false, true, true, false, false]);
    assert!(!stood.is_standing(7, 1, 70)); // no room
}

/// Each number its speed is made of makes the line another one, and so does standing.
#[test]
fn what_its_speed_is_made_of_makes_a_line() {
    let own = [1, 2, 3, 4, 5, 6, 7, 8];
    for at in 0..NAMED {
        let mut other = own;
        other[at] += 1;
        assert_ne!(made_of(&other, false), made_of(&own, false));
    }
    assert_ne!(made_of(&own, true), made_of(&own, false));
}

/// A test names its ships by their keys, and what is no key names none.
#[test]
fn ships_are_named_by_their_keys() {
    assert_eq!(keys_in(b"8738c,bdcc9"), [0x8_738c, 0xb_dcc9, 0, 0]);
    assert_eq!(keys_in(b"80002b8f15c5807"), [0x800_02b8_f15c_5807, 0, 0, 0]);
    assert_eq!(keys_in(b""), [0; 4]);
    assert_eq!(keys_in(b"1,no,3,4,5"), [1, 0, 3, 4]);
}
