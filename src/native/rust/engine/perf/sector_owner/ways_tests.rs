//! Where a way is looked for, and which places are one.
use x4::Address;

use super::Decides;
use super::ways::{beside, grain, heard, only, root, speaks};

/// X4 takes the first of the two that the beginning is in, and only the first when a way ends in what it begins in.
#[test]
fn the_first_that_holds_both_ends() {
    assert_eq!(root([5, 6], false, |own| own == 5 || own == 6), Some(5));
    assert_eq!(root([5, 6], false, |own| own == 6), Some(6));
    assert_eq!(root([5, 6], true, |own| own == 6), None);
    assert_eq!(root([0, 6], false, |own| own == 6), Some(6));
    assert_eq!(root([0, 0], false, |_| true), None);
    assert_eq!(root([5, 5], false, |own| own == 6), None);
}

/// Until the owner has answered it is as where nobody is near; then it is what the owner said.
#[test]
fn nobody_waits_for_the_first_answer() {
    assert_eq!([heard(None, 1.0), heard(None, 0.0)], [1.0, 0.0]);
    assert_eq!([heard(Some(1.0), 0.0), heard(Some(0.0), 1.0)], [1.0, 0.0]);
}

/// One PC answers for all: the owner's, and where there is none that of the lowest slot somebody plays in; nobody's before
/// anybody plays.
#[test]
fn one_pc_speaks_for_all() {
    for first in 0..=8 {
        let all =
            |decided: fn(u32) -> Decides| (1..=8).filter(|&own| speaks(decided(own), first, own)).count();
        assert_eq!(all(|_| Decides::Everyone), usize::from(first != 0));
        assert_eq!(all(|own| if own == 3 { Decides::Here } else { Decides::Elsewhere }), 1);
        assert!(first == 0 || speaks(Decides::Everyone, first, first));
    }
}

/// Somebody stands beside those who go on by one PC's word where every PC asks about a place nobody owns, and nowhere else is it
/// looked for.
#[test]
fn who_stands_beside_one_is_looked_for_only_where_it_counts() {
    assert_eq!(beside(Decides::Everyone, true, || Some(7)), Some(7));
    assert_eq!(beside(Decides::Everyone, true, || None), None);
    let never = || unreachable!("nobody is looked for");
    for (decides, is_common) in [
        (Decides::Everyone, false),
        (Decides::Here, true),
        (Decides::Elsewhere, true),
        (Decides::Here, false),
    ] {
        assert_eq!(beside(decides, is_common, never), None);
    }
}

/// Places nearer than a quarter of a metre to the same half metre are one, and the order of the numbers counts.
#[test]
fn places_near_to_each_other_are_one() {
    assert_eq!(grain([1.0, 0.0, 2.0]), grain([1.2, -0.2, 2.1]));
    assert_ne!(grain([1.0, 0.0, 2.0]), grain([1.5, 0.0, 2.0]));
    assert_ne!(grain([1.0, 0.0, 2.0]), grain([2.0, 0.0, 1.0]));
}

/// Where there is room, X4's list does not grow.
fn no_growth(_: Address, _: Address, _: Address) {
    panic!("there is room");
}

/// X4's list of who is on the way has the one everybody hears of, whoever was in it here, or nobody.
#[test]
fn a_list_has_the_one_or_nobody() {
    let at = |own: &mut [usize]| own.as_mut_ptr().expose_provenance();
    let mut held = [5_usize, 6];
    let first = at(&mut held);
    let own = |list: &mut [usize; 3]| Address::new(at(list));
    let mut list = [first, first + 16, first + 16];
    only(own(&mut list), Address::new(7), no_growth);
    assert_eq!((list, held[0]), ([first, first + 8, first + 16], 7));
    only(own(&mut list), Address::NULL, no_growth);
    assert_eq!(list, [first, first, first + 16]);
    let mut list = [0; 3];
    only(own(&mut list), Address::NULL, no_growth);
    let mut grown = (0, 0);
    only(own(&mut list), Address::new(7), |_, end, one| grown = (end.value(), one.load_plain::<usize>()));
    assert_eq!((list, grown), ([0; 3], (0, 7)), "X4's own growth puts it there");
}
