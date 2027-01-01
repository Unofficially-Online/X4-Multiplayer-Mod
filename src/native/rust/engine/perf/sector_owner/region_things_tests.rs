//! What the record of a region's thing says, and the block X4 makes it by.
extern crate std;

use super::Decides;
use super::in_fields::Home;
use super::lacks::Did;
use super::numbers::{by_key, maker_of, scattered, spelled};
use super::passing::names_at;
use super::records::{DOORS, REGION};
use super::region_things::{
    Block, Lacks, NO_FIELD, Off, Origin, Thing, Watch, all_have, becomes, brings, comes, ended, field_in,
    goes_there, has_told, has_wares, is_first, is_kept_out, is_left_there, is_refused, may_ask, noted, notes,
    out_of, question, takes, wants, watched,
};
use crate::determinism::creation::world_created::by_place;

/// One with something in every place.
const OWN: Thing = Thing {
    key: 0x8007_72f4_4664_f7b2,
    zone: 0x800e_39ff_0311_618d,
    region: 0x4_321,
    place: [-12_345.5, 0.25, 48_000.0],
    much: 1_234,
    field: 16_383,
    area: 77,
    holders: 2,
    colour: 0xff80_4020,
    ship: 0x1_2345,
    kind: 0x8f00_1234,
    is_theirs: false,
};

/// It comes out of its record as it went in.
#[test]
fn a_thing_goes_and_comes_back() {
    let told = OWN.numbers(5_240).unwrap();
    assert_eq!(Thing::of(&told), OWN);
    assert_eq!((told[6], told[7]), (OWN.ship, 0x8f00_1234 << 32 | 5_240));
    let plain = Thing { key: 1, zone: 2, region: 3, ..Thing::default() };
    assert_eq!(plain.numbers(9), Some([1, 2, 3, 0, 0, 0, 0, 9]));
    assert_eq!(Thing::of(&plain.numbers(9).unwrap()), plain);
}

/// More holders than fit are told as the most that do. A field or an area that does not fit is not told as another one.
#[test]
fn what_does_not_fit_is_not_told_wrongly() {
    let held = Thing { holders: 99, ..OWN }.numbers(1).unwrap();
    assert_eq!(Thing::of(&held), Thing { holders: 15, ..OWN });
    assert_eq!(Thing { field: 16_384, ..OWN }.numbers(1), None);
    assert_eq!(Thing { area: 16_384, ..OWN }.numbers(1), None);
    assert_eq!(OWN.numbers(1 << 32), None); // it would be another kind
    assert_eq!(OWN.numbers(1 << 31), None); // and one of another PC's sector
}

/// What came with a save has no field: it is told so, and as no other one. A field the region does not have is not told.
#[test]
fn a_saved_one_is_told_without_its_field() {
    let fields = || [0x1000_usize, 0x2000, 0x3000].into_iter();
    assert_eq!([0x1000, 0x3000].map(|own| field_in(fields(), own)), [Some(0), Some(2)]);
    assert_eq!(
        (field_in(fields(), 0), field_in([0, 0x1000].into_iter(), 0)),
        (Some(NO_FIELD), Some(NO_FIELD))
    );
    assert_eq!((field_in(fields(), 0x1008), field_in([].into_iter(), 0x1000)), (None, None));
    let saved = Thing { field: NO_FIELD, area: 0, ..OWN };
    assert_eq!(Thing::of(&saved.numbers(7).unwrap()), saved);
}

/// The owner asks for a rock whenever he lacks it, and for what was made in this session when he never had it. What came with
/// the save nobody could make again.
#[test]
fn it_asks_for_a_wreck_it_never_had() {
    let (saved, wreck) = (0x1_2ca1, 0x8005_34e8_355f_84b6);
    let rock = by_place(7);
    assert_eq!([saved, wreck, rock].map(|key| may_ask(key, false)), [false, true, true]);
    assert_eq!([saved, wreck, rock].map(|key| may_ask(key, true)), [false, false, true]);
}

