//! Which spot a script gets, and where X4 writes what it finds for us.
use super::hulls::{ACTION, RESULTS, Spot, Spots, on_top, turn_aside};

/// A spot with a number of its own.
fn spot(number: u32) -> Spot {
    Spot { place: [number; 4], turn: [number + 1; 12] }
}

/// A spot is for one script on one hull, and is used up by its first try.
#[test]
fn a_spot_is_used_once() {
    let all = Spots::<4>::new();
    all.tell(7, 1, 100, spot(5));
    assert_eq!(all.take(|key| key == 7, 2, 101, 50), None, "another script");
    assert_eq!(all.take(|key| key == 8, 1, 101, 50), None, "another hull");
    assert!(all.has(7, 1, 101, 50));
    assert_eq!(all.take(|key| key == 7, 1, 101, 50), Some(spot(5)));
    assert_eq!(all.take(|key| key == 7, 1, 101, 50), None, "it is used up");
    assert_eq!(all.take(|_| true, 0, 101, 50), None, "a free place is no spot");
}

/// An old one is none, a newer one takes its place, and when all places are taken the oldest goes.
#[test]
fn an_old_spot_goes() {
    let all = Spots::<2>::new();
    all.tell(7, 1, 100, spot(5));
    assert!(all.has(7, 1, 149, 50) && !all.has(7, 1, 150, 50));
    all.tell(7, 1, 160, spot(6));
    all.tell(8, 1, 161, spot(7));
    assert_eq!(all.take(|key| key == 7, 1, 162, 50), Some(spot(6)));
    all.tell(7, 1, 163, spot(8));
    all.tell(9, 1, 164, spot(9));
    assert!(!all.has(8, 1, 165, 50), "two places, and it was the oldest");
    assert!(all.has(7, 1, 165, 50) && all.has(9, 1, 165, 50));
    all.clear();
    assert!(!all.has(7, 1, 165, 50));
}

/// A place on top of a hull is above its box and not far from its middle, two in one step are two, and what lies there stands
/// upright by X4's usual wish, a quarter turn from looking away from the hull.
#[test]
fn a_place_on_top_is_out_of_the_hull() {
    let (half, middle) = ([20.0, 5.0, 40.0], [1.0, -2.0, 3.0]);
    let same = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let at = |dice| on_top([half, middle], 0.5, same, dice).place.map(f32::from_bits);
    for dice in [0, 0xffff, 0x1234_5678_9abc, u64::MAX] {
        let [x, y, z, _] = at(dice);
        assert_eq!(y, 3.5);
        assert!((x - 1.0).abs() <= 5.0 && (z - 3.0).abs() <= 10.0, "{x} {z}");
    }
    assert_ne!(at(0x10), at(0x20));
    // It looks up; by a quarter turn its own up is the hull's.
    let turn = |wished| on_top([half, middle], 0.5, wished, 0).turn.map(f32::from_bits);
    assert_eq!(turn(same)[8..11], [0.0, 1.0, 0.0]);
    let quarter = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0];
    assert_eq!(turn(quarter)[4..7], [0.0, 1.0, 0.0]);
}

/// X4 writes into our table, and not at all what the script does not want to know; the rest of its wishes stay.
#[test]
fn x4_writes_into_our_table() {
    let mut own: [u64; ACTION] = core::array::from_fn(|i| 0x1000 + i as u64);
    let [place, turn] = RESULTS.map(|at| at / 8);
    own[turn] = 0;
    let before = own;
    turn_aside(&mut own, [0x58, 0xabc0]);
    assert_eq!(own[place..place + 4], [0x58, 0xabc0, 1, 0]);
    assert_eq!(own[turn..], before[turn..], "no wish for how it is turned");
    assert_eq!(own[..place], before[..place]);
    own[turn] = 0x5b;
    turn_aside(&mut own, [0x58, 0xabc0]);
    assert_eq!(own[turn..turn + 4], [0x58, 0xabc0, 1, 1]);
}
