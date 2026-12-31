//! How long the lines at a station's docks are, for everybody.
use super::asked::is_told;
use super::jams::{CODE, Level, WORDS, covers, go, note, with_level};
use super::struck::{Kept, Told};
use super::values::Reader;
use super::{attention, budgets, happened, talk_lines, truths};

/// A station nothing was told of is normal, one that is normal again needs no place, and in another sector it is another matter.
#[test]
fn a_station_is_as_was_told_last() {
    let all = Kept::<Level, 64>::new();
    assert_eq!(all.of(7, 100), Level::NONE);
    for level in [2, 3, 2].map(Level) {
        assert!(note(&all, (7, 100, level), |_| false));
        assert_eq!([all.of(7, 100), all.of(7, 200), all.of(8, 100)], [level, Level::NONE, Level::NONE]);
    }
    assert!(note(&all, (7, 100, Level::NONE), |_| false));
    assert_eq!((all.of(7, 100), all.all().count()), (Level::NONE, 0));
}

/// The stand-in has the level that was told, and all else as the station has it.
#[test]
fn the_stand_in_differs_by_the_level_alone() {
    let own = core::array::from_fn::<u64, WORDS, _>(|at| 0x1111_2222_0000_0001 + at as u64);
    let other = with_level(own, Level(3));
    assert_eq!((other.len() - 1) * size_of::<u64>(), 0xa10);
    assert_eq!(other[..WORDS - 1], own[..WORDS - 1]);
    assert_eq!(other[WORDS - 1], own[WORDS - 1] >> 32 << 32 | 3);
}

/// One question is answered so, for all; half a piece of news says nothing, and its first word is no other's.
#[test]
fn one_question_is_told() {
    assert!(covers(0x301) && is_told(0x301));
    assert!(!attention::covers(0x301) && !budgets::covers(0x301) && !covers(0x41));
    assert!([0, 8, 12, 16, 19].into_iter().all(|length| go(Reader(&[1; 20][..length])).is_none()));
    let others = [attention::CODE, budgets::CODE, happened::CODE, truths::CODE, talk_lines::CODE];
    assert!(others.into_iter().all(|other| other != CODE));
}
