//! Tests of who is to have a cluster.
use super::near::{
    Due, Rule, STAYS_SEEN, aside, due, has, is_anothers, is_far_off, misses, stays, views, worked_by,
};
use super::travel::STAYS;
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// Near, away and not known.
const YES: Option<bool> = Some(true);
/// See `YES`.
const NO: Option<bool> = Some(false);
/// See `YES`.
const OPEN: Option<bool> = None;

/// What both rules say about the players `near`.
fn both(near: &[(u32, Option<bool>)]) -> [Option<Due>; 2] {
    [Rule::Far, Rule::Near].map(|rule| due(rule, near.iter().copied()))
}

/// By `far` one player near is enough for it to be nobody's, by `near` it takes two; a player of a test has no PC that
/// could work it out.
#[test]
fn a_player_alone_has_the_place_by_near_only() {
    let [nobody, anyone] = [Some(Due::Nobody), Some(Due::Anyone)];
    assert_eq!(both(&[]), [anyone, anyone]);
    assert_eq!(both(&[(1, NO), (2, NO), (0, NO)]), [anyone, anyone]);
    assert_eq!(both(&[(1, NO), (2, YES)]), [nobody, Some(Due::Slot(2))]);
    assert_eq!(both(&[(1, YES), (2, YES)]), [nobody, nobody]);
    assert_eq!(both(&[(3, YES), (3, YES)]), [nobody, Some(Due::Slot(3))]);
    assert_eq!(both(&[(1, NO), (0, YES)]), [nobody, nobody]);
    assert_eq!(both(&[(1, YES), (0, YES)]), [nobody, nobody]);
}

/// As long as one player's way is not known nothing changes, unless what is known is enough.
#[test]
fn what_is_not_known_changes_nothing() {
    let nobody = Some(Due::Nobody);
    assert_eq!(both(&[(1, OPEN), (2, NO)]), [None, None]);
    assert_eq!(both(&[(1, OPEN), (2, YES)]), [nobody, None]);
    assert_eq!(both(&[(1, YES), (2, OPEN), (3, YES)]), [nobody, nobody]);
}

/// The owner hands over what is another's or nobody's, and keeps what nobody is near.
#[test]
fn an_owner_leaves_what_is_not_theirs() {
    assert_eq!(
        [Due::Nobody, Due::Slot(1), Due::Slot(2), Due::Anyone].map(|due| due.leaves(1)),
        [true, false, true, false]
    );
}

/// A player who flies on gets the next place as soon as all is settled there; where two were near, and where nobody is, it
/// stays nobody's for a while.
#[test]
fn only_a_player_alone_gets_it_soon() {
    let waits = |due: Due, shared| due.waits(shared, 60, STAYS);
    assert_eq!((waits(Due::Slot(1), false), waits(Due::Slot(1), true)), (60, STAYS));
    assert_eq!((waits(Due::Anyone, false), waits(Due::Nobody, false)), (STAYS, STAYS));
    assert_eq!(Due::Slot(1).waits(true, 60, 4 * STAYS), 4 * STAYS, "they came and went");
}

/// Everybody sees through the eyes of those near a place that is nobody's, about to be handed over, or not known; what a
/// PC has for itself needs its own player's view only.
#[test]
fn a_view_counts_everywhere_near_what_is_nobodys() {
    let of = |places: &[(u32, Option<Due>, u32)]| views(places.iter().copied());
    assert_eq!(of(&[(1, Some(Due::Slot(1)), 0b01), (2, Some(Due::Slot(2)), 0b10)]), 0);
    assert_eq!(of(&[(1, Some(Due::Slot(1)), 0b01), (0, Some(Due::Nobody), 0b11)]), 0b11);
    assert_eq!(of(&[(2, Some(Due::Slot(1)), 0b01), (2, Some(Due::Anyone), 0)]), 0b01);
    assert_eq!(of(&[(1, Some(Due::Nobody), 0b110)]), 0b110);
    assert_eq!(of(&[(1, None, 0b100), (0, Some(Due::Slot(1)), 0b001)]), 0b101);
}

/// A view asked for now and then, as somebody nears a gate, counts all the while; it ceases some time behind the last look
/// that asked for it, and another player's goes its own way.
#[test]
fn a_view_that_counted_does_not_come_and_go() {
    let mut steps = [0; PLAYERS_MAX];
    let mut at = |asked, tick| stays(asked, &mut steps, tick);
    assert_eq!(
        [at(0, 100), at(0b10, 110), at(0, 120), at(0b10, 200), at(0, 210)],
        [0, 0b10, 0b10, 0b10, 0b10]
    );
    assert_eq!([at(0b01, 400), at(0, 200 + STAYS_SEEN)], [0b11, 0b11]);
    assert_eq!([at(0, 201 + STAYS_SEEN), at(0, 401 + STAYS_SEEN)], [0b01, 0], "each by its own last look");
    assert_eq!(at(1 << (PLAYERS_MAX - 1), 5_000), 1 << (PLAYERS_MAX - 1), "the last slot too");
    assert_eq!(at(u32::MAX, 6_000), u32::MAX, "a place not looked at yet: everybody's");
}

