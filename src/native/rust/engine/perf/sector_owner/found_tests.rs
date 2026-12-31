//! Tests of the sectors that are opened for a found ship.
use super::found::{Finds, LONGEST, MORE, Stay, TRIES, WINDOW};

/// The time begins when the sector is nobody's, however long its hand-over takes, and ends when no pod flies.
#[test]
fn a_sector_stays_open_for_its_time() {
    let mut stay = Stay::new(100);
    let pod = || panic!("nobody looks for a pod before the time is over");
    assert!((101..400).all(|tick| stay.goes_on(tick, false, pod)), "it still has an owner");
    assert!((400..400 + WINDOW).all(|tick| stay.goes_on(tick, true, pod)));
    assert!(!stay.goes_on(400 + WINDOW, true, || false));
}

/// A pod under way keeps it open, looked for once in `MORE` steps, but not for good.
#[test]
fn a_pod_keeps_it_open_for_a_while() {
    let mut stay = Stay::new(0);
    let mut looks = 0;
    let mut tick = 1;
    while stay.goes_on(tick, true, || {
        looks += 1;
        true
    }) {
        tick += 1;
    }
    assert_eq!((tick, looks), (LONGEST, (LONGEST - 1 - WINDOW).div_ceil(MORE)));
}

/// It gets an owner again while it is open: nobody looks for a pod there, and its time begins anew when it opens again.
#[test]
fn a_sector_with_an_owner_again_is_not_looked_at() {
    let mut stay = Stay::new(0);
    let pod = || panic!("a pod may be on one PC alone there");
    assert!(stay.goes_on(1, true, pod));
    assert!((2..WINDOW + 50).all(|tick| stay.goes_on(tick, false, pod)));
    assert!((WINDOW + 50..2 * WINDOW + 50).all(|tick| stay.goes_on(tick, true, pod)));
    assert!(!stay.goes_on(2 * WINDOW + 50, true, || false));
}

/// One that is never handed over is not wanted for good either.
#[test]
fn a_sector_that_never_opens_is_given_up() {
    let mut stay = Stay::new(7);
    assert!(stay.goes_on(6 + LONGEST, false, || true));
    assert!(!stay.goes_on(7 + LONGEST, false, || true));
}

/// Once somebody of the faction has looked, the ship opens no sector for it again; for another faction it does.
#[test]
fn a_ship_is_found_once_by_each() {
    let finds = Finds::<4>::new();
    assert!(!finds.is_over([5, 1]));
    finds.opens([5, 1]);
    assert!(!finds.is_over([5, 1]), "nobody has looked yet");
    finds.is_seen([5, 1]);
    assert!(finds.is_over([5, 1]) && !finds.is_over([5, 2]) && !finds.is_over([6, 1]));
    (0..TRIES).for_each(|_| finds.opens([6, 1]));
    assert!(finds.is_over([6, 1]), "tried often enough");
}

/// Who was not opened for is not remembered, and the oldest makes room for a new one.
#[test]
fn the_oldest_find_is_forgotten() {
    let finds = Finds::<2>::new();
    finds.is_seen([1, 1]);
    assert!(!finds.is_over([1, 1]));
    for ship in 1..=3 {
        finds.opens([ship, 1]);
        finds.is_seen([ship, 1]);
    }
    assert!(!finds.is_over([1, 1]) && finds.is_over([2, 1]) && finds.is_over([3, 1]));
}
