//! What the record of an action carries, and the action that is made of it.
use super::doings::{
    ACTS, ALARM, CARGO, COVER, DISTRESS, ENDS, GUARD_PLACE, GUARD_SECTOR, HOLD, LOCK_BOX, MONEY, Node, OWNER,
    Place, RESTORE, Told, act_of, can_do_without, is_an_objects, is_done, numbers, says_nothing, site_of,
};
use super::lacks::{STEP, lacking};

#[test]
fn a_record_says_what_stood_in_the_action() {
    let ware = Told { kind: 0x47, held: u64::MAX };
    let yes = Told { kind: 1, held: 1 };
    let none = Told::default();
    let own = numbers(0x2001, 0x6a2, [ware, yes, none, Told { kind: 0xff, held: 7 }], 1_200);
    assert_eq!((own[0], own[STEP]), (0x2001, 1_200));
    let (act, places) = act_of(&own).expect("an action of the table");
    assert_eq!((act.number, places), (0x6a2, [ware, yes, none, Told { kind: 0xff, held: 7 }]));
    // Marked as one that could not be done, it still says the same.
    let (act, same) = act_of(&lacking(&own)).expect("an action of the table");
    assert_eq!((act.number, same), (0x6a2, places));
    assert!(act_of(&numbers(1, 0x6a3, [none; 4], 1)).is_none());
}

#[test]
fn every_action_has_an_entry_and_room_for_its_places() {
    for act in &ACTS {
        assert!(site_of(act.number).is_some(), "{:x}", act.number);
        let mut node = Node::new(act.number);
        for &place in act.places {
            node.put(place, 1, 1); // stands in it, or this ends the test
        }
        // Its number stands where X4 reads it, and nothing was put over it.
        assert_eq!((node.0[0], node.0[1]), (0, u64::from(act.number)));
    }
    assert!(ACTS.iter().enumerate().all(|(i, act)| ACTS[..i].iter().all(|own| own.number != act.number)));
}

#[test]
fn a_value_and_a_mark_stand_where_x4_looks() {
    let mut node = Node::new(0x93f);
    node.put(Place::Asked(0x28), 0xa, 0x1234);
    node.put(Place::Fixed(0x38), 1, 1);
    assert_eq!(node.0[5..8], [0xa, 0x1234, 1]);
}

#[test]
fn an_owner_goes_by_the_name_of_the_faction() {
    // set_owner: the faction, and whether the ship only looks so; X4's kind of a faction fits the record.
    let faction = Told { kind: 0x49, held: 0x8000_0000_0000_0001 };
    let looks = Told { kind: 1, held: 1 };
    let own = numbers(0x2001, 0x91c, [faction, looks, Told::default(), Told::default()], 7);
    let (act, places) = act_of(&own).expect("an action of the table");
    assert_eq!((act.number, &places[..2]), (OWNER, &[faction, looks][..]));
    assert_ne!(site_of(OWNER), site_of(0x8fa));
}

#[test]
fn who_loses_its_cover_is_told_without_a_faction() {
    let own = numbers(0x2001, 0x881, [Told::default(); 4], 7);
    let (act, places) = act_of(&own).expect("an action of the table");
    assert_eq!((act.number, places), (COVER, [Told::default(); 4]));
    // X4 finds nothing where the faction stands, and takes the cover off.
    let mut node = Node::new(COVER);
    node.put(Place::Asked(0x28), 0xa, 0x2001);
    act.places.iter().for_each(|&place| node.put(place, places[0].kind, places[0].held));
    assert_eq!(node.0[5..9], [0xa, 0x2001, 0, 0]);
    assert!(site_of(COVER).is_some() && site_of(COVER) != site_of(OWNER));
}

#[test]
fn a_wreck_is_made_whole_with_so_much_of_its_hull() {
    // restore_object: how much of the hull, and all that hangs on it; the last one stands empty in X4's scripts.
    let (hull, all) = (Told { kind: 1, held: 1 }, Told { kind: 1, held: 1 });
    let own = numbers(0x2001, 0x85f, [hull, all, Told::default(), Told::default()], 7);
    let (act, places) = act_of(&own).expect("an action of the table");
    assert_eq!(act.number, RESTORE);
    let mut node = Node::new(RESTORE);
    node.put(Place::Asked(0x28), 0xa, 0x2001);
    act.places.iter().zip(places).for_each(|(&place, own)| node.put(place, own.kind, own.held));
    assert_eq!(node.0[5..13], [0xa, 0x2001, 1, 1, 1, 1, 0, 0]);
    assert!(ACTS.iter().all(|own| own.number == RESTORE || site_of(own.number) != site_of(RESTORE)));
}

