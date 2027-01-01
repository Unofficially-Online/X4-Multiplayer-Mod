//! Which scripts go on without a ship's order, and which properties are told.
use x4::Address;
use x4::data::script_property_number::proposed as property;
use x4::data::{value, value_text};

use super::asked::{
    ATTACKED, CALLED, CHANGES, TAKES_DOWN, TOGETHER, VOLLEYS, WING, goes_alone, goes_without, is_kept_there,
    is_note, is_of_orders, is_of_people, is_told, is_turn, seen,
};
use super::firsts::NAME;
use super::values;
use super::wing_notes::{DISTANCE, GROUPS, TURN, is_group, stays};

/// `text` as a script's name.
fn name(text: &str) -> [u8; NAME] {
    let mut name = [0; NAME];
    name[..text.len()].copy_from_slice(text.as_bytes());
    name
}

/// Those of the list do, by their whole name. `lib.recall.subordinates` starts another script on a ship without an
/// order, and `order.assist` would follow one whose orders repeat: they get the true one.
#[test]
fn only_those_of_the_list_go_alone() {
    assert!(TOGETHER.iter().all(|own| own.len() < NAME && goes_alone(&name(own))));
    for own in ["", "order", "move", "move.gate.", "order.dock", "order.assist", "lib.recall.subordinates"] {
        assert!(!goes_alone(&name(own)), "{own}");
    }
}

/// The script of an attack asks for its leader's order: it goes alone. Those it calls, which ask for the orders of the ships that
/// follow their own, do not.
#[test]
fn a_wing_man_at_an_attack_does_not_hear_of_its_leaders_next_enemy() {
    assert!(goes_alone(&name("order.fight.attack.object")));
    for own in ["order.fight.attack", "order.fight.attack.object.", "fight.attack.object.capital"] {
        assert!(!goes_alone(&name(own)), "{own}");
    }
}

/// A mission script gets no order, not the next one either, and not the list of them.
#[test]
fn a_ships_orders_are_one_order_or_all() {
    assert!([property::ORDER, property::NEXT_ORDER, property::ORDERS].into_iter().all(is_of_orders));
    assert!(![0, property::ZONE, property::ORDER + 1, u32::MAX].into_iter().any(is_of_orders));
}

/// Every part of the script that keeps what people do goes on without them at work too, and no other script.
#[test]
fn what_people_do_goes_by_the_scripts_name() {
    assert!(
        ["NPC_State_Machines.Can_Reserve", "NPC_State_Machines."]
            .into_iter()
            .all(|own| is_of_people(&name(own)))
    );
    for own in ["", "NPC_State_Machines", "NPC_Instantiation.Start", "Encounters.NPC_State_Machines."] {
        assert!(!is_of_people(&name(own)), "{own}");
    }
}

/// So does the one that sends the ships away from a station that is taken down, whose name is longer than what is kept of it.
#[test]
fn who_sends_ships_away_goes_without_their_orders() {
    let whole = b"FactionLogic_Economy.Remove_Factory_EvacStart";
    assert!(goes_without(&whole[..NAME]) && TAKES_DOWN.len() <= NAME);
    assert!(goes_without(&name("NPC_State_Machines.Can_Reserve")));
    for own in ["", "FactionLogic_Economy.Request", "FactionLogic.Remove_Factory"] {
        assert!(!goes_without(&name(own)), "{own}");
    }
}

/// Only the script that keeps the turns goes without a station's officers, and only without those two. Who asks for
/// something else is not asked for its name.
#[test]
fn only_the_turns_go_without_officers() {
    assert!([0x11b, 0x516].into_iter().all(|own| is_turn(own, || name("trade.find.commander"))));
    for own in ["", "trade.find", "trade.find.commander.", "trade.station", "order.trade.find"] {
        assert!(!is_turn(0x11b, || name(own)), "{own}");
    }
    assert!(!is_turn(property::ORDER, || unreachable!("not one of the officers")));
}

/// Nobody outside hears that a ship in an owned sector is changing its zone. What it is and where, X4 answers.
#[test]
fn no_ship_is_changing_its_zone_for_those_outside() {
    let own = [u64::from(value::proposed::TYPE_PROPERTY), u64::from(CHANGES)];
    let asked = Address::new(own.as_ptr() as usize);
    assert_eq!(seen(0x40, CHANGES, asked), 0);
    assert_eq!(seen(0x40, property::ZONE, asked), 0x40);
}

/// What X4 reads from a ship's movement controller about its formation, each once, and nothing that is told.
#[test]
fn a_wing_is_asked_for_in_nine_ways() {
    let once = |own: &u32| WING.iter().filter(|&other| other == own).count() == 1;
    assert!(WING.iter().all(once) && !WING.iter().any(|&own| is_told(own) || own == CHANGES));
    let own = [u64::from(value::proposed::TYPE_PROPERTY), u64::from(WING[0])];
    assert_eq!(seen(0, WING[0], Address::new(own.as_ptr() as usize)), 0);
}

/// Where a ship is and what it hangs on is told; its order is not.
#[test]
fn what_is_told_is_not_counted() {
    assert!(
        [property::POSITION, property::DISTANCE_TO, property::ZONE, property::DOCK].into_iter().all(is_told)
    );
    assert!(![property::ORDER, property::NEXT_ORDER, 0, u32::MAX].into_iter().any(is_told));
}

/// What a pilot attacks, that it has been called to, how long its volleys wait, how far its wing flies and who is in it are known
/// by their whole names, and only by their names. (THE FAULT, twice: the call was not among them, so who called for help outside
/// took each PC's copy; and the wait was not, so a large ship outside took its leader's from one PC's officer.)
#[test]
fn a_target_is_known_by_its_name() {
    const AT: usize = value_text::proposed::TEXT / size_of::<u64>();
    let asked = |kind: u32, name: &[u8]| {
        let mut text = [0_u64; AT + 4];
        text[AT..].copy_from_slice(&values::string(name));
        let mut own = [0_u64; 2];
        own[0] = u64::from(kind);
        own[value::SCRIPT_VALUE_PAYLOAD / size_of::<u64>()] = text.as_ptr() as u64;
        let own = Address::new(own.as_ptr() as usize);
        let single = [ATTACKED, CALLED, VOLLEYS, DISTANCE, TURN];
        let is_one = single.iter().any(|name| is_note(own, name)) || is_group(own);
        assert_eq!(is_kept_there(own), is_one);
        // THE FAULT: a script we ended took its ship out of the leader's group, and the leader was not made anew behind it.
        let is_wings = is_one && ![ATTACKED, CALLED, VOLLEYS, TURN].contains(&name);
        assert_eq!([stays(true, own), stays(false, own)], [is_wings, false]);
        is_kept_there(own)
    };
    let all = [ATTACKED, CALLED, VOLLEYS, DISTANCE, TURN, GROUPS[0], GROUPS[1]];
    assert!(all.into_iter().all(|own| asked(value::proposed::TYPE_TEXT, own)));
    assert!(!all.into_iter().any(|own| asked(value::proposed::TYPE_PROPERTY, own)));
    for other in
        [&b""[..], b"$attacktargets", b"attacktarget", b"$escortgroups", b"$fleetcmdr", b"$goattack2"]
    {
        assert!(!asked(value::proposed::TYPE_TEXT, other));
    }
}
