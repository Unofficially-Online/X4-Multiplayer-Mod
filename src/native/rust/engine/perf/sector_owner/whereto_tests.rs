//! Tests of where a script puts a ship.
use x4::Cell;

use super::Decides;
use super::leave::{self, Leaving};
use super::whereto::{Goes, PATIENCE, REST, Told, by_name, by_number, gets_one, in_time, waited};

/// A rock field's zone gets a name when a ship goes into it, whichever PC works its sector out. One X4 made for a ship gets its
/// own, and in a sector that is everybody's no record would tell the name.
#[test]
fn a_zone_of_a_field_gets_a_name_for_a_ship() {
    let all = [Decides::Elsewhere, Decides::Here, Decides::Everyone];
    assert_eq!(all.map(|who| gets_one(who, true)), [true, true, false]);
    assert_eq!(all.map(|who| gets_one(who, false)), [false; 3]);
    // One made while the sector was everybody's has a shared number, but its name goes by a record as well.
    assert!(by_number(false, false) && !by_number(false, true) && !by_number(true, false));
}

/// A zone without a name waits for it, one the others lack is told, and one all have is where the ship goes.
#[test]
fn a_zone_all_have_is_told_by_its_name() {
    let never = || panic!("nothing is told");
    assert_eq!(by_name(None, |_| true, never), Goes::Waits);
    assert_eq!(by_name(Some(7), |key| key == 7, never), Goes::Into(7));
    let mut told = 0;
    let mut tell = |is_told: bool| {
        by_name(
            Some(7),
            |_| false,
            || {
                told += 1;
                is_told
            },
        )
    };
    assert_eq!([tell(true), tell(false)], [Goes::Waits; 2]);
    assert_eq!(told, 2);
}

/// Nobody waits for ever; what has its name by then goes all the same.
#[test]
fn a_ship_waits_so_long_and_no_longer() {
    assert_eq!(
        [PATIENCE, PATIENCE + 1].map(|steps| in_time(Goes::Waits, steps)),
        [Goes::Waits, Goes::Nowhere]
    );
    assert_eq!(in_time(Goes::Into(7), PATIENCE + 1), Goes::Into(7));
}

/// Until the zone has its name the crossing counts as one that is not told, so its sector does not open without the ship, but it
/// has no name to be told by. One that goes nowhere is none any longer, and the others keep their order.
/// Called at the end of `tests::a_ship_crosses_once`, for there is one list of crossings, and tests run side by side.
pub(super) fn a_crossing_gets_its_name_or_goes() {
    let unnamed = |ship: u64, zone: u64, step: u32| {
        let mut own = Leaving::NOTHING;
        own.set_key(0, ship);
        own.stands_by_number(zone, step);
        own
    };
    let mut plain = Leaving::NOTHING;
    plain.set_key(0, 11);
    plain.set_key(2, 0x99);
    for own in [unnamed(5, 0x2005, 40), plain, unnamed(6, 0x2006, 41), unnamed(7, 0x2007, 42)] {
        assert!(leave::keep(own));
    }
    let ships = |has_name: bool| {
        let mut all = [0; 4];
        let own = leave::untold().filter(|own| own.has_name() == has_name).map(|own| own.ship());
        all.iter_mut().zip(own).for_each(|(to, ship)| *to = ship);
        all
    };
    assert_eq!([ships(true), ships(false)], [[11, 0, 0, 0], [5, 6, 7, 0]]);
    let name = |zone, since| match (zone, since) {
        (0x2005, 40) => Goes::Into(0x77),
        (0x2006, 41) => Goes::Nowhere,
        (0x2007, 42) => Goes::Waits,
        other => panic!("{other:?} has a name"),
    };
    leave::name_targets(name, |ship| assert_eq!(ship, 6, "the one that goes nowhere"));
    assert_eq!([ships(true), ships(false)], [[5, 11, 0, 0], [7, 0, 0, 0]]);
    let mut named = Leaving::NOTHING;
    named.set_key(0, 5);
    named.set_key(2, 0x77);
    assert!(leave::untold().any(|own| own == named), "nothing of the number is left in it");
    [5, 7, 11].into_iter().for_each(leave::crossed);
    assert!(leave::untold().next().is_none());
}

/// A crossing waits from the first look on, each for itself; one nobody asked about for a while begins anew, and makes room.
#[test]
fn a_crossing_waits_for_the_record_of_its_zone() {
    let list = [const { Cell::new([0; 4]) }; 2];
    let look = |ship, zone, now| waited(&list, [ship, zone], now, false);
    assert_eq!([10, 11, 30].map(|now| look(5, 0x99, now)), [0, 1, 20].map(Told::Since));
    assert_eq!(look(5, 0x98, 30), Told::Since(0)); // another zone: X4 put it elsewhere
    assert_eq!(look(6, 0x99, 31), Told::Unsure);
    assert_eq!(waited(&list, [6, 0x99], 31, true), Told::Yes); // it needs no room
    assert_eq!([5, 6].map(|ship| look(ship, 0x99, 31 + REST)), [Told::Since(0); 2]);
}

/// The hand-over ends the note that a record told the zone. The ship at the border that saw it goes all the same.
#[test]
fn a_told_zone_counts_behind_the_hand_over() {
    let list = [const { Cell::new([0; 4]) }; 2];
    let look = |now, is_told| waited(&list, [5, 0x99], now, is_told);
    assert_eq!([look(10, false), look(25, true)], [Told::Since(0), Told::Yes]);
    assert_eq!([26, 60, 90].map(|now| look(now, false)), [Told::Yes; 3]);
    assert_eq!(look(91 + REST, false), Told::Since(0));
}
