//! What is known of the conditions of a check put off, and what of it is told.
extern crate std;

use x4::Cell;

use super::answers;
use super::truths::{NODES, Nodes, ROUNDS, Truths, begin, ended, found, may_go_first, numbered, tell};

/// A condition,
const ONE: usize = 0x1000;
/// another,
const TWO: usize = 0x2000;
/// and the sector they look into.
const SECTOR: u64 = 7;

/// A check in which both were tried.
fn both(nodes: Nodes) -> Nodes {
    let mut nodes = nodes.begun();
    assert_eq!([ONE, TWO].map(|own| nodes.meet(own, SECTOR)), [Some(0), Some(1)]);
    nodes.ended()
}

/// How one stands.
fn how(place: usize, is_so: bool) -> Truths {
    Truths::default().and(place, is_so)
}

/// What is told goes in one word, and comes out of it.
#[test]
fn truths_go_in_a_word() {
    let own = how(0, true).and(NODES - 1, false).and(3, true);
    assert_eq!((own.of, own.yes), (0b1000_1001, 0b1001));
    assert_eq!(Truths::from_word(own.word()), own);
    assert_eq!(own.and(0, false), Truths { of: own.of, yes: 0b1000 });
}

/// What the owner tries for itself counts nowhere, to its end.
#[test]
fn a_try_is_the_owners_own_to_its_end() {
    let within = answers::while_asking(|| {
        answers::while_asking(|| ());
        answers::asking()
    });
    assert!(within && !answers::asking());
}

/// They go in front of all that waits, but for one that asks all to look again, and for those behind an older one.
#[test]
fn a_word_goes_in_front_unless_something_goes_before_it() {
    let words =
        |all: &[Truths]| all.iter().map(|own| Cell::new([7, own.word()])).collect::<std::vec::Vec<_>>();
    let [plain, again] =
        [words(&[how(0, true), how(1, false)]), words(&[how(0, true), how(1, true).again(2)])];
    assert_eq!([may_go_first(&plain, || false), may_go_first(&plain, || true)], [true, false]);
    assert!(!may_go_first(&again, || false));
}

/// A condition has its place by the order in which all PCs tried them, and keeps it; the ninth has none.
#[test]
fn a_condition_keeps_its_place() {
    let mut nodes = both(Nodes::NONE).begun();
    assert!(nodes.is_some() && !Nodes::NONE.is_some());
    assert_eq!(nodes.meet(TWO, SECTOR), Some(1));
    for i in 2..NODES {
        assert_eq!(nodes.meet(ONE + i, SECTOR), Some(i));
    }
    assert_eq!(nodes.meet(ONE + NODES, SECTOR), None);
    assert_eq!(nodes.meet(ONE, SECTOR), Some(0));
}

/// What was heard is known until a check does not come to it, or its thing lies in another sector.
#[test]
fn what_is_known_holds_while_it_is_tried() {
    let mut nodes = both(Nodes::NONE);
    assert!(nodes.hear(how(0, true).and(1, false)));
    assert_eq!([0, 1].map(|i| nodes.known(i)), [Some(true), Some(false)]);
    assert!(!nodes.hear(how(0, true)));
    assert!(nodes.hear(how(1, true)));

    let mut only_one = nodes.begun();
    only_one.meet(ONE, SECTOR);
    assert_eq!([0, 1].map(|i| only_one.ended().known(i)), [Some(true), None]);

    let mut moved = nodes.begun();
    moved.meet(ONE, SECTOR + 1);
    assert_eq!(moved.known(0), None);
}

/// Of a check nobody noted nothing can be known.
#[test]
fn a_place_without_a_condition_hears_nothing() {
    let mut nodes = both(Nodes::NONE);
    assert!(!nodes.hear(how(2, true)));
    assert!(!nodes.is_any_known());
}