/// Who comes from far away into what is nobody's waits until their view is taken on every PC; into a place with an owner nobody
/// waits for that, and by `far` every view counts everywhere.
#[test]
fn nobody_comes_unseen_into_what_is_nobodys() {
    let near = |owner, taken| [1, 2].map(|slot| misses(Some(Rule::Near), owner, taken, slot));
    assert_eq!((near(0, 0b10), near(0, 0b11), near(0, 0)), ([true, false], [false, false], [true, true]));
    assert_eq!((near(1, 0), near(2, 0)), ([false, false], [false, false]));
    assert!(!misses(Some(Rule::Far), 0, 0, 1) && !misses(None, 0, 0, 1));
    // One that flies on every PC before it opens is as good as nobody's.
    let flying = |taken| [1, 2].map(|slot| misses(Some(Rule::Near), worked_by(1, true), taken, slot));
    assert_eq!((flying(0b01), flying(0b11)), ([false, true], [false, false]));
    assert_eq!([worked_by(1, false), worked_by(0, false), worked_by(0, true)], [1, 0, 0]);
}

/// A view that counts for one place says nothing of another: who goes there with a ship waits until the look has them near it.
/// Not who lies in no sector, not where an owner works alone, and nobody by `far`.
#[test]
fn a_view_that_counts_elsewhere_is_none_for_a_ship() {
    let places = [(0, Some(Due::Nobody), 0b10), (0, Some(Due::Slot(1)), 0b01)];
    let taken = views(places.into_iter());
    assert_eq!(taken, 0b11, "player 1 is near the second place alone");
    let far_off =
        |owner, between| [1, 2].map(|slot| is_far_off(Some(Rule::Near), owner, [0b10, between], slot));
    assert!(!misses(Some(Rule::Near), 0, taken, 1), "the view counts");
    assert_eq!((far_off(0, 0), far_off(0, 0b01), far_off(2, 0)), ([true, false], [false; 2], [false; 2]));
    assert!(!is_far_off(Some(Rule::Far), 0, [0, 0], 1));
    assert!(!is_far_off(Some(Rule::Near), 0, [u32::MAX, 0], 1), "all is everybody's");
}

/// Who flies on a super highway is seen on every PC, and nobody else for it.
#[test]
fn who_is_in_no_sector_is_known_by_the_slot() {
    assert_eq!([0, 1, 2, 3, 32, 33].map(|slot| has(0b10, slot)), [false, false, true, false, false, false]);
    assert!(has(1 << 31, 32) && !has(u32::MAX, 0) && !has(u32::MAX, 33));
}

/// By `near` a player's own PC works out the place around them, and nobody waits for that; another's place they wait for.
#[test]
fn nobody_waits_for_their_own_place() {
    let by = |rule| [0, 1, 2].map(|owner| is_anothers(rule, owner, 1));
    assert_eq!(by(Some(Rule::Near)), [false, false, true]);
    assert_eq!(by(Some(Rule::Far)), [false, true, true]);
    assert_eq!(by(None), [false, true, true]);
    assert!(is_anothers(Some(Rule::Near), 1, 0), "a player of a test has no PC");
}

/// Whoever is in a sector the plan does not have, or goes there, is seen on every PC; who comes there from a sector with an owner
/// waits until a look has found them. A player of a test has no view, and who lies in no sector is `between`.
#[test]
fn a_sector_the_plan_does_not_have_is_seen_by_all() {
    let of = |players: &[(u32, u64)]| aside(players.iter().copied(), |key| key < 100);
    assert_eq!(of(&[(1, 7), (2, 99)]), 0);
    assert_eq!(of(&[(1, 901), (2, 7)]), 0b01);
    assert_eq!(of(&[(1, 901), (2, 905), (2, 7)]), 0b11, "in one, and on the way back or there");
    assert_eq!(of(&[(0, 901), (1, 0)]), 0);
    assert_eq!(of(&[(32, 901)]), 1 << 31, "the last slot too");
    let waits = |taken, aside| {
        [1, 2].map(|slot| {
            misses(Some(Rule::Near), 0, taken, slot) || is_far_off(Some(Rule::Near), 0, [aside, 0], slot)
        })
    };
    assert_eq!(waits(0, 0), [true; 2]);
    assert_eq!(waits(0b01, 0), [true; 2], "that view counts for another place, and may cease on the way");
    assert_eq!(waits(0b01, 0b01), [false, true]);
}
