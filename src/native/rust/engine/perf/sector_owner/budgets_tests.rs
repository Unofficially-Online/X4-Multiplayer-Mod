//! Tests of what a player's station needs, for everybody.
use super::alike;
use super::asked::is_told;
use super::budgets::{Need, covers, enough};
use super::struck::{Kept, Told};

/// Everybody knows of a station what was told last, and nothing is another answer than that it needs nothing.
#[test]
fn a_station_needs_what_was_told() {
    let all = Kept::<Need, 64>::new();
    assert_eq!(all.told(7, 100), None);
    for need in [Need([2, 5_000]), Need([2, 0])] {
        assert!(all.tell((7, 100, need), |_| false));
        assert_eq!((all.told(7, 100), all.told(7, 200)), (Some(need), None));
        assert!(need != Need::NONE);
    }
    all.forget(100);
    assert_eq!(all.told(7, 100), None);
}

/// A station nobody has told of needs what it has: X4's rule of what is over (more than one and a half times the need) and the
/// one of what is missing (nine tenths of it or less) both leave it alone. An empty one is short of money, as X4 has it, on
/// every PC.
#[test]
fn a_station_nobody_told_of_has_enough() {
    let own = Need([9, 300_000]);
    for has in [0u64, 1, 5_000_000] {
        let need = enough(own, Some([9, has])).map(|own| own.0[1]);
        assert_eq!(need, Some(has));
        assert!(need.is_some_and(|need| has * 2 <= need * 3 && (has == 0 || has * 10 > need * 9)));
    }
    assert_eq!(enough(own, None), None);
    assert_eq!(enough(own, Some([2, 7])), None); // another kind of number: X4's own answer stands
}

/// One question is answered by what was told; the least and the most money a player set are the same everywhere, and how much
/// there is the owner says (`truths`).
#[test]
fn one_question_of_the_four_is_told() {
    let [production, least, most, money] = [0x41d, 0x38e, 0x36c, 0x3ac];
    assert!(covers(production) && is_told(production) && !alike::covers(production));
    assert!([least, most].into_iter().all(|own| alike::covers(own) && !covers(own)));
    assert!(!covers(money) && !alike::covers(money));
}
