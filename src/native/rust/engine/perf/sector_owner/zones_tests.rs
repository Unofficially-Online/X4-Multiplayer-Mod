//! Tests of the zones another PC has: which were there when it got the sector, and what is remembered.
use x4::Address;

use super::zones::{
    Again, CHECKS, ENDED_EVENT, GO_MOST, Last, Lately, REFRESHES, ahead, is_full, is_going, is_let_go,
    keep_old, passes, since_of, then, waits, was_there,
};
use super::{Decides, leave};

/// An object of the save was there; one made since is known by the step in its key.
#[test]
fn a_zone_made_after_the_sector_got_its_owner_was_not_there() {
    let made_in = |step: u64| 1 << 63 | step << 40 | 0x12_3456;
    assert!(was_there(0x3f8e4, 910));
    assert!(was_there(made_in(909), 910) && was_there(made_in(910), 910));
    assert!(!was_there(made_in(911), 910));
}

/// The owner's first reading: the others have what was there before the step the sector got its owner in, nothing newer.
#[test]
fn what_was_made_since_is_new_to_the_others() {
    let made_in = |step: u64| 1 << 63 | step << 40 | 0x12_3456;
    let keys = [0x787fe, 0x3f8e4_0000, made_in(1_128), made_in(1_129), made_in(1_200)];
    let mut sums = [0u8; 5 * 24];
    for (i, key) in keys.iter().enumerate() {
        sums[i * 24..i * 24 + 8].copy_from_slice(&key.to_le_bytes());
        sums[i * 24 + 8..i * 24 + 24].fill(i as u8 + 1);
    }
    let before = sums;
    assert_eq!(keep_old(&mut sums, 1_129), 3 * 24);
    assert_eq!(sums[..3 * 24], before[..3 * 24]);
    // One in the middle goes, and the next ones close up.
    sums = before;
    sums[24..32].copy_from_slice(&made_in(1_300).to_le_bytes());
    assert_eq!(keep_old(&mut sums, 1_201), 4 * 24);
    assert_eq!(sums[24..4 * 24], before[2 * 24..]);
    assert_eq!(keep_old(&mut [], 1_129), 0);
}

/// The first checks come within a minute and the ships' flight within ten seconds, each at a time of its own.
#[test]
fn no_two_objects_have_their_turn_at_one_time() {
    let spread = |again: &Again, until: f64| {
        let mut last = [0.0; 64];
        for (i, own) in last.iter_mut().enumerate() {
            *own = again.first_of(1 << 63 | 910 << 40 | i as u64);
            assert!((1.0..=until).contains(own));
        }
        last.sort_by(f64::total_cmp);
        assert!(last.windows(2).all(|two| two[0] < two[1]));
        assert!(last[0] < until / 6.0 && last[63] > until / 1.2, "they are spread");
    };
    spread(&CHECKS, 60.0);
    spread(&REFRESHES, 10.0);
}

/// One that comes again has its new time, one that goes leaves its place, and when all are taken the first makes room.
#[test]
fn the_last_zones_are_remembered() {
    let last = Last::<2>::new();
    assert_eq!((last.time_of(0), last.time_of(7)), (None, None));
    assert!(last.add(7, 1.0) && last.add(8, 2.0) && last.add(7, 3.0));
    assert_eq!((last.time_of(7), last.time_of(8)), (Some(3.0), Some(2.0)));
    last.remove(8);
    last.remove(8);
    assert!(last.add(9, 4.0));
    assert_eq!((last.time_of(7), last.time_of(8), last.time_of(9)), (Some(3.0), None, Some(4.0)));
    assert!(!last.add(10, 5.0));
    assert_eq!((last.time_of(7), last.time_of(9), last.time_of(10)), (None, Some(4.0), Some(5.0)));
}

/// THE FAULT (loop3-0562-newborn): the list was full, and a zone lost its place that was still here. What is gone goes first.
#[test]
fn a_full_list_has_room_when_some_are_gone() {
    let last = Last::<3>::new();
    assert_eq!(last.taken(), 0);
    assert!((1..4).all(|own| last.add(own, 0.0)));
    assert_eq!(last.taken(), 3);
    last.keep(|own| own != 2);
    assert_eq!(last.taken(), 2);
    assert!(last.add(4, 1.0));
    assert!([1, 3, 4].into_iter().all(|own| last.time_of(own).is_some()));
}

/// One something is still in is marked, and not on its way: the look finds it, and the next turn that says so ends it.
#[test]
fn a_zone_told_as_gone_is_on_its_way_only_when_x4_lets_it_go() {
    let (free, marked) = (since_of(100.0, true), since_of(100.0, false));
    assert_eq!([100.0, 114.9, 115.1].map(|now| is_going(free, now)), [true, true, false]);
    assert_eq!([100.0, 100.1, 200.0].map(|now| is_going(marked, now)), [false; 3]);
}

