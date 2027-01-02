//! Who gets the sectors nobody is near, by what every line carries up.
use super::records::{DOORS, LINE};
use super::slow_lines::{
    LEAST, SAYS_AT, Said, WAITS, carries, heard, is_late, slow, takers, takers_at, word,
};
use super::travel::{STAYS, deal, is_dealt};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// A line that carries little, and a good one.
const LINES: [u64; 2] = [950, 40_000];

/// What players with such lines have said, from slot 1 on; None: nothing yet.
fn said(lines: &[Option<u64>]) -> Said {
    let mut all = [0; PLAYERS_MAX];
    all.iter_mut().zip(lines).for_each(|(own, line)| *own = line.map_or(0, word));
    all
}

/// The record has one door, and makes nothing with a number of this PC's own.
#[test]
fn the_record_has_a_door() {
    let mut doors = DOORS.iter().filter(|door| (door.first..=door.last).contains(&LINE));
    assert!(doors.next().is_some_and(|door| !door.own_numbers));
    assert!(doors.next().is_none());
}

/// A number is taken as it is; none, and what is no number, says that the line is not known, and that is no slow one.
#[test]
fn what_is_no_number_is_not_known() {
    let texts = [b"950" as &[u8], b"0", b"", b"fast", b"-5", b"99999999999"];
    assert_eq!(texts.map(|text| carries(Some(text))), [950, 0, 0, 0, 0, u32::MAX - 1]);
    assert_eq!(carries(None), 0);
    assert_eq!([0, 950, u64::MAX].map(word), [1, 951, u32::MAX]);
    assert_eq!(slow(&said(&[Some(0), None, Some(u64::MAX), Some(1)])), 0b1000);
}

/// The limit itself is enough, one less is not.
#[test]
fn a_line_is_slow_below_the_limit() {
    let least = u64::from(LEAST);
    assert_eq!(slow(&said(&[Some(least), Some(least - 1), Some(least + 1)])), 0b010);
}

/// Every mix of slow and good lines for one to eight players: who has a slow one gets none of the sectors nobody is near and
/// keeps what they are alone near; each such sector goes to a good one, if there is any; and with no good one nobody gets any,
/// and nothing is about to be dealt, for no turn begins on any PC while something is.
#[test]
fn a_slow_line_gets_only_its_own_surroundings() {
    for players in 1..=PLAYERS_MAX {
        let there = u32::MAX >> (32 - players);
        for slow_ones in 0..=there {
            let mut lines = [None; PLAYERS_MAX];
            for (at, line) in lines.iter_mut().enumerate().take(players) {
                *line = Some(LINES[usize::from(slow_ones >> at & 1 == 0)]);
            }
            let said = said(&lines);
            assert_eq!((heard(&said), slow(&said)), (there, slow_ones));
            let may_have = takers_at(SAYS_AT + 1, SAYS_AT, there, &said);
            assert_eq!(may_have, there & !slow_ones);
            assert_eq!(is_dealt(may_have, 0), slow_ones != there);
            let mut loads = [0; PLAYERS_MAX];
            for objects in 1..=40 {
                let slot = deal(&mut loads, may_have, 0, objects);
                assert_eq!(slot == 0, slow_ones == there);
                assert!(slot == 0 || may_have >> (slot - 1) & 1 == 1, "{slot} of {may_have:b}");
            }
            for slot in 1..=players as u32 {
                assert!(is_dealt(may_have, slot));
                assert_eq!(deal(&mut loads, may_have, slot, 1), slot);
            }
        }
    }
}

/// All carry little: nobody gets them, also not the best of them, and who has left counts for nothing.
#[test]
fn when_all_are_slow_nobody_gets_them() {
    let least = u64::from(LEAST);
    assert_eq!(takers(0b111, &said(&[Some(950), Some(least - 1), Some(700)])), 0);
    assert_eq!(takers(0b101, &said(&[Some(950), Some(least), Some(3_200)])), 0);
    assert_eq!(takers(0, &said(&[])), 0);
}

/// The host has no number and counts as good: they get all when everybody else is slow. One who has set a number by hand is dealt
/// to by it, as anybody else.
#[test]
fn a_server_is_a_place_as_any_other() {
    let [little, much] = LINES.map(Some);
    assert_eq!(takers(0b111, &said(&[Some(0), little, little])), 0b001);
    assert_eq!(takers(0b111, &said(&[little, much, much])), 0b110);
    assert_eq!(takers(0b111, &said(&[little, little, much])), 0b100);
}

/// Nobody is dealt such a sector before all who play have said it, but a word that never comes is not waited for for ever, and
/// who left is not at all. All of it is over before the first one is due by the clock.
#[test]
fn all_say_it_before_the_first_sector_is_dealt() {
    let [little, much] = LINES.map(Some);
    let (all, one_lacks) = (said(&[much, little, much]), said(&[much, little, None]));
    assert_eq!(takers_at(SAYS_AT - 1, 0, 0b111, &all), 0);
    assert_eq!(takers_at(SAYS_AT, SAYS_AT, 0b111, &all), 0b101);
    let last = SAYS_AT + WAITS;
    let waits = [SAYS_AT, last - 1, last].map(|tick| takers_at(tick, SAYS_AT, 0b111, &one_lacks));
    assert_eq!(waits, [0, 0, 0b101]);
    assert_eq!(takers_at(SAYS_AT + 1, SAYS_AT, 0b011, &one_lacks), 0b001);
    // A record comes back some 20 to 40 steps later, and nobody waits beyond the step in which the first one is due: the sharing
    // begins in 600 (launcher/hostswitches.py, X4MP_SECTOR_OWNER), and so it is said then.
    const BEGINS: u64 = 600;
    const { assert!(SAYS_AT <= BEGINS && BEGINS + 40 < STAYS && BEGINS + WAITS <= STAYS) };
}

/// A word counts up to the step before the one from which nobody waits for it: from then on the sectors go round, and it changes
/// nothing. Before it could be said at all none is late.
#[test]
fn a_late_word_is_heard_by_nobody() {
    let last = SAYS_AT + WAITS;
    assert_eq!([SAYS_AT, last - 1, last, last + 900].map(|tick| is_late(tick, SAYS_AT)), [false, false, true, true]);
    assert!(!is_late(last, 0));
    // From the step on in which a word is late the dealing goes on without it.
    let one_lacks = said(&[Some(40_000), None]);
    for tick in SAYS_AT..last + 3 {
        assert_eq!(takers_at(tick, SAYS_AT, 0b11, &one_lacks) != 0, is_late(tick, SAYS_AT));
    }
}
