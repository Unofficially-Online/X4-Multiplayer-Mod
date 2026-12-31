//! What scripts are told of the things of a sector that has just opened.
extern crate std;
use std::vec::Vec;

use x4::Cell;
use x4::data::value::proposed::TYPE_LIST;

use super::answers;
use super::first_answers::{List, Told, parts};

/// What `told` has now, by name.
fn all<const N: usize>(told: &Told<N>) -> Vec<(u64, u64)> {
    let mut all = Vec::new();
    told.take(|name, sum| all.push((name, sum)));
    all.sort_unstable();
    all
}

/// What the log has of these questions (thing, kind, asker, answer): the things' numbers and the kinds'.
fn log(asked: &[(u64, u32, u64, u64)]) -> [Vec<(u64, u64)>; 2] {
    let (things, kinds) = (Told::<8>::new(), Told::<8>::new());
    for &(key, kind, asker, answer) in asked {
        let [thing, of_kind] = parts(key, kind, asker, answer);
        assert!(things.add(key, thing) && kinds.add(u64::from(kind) + 1, of_kind));
    }
    [all(&things), all(&kinds)]
}

/// The names that are otherwise.
fn unlike(one: &[(u64, u64)], other: &[(u64, u64)]) -> Vec<u64> {
    assert_eq!(one.len(), other.len());
    one.iter().zip(other).filter(|(one, other)| one != other).map(|(one, _)| one.0).collect()
}

/// The order of the questions does not matter; who asked, and what each was told, does.
#[test]
fn the_same_answers_make_the_same_numbers() {
    let one = log(&[(7, 5, 1, 10), (7, 5, 2, 20), (7, 6, 1, 30)]);
    assert_eq!(log(&[(7, 5, 2, 20), (7, 6, 1, 30), (7, 5, 1, 10)]), one);
    assert_ne!(log(&[(7, 5, 1, 20), (7, 5, 2, 10), (7, 6, 1, 30)]), one);
}

/// Another answer is seen at its thing and at its kind, and nowhere else.
#[test]
fn another_answer_names_its_thing_and_its_kind() {
    let of = |answer: u64| log(&[(7, 0, 1, 10), (7, 9, 1, answer), (8, 9, 1, 10), (8, 3, 2, 10)]);
    let ([things, kinds], [other_things, other_kinds]) = (of(1), of(2));
    assert_eq!(unlike(&things, &other_things), [7]);
    assert_eq!(unlike(&kinds, &other_kinds), [9 + 1]);
}

/// Two things that change answers with each other, and one whose two kinds do, are seen as well.
#[test]
fn answers_that_change_places_are_seen() {
    let [one, other] = [[10, 20], [20, 10]].map(|[a, b]| log(&[(7, 5, 1, a), (8, 5, 1, b)]));
    assert_eq!((unlike(&one[0], &other[0]).len(), unlike(&one[1], &other[1]).len()), (2, 1));
    let [one, other] = [[10, 20], [20, 10]].map(|[a, b]| log(&[(7, 5, 1, a), (7, 6, 1, b)]));
    assert_eq!((unlike(&one[0], &other[0]).len(), unlike(&one[1], &other[1]).len()), (1, 2));
}

/// The keys of the objects in `words`; None: that is no list.
fn listed(words: &[u32]) -> Option<Vec<u64>> {
    let words: Vec<_> = words.iter().map(|&word| Cell::new(word)).collect();
    let mut keys = Vec::new();
    answers::each_in(&words, |key| keys.push(key)).then_some(keys)
}

/// A list is read as it was written: an object is its type and its key in two words, one only this PC has is a single 0.
#[test]
fn a_list_is_read_as_it_was_written() {
    let object = 0x4c;
    assert_eq!(
        listed(&[TYPE_LIST, 3, object, 0xa134e, 0, 0, object, 0x62b5_d474, 0x8007_f452, 9, 9]),
        Some([0xa134e, 0, 0x8007_f452_62b5_d474].into())
    );
    assert_eq!(listed(&[TYPE_LIST, 0, object, 7, 0]), Some([].into()));
    assert_eq!((listed(&[object, 7, 0]), listed(&[])), (None, None));
}

/// Another order is told from another list.
#[test]
fn an_order_is_told_from_what_is_in_it() {
    let of = |keys: &[u64]| keys.iter().fold(List::default(), |list, &key| list.next(key));
    let (one, turned, more) = (of(&[5, 6, 7]), of(&[6, 5, 7]), of(&[5, 6, 7, 0]));
    assert_eq!((one, one.set), (of(&[5, 6, 7]), turned.set));
    assert_ne!(one.order, turned.order);
    assert_ne!(one.set, more.set);
}

/// A ship that asks twice has the last answer, not both.
#[test]
fn the_last_answer_stands() {
    let told = Told::<2>::new();
    assert_eq!(
        [(3, 9), (3, 4), (5, 1), (6, 1)].map(|(name, one)| told.put(name, one)),
        [true, true, true, false]
    );
    assert_eq!(all(&told), [(3, 4), (5, 1)]);
}

/// With no room it says so; a step's names are gone with its lines.
#[test]
fn one_too_many_is_counted() {
    let told = Told::<2>::new();
    assert_eq!([3, 4, 5, 3].map(|name| told.add(name, 1)), [true, true, false, true]);
    assert_eq!(all(&told), [(3, 2), (4, 1)]);
    assert!(all(&told).is_empty());
}