#[test]
fn a_box_is_opened_by_the_ship_that_came_to_it() {
    let own = numbers(
        0x2001,
        0x7f2,
        [Told { kind: 0xa, held: 0x3002 }, Told { kind: 0, held: 0x4003 }, Told::default(), Told::default()],
        7,
    );
    let (act, places) = act_of(&own).expect("an action of the table");
    assert_eq!((act.number, places[0]), (LOCK_BOX, Told { kind: 0xa, held: 0x3002 }));
    // Where the box floats is told, but it is nothing of X4's action.
    assert_eq!((own[3], places[1].held), (0x4003, 0x4003));
    let mut node = Node::new(LOCK_BOX);
    node.put(Place::Asked(0x28), 0xa, 0x2001);
    act.places.iter().zip(places).for_each(|(&place, own)| node.put(place, own.kind, own.held));
    assert_eq!(node.0[5..11], [0xa, 0x2001, 0xa, 0x3002, 0, 0]);
    assert!(ACTS.iter().all(|own| own.number == LOCK_BOX || site_of(own.number) != site_of(LOCK_BOX)));
}

#[test]
fn a_wreck_is_held_once_on_every_pc() {
    let [yes, no, done] = [(1, 1), (1, 0), (0, 1)].map(|(kind, held)| Told { kind, held });
    let none = Told::default();
    let made = |stays| {
        let (act, places) =
            act_of(&numbers(0x2001, HOLD, [stays, done, none, none], 7)).expect("in the table");
        let mut node = Node::new(HOLD);
        node.put(Place::Asked(0x28), 0xa, 0x2001);
        act.places.iter().zip(places).for_each(|(&place, own)| node.put(place, own.kind, own.held));
        node.0
    };
    // The thing and the yes or no; that its owner has done it already is nothing of X4's action.
    assert_eq!(made(yes)[5..9], [0xa, 0x2001, 1, 0]);
    assert_eq!(made(no)[5..9], [0xa, 0x2001, 0, 0]);
    // In the owner's sector X4 did it at once there: only the others do the record.
    let [at_once, by_record] = [done, none].map(|mark| numbers(0x2001, HOLD, [yes, mark, none, none], 7));
    assert_eq!((is_done(&at_once, true), is_done(&at_once, false)), (true, false));
    assert!(!is_done(&by_record, true) && !is_done(&by_record, false));
    // The place of a box is no such mark.
    let place = Told { kind: 0, held: 0x4003 };
    assert!(!is_done(
        &numbers(0x2001, LOCK_BOX, [Told { kind: 0xa, held: 0x3002 }, place, none, none], 7),
        true
    ));
    assert!(ACTS.iter().all(|own| own.number == HOLD || site_of(own.number) != site_of(HOLD)));
}

#[test]
fn a_part_of_a_fleet_is_to_guard_a_gate() {
    let [group, gate, sector] =
        [(1, 3), (0xa, 0x3002), (0xa, 0x4003)].map(|(kind, held)| Told { kind, held });
    let made = |number, all| {
        let (act, places) = act_of(&numbers(0x2001, number, all, 7)).expect("an action of the table");
        let mut node = Node::new(number);
        node.put(Place::Asked(0x28), 0xa, 0x2001);
        act.places.iter().zip(places).for_each(|(&place, own)| node.put(place, own.kind, own.held));
        node.0
    };
    let own = made(GUARD_PLACE, [group, gate, sector, Told::default()]);
    assert_eq!(own[5..9], [0xa, 0x2001, 1, 3]);
    // X4's place: which kind of value it has and x, y and z are nothing; the object, and in whose space that is asked for.
    assert_eq!((&own[9..18], &own[18..22]), (&[0; 9][..], &[0xa, 0x3002, 0xa, 0x4003][..]));
    assert!(own[22..].iter().all(|&rest| rest == 0));
    let own = made(GUARD_SECTOR, [group, sector, Told::default(), Told::default()]);
    assert_eq!(own[5..12], [0xa, 0x2001, 1, 3, 0xa, 0x4003, 0]);
    assert_ne!(site_of(GUARD_PLACE), site_of(GUARD_SECTOR));
    // A place with a value, with x, y or z, or with dice is not told. What stands behind those marks is no part of them.
    assert!(is_an_objects([0, 0]) && is_an_objects([0xabcd_ef00_0000_0000, 5 << 32]));
    assert!([[1, 0], [3, 0], [1 << 32, 0], [0, 5]].into_iter().all(|marks| !is_an_objects(marks)));
}

#[test]
fn money_goes_from_a_faction_to_a_station_or_back() {
    // The record is about the station, whichever side it is; the action gets both sides as they were told.
    let (act, _) = act_of(&numbers(0x2001, MONEY, [Told::default(); 4], 7)).expect("an action of the table");
    let mut node = Node::new(MONEY);
    node.put(Place::Asked(0x28), 0xa, 0x2001);
    for (&place, (kind, held)) in act.places.iter().zip([(0x49, 5), (0xa, 0x2001), (6, 900)]) {
        node.put(place, kind, held);
    }
    assert_eq!(node.0[5..11], [0x49, 5, 0xa, 0x2001, 6, 900]);
}

