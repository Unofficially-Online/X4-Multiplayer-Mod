//! Tests of the things ships reserve before they take them.
use super::doings::{OWNER, Told, act_of, numbers};
use super::lacks::is_lacking;
use super::leave::{self, Leaving};
use super::reserved::{OnTheWay, belonging_to, ends, is_marked, marked};
use x4::Address;
use x4::data::object::TRUE_OWNER;

/// The owner does a record again only when nothing newer about the same thing comes behind it.
#[test]
fn the_newest_record_counts() {
    let on_the_way = OnTheWay::<4>::new();
    [7, 8, 7].into_iter().for_each(|key| on_the_way.goes(key, 0));
    assert_eq!([7, 8, 7].map(|key| on_the_way.comes(key, 0)), [false, true, true]);
    assert!(on_the_way.comes(7, 0), "none is on its way any longer");
}

/// Until a record is done a thing is on the others whose it was before the script's line, and then whose that record says.
#[test]
fn whose_a_thing_is_on_the_others() {
    let (nobody, player, pirates) = (0, 11, 12);
    let on_the_way = OnTheWay::<2>::new();
    assert_eq!(on_the_way.theirs(7), None);
    on_the_way.goes(7, nobody); // a ship of the player's reserves it,
    on_the_way.goes(7, player); // lets it go,
    on_the_way.goes(7, nobody); // and a pirate gets it
    assert_eq!([7, 8, 0].map(|key| on_the_way.theirs(key)), [Some(nobody), None, None]);
    assert!(!on_the_way.comes(7, player));
    assert_eq!(on_the_way.theirs(7), Some(player));
    assert!(!on_the_way.comes(7, nobody));
    assert_eq!(on_the_way.theirs(7), Some(nobody));
    assert!(on_the_way.comes(7, pirates));
    assert_eq!(on_the_way.theirs(7), None, "all have it alike");
}

/// THE FAULT, by what shipped81 did in step 6,631: a crate that was the player's on one PC some steps before the others was known
/// to the player there in the record's step, whatever that took back. X4 asks its owner first (`IS_KNOWN_TO`).
#[test]
fn a_record_finds_a_reserved_crate_as_the_others_have_it() {
    let mut room = [0_usize; 0x100];
    let thing = Address::new(room.as_mut_ptr().expose_provenance());
    let owner = thing.offset(TRUE_OWNER);
    let [player, pirates] = [0x10_000, 0x20_000].map(Address::new);
    let is_known = || owner.load_plain::<Address>() == player;
    owner.store_plain::<Address>(player);
    assert!(is_known(), "the script's line has given it to the player");
    assert!(!belonging_to(thing, Address::NULL, is_known), "nobody's, as on the others");
    assert!(is_known(), "and the player's again behind the record");
    // Who gets it meanwhile keeps it.
    belonging_to(thing, Address::NULL, || owner.store_plain::<Address>(pirates));
    assert_eq!(owner.load_plain::<Address>(), pirates);
}

/// Both records about who knows a thing are done so.
#[test]
fn who_knows_a_thing_is_asked_as_on_the_others() {
    let own = include_str!("known.rs");
    assert_eq!(own.matches("reserved::as_others(key, || learn").count(), 2);
}

/// More things than there is room for: those without a place count as the newest, and a place that is free again is used.
#[test]
fn a_thing_without_a_place_counts() {
    let on_the_way = OnTheWay::<2>::new();
    [1, 2, 3, 3].into_iter().for_each(|key| on_the_way.goes(key, 0));
    assert_eq!(on_the_way.theirs(3), None);
    assert!(on_the_way.comes(3, 0) && on_the_way.comes(1, 0));
    [4, 4].into_iter().for_each(|key| on_the_way.goes(key, 0));
    assert_eq!([4, 4, 2].map(|key| on_the_way.comes(key, 0)), [false, true, true]);
}

/// The mark leaves the action, its places and what makes it a record of its own as they are.
#[test]
fn a_marked_record_says_the_same() {
    let faction = Told { kind: 0x49, held: u64::MAX };
    let own = numbers(0x2001, OWNER, [faction, Told { kind: 0xff, held: 1 }, faction, faction], 7);
    let (act, places) = act_of(&marked(own)).expect("an action of the table");
    assert_eq!((act.number, places[0], places[3]), (OWNER, faction, faction));
    assert!(is_marked(&marked(own)) && !is_marked(&own) && !is_lacking(&marked(own)));
}

/// THE FAULT, by what near34-wheelred-b did in step 2,710: a rock got an owner on one PC between the word of its end and that end.
/// From that word on until X4 has done it nobody gets it; another thing is given away as ever.
#[test]
fn what_ends_is_not_given_away() {
    assert!(!ends(8_101, 2_700));
    let mut death = Leaving::NOTHING;
    death.set_key(0, 8_101);
    death.0[42] = 8;
    assert!(leave::keep(death));
    assert!(ends(8_101, 2_700) && !ends(8_102, 2_700), "the one whose end is told");
    leave::died(8_101);
    leave::note_killed(8_101, 5, 2_709, true);
    let is_ending = [2_708, 2_709, 2_710, 2_711].map(|tick| ends(8_101, tick));
    assert_eq!(is_ending, [false, true, true, false], "X4 does it in the record's step or the next one");
}

/// It is asked before anything is told of the thing, and before X4 gives it away.
#[test]
fn the_end_is_asked_for_first() {
    let own = include_str!("doings.rs");
    let [asked, told] = ["reserved::stays(", "reserved::tell("].map(|place| own.find(place));
    assert!(asked.is_some() && asked < told);
}