/// What X4 has made for a script is told once, in the order it was made in, and what comes behind a message waits for the next.
#[test]
fn what_a_script_leaves_is_told_once() {
    [7, 9].into_iter().for_each(notes);
    assert_eq!(noted().collect::<std::vec::Vec<_>>(), [7, 9]);
    assert_eq!(noted().count(), 0);
    notes(8);
    assert_eq!(noted().collect::<std::vec::Vec<_>>(), [8]);
}

/// What the owner lacks it asks for by its name alone: no thing is told without a zone, so nobody takes that for one.
#[test]
fn a_question_is_no_thing() {
    let asked = question(OWN.key).numbers(31).unwrap();
    assert_eq!(asked, [OWN.key, 0, 0, 0, 0, 0, 0, 31]);
    assert_eq!((Thing::of(&asked).key, Thing::of(&asked).zone), (OWN.key, 0));
}

/// THE FAULT (row 147): the owner told a rock in the step a look had found it on his PC alone, and as nothing waited any longer
/// the look took it for one that nobody can bring. What was told before and is alone still can not be brought.
#[test]
fn what_is_told_in_the_step_that_found_it_comes() {
    assert!(comes(true, false, false), "it waits for its zone");
    assert!(comes(false, false, true), "told just now");
    assert!(!comes(false, true, true), "told before, and alone still");
    assert!(!comes(false, false, false), "out of no region");
}

/// A crystal its rock's maker hangs some steps later has one look more, not one after the other.
#[test]
fn what_hangs_on_a_rock_is_waited_for_once() {
    let crystal = by_place(0x40_c429_0d93);
    assert!(is_first(crystal, 7_040));
    assert!(!is_first(crystal, 7_072), "the next look finds it alone still");
    assert!(is_first(by_place(0x40_c429_0d94), 7_072), "another one");
    assert!(is_first(crystal, 9_000), "another hand-over");
}

/// The words stand where X4's function reads them.
#[test]
fn the_block_is_laid_out_as_x4s() {
    let area = 0x0123_4567_89ab_cdef;
    let Block(words) = Block::new(&OWN, area, 1_000.5);
    let float = |at: usize| f32::from_bits(words[at / 4]);
    let long = |at: usize| u64::from(words[at / 4]) | u64::from(words[at / 4 + 1]) << 32;
    assert_eq!(size_of::<Block>(), 0x90);
    assert_eq!([0x0, 0x4, 0x8, 0xc].map(float), [-12_345.5, 0.25, 48_000.0, 0.0]);
    assert_eq!([0x10, 0x24, 0x38].map(float), [1.0; 3]);
    assert!([0x14, 0x18, 0x1c, 0x20, 0x28, 0x2c, 0x30, 0x34, 0x3c].iter().all(|&at| words[at / 4] == 0));
    assert!((0x40..0x60).step_by(4).all(|at| words[at / 4] == 0)); // it neither drifts nor turns
    assert_eq!(f64::from_bits(long(0x60)), 1_000.5);
    assert_eq!(words[0x68 / 4], OWN.much);
    assert_eq!(long(0x70), area);
    assert_eq!(words[0x78 / 4], OWN.colour);
    assert_eq!(long(0x80), 0);
}

/// What goes by others must name the thing, its zone and its region.
#[test]
fn its_record_names_three_things_and_has_one_door() {
    assert_eq!(names_at(REGION), Some(0b111));
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&REGION)).count(), 1);
}

/// What X4 did not make out of a region is not told so, and nothing was told.
#[test]
fn what_is_out_of_no_region_is_not_told() {
    let object = std::vec![0_u64; 0x100].leak();
    assert!(!wants(x4::Address::new(object.as_ptr().expose_provenance())));
    assert!(!takes(0) && !has_told(OWN.key));
}