/// By its own clock a script is told what all PCs take wrongly, once, and then only what has changed.
#[test]
fn only_what_the_others_take_wrongly_is_news() {
    let mut nodes = both(Nodes::NONE);
    let news = |nodes: &Nodes, taken, is_so| nodes.is_news(0, false, taken, is_so);
    assert!(news(&nodes, false, true) && news(&nodes, true, false));
    assert!(!news(&nodes, false, false) && !news(&nodes, true, true));

    nodes = nodes.told(how(0, true));
    assert!(!nodes.is_open(0));
    assert!(!news(&nodes, false, true), "it is on its way");
    assert!(news(&nodes, false, false), "it is on its way, and no longer so");
    nodes.hear(how(0, true));
    assert!(!news(&nodes, false, true));
    assert!(news(&nodes, false, false));
}

/// Of an event all are told, once.
#[test]
fn an_event_is_told_once() {
    let mut nodes = both(Nodes::NONE);
    assert!(nodes.is_news(0, true, false, false));
    nodes = nodes.told(how(0, false));
    assert!(!nodes.is_news(0, true, false, true));
    nodes.hear(how(1, true));
    assert!(!nodes.is_news(1, true, false, true));
}

/// A script that waits again after it went on does not go on with the same word twice; its owner tells it anew.
#[test]
fn a_word_is_used_once() {
    let mut nodes = both(Nodes::NONE).told(how(0, true));
    nodes.hear(how(0, true));
    let nodes = nodes.used();
    assert_eq!(nodes.known(0), None);
    assert!(nodes.is_news(0, false, false, true));
}

/// What is on its way is still told when a check did not come to it, or it would be told twice.
#[test]
fn what_is_on_its_way_stays_told() {
    let nodes = both(Nodes::NONE).told(how(1, true));
    let mut only_one = nodes.begun();
    only_one.meet(ONE, SECTOR);
    let mut nodes = only_one.ended();
    assert!(!nodes.is_open(1));
    nodes.hear(how(1, true));
    let mut only_one = nodes.begun();
    only_one.meet(ONE, SECTOR);
    assert!(only_one.ended().is_open(1));
}

/// The owner finds that all PCs take a condition rightly for not so. It keeps that to itself while the script asks again by
/// itself. It tells it when the script is over with that, or goes on: only the open condition keeps it waiting then.
#[test]
fn what_all_take_rightly_is_told_when_the_script_waits_for_it() {
    let told_when = |all_true, is_over| {
        begin(both(Nodes::NONE), false);
        found(0, false);
        !tell(Some(5), ended(all_true, is_over, true)).is_open(0)
    };
    assert!(!told_when(false, false));
    assert!(told_when(true, false));
    assert!(told_when(false, true));
    super::truths::forget();
}

/// No two checks of one step, or of two steps one behind the other, have one number; one too many has none.
#[test]
fn a_number_names_one_check() {
    let last = (0..).take_while(|&many| numbered(7, many).is_some()).last();
    let last = last.expect("some have one");
    assert_eq!(numbered(7, last).map(|own| own + 1), numbered(8, 0));
    assert_eq!(numbered(7, last + 1), None);
    assert_ne!(numbered(7, 0), numbered(7, 1));
}

/// A try that found a station old says nothing of its condition: every PC looks again, some rounds at most.
#[test]
fn a_look_at_old_stock_is_made_again() {
    let again = Truths::default().and(1, true).again(0);
    assert_eq!((again.of, again.yes), (0b10, 0b11));
    assert!(again.asks_again() && !Truths::default().and(1, true).asks_again());
    assert_eq!(Truths::from_word(again.word()), again);

    let mut nodes = Nodes::NONE;
    assert_eq!([0x10, 0x20].map(|at| nodes.meet(at, 7)), [Some(0), Some(1)]);
    for round in 0..ROUNDS {
        assert_eq!((nodes.rounds(0), nodes.rounds(1)), (round, 0));
        nodes = nodes.again(0);
    }
    assert_eq!((nodes.rounds(0), nodes.again(1).rounds(1), nodes.tried(0).rounds(0)), (ROUNDS, 1, 0));
    assert!(nodes.told(again).is_open(0) && !nodes.told(again).is_open(1));
    assert!(nodes.hear(again));
    assert_eq!((nodes.known(0), nodes.known(1)), (None, Some(true)));
    assert!(!nodes.hear(Truths::default().again(0)), "nothing new is known by that");
    nodes.meet(0x10, 9);
    assert_eq!(nodes.rounds(0), 0, "another sector, another owner");
}
