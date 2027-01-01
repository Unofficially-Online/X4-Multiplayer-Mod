//! Tests of what X4 tells a player of a fight or a thing of theirs.
extern crate std;

use x4::Address;
use x4::data::{component, script_event_handler, value, value_text};

use super::attention_tests::thing;
use super::events::{FIRST, VALUES};
use super::events_tests::stays;
use super::region_things::is_of_a_rock;
use super::theirs::{
    IS_OFF, SHIP_HIT, STOPS, asks, docks_a_copy, done_in, is_a_scenarios, is_deal, is_deed, is_drive, is_leaks, is_work, lands, of_deal,
    place_of, says_off, signals, victim_of,
};
use super::trade::sector_of;
use super::values::{self, VALUE};
use super::{Decides, asked};

/// The ten kinds, and none beside them: a claim may be a click, and what the player is or does at a place is told as before.
#[test]
fn ten_kinds_are_deeds() {
    let deeds = (0x480..0x600).filter(|&kind| is_deed(kind));
    assert!(deeds.eq([0x4ba, 0x4bb, 0x4bc, 0x4be, 0x4bf, 0x4c0, 0x4c1, 0x4c2, 0x4c3, 0x4c5]));
}

/// The ten kinds of what is built and made, and four more: none of them is a deed, a deal or a drive.
#[test]
fn fourteen_kinds_are_works() {
    let works: std::vec::Vec<u32> = (0..0x1000).filter(|&kind| is_work(kind)).collect();
    assert_eq!(works[..10], [0x544, 0x545, 0x546, 0x547, 0x548, 0x549, 0x54a, 0x54b, 0x54c, 0x54d]);
    assert_eq!(works[10..], [0x5ed, 0x5ff, 0x60e, 0x60f]);
    assert!(!works.iter().any(|&kind| is_deed(kind) || is_deal(kind) || is_drive(kind)));
}

/// THE FAULT: X4 leaves the first value empty, so the player's own place decided. The module that has made something is in the
/// second, and where a crew is hired the ship is in the third, behind the people.
#[test]
fn a_work_is_where_its_thing_is() {
    for keyword in [0x545, 0x54c, 0x5ed, 0x60f] {
        assert_eq!(place(keyword, [0, 9, 0, 0]), Some(9));
    }
    assert_eq!(place_of(0x5ff, |n| (n == 2).then_some(7)), Some(7));
}

/// The mode, the four kinds of the boost, the four of the travel drive and the autopilot's two are the player's own, and no
/// deed is one of them. THE FAULT: the autopilot's were everybody's, and one PC alone heard that it was off.
#[test]
fn eleven_kinds_are_drives() {
    let drives = (0x480..0x600).filter(|&kind| is_drive(kind));
    assert!(drives.eq([0x4fa, 0x58a, 0x58b, 0x58c, 0x58d, 0x59b, 0x59c, 0x5e0, 0x5e1, 0x5e2, 0x5e3]));
    assert!(!(0..0x1000).any(|kind| is_drive(kind) && (is_deed(kind) || is_deal(kind))));
}

/// THE FAULT, by what the round on 0.29.9.3 did in 41,565: the word that a player has opened a leak was heard by the scripts of the
/// one PC that scans for that player. All four words of that scan are the player's own, and nothing else has one of them.
#[test]
fn four_kinds_are_a_leaks() {
    let leaks = (0..0x1000).filter(|&kind| is_leaks(kind));
    assert!(leaks.clone().eq([0x5e4, 0x5e5, 0x5e6, 0x5e7]));
    assert!(!leaks.clone().any(|kind| is_deed(kind) || is_deal(kind) || is_drive(kind) || is_work(kind)));
}

