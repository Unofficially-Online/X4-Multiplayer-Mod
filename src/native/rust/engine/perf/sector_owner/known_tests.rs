//! Whose word counts when something becomes known, and what is on its way.
use super::Decides::{Elsewhere, Everyone, Here};
use super::known::{
    ALL, Fate, Finds, Heard, Opens, Recent, Way, all_have, fate, finder, finder_of_work, looks, said_of,
};

/// In an owned sector the owner's word counts alone, whoever works there; outside X4 does it on every PC, and what the
/// owner's work finds outside goes to all by a record, too.
#[test]
fn in_an_owned_sector_only_the_owner_finds_something() {
    let of = |whose| [Everyone, Here, Elsewhere].map(|lies| fate(whose, lies));
    assert_eq!(of(Everyone), [Fate::X4s, Fate::Told, Fate::Left]);
    assert_eq!(of(Here), [Fate::Told; 3]);
    assert_eq!(of(Elsewhere), [Fate::Left; 3]);
}

/// Where nobody owns the sector the old owner finds what was its own a moment ago, and everybody what was nobody's.
#[test]
fn what_has_just_left_its_owner_is_the_old_owners_to_find() {
    assert_eq!(
        [None, Some(2), Some(1), Some(0)].map(|before| finder(before, 2)),
        [Everyone, Here, Elsewhere, Elsewhere]
    );
}

/// So does what X4's own work finds there, but nobody is left out: where the old owner has gone every PC does it at once.
#[test]
fn what_x4_raises_at_an_opening_is_the_old_owners_to_tell() {
    let of = |before| [1, 2].map(|own| fate(Everyone, finder_of_work(before, own)));
    assert_eq!(of(Some(1)), [Fate::Told, Fate::Left]);
    assert_eq!(of(Some(0)), [Fate::X4s; 2]);
    assert_eq!(of(None), [Fate::X4s; 2]);
}

/// The others have a thing that was made under an owner once a turn has told it, and whenever its sector is not this PC's, but
/// not what X4 made of a region there for this PC alone; who lies in no sector is on its way somewhere.
#[test]
fn a_thing_made_under_an_owner_is_named_when_all_have_it() {
    let of = |is_told, is_lone| {
        [Some(Here), Some(Everyone), Some(Elsewhere), None].map(|lies| all_have(lies, || is_told, || is_lone))
    };
    assert_eq!([of(false, false), of(true, false)], [[false, true, true, false], [true, true, true, false]]);
    assert_eq!([of(false, true), of(true, true)], [[false; 4], [true, false, false, false]]);
}

/// The last one it left counts, by the thing or by its sector; the oldest go first, and early when there is no room.
#[test]
fn things_are_their_old_owners_for_a_while() {
    let own = Recent::<3>::new();
    assert_eq!([own.add(5, 1, 100), own.add(6, 2, 110), own.add(5, 2, 120)], [None; 3]);
    assert_eq!(
        [[5, 0], [0, 6], [9, 6], [9, 0], [0, 0]].map(|own_ones| own.owner(own_ones)),
        [Some(2), Some(2), Some(2), None, None]
    );
    assert_eq!(own.take(109), None);
    assert_eq!([own.take(119), own.take(119), own.take(120), own.take(900)], [Some(6), None, Some(5), None]);
    assert_eq!([1, 2, 3, 4].map(|runtime| own.add(runtime, 1, 200)), [None, None, None, Some(1)]);
    assert_eq!([[1, 0], [2, 0], [4, 0]].map(|own_ones| own.owner(own_ones)), [None, Some(1), Some(1)]);
}

/// X4 finds a thing again in every look until it knows it: that is told once, for each faction, until it is done.
#[test]
fn a_discovery_on_its_way_is_not_told_again() {
    let own = Opens::<3>::new();
    let (first, other, for_all) = ([5, 0x77], [5, 0x88], [5, ALL]);
    for told in [first, other, for_all] {
        assert!(!own.has(told));
        assert!(own.add(told));
    }
    assert!(!own.add([6, 0x77]));
    assert!([first, other, for_all].into_iter().all(|told| own.has(told)));
    assert!(!own.has([6, 0x77]), "no room: it is told again");
    own.remove(first);
    own.remove(first);
    assert!(!own.has(first) && own.has(other) && own.has(for_all));
    own.add([6, 0x77]);
    assert!(own.has([6, 0x77]), "there is room again");
}

/// What the radar finds is told in the order it was found, once; a full list takes no more until something was told.
#[test]
fn finds_of_the_radar_wait_for_the_message() {
    let own = Finds::<2>::new();
    assert!(own.take().is_none() && !own.add(0, 0x77), "without an ID it would shut the list");
    for round in 1..=3 {
        assert!(own.add(round, 0x77) && own.add(round + 10, 0x88));
        assert!(!own.add(99, 0x77), "no room");
        assert_eq!(own.take(), Some((round, 0x77)));
        assert!(own.add(round + 20, 0x77), "there is room again");
        assert_eq!(
            [own.take(), own.take(), own.take()],
            [Some((round + 10, 0x88)), Some((round + 20, 0x77)), None]
        );
    }
}

/// How a thing became known is kept per thing and player; the last one counts, and the oldest ones go.
#[test]
fn the_last_way_a_thing_became_known_is_kept() {
    let heard = Heard::<3>::new();
    assert_eq!(heard.last(7, None), 0);
    heard.add(7, 1, 100, Way::Radar);
    heard.add(7, 2, 200, Way::Mission);
    assert_eq!([Some(1), Some(2), Some(3), None].map(|whom| heard.last(7, whom)), [801, 1603, 0, 1603]);
    heard.add(7, 1, 300, Way::Back);
    assert_eq!([heard.last(7, Some(1)), heard.last(8, None)], [2406, 0]);
    heard.add(8, 1, 400, Way::Step);
    heard.add(8, 1, 500, Way::Step);
    assert_eq!([heard.last(7, Some(2)), heard.last(7, Some(1))], [0, 2406], "the third has gone, too");
}

/// Few things that wait are all looked at in each step, many by turns: each comes within some steps.
#[test]
fn many_things_that_wait_are_looked_at_by_turns() {
    assert_eq!([looks(0, 0), looks(10, 7), looks(64, 64)], [(0, 0), (0, 10), (0, 64)]);
    let (mut next, mut seen) = (0, [false; 264]);
    for _ in 0..5 {
        let (from, many) = looks(seen.len(), next);
        next = from + many;
        seen.iter_mut().skip(from).take(many).for_each(|own| *own = true);
    }
    assert!(seen.iter().all(|&own| own));
    assert_eq!(looks(seen.len(), next), (0, 64), "and from the first one again");
}

/// A rock only one PC has does not part the sum; any other thing that is not here does, and so does who knew it.
#[test]
fn a_rock_one_pc_lacks_leaves_the_sum_alike() {
    let all = [None, Some(false), Some(true)];
    assert!(all.iter().all(|&was| said_of(was, true) == said_of(None, true)));
    assert_eq!(all.map(|was| said_of(was, false)), [2, 0, 1]);
    assert!(all.iter().all(|&was| said_of(was, false) != said_of(was, true)));
}