#[test]
fn so_many_of_a_ware_go_into_the_pockets() {
    let (act, _) = act_of(&numbers(1, 0x680, [Told::default(); 4], 7)).expect("an action of the table");
    let mut node = Node::new(0x680);
    for (&place, (kind, held)) in act.places.iter().zip([(0x47, 0x5000), (1, 1), (1, 12)]) {
        node.put(place, kind, held);
    }
    // The ware, that the number is an exact one, and the number.
    assert_eq!((node.0[7], node.0[8], node.0[10], node.0[12], node.0[13]), (0x47, 0x5000, 1, 1, 12));
    assert_eq!(site_of(0x680), site_of(0x827));
}

/// The computer that trades for a player ends on every PC (b1-0557b-trade: its ship started on one PC alone).
#[test]
fn who_trades_for_a_player_ends_everywhere() {
    let quietly = Told { kind: 1, held: 0 };
    let own = numbers(0x9_2e2b, ENDS, [quietly, Told::default(), Told::default(), Told::default()], 7);
    let (act, places) = act_of(&own).expect("an action of the table");
    // Somebody is told by key, and it takes nothing from a ship that may be another player's by then.
    assert!(act.number == 0x71b && act.takes.is_none() && places[0] == quietly);
    let mut node = Node::new(ENDS);
    node.put(Place::Asked(0x28), 0xa, 0x1234);
    act.places.iter().zip(places).for_each(|(&place, own)| node.put(place, own.kind, own.held));
    assert_eq!((node.0[1], node.0[5], node.0[6], node.0[7]), (0x71b, 0xa, 0x1234, 0), "it does not blow up");
    // What destroys a whole group has the same entry in X4 and is none of these.
    assert!(ACTS.iter().all(|own| own.number == ENDS || site_of(own.number) != site_of(ENDS)));
}

/// The wares of a station that is taken down lie in its building place on every PC (hulls45-down: on the owner's alone).
#[test]
fn so_many_of_a_ware_go_into_a_building_place() {
    let told = [Told { kind: 0x47, held: 0x5151 }, Told { kind: 1, held: 1 }, Told { kind: 1, held: 608 }];
    let own = numbers(0xb0a0b, CARGO, [told[0], told[1], told[2], Told::default()], 7);
    let (act, places) = act_of(&own).expect("an action of the table");
    // A place gets something: whoever has it by then, the record is done, and X4 looks how much of it fits.
    assert!(act.number == 0x66f && act.takes.is_none() && places[..3] == told);
    let mut node = Node::new(CARGO);
    act.places.iter().zip(places).for_each(|(&place, own)| node.put(place, own.kind, own.held));
    assert_eq!((node.0[7], node.0[8], node.0[10], node.0[12], node.0[13]), (0x47, 0x5151, 1, 1, 608));
    // What takes wares out has the same entry in X4 and is none of these: X4 does it at once, on the owner's PC.
    assert!(ACTS.iter().all(|own| own.number != 0x815));
    assert!(site_of(CARGO).is_some() && site_of(0x815).is_none());
    assert!(ACTS.iter().all(|own| own.number == CARGO || site_of(own.number) != site_of(CARGO)));
}

#[test]
fn a_drone_calls_for_help_whoever_attacks() {
    let kind = Told { kind: 0x50, held: 0x5151 };
    let own = numbers(0x2001, DISTRESS, [kind, Told::default(), Told::default(), Told::default()], 7);
    let (act, places) = act_of(&own).expect("an action of the table");
    assert_eq!((act.number, places[0], places[1]), (0x7c9, kind, Told::default()));
    // Without its kind it is no drone; without an attacker it is one.
    let [kind, attacker] = *act.places else { panic!("two places") };
    assert!(!can_do_without(act, kind) && can_do_without(act, attacker));
    for act in ACTS.iter().filter(|act| act.number != DISTRESS) {
        assert!(act.places.iter().all(|&place| !can_do_without(act, place)), "{:x}", act.number);
    }
    let towers = site_of(0x7cb);
    assert!(site_of(DISTRESS).is_some() && site_of(DISTRESS) != towers);
}

/// A carrier that fights has its alarm on every PC (hl99-near: on its owner's alone, and five people came aboard there).
#[test]
fn an_alarm_is_raised_on_every_pc() {
    let [none, red] = [0, 3].map(|held| Told { kind: 1, held });
    let (act, places) = act_of(&numbers(0x2001, ALARM, [red, none, none, none], 7)).expect("in the table");
    let mut node = Node::new(ALARM);
    node.put(Place::Asked(0x28), 0xa, 0x2001);
    act.places.iter().zip(places).for_each(|(&place, own)| node.put(place, own.kind, own.held));
    // Whose it is, and the level: a number in the action itself.
    assert_eq!(node.0[5..9], [0xa, 0x2001, 3, 0]);
    assert!(ACTS.iter().all(|own| own.number == ALARM || site_of(own.number) != site_of(ALARM)));
    // It is so already: nothing to tell, unless a word is on its way that ends it. No level at all is nothing for X4.
    assert!(says_nothing(Some(3), 3, 0) && says_nothing(Some(3), 0, 1));
    assert!(!says_nothing(Some(3), 3, 1) && !says_nothing(Some(1), 3, 0) && !says_nothing(None, 3, 0));
}
