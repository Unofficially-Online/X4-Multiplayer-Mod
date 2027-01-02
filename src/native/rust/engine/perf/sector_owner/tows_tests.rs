//! Tests of the tow that outlives its pilot's scripts. X4's own part runs in the game only.
use core::cell::Cell;

use x4::Row;

use super::tows::{is_with, jump, names, next_fields, old, put, since_fields, tells, told, unless};

/// THE FAULT (s76-long, step 5,077): the old order of a tug's pilot was broken off behind the record that said what it tows,
/// and let go of it on one PC.
#[test]
fn a_script_that_we_end_lets_go_of_nothing() {
    let ends = Cell::new(0);
    let lets_go = || ends.set(ends.get() + 1);
    unless(true, lets_go);
    assert_eq!(ends.get(), 0);
    unless(false, lets_go);
    assert_eq!(ends.get(), 1, "a script that runs does what it says");
}

/// THE FAULT (s76-long, steps 5,077 to 5,098): the wreck on a tug's rope was kept back when the tug crossed.
#[test]
fn what_is_on_the_rope_of_the_ship_that_crosses_goes_along() {
    let [tug, other] = [0x601, 0x602];
    assert!(!is_with(Some(tug)), "nothing crosses");
    names(tug); // `crosses` itself needs C's guard, which a unit test has not
    assert!(is_with(Some(tug)));
    assert!(!is_with(Some(other)), "another ship's");
    assert!(!is_with(None), "it drifts");
    names(0);
    assert!(!is_with(Some(tug)) && !is_with(Some(0)), "the crossing is over");
}

/// THE FAULT (s5-0562-13-walk, step 7,603): the load had flown on its owner's PC alone, and no counter said that it began anew.
#[test]
fn a_load_that_crosses_is_counted_alike_on_every_pc() {
    assert_eq!(told(1, 1), [true, true], "at its owner, who had flown it");
    assert_eq!(told(-1, 1), [true, false], "put on the rope in this crossing");
    assert_eq!(told(0, 0), [true, false], "far from every player");
    assert_eq!(told(1, -1), [false, false], "the rope is gone behind it");
    assert_eq!(told(-1, -1), [false, false], "the ship tows nothing");
}

/// What a player would see of a crossing (share-audit, 30 Dec): a load that swung beside its ship is put straight behind it.
#[test]
fn a_jump_is_told_in_mm_and_thousandths_of_a_round() {
    let straight = [10.0, 0.0, -80.0, 9.0, 1.0, 0.0, 0.0, 9.0, 0.0, 1.0, 0.0, 9.0, 0.0, 0.0, 1.0, 9.0];
    assert_eq!(jump(&straight, &straight), [0, 0]);
    let mut swung = straight;
    swung[0] += 3.0;
    swung[1] = 4.0;
    swung[3] = 7.0; // the fourth of four is nothing
    assert_eq!(jump(&swung, &straight), [5_000, 0]);
    let mut quarter = straight; // a quarter of a round about the second axis
    (quarter[4], quarter[6]) = (0.0, -1.0);
    (quarter[12], quarter[14]) = (1.0, 0.0);
    assert_eq!(jump(&quarter, &straight), [0, 250]);
}

/// THE FAULT (ring12-0582, step 9,757): X4 put a load onto a highway with a spin each PC had kept from another time.
#[test]
fn a_load_that_is_put_somewhere_is_named_when_it_would_have_turned() {
    let asked = Cell::new(0);
    let named = || {
        asked.set(asked.get() + 1);
        [9_757, 0x76d87]
    };
    put(named, 0);
    assert_eq!(asked.get(), 0, "without a spin it flies on alike");
    put(named, 2_960);
    assert_eq!(asked.get(), 1);
}

/// Row 646: each old rope that went is named with its ship, what was on it and how, and one that stays is counted by itself.
#[test]
fn an_old_rope_is_named() {
    old(92_637, 0xd_d6ef, 0xd_d73a, 1);
    old(92_638, 0xa_7ead, 0xd_d73a, 2);
    old(92_639, 0xa_7ead, 0xd_d73a, 3);
    let mut text = [0; 1024];
    let mut row = Row::begin(&mut text);
    since_fields(&mut row);
    let length = row.len();
    let text = core::str::from_utf8(&text[..length]).expect("a row");
    assert!(text.contains("sown_tow_old=1 sown_tow_old_stay=1 sown_tow_old_left=1"), "{text}");
    assert!(text.contains("92637:dd6ef:dd73a:1+92638:a7ead:dd73a:2+92639:a7ead:dd73a:3"), "{text}");
}

/// Row 523: what put a load on a highway to a place stands in the row as it was told, the step in tens and the rest in sixteens.
#[test]
fn a_load_on_a_highway_is_named() {
    tells([6262, 0x84a27], 0x61, 0x4247_ff16, 0x3f3c_a989);
    let mut text = [0; 512];
    let mut row = Row::begin(&mut text);
    next_fields(&mut row);
    let length = row.len();
    let text = core::str::from_utf8(&text[..length]).expect("a row");
    assert!(text.contains("sown_tow_ways="), "{text}");
    assert!(text.contains("6262:84a27:61:4247ff16:3f3ca989"), "{text}");
}
