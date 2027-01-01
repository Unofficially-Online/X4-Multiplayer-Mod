//! Tests of what a player's hit brings with it. What X4's guns aim at only a game shows.
extern crate std;

use std::vec::Vec;

use x4::Address;
use x4::data::{script_event_handler, value, value_list};

use super::aimed::{HIT, Meant, named, split};
use super::events::FIRST;
use super::values::{Reader, VALUE};

/// The words of `own` as bytes.
fn told(own: Meant) -> Vec<u8> {
    let mut all = Vec::new();
    own.put(|word| all.extend(word.to_le_bytes()));
    all
}

/// Each of the three answers comes to the others by itself, with who was hit.
#[test]
fn each_answer_is_told_whole() {
    for bits in 0..8 {
        let is = |at: u32| bits >> at & 1 == 1;
        let own = Meant { victim: 0x8003_ac65_7f32_5df9, by_hand: is(0), aims: is(1), at_leader: is(2) };
        let bytes = told(own);
        let mut from = Reader(&bytes);
        assert_eq!(Meant::read(&mut from), Some(own));
        assert!(from.0.is_empty());
    }
    assert_eq!(Meant::read(&mut Reader(&told(Meant::NONE))), Some(Meant::NONE));
}

/// Only a hit brings them, in front of its values; another event is left as it is, and a hit that is cut short is none.
#[test]
fn only_a_hit_brings_them() {
    let own = Meant { victim: 7, aims: true, ..Meant::NONE };
    let mut bytes = told(own);
    bytes.extend([1, 2, 3, 4]);
    assert_eq!(split(HIT, &bytes), Some((own, &bytes[12..])));
    assert_eq!(split(HIT + 1, &bytes), Some((Meant::NONE, &bytes[..])));
    assert_eq!(split(HIT, &bytes[..11]), None);
}

/// THE FAULT of the first form (aimed526-0595w3): X4 lays nothing, what was hit, how, and the list of the part and the weapon
/// (0xcabe50), and the first of them was taken for what was hit. The victim and the weapon are found where X4 puts them.
#[test]
fn the_victim_and_the_weapon_are_found_where_x4_puts_them() {
    let thing = |runtime: u64| [u64::from(value::TYPE_COMPONENT), runtime];
    let items = [thing(0x501), thing(0x77)];
    let first = items.as_ptr() as u64;
    let mut list = [0u64; 16];
    list[value_list::proposed::VALUES / 8] = first;
    list[value_list::proposed::VALUES / 8 + 1] = first + (items.len() * VALUE) as u64;
    let mut script = [0u64; 32];
    script[script_event_handler::EVENT_ID / 8] = HIT.into();
    let mut put = |n: usize, own: [u64; 2]| script[(FIRST + n * VALUE) / 8..][..2].copy_from_slice(&own);
    put(1, thing(0x500));
    put(2, [0x1e, 3]);
    put(3, [value::proposed::TYPE_LIST.into(), list.as_ptr() as u64]);
    assert_eq!(named(Address::new(script.as_ptr() as usize)), [Some(0x500), Some(0x77)]);
    script[(FIRST + 3 * VALUE) / 8] = 0;
    assert_eq!(named(Address::new(script.as_ptr() as usize)), [Some(0x500), None], "no list, no weapon");
}
