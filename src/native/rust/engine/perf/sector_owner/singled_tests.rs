//! What one PC alone has is named by one look.
extern crate std;
use std::{vec, vec::Vec};

use super::equal::{GROUPS, Made, THING, ZONE, group_of, is_of_things, picked};
use super::singled::{Alone, Cells, MOST, is_cell, named};

/// The list of a PC that has `common` and those of `own`.
fn list(common: &[u64], own: &[(u64, u64)]) -> Vec<Made> {
    let mut cells = Cells::new();
    common.iter().for_each(|&key| cells.adds(key, THING));
    own.iter().for_each(|&(key, parts)| cells.adds(key, parts));
    cells.made().collect()
}

/// What is found by two lists, by its key.
fn found(first: &[Made], other: &[Made]) -> Option<Vec<Alone>> {
    let mut room = [Alone::NONE; MOST];
    let count = named(first.iter().copied(), other.iter().copied(), &mut room)?;
    let mut all = room[..count].to_vec();
    all.sort_unstable_by_key(|own| own.key);
    Some(all)
}

/// The keys of so many things of a save.
fn save(many: u64) -> Vec<u64> {
    (0x1_0000..0x1_0000 + many).collect()
}

/// The keys of rocks: made in this session, by their places.
fn rock(nth: u64) -> u64 {
    0xffff_ff00_0000_0000 | x4::lockstep::mix(nth) >> 24
}

/// THE FAULT (row 147): in a sector with 25,600 things some rocks were one PC's alone, all before the first look. A closer look took
/// the things of two or three groups, so five looks found them one after the other. One list names them all, whose each is, and
/// which is a zone.
#[test]
fn one_look_names_all_that_is_alone() {
    let common = save(25_600);
    let its: Vec<_> = (0..11).map(|nth| (rock(nth), THING)).chain([(0x7_1234, ZONE)]).collect();
    let his = [(rock(100), THING), (rock(101), THING), (0x7_4321, ZONE)];
    let all = found(&list(&common, &his), &list(&common, &its)).unwrap();
    assert_eq!(all.len(), 15);
    let has = |&(key, parts): &(u64, u64), is_first| all.contains(&Alone { key, parts, is_first });
    assert!(his.iter().all(|own| has(own, true)) && its.iter().all(|own| has(own, false)));

    // As it was: the groups of these are otherwise, and a closer look goes through some of them.
    let groups = (0..u64::from(GROUPS)).map(|of| {
        let parts = common.iter().filter(|&&key| u64::from(group_of(key, GROUPS)) == of).count() as u64;
        Made { of: u64::from(GROUPS) + of, sum: 1, parts }
    });
    let apart = its.iter().fold(0_u64, |all, &(key, _)| all | 1 << group_of(key, GROUPS));
    assert!(picked(apart, groups).count_ones() <= 3 && apart.count_ones() > 6);
}

/// Lists that are the same name nothing, and an empty sector has no cells.
#[test]
fn what_both_have_is_not_named() {
    let own = list(&save(3_000), &[(5, ZONE)]);
    assert_eq!(found(&own, &own), Some(vec![]));
    assert_eq!(list(&[], &[]), []);
    let one = list(&[], &[(rock(1), THING)]);
    assert!(one.len() == 3 && one.iter().all(|own| is_cell(own.of) && !is_of_things(own.of)));
    assert_eq!(found(&one, &[]), Some(vec![Alone { key: rock(1), parts: THING, is_first: true }]));
}

/// Two hundred are named nearly always: in one of these fifty sectors two of them share all their cells. When a field of a thousand is
/// one PC's alone none is, for some would be left out and nobody would know: the closer looks go through their groups then.
#[test]
fn what_is_too_much_is_left_to_the_closer_looks() {
    let common = save(5_000);
    let of = |from: u64, many: u64| (from..from + many).map(|nth| (rock(nth), THING)).collect::<Vec<_>>();
    let all = (0..50).filter_map(|from| found(&list(&common, &[]), &list(&common, &of(from * 1_000, 200))));
    let counts: Vec<_> = all.map(|all| all.len()).collect();
    assert!(counts.len() >= 48 && counts.iter().all(|&count| count == 200), "{counts:?}");
    assert_eq!(found(&list(&common, &[]), &list(&common, &of(0, 1_000))), None);
}
