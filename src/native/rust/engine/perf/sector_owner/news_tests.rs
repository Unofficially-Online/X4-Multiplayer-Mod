//! Who hands an event over, and news cut into records and joined again.
extern crate std;

use std::vec::Vec;

use x4::Cell;

use super::Decides::{Elsewhere, Everyone, Here};
use super::news::{Fate, fate, joined, parts, remembered, script_begins};
use super::records::{FIRST_NEWS, NEWS};

/// An event out of an owned sector goes to a script elsewhere by its owner's word alone, also when another owner runs that
/// script; one from outside, and one that stays inside, goes as X4 sends it, on every PC that runs the script. One of
/// another PC's sector hears nothing here.
#[test]
fn an_owner_tells_what_happens_inside() {
    let of = |raised| [Everyone, Here, Elsewhere].map(|hears| fate(raised, hears, false));
    assert_eq!(of(Everyone), [Fate::X4s, Fate::X4s, Fate::Deaf]);
    assert_eq!(of(Here), [Fate::Told, Fate::X4s, Fate::Told]);
    assert_eq!(of(Elsewhere), [Fate::Dropped, Fate::Dropped, Fate::Deaf]);
}

/// A death is no news, for every PC lets go in the same step; but a script that stands still here does not hear of it.
#[test]
fn a_death_reaches_no_script_that_stands_still() {
    for raised in [Everyone, Here, Elsewhere] {
        assert_eq!(fate(raised, Elsewhere, true), Fate::Deaf);
        assert_eq!(fate(raised, Everyone, true), fate(raised, Everyone, false));
        assert_eq!(fate(raised, Here, true), fate(raised, Here, false));
    }
}

/// Whose script reads is asked once in a run; another one's in the same step is asked for itself, and so is the same one's
/// next run, for its ship may have crossed a border.
#[test]
fn whose_script_reads_is_known_for_one_run() {
    script_begins();
    let asked = Cell::new(0);
    let of = |entity, step, outside| {
        remembered(entity, step, |own| {
            asked.set(asked.get() + own);
            outside
        })
    };
    assert!(of(1, 7, true) && of(1, 7, false));
    assert!(!of(20, 7, false) && !of(20, 7, true));
    assert_eq!(asked.get(), 21);
    assert!(of(20, 8, true));
    script_begins();
    assert!(!of(20, 8, false));
    assert_eq!(asked.get(), 61);
}

/// News of two PCs come part by part, one PC's between the other's: each is whole after its own last part, and the next
/// one of the same PC begins anew.
#[test]
fn news_come_in_parts() {
    let news = |count: u32, first: u32| -> Vec<Cell<u32>> {
        (0..count).map(|i| Cell::new(if i == 0 { count } else { first + i })).collect()
    };
    let bytes =
        |news: &[Cell<u32>]| news[1..].iter().flat_map(|word| word.get().to_le_bytes()).collect::<Vec<_>>();
    let (long, short) = (news(37, 100), news(16, 900));
    let [mine, theirs] = [&long, &short].map(|news| parts(news).collect::<Vec<_>>());
    assert_eq!([mine.len(), theirs.len()], [3, 1]);
    assert_eq!([mine[0].0, mine[1].0, mine[2].0, theirs[0].0], [NEWS[0], NEWS[0], NEWS[1], NEWS[1]]);
    for _ in 0..2 {
        assert!(joined(1, mine[0].0, &mine[0].1).is_none());
        let (own, length) = joined(2, theirs[0].0, &theirs[0].1).expect("one part");
        assert_eq!(own[..length], bytes(&short));
        assert!(joined(1, mine[1].0, &mine[1].1).is_none());
        let (own, length) = joined(1, mine[2].0, &mine[2].1).expect("the last part");
        assert_eq!(own[..length], bytes(&long));
    }
    assert!(joined(99, NEWS[1], &[0; 8]).is_none());
    // One that went in front of all that waited comes between the parts of another of the same PC.
    let kind = |own: u8| FIRST_NEWS[usize::from(own == NEWS[1])];
    assert!(joined(1, mine[0].0, &mine[0].1).is_none());
    let first: Vec<_> = mine.iter().filter_map(|(own, numbers)| joined(1, kind(*own), numbers)).collect();
    assert!(first.len() == 1 && first[0].0[..first[0].1] == bytes(&long));
    assert!(joined(1, mine[1].0, &mine[1].1).is_none());
    let (own, length) = joined(1, mine[2].0, &mine[2].1).expect("the last part");
    assert_eq!(own[..length], bytes(&long));
}
