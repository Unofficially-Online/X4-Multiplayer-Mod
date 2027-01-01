//! X4's list of wares, as a ship throws them out. X4's own part runs in the game only.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::drops::{One, amounts, packed, unpacked};

#[test]
fn one_ware_is_read_as_it_was_put_in() {
    for (ware, amount) in [(0x7000_1230usize, 1), (0x7ff6_1234_5678, 0x7fff_ffff), (8, 40_000)] {
        let mut list = One::new();
        let at = list.fill(Address::new(ware), amount);
        assert_eq!(amounts(at).collect::<Vec<_>>(), [(Address::new(ware), amount)]);
    }
}

/// X4 writes into a list that says it has room for two in itself: one of zeros would have it look for a place elsewhere.
#[test]
fn an_empty_list_has_room_in_itself() {
    let mut list = One::new();
    let at = list.empty();
    assert_eq!(amounts(at).count(), 0);
    assert_eq!(at.offset(0x20).load_plain::<[usize; 2]>(), [2, 0]);
}

#[test]
fn more_wares_than_lie_in_the_list_are_found_beside_it() {
    let mut beside = [[0u64; 2]; 3];
    let first = Address::new(beside.as_mut_ptr().expose_provenance());
    for (i, amount) in [5u32, 6, 7].into_iter().enumerate() {
        let at = first.offset(i * 16);
        let hidden = (0x9000 + i * 0x100) as u64 ^ at.value() as u64;
        at.store_plain::<[u64; 2]>([hidden, u64::from(hidden as u32 & 0x7fff_ffff ^ amount)]);
    }
    let list = [first.value(), 0, 0, 0, 4, 3];
    let at = Address::new(list.as_ptr().expose_provenance());
    let all = amounts(at).map(|(ware, amount)| (ware.value(), amount)).collect::<Vec<_>>();
    assert_eq!(all, [(0x9000, 5), (0x9100, 6), (0x9200, 7)]);
}

#[test]
fn a_record_says_how_much_falls_out_and_whether_of_pockets() {
    for amount in [0, 1, 40_000, u32::MAX] {
        for (how, answers, is_pockets) in [
            (0, [0, 0], false),
            (1, [1, 0], false),
            (2, [0, 1], false),
            (3, [1, 1], false),
            (4, [0, 0], true),
        ] {
            assert_eq!(unpacked(packed(how, amount)), (amount, answers, is_pockets));
        }
    }
}
