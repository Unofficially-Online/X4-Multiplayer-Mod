//! What a player on foot was told to be, and in which order.
use x4::Address;

use super::afoot::{Walk, has_come, is_far, is_silent, millimetres, newcomers, quietly, slot_among};
use super::flown::{flight_in, is_same, numbers_of, read_after};
use super::passing;
use super::records::{AFOOT, DOORS, NUMBERS};
use super::told::Flight;

/// Somebody at `at` in a room, on the way ahead.
fn stands(at: [f32; 3]) -> Flight {
    let mut own = Flight { pose: Flight::MIDDLE, speed: [0.0; 8], parent: 7, duty: 0, dock: 0 };
    own.pose[..3].copy_from_slice(&at);
    own.speed[2] = 3.5;
    own
}

/// The room and the place in it come out as they went in, to the last bit, and the record is done by one door.
#[test]
fn a_place_in_a_room_goes_into_a_record() {
    let own = stands([-0.234, 1.75, -12.0]);
    let numbers = numbers_of([2, 77, 88], &own, 1_301).expect("somebody stands somewhere");
    assert_eq!(numbers[..3], [2, 77, 88]);
    let out = flight_in(&numbers);
    assert_eq!((&out.pose[..3], &out.speed[..3]), (&own.pose[..3], &own.speed[..3]));
    assert!(numbers_of([2, 77, 88], &stands([f32::NAN, 0.0, 0.0]), 1_301).is_none());
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&AFOOT)).count(), 1);
    // It keeps its place among what is told: in front of what scripts hear of the same step.
    assert!(passing::names_at(AFOOT).is_none());
}

/// No script hears that somebody came into the room they are put in, and it hears all that comes behind.
#[test]
fn who_is_put_into_a_room_comes_there_silently() {
    assert!(!is_silent(Address::NULL));
    assert!(quietly(|| is_silent(Address::NULL)));
    assert!(!is_silent(Address::NULL));
}

/// Player 1 is told, player 2 is or is not: who is asked for is found by their own slot, and nobody is taken for player 1.
#[test]
fn nobody_is_taken_for_player_1() {
    let [one, two] = [0x1000, 0x2000].map(Address::new);
    let in_slot = |slot: u32| [one, two].get(slot as usize - 1).copied().unwrap_or(Address::NULL);
    assert_eq!([one, two].map(|own| slot_among(0b11, own, in_slot)), [Some(1), Some(2)]);
    assert_eq!([one, two].map(|own| slot_among(0b01, own, in_slot)), [Some(1), None]);
    assert_eq!([one, two].map(|own| slot_among(0b10, own, in_slot)), [None, Some(2)]);
}

/// Who comes within a step is found whichever player it is, once, and nobody who is told so already.
#[test]
fn who_comes_is_told_in_the_same_step() {
    for slot in 1..=8 {
        assert_eq!(newcomers(0, |own| own == slot), 1 << (slot - 1));
        assert_eq!(newcomers(1 << (slot - 1), |own| own == slot), 0);
    }
    assert_eq!(newcomers(0b01, |own| own <= 2), 0b10, "player 1 is told, player 2 comes");
    assert_eq!(newcomers(0b01, |_| false), 0);
}

/// Nothing is told of who has just got up; then the newest record counts, in whatever order they come, and none of the time
/// before.
#[test]
fn the_newest_record_counts() {
    let at = |x: f32, tick: u64| numbers_of([1, 77, 88], &stands([x, 0.0, 0.0]), tick).expect("a place");
    let hears = |walk: &Walk, x: f32, tick: u64| walk.hears(&at(x, tick), read_after(&at(x, tick), tick + 9));
    let first = Walk::begins(1_300, 5);
    assert!(!first.is_told() && first.told == [0; NUMBERS]);
    assert!(hears(&first, 9.0, 1_299).is_none());
    let own = hears(&first, 1.0, 1_300).expect("read in the step they got up in");
    assert!(own.is_told() && (own.since, own.room, own.read) == (1_300, 5, 1_300));
    // The one that says another room went ahead of an older one.
    let later = hears(&own, 3.0, 1_305).expect("newer");
    assert!(hears(&later, 2.0, 1_303).is_none());
    assert!(is_same(&hears(&later, 3.0, 1_305).expect("the same again").told, &at(3.0, 1_400)));
}

/// THE FAULT, first68, step 767: player 1 stood in a room of which nobody else knew yet that somebody is near it. All PCs know which
/// room a player counts as in: the one they got up in, then the one that was told, by its name for all.
#[test]
fn a_player_is_in_the_room_that_was_told_last() {
    let [first, second]: [u64; 2] = [0x8_f3a8, 0x10_3625];
    let here = |key: u64| if key == 77 { second } else { 0 };
    let walk = Walk::begins(620, first);
    assert_eq!(walk.room_now(here), first);
    let told = numbers_of([1, 77, 88], &stands([0.0, 0.6, -5.0]), 747).expect("a place");
    let walk = walk.hears(&told, read_after(&told, 750)).expect("newer");
    assert_eq!(walk.room_now(here), second);
    let elsewhere = numbers_of([1, 99, 88], &stands([0.0; 3]), 760).expect("a place");
    let walk = walk.hears(&elsewhere, read_after(&elsewhere, 763)).expect("newer");
    assert_eq!(walk.room_now(here), 0, "a room this PC does not have is nobody's");
}

/// Scripts hear where somebody stood until X4 has them at the seat, however long a step is.
#[test]
fn who_sits_down_is_at_the_seat_a_second_later() {
    assert!(!has_come(0, 0.0) && !has_come(60, 1.0) && has_come(75, 1.25));
    assert!(!has_come(5, 1.5) && has_come(8, 2.4));
}

/// How far somebody is set back, whichever way they look.
#[test]
fn a_set_back_is_measured_in_millimetres() {
    let (one, mut other) = (stands([1.0, 2.0, 3.0]).pose, stands([1.0, 2.0, 3.0]).pose);
    other[4] = -1.0;
    assert_eq!(millimetres(&one, &other), 0);
    other[..3].copy_from_slice(&[4.0, 2.0, 7.0]);
    assert_eq!(millimetres(&one, &other), 5_000);
}

/// A place by the way between two sectors is none in the room, on whichever axis; a big ship's or a station's far end is one.
#[test]
fn a_place_in_another_sector_is_not_told() {
    for axis in 0..3 {
        let mut at = [1.0; 3];
        at[axis] = -253_489_792.0;
        assert!(is_far(&stands(at).pose));
        at[axis] = f32::NAN;
        assert!(is_far(&stands(at).pose));
        at[axis] = 20_000.0;
        assert!(!is_far(&stands(at).pose));
    }
}
