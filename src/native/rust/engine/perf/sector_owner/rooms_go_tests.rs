//! The rooms X4 takes out by itself: who says so, and when. X4's own part runs in the game only.
use super::Decides::{Elsewhere, Everyone, Here};
use super::passing::names_at;
use super::records::{DOORS, ROOMS};
use super::rooms_go::{Fate, fate, may_go, with};

/// THE FAULT: a ship crossed in a record, and the PCs its player's view did not count on ended its rooms alone.
#[test]
fn rooms_go_by_their_owners_word_in_a_record_too() {
    assert_eq!(fate(true, true, Elsewhere), Fate::IsTold);
    assert_eq!(fate(true, true, Here), Fate::IsTold);
}

/// Between two sectors nobody works a ship out, and that is no word that nobody is near.
#[test]
fn a_ship_in_no_sector_keeps_its_rooms() {
    for who in [Everyone, Here, Elsewhere] {
        assert_eq!(fate(true, false, who), Fate::Stays);
    }
}

/// What every PC works out is X4's as before.
#[test]
fn everybodys_rooms_go_as_x4_has_it() {
    assert_eq!(fate(true, true, Everyone), Fate::Goes);
    for lies in [true, false] {
        assert_eq!(fate(false, lies, Everyone), Fate::Goes);
    }
}

/// THE FAULT: X4 ended the rooms of a station at once, with the people in them, and its script was told some steps later that
/// they go. In a sector with an owner no PC ends them at once, outside of a record either.
#[test]
fn an_owners_rooms_wait_for_the_scripts() {
    for in_record in [true, false] {
        for who in [Here, Elsewhere] {
            assert_eq!(fate(in_record, true, who), Fate::IsTold);
        }
    }
}

/// They are told behind the event, never while it is still kept here, and leave room for all else.
#[test]
fn rooms_are_told_behind_their_event() {
    assert_eq!(may_go(3, true, 4_000), 0);
    assert_eq!(may_go(3, false, 4_000), 3);
    assert_eq!([0, 256, 258].map(|free| may_go(3, false, free)), [0, 0, 2]);
}

/// Their record names the ship or station and what the rooms hang on: nothing told later of either goes in front of it.
#[test]
fn their_record_names_both_and_has_one_door() {
    assert_eq!(names_at(ROOMS), Some(0b11));
    assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&ROOMS)).count(), 1);
}

/// Row 490's witness: two ships left in one step are the same in either order, and rooms that went on one PC alone show, as do
/// those that went there a step later.
#[test]
fn rooms_that_go_on_one_pc_alone_show_in_the_sum() {
    let [first, second] = [(0x9_2dab, 0x77, 9_080), (0x1_7056, 0x78, 9_080)];
    let all = |rooms: &[(u64, u64, u64)]| {
        rooms.iter().fold(0, |sum, &(whole, inside, tick)| with(sum, whole, inside, tick))
    };
    assert_eq!(all(&[first, second]), all(&[second, first]));
    assert_ne!(all(&[first, second]), all(&[first]));
    assert_ne!(all(&[first]), all(&[(first.0, first.1, first.2 + 1)]));
    assert_ne!(all(&[first]), 0);
}
