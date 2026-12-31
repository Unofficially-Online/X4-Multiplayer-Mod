use super::top_speeds::{Able, Hands, WORDS, covers, value_in};

/// X4's numbers of `maxspeed`, `maxyawspeed`, `maxpitchspeed` and `maxrollspeed`.
const NUMBERS: [u32; 4] = [0x37c, 0x37f, 0x375, 0x379];

/// What a ship can do where each number says at which place it stands.
fn able() -> Able {
    Able(core::array::from_fn(|at| (at as f32).to_bits()))
}

#[test]
fn each_word_reads_its_own_place() {
    let places = NUMBERS
        .map(|number| value_in(&able(), number).map(|[kind, held]| (kind, f32::from_bits(held as u32))));
    assert_eq!(places, [Some((5, 9.0)), Some((6, 14.0)), Some((6, 15.0)), Some((6, 16.0))]);
}

#[test]
fn nothing_else_is_answered_here() {
    assert_eq!(WORDS.len(), NUMBERS.len());
    assert!(NUMBERS.into_iter().all(covers));
    for other in [0x131, 0x377, 0x4b1, 0x523] {
        assert!(!covers(other) && value_in(&able(), other).is_none(), "{other:x}");
    }
}

/// A pilot who leaves half of what is above 20, and all of what is below 10.
const HALF: Hands = Hands { share: 0.5, least: 10.0, most: 20.0 };

#[test]
fn a_pilot_who_knows_less_turns_a_quick_ship_slower() {
    assert_eq!([5.0, 10.0].map(|speed| HALF.turn(speed)), [5.0, 10.0]);
    assert_eq!([20.0, 40.0].map(|speed| HALF.turn(speed)), [10.0, 20.0]);
}

#[test]
fn between_the_two_speeds_it_goes_over_little_by_little() {
    assert_eq!([12.0, 15.0].map(|speed| HALF.turn(speed)), [12.0 * 0.9, 15.0 * 0.75]);
}

#[test]
fn without_a_way_between_them_all_of_it_is_slower() {
    let hands = Hands { most: 10.0, ..HALF };
    assert_eq!([10.0, 12.0].map(|speed| hands.turn(speed)), [10.0, 6.0]);
}
