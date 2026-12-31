//! Tests of which ships are posed alone, and when.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::Cell;

use super::chairs::{Added, Told, add, now};
use super::poses::BETWEEN;

/// docks33-gun2: the opening of 1,792 posed all in 1,793 and in 1,817, and the chair came to rest between them. Its ship is posed
/// in each step between the two, and not in these, in which all are.
#[test]
fn a_ship_whose_chair_was_told_is_posed_until_the_second_time() {
    let list: [Cell<Told>; 2] = [const { Cell::new((0, 0)) }; 2];
    let used = AtomicUsize::new(0);
    let mut to = [(0, 0); 2];
    assert_eq!(add(&list, &used, (0xbfba5, 1_793)), Added::New);
    let posed = |tick, to: &mut [Told]| now(&list, &used, tick, to);
    assert_eq!(posed(1_793, &mut to), 0);
    let steps = (1_794..1_793 + BETWEEN).filter(|&tick| posed(tick, &mut to) == 1).count() as u64;
    assert_eq!((steps, to[0]), (BETWEEN - 1, (0xbfba5, 1_793)));
    // the second time tells the chair once more, before the ship leaves the list: it does not begin again
    assert_eq!(add(&list, &used, (0xbfba5, 1_793 + BETWEEN)), Added::Known);
    assert_eq!((posed(1_793 + BETWEEN, &mut to), used.load(Relaxed)), (0, 0));
}

/// Two players' ships go each by its own time, and one too many is not lost without a word.
#[test]
fn each_ship_has_its_own_time() {
    let list: [Cell<Told>; 2] = [const { Cell::new((0, 0)) }; 2];
    let used = AtomicUsize::new(0);
    let mut to = [(0, 0); 2];
    assert_eq!(add(&list, &used, (0x92dab, 100)), Added::New);
    assert_eq!(add(&list, &used, (0xbfba5, 110)), Added::New);
    assert_eq!(add(&list, &used, (0x5261f, 110)), Added::Full);
    assert_eq!((now(&list, &used, 111, &mut to), to), (2, [(0x92dab, 100), (0xbfba5, 110)]));
    assert_eq!((now(&list, &used, 100 + BETWEEN, &mut to), to[0]), (1, (0xbfba5, 110)));
    assert_eq!((now(&list, &used, 110 + BETWEEN, &mut to), used.load(Relaxed)), (0, 0));
}
