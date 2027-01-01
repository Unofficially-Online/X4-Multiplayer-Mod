//! The real ships of the mass traffic (`craft`).
use x4::Address;
use x4::data::highway_traffic_spawn_source::proposed::slot;
use x4::data::{class_id, component, zone};

use super::craft;

/// X4's list of what is to have a real ship, in a traffic: it forgets the ships that are gone, but not what X4 took for lost.
#[test]
fn a_traffic_forgets_ships_that_are_gone() {
    let mut nodes = [[0_usize; 10]; 3];
    let mut traffic = [0_usize; 0x2c0 / 8];
    let [low, own, high] = nodes.each_ref().map(|node| node.as_ptr() as usize);
    let end = traffic.as_ptr() as usize + 0x290;
    // Each with its parent, what is left and right of it, and its ship: the last one was lost before.
    for (node, [parent, left, right, ship]) in
        nodes.iter_mut().zip([[own, 0, 0, 71], [end, low, high, 72], [own, 0, 0, 73]])
    {
        (node[0], node[1], node[2], node[9]) = (parent, left, right, ship);
    }
    nodes[2][0x38 / 8] = 1;
    (traffic[0x290 / 8], traffic[0x298 / 8], traffic[0x2b0 / 8]) = (end, own, low);
    let at = Address::new(end - 0x290);
    assert_eq!(craft::forgets(at, |_| false), 0);
    assert_eq!(craft::forgets(at, |runtime| runtime > 71), 1);
    assert_eq!(craft::forgets(at, |runtime| runtime > 71), 0);
    let ships = [low, own, high].map(|node| Address::new(node + 0x48).load_plain::<usize>());
    assert_eq!(ships, [71, 0, 73]);
}

/// What a ship comes from tells the ones made for a tunnel, by the function that makes such a source anew; one that comes from
/// nothing X4 keeps is none, nor is one of any other source.
#[test]
fn a_ship_made_for_a_tunnel_is_known_by_its_source() {
    let mut table = [1_usize; slot::CLONE.0 as usize + 1];
    let mut source = [0_usize; 1];
    let mut ship = [0_usize; 0x3e8 / 8];
    let own = Address::new(ship.as_mut_ptr() as usize);
    let clone = Address::new(0x5b_fa10);
    assert!(!craft::is_made_anew_by(own, clone));
    source[0] = table.as_mut_ptr() as usize;
    ship[0x3e0 / 8] = source.as_mut_ptr() as usize;
    assert!(!craft::is_made_anew_by(own, clone));
    table[slot::CLONE.0 as usize] = clone.value();
    assert!(craft::is_made_anew_by(own, clone));
}

/// THE FAULT, by reading: a ship of the traffic keeps its source when a player gets it, so it ended with the traffic.
#[test]
fn a_ship_of_the_traffic_that_is_a_players_is_none_any_longer() {
    let mut source = [0_usize; 1];
    let mut ship = [0_usize; 0x3e8 / 8];
    let own = Address::new(ship.as_mut_ptr() as usize);
    let its = Address::new(0x2b9_71a0);
    assert!(!craft::is_still_from(own, its, |_| false), "it comes from nothing");
    ship[0x3e0 / 8] = source.as_mut_ptr() as usize;
    assert!(!craft::is_still_from(own, its, |_| false), "it comes from something else");
    source[0] = its.value();
    assert_eq!([false, true].map(|is_theirs| craft::is_still_from(own, its, |_| is_theirs)), [true, false]);
}

/// THE FAULT: X4 says of a wreck that it is no ship, so what was left of a ship only one PC had was nobody's when its sector
/// changed hands. A ship that stands is none, nor what never was a ship, nor the wreck of one all PCs had.
#[test]
fn what_is_left_of_a_ship_one_pc_had_is_found() {
    extern "C" fn no_ship(_: Address, _: i32) -> i32 {
        0
    }
    extern "C" fn was_a_ship(_: Address, class: i32) -> u8 {
        (class == class_id::proposed::SHIP as i32).into()
    }
    extern "C" fn was_none(_: Address, _: i32) -> u8 {
        0
    }
    type Was = extern "C" fn(Address, i32) -> u8;
    let is: extern "C" fn(Address, i32) -> i32 = no_ship;
    let is_left = |was: Was, mode: usize, is_alone: bool| {
        let mut table = [0_usize; component::slot::IS_CLASS.0 as usize + 1];
        table[component::slot::IS_CLASS.0 as usize] = is as usize;
        table[component::slot::IS_REAL_CLASS.0 as usize] = was as usize;
        let mut own = [0_usize; 0x78 / 8];
        (own[0], own[component::CREATION_MODE / 8]) = (table.as_ptr() as usize, mode);
        craft::is_left(Address::new(own.as_ptr() as usize), || is_alone)
    };
    assert!(is_left(was_a_ship, 1, true));
    assert!(!is_left(was_a_ship, 0, true), "it stands");
    assert!(!is_left(was_none, 1, true), "a station's part");
    assert!(!is_left(was_a_ship, 1, false), "all PCs have it");
}

/// X4 lets a ship out at the tunnel's end, and a player may claim one: neither ends as a sector opens. In the tunnel a ship hangs in
/// the highway's scene.
#[test]
fn a_tunnel_ship_that_is_outside_or_a_players_stays() {
    type Is = extern "C" fn(Address, i32) -> i32;
    extern "C" fn nothing(_: Address, _: i32) -> i32 {
        0
    }
    extern "C" fn a_zone(_: Address, class: i32) -> i32 {
        (class == zone::CLASS_ID).into()
    }
    extern "C" fn a_highway(_: Address, class: i32) -> i32 {
        (class == zone::CLASS_ID || class == class_id::proposed::HIGHWAY as i32).into()
    }
    let table = |is: Is| {
        let mut table = [0_usize; component::slot::IS_CLASS.0 as usize + 1];
        table[component::slot::IS_CLASS.0 as usize] = is as usize;
        table
    };
    let (none, zone, highway) = (table(nothing), table(a_zone), table(a_highway));
    let thing = |table: &[usize], parent: usize| {
        let mut own = [0_usize; 0x78 / 8];
        (own[0], own[component::PARENT.offset / 8]) = (table.as_ptr() as usize, parent);
        own
    };
    let at = |own: &[usize]| own.as_ptr() as usize;
    let (road, outside) = (thing(&highway, 0), thing(&zone, 0));
    let scene = thing(&none, at(&road));
    let goes = |parent: usize, is_theirs: bool| {
        let ship = thing(&none, parent);
        craft::goes_with_tunnel(Address::new(at(&ship)), |_| is_theirs)
    };
    assert!(goes(at(&scene), false) && goes(at(&road), false));
    assert!(!goes(at(&scene), true));
    assert!(!goes(at(&outside), false) && !goes(0, false));
}

/// From its hand-over on a sector has none of these ships, and no other sector is meant by that. Whether a zone's traffic is off
/// goes by the step number, which the library has from C: no test can ask for it.
#[test]
fn a_sector_that_was_handed_over_has_no_traffic() {
    craft::forget();
    craft::handed(5, &[]);
    assert_eq!([4, 5, 6].map(craft::rests), [false, true, false]);
    craft::forget();
    assert!(!craft::rests(5));
}
