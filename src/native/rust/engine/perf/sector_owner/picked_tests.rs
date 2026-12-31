//! Tests of what an event brings of a ship's holds.
extern crate std;

use std::vec::Vec;

use super::picked::{Holds, PICKED_UP, WARES, split};

/// A ship with these wares.
fn ship(wares: &[(u64, [u32; 2])]) -> Holds {
    let mut own = Holds { ship: 0x6f558, ..Holds::NONE };
    own.wares[..wares.len()].copy_from_slice(wares);
    own
}

/// `own` as it is told, with a word behind it.
fn told(own: &Holds) -> Vec<u8> {
    let mut bytes = Vec::new();
    own.put(|word| bytes.extend(word.to_le_bytes()));
    bytes.extend(7u32.to_le_bytes());
    bytes
}

/// It comes out as it went in, an empty ship and a full list, too, and what stands behind it is left.
#[test]
fn a_ships_holds_come_out_as_they_went_in() {
    let full = core::array::from_fn::<_, WARES, _>(|at| (at as u64 + 1 << 40, [at as u32, u32::MAX]));
    for own in [Holds::NONE, ship(&[]), ship(&[(u64::MAX, [40, 60])]), ship(&full)] {
        assert_eq!(split(PICKED_UP, &told(&own)), Some((own, &7u32.to_le_bytes()[..])));
    }
}

/// Every other event has nothing of it in front of its values.
#[test]
fn only_a_pick_up_tells_of_holds() {
    let bytes = told(&ship(&[(5, [1, 2])]));
    assert_eq!(split(PICKED_UP + 1, &bytes), Some((Holds::NONE, &bytes[..])));
}

/// One that is cut short, or says it has more wares than there can be, is none.
#[test]
fn half_of_it_is_none() {
    let mut bytes = told(&ship(&[(5, [1, 2])]));
    assert!((0..bytes.len() - 4).all(|end| split(PICKED_UP, &bytes[..end]).is_none()));
    bytes[8] = WARES as u8 + 1;
    bytes.resize(4096, 0);
    assert!(split(PICKED_UP, &bytes).is_none());
}

/// Of what it did not have there is none; how much of that would go in nobody knows.
#[test]
fn a_ware_it_did_not_have() {
    let own = ship(&[(5, [40, 60]), (6, [0, 3])]);
    assert_eq!([0, 1].map(|which| own.answer(5, which)), [Some(40), Some(60)]);
    assert_eq!([0, 1].map(|which| own.answer(6, which)), [Some(0), Some(3)]);
    assert_eq!([0, 1].map(|which| own.answer(7, which)), [Some(0), None]);
}