/// A drone gives its rock an owner in the step it is made, and X4 forgets the region: what that said before counts then, and only
/// then. Nothing waits here, so whose something is goes at once.
#[test]
fn what_gets_an_owner_is_still_out_of_its_region() {
    let kept = Origin { region: 0x4_321, field: 3, area: 0x77, held: 1 };
    let now = Origin { held: 2, ..kept };
    assert_eq!(out_of(Err(Lacks::Source), Some(kept)), Ok(kept));
    assert_eq!(out_of(Ok(now), Some(kept)), Ok(now));
    assert_eq!(out_of(Err(Lacks::Source), None), Err(Lacks::Source));
    assert_eq!(out_of(Err(Lacks::Field), Some(kept)), Err(Lacks::Field));
    assert!(!brings(0x1e_2042, &[0; 8]));
}

/// A code has three letters and three figures, and the same key gives the same one.
#[test]
fn a_code_is_spelled_as_x4s() {
    assert_eq!(&spelled(0), b"AAA-000\0");
    assert_eq!(&spelled(676_000 + 2 * 26_000 + 3 * 1_000 + 45), b"BCD-045\0");
    assert_eq!(spelled(26 * 676_000 + 7), spelled(7));
    assert_eq!(by_key(OWN.key), by_key(OWN.key));
    assert_ne!(by_key(OWN.key), by_key(OWN.key + 1));
    let next = [0x80_0001, 0x80_0002].map(|count| scattered(count, 0x12_3456));
    assert!(next[0] != next[1] && next.iter().all(|&own| own < 1 << 32));
}

/// Whose code it is says the innermost of X4's return addresses: a person, an object, a zone, a planet.
#[test]
fn a_code_has_a_maker() {
    let zone = [0x7e_bf84, 0x7e_be62, 0x83_25f7];
    assert_eq!(maker_of(&zone), Some(2));
    assert_eq!([0x55_2014, 0x6c_a9a4, 0xd5_4d14].map(|from| maker_of(&[from])), [Some(0), Some(1), Some(3)]);
    assert!(maker_of(&zone[1..]).is_none() && maker_of(&[]).is_none());
}

/// A piece of rock its owner has no longer goes with him. One of a region goes back into its field with the owner's word, too: X4
/// puts none back in a sector that stands. Where nobody else decides nobody told so.
#[test]
fn what_a_drone_has_carried_off_ends_everywhere() {
    assert_eq!(becomes(Decides::Elsewhere, None), Off::Ends);
    assert_eq!(becomes(Decides::Elsewhere, Some(Home::Field)), Off::GoesBack);
    // A piece of a broken rock never stands in a field's list, and X4 has no place there for one whose field it does not know.
    assert_eq!(
        [Home::Region, Home::Loose].map(|home| becomes(Decides::Elsewhere, Some(home))),
        [Off::Ends; 2]
    );
    for who in [Decides::Here, Decides::Everyone] {
        let homes = [None, Some(Home::Field), Some(Home::Region), Some(Home::Loose)];
        assert_eq!(homes.map(|home| becomes(who, home)), [Off::NotTold; 4]);
    }
}

/// The owner says at once that a rock it told is no more, for the next one there has its name. It says so only of a sector that is
/// still its own.
#[test]
fn a_rock_that_is_no_more_is_told_at_once() {
    assert_eq!(watched(true, Decides::Here), Watch::GoesOn);
    assert_eq!(watched(false, Decides::Here), Watch::Tells);
    for who in [Decides::Elsewhere, Decides::Everyone] {
        assert_eq!([false, true].map(|is_there| watched(is_there, who)), [Watch::Over; 2]);
    }
    let key = 0xffff_fff9_0f29_7b23;
    let says = Thing::of(&ended(key).numbers(4_712).expect("it fits"));
    assert_eq!(says, ended(key));
    assert!(says.zone == 0 && says != question(key), "no question for it");
}