/// A recorded game, step 23,660: a search for the zones of a sector with an owner found one its owner had let go. What X4 made for
/// ships is in no such search, on the owner's PC or on another; a zone of the map is, and where every PC works all of them are.
#[test]
fn a_search_finds_no_zone_that_comes_and_goes() {
    for who in [Decides::Here, Decides::Elsewhere] {
        assert!(passes(who, true) && !passes(who, false));
    }
    assert!(!passes(Decides::Everyone, true) && !passes(Decides::Everyone, false));
}

/// A rock field's zones are known until so many others have come; one that comes twice has one place.
#[test]
fn the_last_zones_of_rock_fields_are_known() {
    let made = Lately::<4>::new();
    [7, 8, 7, 8, 7].into_iter().for_each(|own| made.add(own));
    [9, 10].into_iter().for_each(|own| made.add(own));
    assert!([7, 8, 9, 10].into_iter().all(|own| made.has(own)));
    assert!(!made.has(0) && !made.has(11), "a free place is no zone");
    made.add(11);
    assert_eq!([7, 8, 9, 10, 11].map(|own| made.has(own)), [false, true, true, true, true]);
    made.clear();
    assert!(![8, 9, 10, 11].into_iter().any(|own| made.has(own)));
}

/// gate50-a4, step 3,783: X4 had taken a zone off its sector and was yet to end it, so its owner did not tell that it is gone. A
/// ship without a sector is on its way into another one.
#[test]
fn a_zone_without_a_sector_is_told_as_gone() {
    let sector = Address::new(0x1000);
    assert!(is_let_go(true, Address::new(0)));
    assert!(!is_let_go(true, sector) && !is_let_go(false, Address::new(0)) && !is_let_go(false, sector));
}

#[test]
fn no_zone_goes_ahead_of_a_sector_that_was_handed_over() {
    for stands in [false, true] {
        assert_eq!(ahead(Decides::Everyone, stands, None, Some(0)), 0); // it is there on every PC, or on none
        assert_eq!(ahead(Decides::Here, stands, None, Some(0)), i32::from(!stands));
        assert_eq!(ahead(Decides::Elsewhere, stands, None, None), 2 * i32::from(!stands));
    }
}

/// THE FAULT (s5-0562-27-meet, 9,447): a zone of step 9,272 lay in a sector its owner was handing over. That sector's turn came six
/// steps behind the ship whose way named the zone, and the other PC could not take in where that ship flew.
#[test]
fn a_zone_goes_ahead_of_the_last_turn_of_its_sector_when_that_one_tells_it() {
    let made_in = |step: u64| Some(1 << 63 | step << 40 | 0x12_3456);
    assert_eq!(ahead(Decides::Here, false, None, made_in(9_272)), 1); // that turn is still to be read
    assert_eq!(ahead(Decides::Here, false, Some(9_440), made_in(9_439)), 1); // it is on its way
    assert_eq!(ahead(Decides::Here, false, Some(9_440), made_in(9_440)), 0); // its owner ends this one
    assert_eq!(ahead(Decides::Here, true, Some(9_440), made_in(9_272)), 0);
    // One that is gone at its owner is made there again only when a turn still comes that tells it.
    assert_eq!(ahead(Decides::Here, false, None, None), 1);
    assert_eq!(ahead(Decides::Here, false, Some(9_440), None), 0);
}

/// A rock field had 68 zones nobody was told of where a player came in (MEASURED); eight players can be around one.
#[test]
fn all_zones_of_a_rock_field_go_at_a_hand_over() {
    assert!(!is_full(68) && !is_full(8 * 32) && !is_full(GO_MOST - 1));
    assert!(is_full(GO_MOST), "there may be more than there is room for");
}

/// Whether a PC's copy of a ship had its event does not say whether it gets one: what steers it does.
#[test]
fn a_ship_works_out_how_it_flies_on_every_pc_or_on_none() {
    for had in [false, true] {
        assert!(then(had, true).0);
        assert!(!then(had, false).0);
    }
    assert_eq!([then(false, true).1, then(true, false).1], [Some(0), Some(1)]);
    assert_eq!([then(true, true).1, then(false, false).1], [None, None]);
}

/// A load's place is told by the looks behind the hand-over: X4 looks at it when the sector opens, at everything else at once.
#[test]
fn a_load_on_a_rope_is_looked_at_when_its_sector_opens() {
    assert!(waits(true, false) && !waits(true, true));
    assert!(!waits(false, false) && !waits(false, true));
}

/// X4 has three events around an end: the look, what ends the thing, and what tells of it. Scripts listen to the last.
#[test]
fn scripts_listen_to_the_word_of_an_end_not_to_what_ends() {
    assert_eq!([0xec, leave::ENDS, ENDED_EVENT], [0xec, 0xeb, 0xed]);
    assert_ne!(ENDED_EVENT, leave::ENDS);
}
