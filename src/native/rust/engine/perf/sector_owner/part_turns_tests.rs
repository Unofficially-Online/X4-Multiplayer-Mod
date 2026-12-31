//! Tests of which solid parts of a ship turn by themselves.
extern crate std;

use std::boxed::Box;
use std::vec;

use x4::Address;

use super::part_turns::{Movers, is_carried};

/// `words` zeros of X4's memory that stay for good, with these values at these bytes.
fn with<const N: usize>(words: usize, own: [(usize, Address); N]) -> Address {
    let mut all = vec![0; words];
    own.into_iter().for_each(|(at, value)| all[at / 8] = value.value());
    Address::new(Box::leak(all.into_boxed_slice()).as_ptr().expose_provenance())
}

/// A part that is on the part `on`, and is moved by what has the number `by`.
fn part(on: Address, by: Option<u16>) -> Address {
    let place = with(9, [(0x40, on)]);
    let own = with(0x30, [(0x170, place)]);
    own.offset(0xe2).store_plain::<u16>(by.unwrap_or(7));
    own.offset(0xe8).store_plain::<u32>(if by.is_some() { 1 << 9 } else { 0 });
    own
}

/// What turns: the mover 7 of everything.
fn turns(_: Address, at: usize) -> bool {
    at == 7
}

/// A ring turns, and so does all that is on it, in the ship itself and in what hangs there. A part that something else moves, and
/// one that nothing moves, do not, whatever number stands there.
#[test]
fn a_ring_carries_what_is_on_it() {
    let ship = with(0x20, []);
    let hull = part(Address::NULL, None);
    let (ring, door) = (part(hull, Some(7)), part(hull, Some(3)));
    let is = |own| is_carried([ship, own], ship, turns);
    assert_eq!([hull, ring, door].map(is), [false, true, false]);
    assert_eq!(
        [part(ring, None), part(part(ring, Some(3)), None), part(door, None)].map(is),
        [true, true, false]
    );
    let on = |own: Address| with(0x20, [(0x70, ship), (0x78, with(9, [(0x40, own)]))]);
    let of = |dish: Address, own| is_carried([dish, own], ship, turns);
    assert_eq!([ring, hull].map(|own| of(on(own), Address::NULL)), [true, false]);
    assert_eq!([ring, hull].map(|own| of(on(own), part(Address::NULL, None))), [true, false]);
}

/// crowd174-0564: the lights of four ships jumped for a player, moved pictures that nothing hits. Only what moves a solid part, or
/// what carries one of the ship or of something on it, counts.
#[test]
fn only_what_moves_something_solid_counts() {
    let ship = with(0x20, []);
    let ring = part(part(Address::NULL, None), Some(70));
    let gun = with(0x20, [(0x70, ship), (0x78, with(9, [(0x40, ring)]))]);
    let mut own = Movers::NONE;
    assert!(!own.is_any() && !own.has(70));
    own.adds([ship, part(Address::NULL, Some(3))], ship);
    own.adds([gun, part(Address::NULL, Some(5))], ship);
    let has: vec::Vec<usize> = (0..512).filter(|&at| own.has(at)).collect();
    assert_eq!(has, [3, 70], "the 5 is the gun's own");
    assert!(own.is_any() && own.has(512), "there is no room to know it");
    assert!(Movers::ALL.is_any() && (0..600).all(|at| Movers::ALL.has(at)), "what has no body here");
}

/// The ship as a whole is carried by nobody, though it hangs on something that turns itself, and what hangs nowhere is left.
#[test]
fn it_ends_at_the_ship() {
    let dock = with(0x20, []);
    let ship = with(0x20, [(0x70, dock), (0x78, with(9, [(0x40, part(Address::NULL, Some(7)))]))]);
    assert!(!is_carried([ship, Address::NULL], ship, turns));
    assert!(!is_carried([with(0x20, []), Address::NULL], ship, turns));
}
