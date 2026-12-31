//! When a station's stock moves, and how often one that does not is told.
use core::sync::atomic::AtomicUsize;

use x4::data::component;
use x4::{Address, Cell};

use super::Decides::{Elsewhere, Everyone, Here};
use super::stock::{Around, TRIED_AGAIN, Tried, around, heard, is_due, upwards, waits};

/// The owner's work moves no station every PC has, wherever it is. What only this PC has it moves, and all PCs together
/// move all.
#[test]
fn stock_moves_only_where_every_pc_moves_it() {
    for there in [Everyone, Here, Elsewhere] {
        assert!(waits(false, there, || true));
        assert!(!waits(true, there, || true), "every PC renews its offers");
    }
    assert!(!waits(false, Here, || false), "nobody else has it");
    assert!(waits(false, Everyone, || false) && waits(false, Elsewhere, || false));
}

/// The station around a player is renewed by the word of the player's PC alone; one nobody else has, X4 renews as ever.
#[test]
fn the_station_around_a_player_is_told_by_the_players_pc() {
    let of_two = [1, 2].map(|own| around(Some(2), own, true));
    assert_eq!(of_two, [Around::Theirs, Around::Told]);
    assert_eq!([around(None, 1, true), around(Some(1), 1, false)], [Around::X4s; 2]);
}

/// THE FAULT: the player was taken from the event that is delivered, and one X4 delivers on the spot was nobody's: the PC whose
/// player it is told the renewal, and the other one made it by itself, too. X4 names the player just before, for one renewal.
#[test]
fn the_player_is_the_one_x4_has_just_named() {
    let hearer = AtomicUsize::new(0x5000);
    assert_eq!(heard(&hearer), Some(Address::new(0x5000)));
    assert_eq!(heard(&hearer), None, "the next renewal names its own");
}

/// Old stock is told once in a while, each station for itself.
#[test]
fn old_stock_is_told_once_in_a_while() {
    let asked = [const { Cell::new([0; 2]) }; 64];
    assert!(is_due(&asked, 7, 1000) && !is_due(&asked, 7, 1001) && !is_due(&asked, 7, 1299));
    assert!(is_due(&asked, 7, 1300) && !is_due(&asked, 7, 1301));
    assert!(is_due(&asked, 8, 1301));
}

/// A station a condition found old is told once, and its wait counts from the first look to the step every PC brought it up to
/// date in, also when there was no room for it at first.
#[test]
fn a_station_a_condition_found_old_is_told_and_done() {
    let told = Tried::NONE.next(7, 1000, true);
    assert!(Tried::NONE.is_due(7, 1000) && !Tried::NONE.is_on_its_way(7, 1000));
    assert!(told.is_on_its_way(7, 1001) && !told.is_due(7, 1001) && told.is_due(8, 1001));
    assert_eq!(told.done(8, 1004), None);
    let (steps, done) = told.done(7, 1018).unwrap();
    assert_eq!(steps, 18);
    // what stays old is not asked for once more at once
    assert!(!done.is_on_its_way(7, 1019) && !done.is_due(7, 1019));
    assert!(done.is_due(7, 1018 + TRIED_AGAIN) && done.done(7, 1019).is_none());

    let left = Tried::NONE.next(7, 1000, false);
    assert!(left.is_due(7, 1001), "the next try tells it");
    assert_eq!(left.next(7, 1012, true).done(7, 1015).unwrap().0, 15);
}

/// A part that is in no station: the walk ends at the uppermost object, and nothing is read behind it.
#[test]
fn the_walk_upwards_ends_at_the_top() {
    const PARENT: usize = component::PARENT.offset / size_of::<usize>();
    let mut all = [[0usize; PARENT + 1]; 3];
    let at: [usize; 3] = core::array::from_fn(|i| &raw const all[i] as usize);
    all[0][PARENT] = at[1];
    all[1][PARENT] = at[2];
    assert!(upwards(Address::new(at[0])).map(Address::value).eq(at));
    assert_eq!(upwards(Address::NULL).count(), 0);
}
