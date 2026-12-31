//! Who left which ship, and X4's list of those let out. That a pod gets its ship's name needs X4's objects: a game shows it.
use x4::Address;
use x4::data::ship::proposed::OBJECT_CODE;

use super::bailed::{Left, ROOM, coded, one, things_in};
use super::numbers;

const SHIP: u64 = 0x4b1c7;
const POD: u64 = 0x1_0000_9a31;

/// Each thing knows its own ship, and what nobody left a ship in has none.
#[test]
fn a_pod_is_named_by_the_ship_it_left() {
    let left = Left::new();
    assert_eq!(left.ship_of(POD), None, "nobody left yet");
    left.add(POD, SHIP);
    left.add(POD + 1, SHIP);
    left.add(POD + 2, SHIP + 1);
    assert_eq!([0, 1, 2].map(|i| left.ship_of(POD + i)), [Some(SHIP), Some(SHIP), Some(SHIP + 1)]);
    assert_eq!(left.ship_of(POD + 3), None);
    assert_eq!(left.ship_of(0), None, "a free place is nobody");
    left.clear();
    assert_eq!(left.ship_of(POD), None, "another session");
}

/// More than there is room for: the oldest ones, which have their names by then, go first.
#[test]
fn the_last_ones_are_kept() {
    let left = Left::new();
    (0..=ROOM as u64).for_each(|i| left.add(POD + i, SHIP + i));
    assert_eq!(left.ship_of(POD), None);
    assert!((1..=ROOM as u64).all(|i| left.ship_of(POD + i) == Some(SHIP + i)));
}

/// X4's list has a place for one it could not make; and an empty one has no first.
#[test]
fn a_list_is_read_to_its_end() {
    let things = [0x1000_usize, 0, 0x3000];
    let first = things.as_ptr().expose_provenance();
    let read = |list: [usize; 2]| {
        let at = Address::new(core::ptr::from_ref(&list).expose_provenance());
        let mut all = [0; 4];
        let mut many = 0;
        things_in(at).for_each(|thing| {
            all[many] = thing.value();
            many += 1;
        });
        (many, all)
    };
    assert_eq!(read([first, first + size_of_val(&things)]), (2, [0x1000, 0x3000, 0, 0]));
    assert_eq!(read([first, first]).0, 0);
    assert_eq!(read([0, 0]).0, 0);
    assert_eq!(read([first + 8, first]).0, 0, "an end before its beginning is no list");
}

/// Two PCs gave it two codes; now both have the one made of the step, the ship and which it was. What has none stays without.
#[test]
fn the_same_pod_has_the_same_code() {
    const WORDS: usize = OBJECT_CODE / 8 + 4;
    let word = one(6290, SHIP, 0);
    let code_of = |letters: &[u8; 8], length: u64| {
        let mut thing = [0_u64; WORDS];
        thing[OBJECT_CODE / 8] = u64::from_le_bytes(*letters);
        thing[OBJECT_CODE / 8 + 2] = length;
        thing[OBJECT_CODE / 8 + 3] = 15;
        let is_new = coded(Address::new(thing.as_mut_ptr().expose_provenance()), word);
        (is_new, thing[OBJECT_CODE / 8].to_le_bytes())
    };
    let all = [code_of(b"QKV-114\0", 7), code_of(b"BTE-903\0", 7)];
    assert_eq!(all, [(true, numbers::by_key(word)); 2]);
    assert_eq!(code_of(&[0; 8], 0), (false, [0; 8]));
}

/// The step, the ship and which of its own it is: another number for each.
#[test]
fn each_has_a_number_of_its_own() {
    let all = [one(6290, SHIP, 0), one(6290, SHIP, 1), one(6291, SHIP, 0), one(6290, SHIP + 1, 0)];
    assert!((0..4).all(|i| (0..i).all(|j| all[i] != all[j])));
}
