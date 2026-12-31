//! What a launcher has loaded, in memory laid out as X4's.
extern crate std;
use std::vec;

use x4::Address;
use x4::data::component;

use super::loaded::{load, other_than_its_own};

/// What is told by a name is a missile alone: a gun with its own bullet, one that is laid up and one without a macro have
/// nothing of the kind, and what was told is what the launcher has from then on.
#[test]
fn a_launcher_has_the_missile_that_was_told() {
    let (bullet, first, next) = (0x5150usize, 0x5250usize, 0x5350usize);
    let at = |room: &[u64]| Address::new(room.as_ptr().expose_provenance());
    let mut kind = vec![0u64; 0x798 / 8];
    kind[0x790 / 8] = bullet as u64;
    let macro_of_all = [0, 0, 0, at(&kind).value() as u64];
    let mut room = vec![0u64; 0x2e8 / 8];
    room[component::MACRO / 8] = at(&macro_of_all).value() as u64;
    let gun = Address::new(room.as_mut_ptr().expose_provenance());
    let has = || other_than_its_own(gun).map(|own| own.value());
    assert_eq!(has(), None);
    assert!(load(gun, Address::new(bullet)) && has().is_none());
    assert!(load(gun, Address::new(first)) && has() == Some(first));
    assert!(load(gun, Address::new(next)) && has() == Some(next));
    assert!(!load(gun, Address::new(next)) && has() == Some(next));
    gun.offset(component::MACRO).store_plain::<u64>(0);
    assert_eq!(has(), None);
}