/// A script, with room for what X4 has in a mission script, hears the event `keyword` about somebody, with the value of type
/// `kind` that says `word`.
pub(super) fn hears(keyword: u32, kind: u32, word: &[u8]) -> Address {
    const AT: usize = value_text::proposed::TEXT / size_of::<u64>();
    let mut text = [0; AT + 4];
    text[AT..].copy_from_slice(&values::string(word));
    const ROOM: usize = 0x80;
    const { assert!(FIRST + VALUES * VALUE <= ROOM * 8) };
    let script = stays(&[0; ROOM]);
    script.offset(script_event_handler::EVENT_ID).store_plain::<u32>(keyword);
    script.offset(FIRST).store_plain::<u32>(value::TYPE_COMPONENT);
    script.offset(FIRST + VALUE).store_plain::<u32>(kind);
    let says = stays(&text).value() as u64;
    script.offset(FIRST + VALUE + value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(says);
    script
}

/// THE FAULT, by what find42f-ap did at step 2,915: the word to the ship's computer that the autopilot is off was heard by the
/// scripts of the one PC whose copy was on until the press. It is known by the whole word, in a signal, and by nothing else.
#[test]
fn the_word_to_the_computer_is_the_autopilots() {
    const SIGNAL: u32 = 0x580;
    let text = value::proposed::TYPE_TEXT;
    assert!(says_off(hears(SIGNAL, text, IS_OFF)));
    assert!(!is_drive(SIGNAL), "no other signal is meant");
    for other in [&b"autopilot_engaged"[..], b"autopilot_disengageD", b"autopilotfailed_docked"] {
        let script = hears(SIGNAL, text, other);
        assert!(asked::is_note(script.offset(FIRST + VALUE), other) && !says_off(script));
    }
    assert!(!says_off(hears(0x599, text, IS_OFF)), "a menu's word");
    assert!(!says_off(hears(SIGNAL, value::TYPE_COMPONENT, IS_OFF)), "a thing, no text");
}

/// THE FAULT, by what stays1-0562 did in 2,699: the word that ends an activity, said as a copy was put into its dock, was heard by
/// one PC's scripts alone. It is known by the whole word, and asked for only while the copy is put there.
#[test]
fn the_end_of_an_activity_is_known_while_a_copy_lands() {
    let text = value::proposed::TYPE_TEXT;
    assert!(signals(hears(0x580, text, STOPS), STOPS) && !says_off(hears(0x580, text, STOPS)));
    assert!(!signals(hears(0x580, text, b"startactivity"), STOPS));
    assert!(!signals(hears(0x599, text, STOPS), STOPS), "a menu's word");
    assert_eq!((lands(), docks_a_copy(3, lands), lands()), (None, Some(3), None));
}

/// THE FAULT: whoever only carries a record out heard of a player's drive or mode at once, the owner's PC did not. Whose it is
/// is asked while a record is done, and not in what is the sector's own work, which nobody outside hears of. Off: as before.
#[test]
fn a_record_does_not_make_a_drive_everybodys() {
    assert!(asks(true, false, true));
    assert!(!asks(true, true, true));
    assert!(!asks(false, false, true));
    assert!(!asks(false, true, true));
    assert!(!asks(true, false, false));
}

/// The sector of a deed whose four values lie in `sectors`, 0: in none.
fn place(keyword: u32, sectors: [u64; 4]) -> Option<u64> {
    place_of(keyword, |n| Some(sectors[n]))
}

/// A missile hits when its shooter is through the gate: whoever works out the victim's sector tells it. A victim that lies
/// nowhere any more leaves it to the shooter.
#[test]
fn the_victim_says_where_not_the_shooter() {
    for keyword in [0x4bc, 0x4bf] {
        assert_eq!(place(keyword, [0, 7, 9, 0]), Some(9));
        assert_eq!(place(keyword, [0, 7, 0, 0]), Some(7));
    }
    // these name the victim first
    for keyword in [0x4ba, 0x4bb, 0x4be, 0x4c5] {
        assert_eq!(place(keyword, [0, 9, 7, 0]), Some(9));
    }
}

/// THE FAULT, by what volley438-0594 did from step 1,956 on: a copy's missile burst at a player's ship in a sector of another PC,
/// and nothing said where that was. The ship that was hit says it, and never the shooter or the missile, wherever those are.
#[test]
fn a_hit_on_a_players_ship_is_where_the_ship_is() {
    let done = |sectors: [u64; 4]| done_in(SHIP_HIT, |n| Some(sectors[n]));
    assert_eq!(done([0, 9, 7, 9]), Some(9), "the shooter is through a gate");
    assert_eq!(done([0, 9, 0, 9]), Some(9), "nobody shot it");
    assert_eq!(done([0; 4]), None, "nowhere: the player's sector decides, as before");
    assert_eq!(done_in(0x4c4, |_| Some(9)), None, "X4 names the attacked thing first there");
}

/// THE FAULT, by what mine2-0591 did from step 1,361 on: a player's hits on a crystal were told by a name that only their own PC has a
/// thing for. What was hit is known in all four kinds that tell of a hit or an end, and the shooter is never taken for it.
#[test]
fn what_was_hit_is_known() {
    let named = |own: [u64; 4]| move |n: usize| Some(own[n]);
    for keyword in [0x4bc, 0x4bf] {
        assert_eq!(victim_of(keyword, named([0, 7, 9, 5])), Some(9));
        assert_eq!(victim_of(keyword, named([0, 7, 0, 5])), None, "the shooter, and what it shot with");
    }
    for keyword in [0x4ba, 0x4c5] {
        assert_eq!(victim_of(keyword, named([0, 9, 5, 0])), Some(9));
        assert_eq!(victim_of(keyword, named([9, 5, 0, 0])), Some(9));
        assert_eq!(victim_of(keyword, |_| None), None);
    }
    // whose own ship was hit or is lost, what was mined, dropped or paid, and what is no deed
    let others = (0..0x1000).filter(|kind| ![0x4ba, 0x4bc, 0x4bf, 0x4c5].contains(kind));
    assert!(others.into_iter().all(|kind| victim_of(kind, named([1, 2, 3, 4])).is_none()));
}

/// What of X4's kinds of things the made up ones are: rocks,
extern "C" fn is_a_rock(_: Address, class: i32) -> i32 {
    (class == 4).into()
}

/// lockboxes,
extern "C" fn is_a_lockbox(_: Address, class: i32) -> i32 {
    (class == 0x3f).into()
}

/// and anything else.
extern "C" fn is_no_rock(_: Address, _: i32) -> i32 {
    0
}

/// A rock is known by its class, and what hangs on it by its rock: a crystal on a rock that came with the save has no name by its
/// place. A lock hangs on its box, and the box may hang on a rock: whoever opens it is to hear of it.
#[test]
fn what_hangs_on_a_rock_is_known_by_the_rock() {
    let on = |over: Address, is_class| {
        let own = thing(is_class, 0, &[]);
        own.offset(component::PARENT.offset).store_plain::<Address>(over);
        own
    };
    let space = thing(is_no_rock, 0, &[]);
    let rock = on(space, is_a_rock);
    assert!(is_of_a_rock(rock) && is_of_a_rock(on(rock, is_no_rock)));
    let ship = on(space, is_no_rock);
    assert!(
        !is_of_a_rock(ship)
            && !is_of_a_rock(on(ship, is_no_rock))
            && !is_of_a_rock(on(Address::NULL, is_no_rock))
    );
    for over in [space, rock] {
        assert!(!is_of_a_rock(on(on(over, is_a_lockbox), is_no_rock)));
    }
}

/// The lesson in mining and the mining contest go on for what is done to a rock, and hear of it; the two scripts that parted the
/// worlds do not.
#[test]
fn a_scenario_hears_of_rocks() {
    for name in ["Scenario_Tutorials.MiningNode", "Scenario_Mining_LIB.Asteroids"] {
        assert!(is_a_scenarios(name.as_bytes()));
    }
    for name in ["Notifications.PlayerAttacks", "Notifications.PlayerOwnedShipAttacks", "Scenario", ""] {
        assert!(!is_a_scenarios(name.as_bytes()));
    }
}

/// Without a thing that lies in a sector the player's own decides.
#[test]
fn nothing_in_a_sector_says_nothing() {
    assert_eq!(place(0x4bc, [0; 4]), None);
    assert_eq!(place_of(0x4c2, |_| None), None);
    assert_eq!(place(0x4c2, [5, 0, 0, 0]), Some(5));
}

/// The three kinds that name a deal and nothing else are no deeds, and there is no fourth.
#[test]
fn three_kinds_name_a_deal() {
    let deals = (0x480..0x600).filter(|&kind| is_deal(kind));
    assert!(deals.eq([0x4f1, 0x4f2, 0x4f3]));
    assert!((0x4f1..=0x4f3).all(|kind| !is_deed(kind)));
}

/// A deal is where its station is, whichever side that is and wherever the ship is by now; between two ships where the first of
/// them is that is anywhere.
#[test]
fn a_deal_is_where_its_station_is() {
    assert_eq!([sector_of([(false, 7), (true, 9)]), sector_of([(true, 9), (false, 7)])], [Some(7); 2]);
    assert_eq!(sector_of([(false, 0), (true, 9)]), Some(9));
    assert_eq!([sector_of([(true, 9), (true, 7)]), sector_of([(true, 0), (true, 7)])], [Some(9), Some(7)]);
    assert_eq!(sector_of([(true, 0), (false, 0)]), None);
}

/// A deal that is nowhere is no PC's, and never everybody's: only the one that worked it out has the event. Else its sector says.
#[test]
fn a_deal_that_is_nowhere_is_nobodys() {
    assert!(of_deal(None, |key| (Decides::Everyone, key)) == (Decides::Elsewhere, 0));
    assert!(of_deal(Some(7), |key| (Decides::Everyone, key)) == (Decides::Everyone, 7));
    assert!(of_deal(Some(9), |key| (Decides::Here, key)) == (Decides::Here, 9));
}