/// Its name is free again, and the others' names stay.
#[test]
fn a_name_that_is_free_is_forgotten() {
    let told = Did::<4>::new();
    [7, 8, 9].into_iter().for_each(|key| told.add(key, 0));
    told.lets_go(8, 0);
    assert_eq!([7, 8, 9].map(|key| told.has(key, 0)), [true, false, true]);
    assert!(!told.has(0, 0), "a free place is no name");
    told.add(8, 0);
    assert!(told.has(8, 0));
}

/// X4's plain object, which some wrecks with a container are, ends where the others have their wares.
#[test]
fn what_has_no_wares_is_not_asked() {
    let [rock, wreck, object, lockbox] = [4, 0x51, 0x49, 0x3f].map(|own| has_wares(|class| class == own));
    assert!(rock && wreck && lockbox && !object);
}

/// What a tug's search made in another PC's sector is told once; what lies in its own sector or in everybody's goes another way.
#[test]
fn what_a_search_leaves_in_another_pcs_sector_is_told_once() {
    assert!(is_left_there(Decides::Elsewhere, false, false));
    assert!(
        !is_left_there(Decides::Elsewhere, true, false) && !is_left_there(Decides::Elsewhere, false, true)
    );
    assert!(![Decides::Here, Decides::Everyone].into_iter().any(|who| is_left_there(who, false, false)));
}

/// A record says whether its teller works the place out, and nothing else in it is otherwise for that.
#[test]
fn a_record_says_that_it_lies_in_another_pcs_sector() {
    let there = Thing { is_theirs: true, ..OWN };
    let [told, own] = [there, OWN].map(|thing| thing.numbers(1_285).unwrap());
    assert_eq!((Thing::of(&told), Thing::of(&own)), (there, OWN));
    assert_eq!((told[..7] == own[..7], told[7] ^ own[7]), (true, 1 << 31));
}

/// Who could not make what another one told in a sector that is not the teller's says so. The owner's own things stay, whoever
/// lacks them, and rocks are made anew by their place.
#[test]
fn what_nobody_has_a_place_for_is_refused_at_once() {
    assert!(is_refused(false, false, true, false));
    let not = [(true, false, true, false), (false, true, true, false), (false, false, false, false)];
    assert!(!not.into_iter().any(|(there, own, theirs, rocks)| is_refused(there, own, theirs, rocks)));
    assert!(!is_refused(false, false, true, true));
}

/// The test switch keeps out only what others told where this PC works things out, no rock, and no more than it was told to.
#[test]
fn a_test_keeps_out_what_others_told_here() {
    assert!(is_kept_out(Decides::Here, true, false, 1));
    assert!(!is_kept_out(Decides::Here, true, false, 0));
    assert!(!is_kept_out(Decides::Here, false, false, 1) && !is_kept_out(Decides::Here, true, true, 1));
    assert!(!is_kept_out(Decides::Elsewhere, true, false, 1));
    assert!(!is_kept_out(Decides::Everyone, true, false, 1));
}

/// What this PC told in another PC's sector goes when that one has let its zone go, and is remembered no longer when the sector
/// is this PC's own or everybody's.
#[test]
fn what_the_owner_had_no_place_for_goes() {
    assert_eq!(goes_there(Decides::Elsewhere, true), Watch::Tells);
    assert_eq!(goes_there(Decides::Elsewhere, false), Watch::GoesOn);
    for who in [Decides::Here, Decides::Everyone] {
        assert_eq!([true, false].map(|is_gone| goes_there(who, is_gone)), [Watch::Over; 2]);
    }
}

/// All hear of the end of a rock that is told once more, also of one every PC had made. When that one can not be told it ends as if
/// all had it still; of any other nobody hears then.
#[test]
fn a_rock_all_made_is_told_at_its_end_too() {
    assert_eq!([all_have(true, false), all_have(true, true)], [Some(true); 2]);
    assert_eq!([all_have(false, true), all_have(false, false)], [None, Some(false)]);
}
