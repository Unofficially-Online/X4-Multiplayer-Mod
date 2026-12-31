//! The crates a mission's script lets fall out of a ship are named by the ship.
use super::let_fall::{Fell, ROOM, is_every_pcs, names};
use crate::determinism::creation::world_created::make_id;
use crate::determinism::scripts::md::script_rng::Running;

/// THE FAULT, by what crates2-0592 did in step 3,704: the ship was in another zone on each PC, and the crate was named by the zone.
#[test]
fn a_crate_has_one_name_wherever_its_ship_is() {
    let (at_its_owner, elsewhere, ship) =
        (0x800d_d877_c060_c68e, 0x8008_c3a7_429c_8af8, 0x8000_0257_3fdf_b057);
    let name = |parent: u64| make_id(3704, parent, 0, 0);
    assert_ne!(name(at_its_owner), name(elsewhere), "by the zone: two names for one crate");
    let named = [at_its_owner, elsewhere].map(|zone| {
        let fell = Fell::new();
        fell.begins(3704);
        assert!(fell.add(0x1e4_1854 ^ zone, ship), "its number is another one on each PC");
        fell.ship_of(0x1e4_1854 ^ zone).map(|(_, key)| name(key))
    });
    assert!(named[0].is_some() && named[0] == named[1], "by the ship: one");
}

/// What fell in this step is known, and nothing else; the next step begins with none.
#[test]
fn what_fell_is_known_for_its_step() {
    let fell = Fell::new();
    assert_eq!(fell.ship_of(0), None);
    fell.begins(7);
    assert!(fell.add(11, 100) && fell.add(12, 200));
    fell.begins(7);
    assert_eq!([11, 12, 13, 0].map(|own| fell.ship_of(own)), [Some((7, 100)), Some((7, 200)), None, None]);
    fell.begins(8);
    assert_eq!(fell.ship_of(11), None, "it has its name");
    assert!((0..ROOM as u64).all(|own| fell.add(own, 1)));
    assert!(!fell.add(9999, 1), "no room: it is named by its zone, and counted");
    assert_eq!(fell.ship_of(9999), None);
}

/// Only what a mission's script says is said on every PC: a ship's own script runs at the owner alone, and what breaks by itself has
/// other reasons.
#[test]
fn only_a_missions_word_is_every_pcs() {
    assert!(is_every_pcs(5, Some(&Running::Mission(1))));
    assert!(!is_every_pcs(5, Some(&Running::Ship(1))) && !is_every_pcs(5, None));
    assert!([0, 1, 2].iter().all(|&why| !is_every_pcs(why, Some(&Running::Mission(1)))));
    assert_eq!([None, Some(0), Some(0x98fcb)].map(names), [None, None, Some(0x98fcb)]);
    assert_eq!(names(Some(0xffff_ff6d_f338_0120)), None, "a rock's pieces are named by its place");
}
