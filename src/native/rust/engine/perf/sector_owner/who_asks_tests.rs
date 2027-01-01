//! Which of two bodies is asked whether they touch (`who_asks`).
use x4::Address;
use x4::data::collision_group_filter::proposed::MAY_MEET;
use x4::data::jolt_body::proposed::{COLLISION_GROUP, MOTION_TYPE};

use super::who_asks::{Rank, is_turned};

/// X4's filters (0xc6fa0): of a ship, of one on its way out of a yard and of a drone, of small traffic, of a missile.
const SHIP: u32 = 0x6_fffe;
const DRONE: u32 = 0x6_f0fe;
const TRAFFIC: u32 = 0x40e2;
const MISSILE: u32 = 0x80;
/// The groups of ships, of drones, of small traffic and of missiles.
const SHIPS: u32 = 8;
const DRONES: u32 = 9;
const SMALL: u32 = 10;
const MISSILES: u32 = 7;

/// A filter that lets these groups touch.
fn filter(groups: u32) -> [u32; 6] {
    let mut own = [0; 6];
    own[MAY_MEET / 4] = groups;
    own
}

/// A body with this filter, of this group, that can move or not, of the thing `whose`.
fn body(filter: &[u32; 6], group: u32, moves: u8, whose: u64) -> [u64; 0x20] {
    let mut own = [0; 0x20];
    own[COLLISION_GROUP / 8] = filter.as_ptr() as u64;
    own[COLLISION_GROUP / 8 + 1] = u64::from(group) | whose << 32;
    own[MOTION_TYPE / 8] = u64::from(moves) << (MOTION_TYPE % 8 * 8);
    own
}

/// The body that says whether the two touch, when X4 asks `one`: 0 or 1, its place in the order.
fn asked(one: (&[u64; 0x20], u64), other: (&[u64; 0x20], u64)) -> u64 {
    let at = |own: &[u64; 0x20]| Address::new(own.as_ptr() as usize);
    let rank = |own: Address| -> Rank { (0, if own == at(one.0) { one.1 } else { other.1 }, 0) };
    let word = |own| at(own).offset(COLLISION_GROUP);
    let filter = Address::new(one.0[COLLISION_GROUP / 8] as usize);
    if is_turned(filter, word(one.0), word(other.0), rank) == Some(true) { other.1 } else { one.1 }
}

/// A missile and a ship or a drone: the older one is asked, whichever comes first in the PC's own list.
#[test]
fn a_missile_goes_by_the_older_one() {
    let [ship, drone, missile] = [SHIP, DRONE, MISSILE].map(filter);
    for other in [&ship, &drone] {
        let [own, its] = [body(other, SHIPS, 2, 1), body(&missile, MISSILES, 1, 2)];
        assert_eq!([asked((&own, 0), (&its, 1)), asked((&its, 1), (&own, 0))], [0, 0]);
        assert_eq!([asked((&own, 1), (&its, 0)), asked((&its, 0), (&own, 1))], [0, 0]);
    }
}

/// A no counts, whoever says it and be it the older or the younger one, and the first or the second in the list.
#[test]
fn a_no_counts() {
    let [ship, drone, small] = [SHIP, DRONE, TRAFFIC].map(filter);
    let own = body(&ship, SHIPS, 2, 1);
    for its in [body(&drone, SHIPS, 2, 2), body(&drone, DRONES, 2, 2), body(&small, SMALL, 2, 2)] {
        assert_eq!([asked((&own, 0), (&its, 1)), asked((&its, 1), (&own, 0))], [1, 1]);
        assert_eq!([asked((&own, 1), (&its, 0)), asked((&its, 0), (&own, 1))], [0, 0]);
    }
}

/// Where both say the same X4's own order stays; where one of them cannot move as well, for that one is never asked; and
/// between two bodies of one thing, which never touch.
#[test]
fn else_it_is_as_x4_has_it() {
    let [ship, drone] = [SHIP, DRONE].map(filter);
    for (own, its) in [
        (body(&ship, SHIPS, 2, 1), body(&ship, SHIPS, 2, 2)),
        (body(&drone, SHIPS, 2, 1), body(&drone, SHIPS, 2, 2)),
        (body(&ship, SHIPS, 0, 1), body(&drone, SHIPS, 2, 2)),
        (body(&ship, SHIPS, 2, 1), body(&drone, SHIPS, 2, 1)),
    ] {
        assert_eq!([asked((&own, 0), (&its, 1)), asked((&its, 1), (&own, 0))], [0, 1]);
    }
}

/// A ray has a word of its own, in no body: X4 answers, whichever of the two is asked, and whatever lies beside that word.
#[test]
fn a_ray_is_no_body() {
    let [ship, big, ray] = [SHIP, 0x7_fffe, 0x7_bfde].map(filter);
    for (own, its) in [
        (body(&ray, MISSILES, 2, u32::MAX.into()), body(&big, 14, 2, 2)),
        (body(&ray, MISSILES, 0, u32::MAX.into()), body(&big, 14, 2, 2)),
        (body(&ray, MISSILES, 2, u32::MAX.into()), body(&ship, SHIPS, 2, 2)),
    ] {
        assert_eq!([asked((&own, 1), (&its, 0)), asked((&its, 0), (&own, 1))], [1, 0]);
    }
}
