//! What a crate gives to a ship of an owned sector: who hears what, and what a record says. X4's own parts run in the game
//! only.
extern crate std;

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::vec;

use x4::Address;

use super::Decides;
use super::lacks::{STEP, is_lacking, lacking};
use super::loot::{PUT, TAKER, is_a_copys, numbers, on_put};

/// What the last call asked: 1 + whether it only says.
static ASKED: AtomicU32 = AtomicU32::new(0);

extern "C" fn put(_who: Address, to: Address, _wares: Address, _tells: u8, only_says: u8) -> Address {
    ASKED.store(1 + u32::from(only_says), Relaxed);
    to
}

#[test]
fn a_crate_of_everybodys_sector_goes_x4s_way() {
    let mut kind = vec![0usize; PUT / 8 + 1];
    kind[PUT / 8] = (put as extern "C" fn(Address, Address, Address, u8, u8) -> Address) as usize;
    // Somebody no PC has a key for.
    let who = vec![kind.as_ptr().expose_provenance(); 64];
    let [who, list] = [who.as_ptr().expose_provenance(), 0x40].map(Address::new);
    assert_eq!(TAKER.get(), Decides::Everyone);
    for only_says in [0, 1] {
        assert_eq!(on_put(who, list, list, 0, only_says), list);
        assert_eq!(ASKED.load(Relaxed), 1 + u32::from(only_says));
    }
}

/// Another PC decides: nothing is taken here, but where this PC does the owner's work after it.
#[test]
fn a_ships_copy_takes_nothing() {
    assert!(is_a_copys(Decides::Elsewhere, false));
    assert!(!is_a_copys(Decides::Elsewhere, true));
    assert!(!is_a_copys(Decides::Here, false) && !is_a_copys(Decides::Everyone, false));
}

#[test]
fn a_record_names_who_what_and_how_much() {
    let own = numbers(0x2001, 0xabc, 12, 0xd, 900);
    assert_eq!((own[..4].to_vec(), own[STEP]), (vec![0x2001, 0xabc, 12, 0xd], 900));
    assert!(!is_lacking(&own) && is_lacking(&lacking(&own)));
}
