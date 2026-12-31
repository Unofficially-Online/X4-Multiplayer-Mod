//! The goal of a way, and its last point. What was told of a ship and X4's search are X4's objects, and no test has those.
use x4::Address;

use super::goals::{COUNT, ON, OWN_ROOM, POSE, Point, ROOM, WORDS, laid, leads_to, pose_of, seen_from};
use super::told::Flight;

const SHIP: u64 = 0x27dd5;
const ZONE: u64 = 0x1d0ae;

/// X4's points of a way, with room for sixteen in the list itself.
#[repr(C, align(16))]
struct Way([u64; COUNT / 8 + 1]);

fn way(all: &[Point]) -> Way {
    let mut own = Way([0; COUNT / 8 + 1]);
    for (to, point) in own.0.chunks_exact_mut(WORDS).zip(all) {
        to.copy_from_slice(point);
    }
    own.0[ROOM / 8] = OWN_ROOM;
    own.0[COUNT / 8] = all.len() as u64;
    own
}

fn at(own: &mut Way) -> Address {
    Address::new(core::ptr::from_mut(own).expose_provenance())
}

/// The pilot flies after the ship: the last point hangs on it again, as X4 had it, and the points before stay.
#[test]
fn the_way_still_leads_to_the_ship() {
    let goal = laid([7; WORDS], SHIP, [0.0, 0.0, -300.0]);
    let stood = laid(goal, ZONE, [249.272, 98.36, 15_318.354]);
    let exit = laid([9; WORDS], ZONE, [0.0, 0.0, 15_317.0]);
    let mut own = way(&[exit, stood]);
    assert_eq!(leads_to(at(&mut own), &stood, &goal), Some(true));
    assert_eq!((&own.0[..WORDS], &own.0[WORDS..2 * WORDS]), (&exit[..], &goal[..]));
    // One that ends elsewhere in the same zone is left as it is, and where no way was found there is nothing to look at.
    let mut own = way(&[stood, exit]);
    assert_eq!(leads_to(at(&mut own), &stood, &goal), Some(false));
    assert_eq!(&own.0[WORDS..2 * WORDS], &exit[..]);
    assert_eq!(leads_to(at(&mut way(&[])), &stood, &goal), None);
}

/// More than sixteen points lie elsewhere, and the list says where.
#[test]
fn a_long_way_has_its_points_elsewhere() {
    let goal = laid([7; WORDS], SHIP, [0.0; 3]);
    let stood = laid(goal, ZONE, [1.0, 2.0, 3.0]);
    let mut far = [stood; 17];
    let mut own = way(&[]);
    own.0[0] = core::ptr::from_mut(&mut far).expose_provenance() as u64;
    (own.0[ROOM / 8], own.0[COUNT / 8]) = (32, 17);
    assert_eq!(leads_to(at(&mut own), &stood, &goal), Some(true));
    assert_eq!((far[15][ON], far[16][ON]), (ZONE, SHIP));
}

#[test]
fn a_point_says_where_it_is() {
    let own = laid([0; WORDS], ZONE, [1.5, -2.0, 15_317.0]);
    let mut pose = Flight::MIDDLE;
    pose[..3].copy_from_slice(&[1.5, -2.0, 15_317.0]);
    assert_eq!(pose_of(&own), pose);
    assert_eq!(own[POSE] as u32, 1.5_f32.to_bits());
}

/// A zone that is not turned, and one that is, a quarter to the right.
#[test]
fn a_zone_sees_a_place_from_where_it_lies() {
    let mut zone = Flight::MIDDLE;
    zone[..3].copy_from_slice(&[1000.0, 0.0, -500.0]);
    assert_eq!(seen_from(&zone, [1010.0, 5.0, -520.0]), [10.0, 5.0, -20.0]);
    zone[4..7].copy_from_slice(&[0.0, 0.0, -1.0]);
    zone[12..15].copy_from_slice(&[1.0, 0.0, 0.0]);
    assert_eq!(seen_from(&zone, [1010.0, 5.0, -520.0]), [20.0, 5.0, 10.0]);
}
