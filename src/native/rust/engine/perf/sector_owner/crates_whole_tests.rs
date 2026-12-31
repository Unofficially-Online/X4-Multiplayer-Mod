//! Crates of ammunition, shields, data and blueprints (`crates_whole`).
use x4::Address;

use super::crates_whole::{WHOLE, is_for_good, must_tell, numbers, slot_of};
use super::lacks::{Did, STEP, is_lacking, lacking, lacking_of, what};

/// A record names the ship, the crate and the player, and can not be read as wares or as money.
#[test]
fn a_record_names_the_ship_and_the_crate() {
    let own = numbers(0x2001, (0x3002, 3), 2, 900);
    assert_eq!((own[0], own[1], own[2], own[3], own[STEP]), (0x2001, 0x3002, 2, WHOLE, 900));
    assert!(WHOLE > u64::from(u32::MAX), "X4's word for money is no longer than that");
    assert!(!is_lacking(&own) && is_lacking(&lacking(&own)));
}

/// The player X4 has as its own at the touch is the one who gets it: slot 1's but in the scope of another slot.
#[test]
fn the_player_is_the_one_x4_asked_for() {
    let sits = |slot: u32| Address::new([0, 0x100, 0x200, 0][slot.min(3) as usize]);
    assert_eq!(slot_of(Address::new(0x100), sits), 1);
    assert_eq!(slot_of(Address::new(0x200), sits), 2);
    assert_eq!(slot_of(Address::new(0x900), sits), 1);
    assert_eq!(slot_of(Address::NULL, sits), 1, "an empty seat is nobody's");
}

/// THE FAULT: a crate laid while its sector had an owner has no number all PCs share, so by its number nobody ever took it
/// (crates2-0592: 3,157 touches). The record names it by the name the turn has told.
#[test]
fn a_crate_laid_under_an_owner_can_be_taken() {
    let own = include_str!("crates_whole.rs");
    assert!(own.contains(".and_then(leave::key_told)"));
    assert!(own.contains("name_at(ship).zip(name_at(own))") && !own.contains("key_at("));
}

/// A PC without the crate has not done the record, so it lets go of it and says so. One that has the crate hears that and counts it
/// as lost; where nobody has it nobody does.
#[test]
fn who_lacks_the_crate_has_not_done_it() {
    let (own, step) = (numbers(0x2001, (0x3002, 3), 1, 900), 900);
    let [has_it, lacks_it] = [Did::<4>::new(), Did::<4>::new()];
    for did in [&has_it, &lacks_it] {
        did.add(what(1, &own), step);
    }
    lacks_it.lets_go(what(1, &own), step);
    let word = lacking_of(1, &own);
    assert!(has_it.has(what(2, &word), step), "another slot's word is about the same record");
    assert!(!lacks_it.has(what(2, &word), step));
    let go = include_str!("loot.rs");
    assert!(go.contains("DID.lets_go(lacks::what(slot, numbers), numbers[lacks::STEP]);"));
}

/// Ammunition and shields come right again without a word, data and blueprints never do: only those put the game out of step.
#[test]
fn only_what_no_turn_brings_is_told() {
    assert_eq!(
        [0, 1, 2, 3].map(is_for_good),
        [false, false, true, true],
        "ammunition, a shield, data, blueprints"
    );
    let must = |kind: usize| must_tell(&numbers(0x2001, (0x3002, kind), 1, 900));
    assert_eq!([0, 1, 2, 3].map(must), [false, false, true, true]);
    let word = lacking_of(1, &numbers(0x2001, (0x3002, 2), 1, 900));
    assert!(must_tell(&word), "the mark of who lacks it leaves that number alone");
    assert!(include_str!("loot.rs").contains("if crates_whole::must_tell(numbers) {"));
}
