//! When everybody of a sector is written down, and how.
extern crate std;

use x4::Row;

use super::people_list::{Agent, HELD, Stands, apart, is_due, is_fresh, place_of, write};

/// Somebody who stands about with nobody near.
const FAR: Stands =
    Stands { key: 0x92dce, parent: 0x98fcb, place: 0xab, turn: 0x12, state: 0, way: None, agent: None };

/// In the step a sector opens, in the one behind it, and once more much later.
#[test]
fn an_opening_is_looked_at_three_times() {
    let due: std::vec::Vec<u64> = (2_400..3_200).filter(|&tick| is_due(2_495, tick)).collect();
    assert_eq!(due, [2_495, 2_496, 3_095]);
    assert!(!is_due(0, 0) && !is_due(0, 1)); // an empty place of the list
}

/// Another room, another place or another way is another number; who goes on by one PC's word has none.
#[test]
fn what_is_the_same_on_every_pc_has_a_number() {
    let own = FAR.number();
    assert!(own.is_some());
    for other in [
        Stands { key: 1, ..FAR },
        Stands { parent: 1, ..FAR },
        Stands { place: 1, ..FAR },
        Stands { way: Some(1), ..FAR },
    ] {
        assert_ne!(other.number(), own);
    }
    // How somebody is turned, their body and their place in the crowd stand in the row alone.
    let agent = Some(Agent { place: 1, apart: Some(2), how: 3 });
    assert_eq!(Stands { turn: 1, state: 1, agent, ..FAR }.number(), own);
    assert_eq!(Stands { state: HELD, ..FAR }.number(), None);
}

/// A place is one of a thing, to the last bit; zero has two signs and is one place.
#[test]
fn a_place_is_told_to_the_last_bit() {
    let own = place_of(7, [1.0, 0.0, 2.0]);
    assert_eq!(place_of(7, [1.0, -0.0, 2.0]), own);
    assert_ne!(place_of(8, [1.0, 0.0, 2.0]), own);
    assert_ne!(place_of(7, [f32::from_bits(1.0f32.to_bits() + 1), 0.0, 2.0]), own);
    // On the floor: how high the crowd has them is no matter.
    assert_eq!(apart([1.0, 5.0, 2.0], [4.0, 0.0, 6.0]), 5_000);
}

/// Who has nothing but a place needs few letters, all others say what they are about.
#[test]
fn a_line_has_what_there_is() {
    let written = |own: Stands| {
        let mut out = [0u8; 256];
        let mut row = Row::begin(&mut out);
        write(&mut row, own);
        let length = row.len();
        std::string::String::from_utf8(out[..length].to_vec()).unwrap()
    };
    assert_eq!(written(FAR), " 92dce/ab.12");
    assert_eq!(written(Stands { state: 1, ..FAR }), " *92dce:98fcb/ab.12/1/-/-");
    let agent = Some(Agent { place: 0xcd, apart: Some(137), how: 0xef });
    let walks = Stands { state: HELD | 0x13, way: Some(0x77), agent, ..FAR };
    assert_eq!(written(walks), " *92dce:98fcb/ab.12/33/77/cd.137.ef");
    let agent = agent.map(|own| Agent { apart: None, ..own });
    assert_eq!(written(Stands { agent, ..FAR }), " *92dce:98fcb/ab.12/0/-/cd.-.ef");
}

/// The log asks behind the step's own work, so there the last time was the step before; one that never asked is not full.
#[test]
fn a_log_that_asks_in_every_step_is_full() {
    assert_eq!(
        [(41, 42), (42, 42), (40, 42), (0, 1), (0, 0)].map(|(asked, tick)| is_fresh(asked, tick)),
        [true, true, false, false, false]
    );
}
