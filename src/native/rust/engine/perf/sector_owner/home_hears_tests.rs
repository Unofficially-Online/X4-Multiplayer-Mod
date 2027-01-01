//! Tests of who listens for the arrival of a drone and is taken out.
extern crate std;
use core::cell::RefCell;
use std::vec::Vec;

use x4::Address;

use super::home_hears::{all_off, is_home};

/// THE FAULT: behind an opening the home ship of a drone listened for its arrival on the PC of the old owner alone. Every ship among
/// the listeners goes, a script stays, and one that cannot be taken out does not hold the step up.
#[test]
fn ships_that_listen_for_an_arrival_are_taken_out() {
    let takes_in = Address::new(0x4c_f780);
    let table = |hears: usize| {
        let mut table = [0_usize; 186];
        table[185] = hears;
        table
    };
    let (ships, scripts) = (table(0x4c_f780), table(0xcb_0000));
    let of = |table: &[usize; 186]| [table.as_ptr().expose_provenance()];
    let all = [of(&scripts), of(&ships), of(&ships)];
    let at = |own: &[usize; 1]| Address::new(own.as_ptr().expose_provenance());
    let left = RefCell::new(all.iter().map(at).collect::<Vec<_>>());
    let next = || left.borrow().iter().copied().find(|&own| is_home(own, takes_in));
    assert_eq!(all_off(next, |own| left.borrow_mut().retain(|&one| one != own)), Some(2));
    assert_eq!(*left.borrow(), [at(&all[0])]);
    assert_eq!(all_off(|| Some(at(&all[1])), |_| ()), None);
    assert!(!is_home(Address::NULL, takes_in));
}
