//! Tests of the plans of interiors that are under way while all PCs look at a sector.
use super::plans::{NOTHING, ROOM, are_alike, is_common, read, write};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// What the first four slots have told, and nobody else.
fn told(first: [u64; 4]) -> [u64; PLAYERS_MAX] {
    core::array::from_fn(|at| first.get(at).copied().unwrap_or(0))
}

/// A sector opens where all who play have told the same of their plans, whether that is none or some.
#[test]
fn plans_that_are_the_same_hold_nothing_up() {
    assert_eq!(are_alike(&told([NOTHING, NOTHING, 0, 0]), 0b0011), Some(true));
    assert_eq!(are_alike(&told([77, 77, 77, 0]), 0b0111), Some(true), "some, and the same ones");
    assert_eq!(are_alike(&told([77, 5, 77, 0]), 0b0101), Some(true), "the second has left");
    assert_eq!(are_alike(&told([77, 0, 0, 0]), 0b0001), Some(true), "nobody else is there");
}

/// Where somebody has others, or none, each has to say that it has none any more.
#[test]
fn plans_that_are_not_are_waited_for() {
    assert_eq!(are_alike(&told([77, NOTHING, 0, 0]), 0b0011), Some(false));
    assert_eq!(are_alike(&told([77, 77, 78, 0]), 0b0111), Some(false));
    assert_eq!(are_alike(&told([NOTHING, 77, 0, 0]), 0b0011), Some(false), "the second did not say so yet");
    assert_eq!(are_alike(&told([NOTHING, NOTHING, 78, 0]), 0b0011), Some(true));
}

/// Nobody takes a word that did not come for the same: a closer look may begin before all have told their marks.
#[test]
fn plans_nobody_told_of_are_not_the_same() {
    assert_eq!(are_alike(&told([0, 0, 0, 0]), 0b0011), None);
    assert_eq!(are_alike(&told([77, 0, 77, 0]), 0b0111), None);
}

/// The rows of the first three slots, and nobody else's.
fn rows(first: [&[u64]; 3]) -> [[u64; ROOM]; PLAYERS_MAX] {
    let own = |at: usize, of: usize| first.get(at).and_then(|row| row.get(of)).copied().unwrap_or(0);
    core::array::from_fn(|at| core::array::from_fn(|of| own(at, of)))
}

/// What each has told of its plans, one for one: only what all have waits for the opening.
#[test]
fn a_plan_that_somebody_lacks_is_known() {
    let told = rows([&[7, 8, 9], &[9, 7], &[9, 5]]);
    assert!(is_common(9, &told, 0b0111) && !is_common(7, &told, 0b0111) && !is_common(5, &told, 0b0111));
    assert!(is_common(7, &told, 0b0011), "the third has left");
    assert!(!is_common(7, &told, 0b1011), "the fourth has none");
    assert!(!is_common(0, &told, 0b0111), "it has no key: nobody can say who else has it");
}

/// A row comes to the others as it was, also an empty and a full one; half a row is none.
#[test]
fn a_row_of_plans_is_told_whole() {
    let mut room = [0xff; (ROOM + 1) * 8];
    let full: [u64; ROOM] = core::array::from_fn(|at| at as u64 + 1);
    for row in [&full[..0], &full[..3], &full] {
        let used = write(&mut room, row.iter().copied()).expect("there is room");
        assert_eq!(used, (row.len() + 1) * 8);
        let told = read(&room[..used]).expect("it was just written");
        assert!(told[..row.len()] == *row && told[row.len()..].iter().all(|&own| own == 0));
        assert!(row.is_empty() || read(&room[..used - 8]).is_none());
    }
    assert!(write(&mut room[..24], full[..3].iter().copied()).is_none());
}
