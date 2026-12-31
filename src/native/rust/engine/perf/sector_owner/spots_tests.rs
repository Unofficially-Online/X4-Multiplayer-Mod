//! How a place is named, and how many go into one piece of news.
use super::spots::{Ties, fitting};

/// A place has its number among all that can be tied to the thing, and is found by it again; nothing beside them has one.
#[test]
fn a_place_is_found_by_its_number() {
    let own = Ties { first: 0x1000, end: 0x1000 + 3 * 0x160 };
    for number in 0..3 {
        assert_eq!(own.at(number).and_then(|at| own.number(at)), Some(number));
    }
    assert_eq!(own.at(3), None);
    assert_eq!(own.number(0x1000 + 3 * 0x160), None);
    assert_eq!(own.number(0x1008), None);
    assert_eq!(own.number(0xfff), None);
    assert_eq!(Ties { first: 0, end: 0 }.at(0), None);
}

/// A place costs one word, and three where it is of another thing than the one before.
#[test]
fn as_many_go_as_have_room() {
    let of_one = |many: u32| (0..many).map(|number| (7, number));
    assert_eq!(fitting(of_one(0)), 0);
    assert_eq!(fitting(of_one(5)), 5);
    let most = fitting(of_one(10_000));
    let each_another = fitting((0..10_000).map(|number| (u64::from(number) + 1, number)));
    assert!(each_another * 3 <= most + 2 && most + 2 < (each_another + 1) * 3);
    assert!(each_another > 0);
}
