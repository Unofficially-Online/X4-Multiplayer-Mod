//! Tests of the line of ships that are told once more.
extern crate std;
use std::vec::Vec;

use super::again::{ANSWER, Asks, Due, Line, ends_group, is_anew, sum, whose_word};
use super::onward::SHIPS_MAX;

/// All that wait in `line`, one after the other, until nobody waits.
fn all<const N: usize>(line: &Line<N>) -> Vec<Due> {
    core::iter::from_fn(|| line.first().inspect(|_| line.drop_first())).collect()
}

/// No ship is a player's.
const fn nobodys(_: u64) -> bool {
    false
}

/// The ships of a sector are told in their order, and each says how many follow: the last one says none.
#[test]
fn each_ship_says_how_many_follow() {
    let line = Line::<8>::new();
    assert!(line.add(5, &[11, 12, 13], nobodys) && line.add(2, &[21], nobodys));
    let due = |place, ship, follow| Due { place, ship, follow };
    assert_eq!(all(&line), [due(5, 11, 2), due(5, 12, 1), due(5, 13, 0), due(2, 21, 0)]);
    line.drop_first();
    assert_eq!(line.first(), None);
}

/// Ships that have no room do not come at all, or a sector would wait for one that is never told; nobody is no list.
#[test]
fn ships_without_room_do_not_come() {
    let line = Line::<4>::new();
    assert!(line.add(1, &[1, 2, 3], nobodys));
    assert!(!line.add(2, &[4, 5], nobodys) && !line.add(2, &[], nobodys));
    assert!(line.add(3, &[6], nobodys));
    let told: Vec<_> = all(&line).iter().map(|due| due.ship).collect();
    assert_eq!(told, [1, 2, 3, 6]);
    assert!(line.add(4, &[7, 8, 9, 10], nobodys), "the room is free again");
}

/// A player's ship is told behind all others of its sector, which keep their order, and the last of all still says none follow.
#[test]
fn a_players_ship_is_told_last() {
    let line = Line::<8>::new();
    assert!(line.add(5, &[11, 12, 13, 14], |ship| ship == 11 || ship == 13));
    let told: Vec<_> = all(&line).iter().map(|due| (due.ship, due.follow)).collect();
    assert_eq!(told, [(12, 3), (14, 2), (11, 1), (13, 0)]);
}

/// More ships than X4 may fly on in one step are one round all the same: they are put in groups, none of them larger, and the
/// next look comes behind the last one alone.
#[test]
fn a_long_list_is_one_round_in_groups() {
    let line = Line::<200>::new();
    let ships: Vec<u64> = (1..=150).collect();
    assert!(line.add(5, &ships, |ship| ship == 40));
    let told = all(&line);
    let mut groups = Vec::new();
    let mut of_group = 0;
    for due in &told {
        of_group += 1;
        if ends_group(due.follow) {
            groups.push((of_group, due.follow == 0));
            of_group = 0;
        }
    }
    assert_eq!(groups, [(150 - 2 * SHIPS_MAX, false), (SHIPS_MAX, false), (SHIPS_MAX, true)]);
    assert_eq!(told.last().map(|due| due.ship), Some(40), "the player's is the last of all");
    assert!((0..10).filter(|&follow| ends_group(follow)).eq([0]), "a short list is one group");
}

/// The ship of another player is asked for from their PC, its pilot's when several are aboard; a ship the owner's own player is in,
/// and one nobody is in, he tells himself.
#[test]
fn a_players_own_pc_has_the_word() {
    assert_eq!(whose_word(0, 0, 1), 0);
    assert_eq!(whose_word(0b0001, 1, 2), 1);
    assert_eq!(whose_word(0b0010, 0, 1), 2, "aboard, not at the controls");
    assert_eq!(whose_word(0b0011, 1, 2), 0, "his own player is aboard, too");
    assert_eq!(whose_word(0b1010, 4, 1), 4, "the pilot before the first");
    assert_eq!(whose_word(0b1010, 3, 1), 2, "who flies it from elsewhere is not aboard");
    assert_eq!(whose_word(0b1000_0000, 8, 1), 8);
}

/// A round with ships that are asked for is over when the last of the others has come and all answers have, whichever is first.
#[test]
fn a_round_waits_for_all_answers() {
    let asks = Asks::<3>::new();
    assert!(asks.ends(5), "nobody is asked for: the last ship ends it");
    assert!(asks.add(5, 11, 1) && asks.add(5, 12, 3) && asks.add(2, 21, 1));
    assert!(!asks.add(5, 13, 4), "no room");
    assert_eq!(asks.answers(5, 11), Some(false), "the others are not here yet");
    assert_eq!(asks.answers(5, 11), None, "answered already");
    assert!(!asks.ends(5));
    assert_eq!(asks.answers(2, 12), None, "of another sector");
    assert_eq!(asks.answers(5, 12), Some(true));
    assert!(asks.ends(5) && !asks.ends(2));
    asks.forget(|place| place == 2);
    assert!(asks.ends(2) && asks.answers(2, 21).is_none(), "its sector is open");
    assert!(!ends_group(ANSWER), "an answer ends no group");
}

/// Who has left the session is said for once, by the owner of the sector alone, and the round ends with that.
#[test]
fn nobody_waits_for_who_has_left() {
    let asks = Asks::<4>::new();
    assert!(asks.add(5, 11, 1) && asks.add(5, 12, 3));
    assert!(!asks.ends(5));
    assert_eq!(asks.left(0b0101, |_| true), None, "both play");
    assert_eq!(asks.left(0b0001, |place| place != 5), None, "another PC's sector");
    assert_eq!(asks.left(0b0001, |_| true), Some((5, 12)));
    assert_eq!(asks.left(0b0001, |_| true), None, "only once");
    assert_eq!(asks.answers(5, 12), Some(false));
    assert_eq!(asks.answers(5, 11), Some(true));
}

/// Ships kept for a sector go when its next round begins and theirs never ended, and those of another sector stay.
#[test]
fn a_new_round_is_known_by_how_many_follow() {
    let kept = [(5, 9), (2, 1), (5, 8)];
    assert!(!is_anew(kept.into_iter(), 5, 7), "the next of the same round");
    assert!(is_anew(kept.into_iter(), 5, 8) && is_anew(kept.into_iter(), 5, 30), "another round");
    assert!(!is_anew(kept.into_iter(), 3, 30), "nobody waits there");
}

/// The number of all ships that were put is another one when a ship, its step, what it was or the order is another.
#[test]
fn the_sum_tells_every_ship_and_their_order() {
    let one = sum(0, 7, 100, 9);
    for other in [sum(0, 8, 100, 9), sum(0, 7, 101, 9), sum(0, 7, 100, 10), sum(1, 7, 100, 9)] {
        assert_ne!(one, other);
    }
    assert_ne!(sum(sum(0, 1, 5, 3), 2, 5, 4), sum(sum(0, 2, 5, 4), 1, 5, 3));
}
