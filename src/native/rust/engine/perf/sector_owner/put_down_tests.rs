//! The zone of something new has one name on every PC, and only for a while more is put into it.
use super::put_down::{is_lately, name_at};
use crate::determinism::creation::world_created::{CREATED_BIT, is_by_place};

/// A sector, and a place in it.
const SECTOR: u64 = 0x1_350a;
const PLACE: [f32; 3] = [12_000.5, 0.0, -4e4];

/// The step, the sector and the place say it all; which way a zero points is no other place.
#[test]
fn a_new_zone_has_one_name() {
    let own = name_at(24_301, SECTOR, PLACE);
    assert_eq!(own, name_at(24_301, SECTOR, [PLACE[0], -0.0, PLACE[2]]));
    assert!(own & CREATED_BIT != 0 && !is_by_place(own), "a name of its step, as of all X4 makes");
    let others = [
        name_at(24_302, SECTOR, PLACE),
        name_at(24_301, SECTOR + 1, PLACE),
        name_at(24_301, SECTOR, [PLACE[0], 1.0, PLACE[2]]),
        name_at(24_301, SECTOR, [PLACE[2], PLACE[1], PLACE[0]]),
    ];
    assert!(others.iter().all(|&other| other != own));
}

/// X4 takes an empty one away after a minute, on each PC when it looks: none is used again by then.
#[test]
fn a_new_zone_is_used_again_for_a_while() {
    assert!(is_lately(500.0, 500.0) && is_lately(500.0, 539.9));
    assert!(!is_lately(500.0, 540.0));
}
