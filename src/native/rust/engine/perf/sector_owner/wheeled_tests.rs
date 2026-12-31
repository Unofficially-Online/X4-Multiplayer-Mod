use super::wheeled::{Refused, Why, holds};

#[test]
fn a_ship_that_stayed_is_named() {
    const SHIP: u64 = 0x61;
    const FROM: u64 = 0x7a;
    const TO: u64 = 0x7b;
    let all = Refused::new();
    let why = Why::of(true, false, [false; 2]);
    assert!(!all.notes(SHIP, [TO, TO], 100, why), "it is there");
    assert!(!all.notes(SHIP, [FROM, 0], 101, why), "nobody can say");
    assert_eq!(all.all(), [0; 4]);
    // THE FAULT: X4 left it in the sector it was in, on this PC alone, and nothing said so.
    assert!(all.notes(SHIP, [FROM, TO], 102, why));
    assert!(all.notes(0x62, [0, TO], 103, Why::of(true, true, [true; 2])), "it hangs in no sector");
    assert_eq!(all.all(), [2, SHIP, 102, 1], "the first one is kept");
}

#[test]
fn why_x4_said_nothing() {
    let word = |asks, steers, goes| Why::of(asks, steers, goes);
    assert_eq!(
        word(true, true, [false; 2]),
        word(false, false, [false; 2]),
        "a gate's warp asks for no controller"
    );
    assert_ne!(word(true, false, [false; 2]), word(true, true, [false; 2]));
    assert_ne!(word(true, true, [true, false]), word(true, true, [false, true]), "the space, or the ship");
    let none = word(true, true, [false; 2]);
    assert_eq!(none.and(false, false), none);
    assert_ne!(
        none.and(true, false),
        none.and(false, true),
        "the event keeps it in its sector, or the space hangs nowhere"
    );
    assert_ne!(
        word(true, false, [true; 2]).and(true, true),
        word(true, false, [true; 2]),
        "each has a place of its own"
    );
}

#[test]
fn what_is_about_to_go_is_found() {
    // 0x50 with 0x30 below it and 0x70 above, by the places 1 to 3; place 0 is no node.
    let node = |at: usize| [[0, 0, 0], [2, 0x50, 3], [0, 0x30, 0], [0, 0x70, 0]][at];
    assert!([0x30, 0x50, 0x70].iter().all(|&own| holds(1, own, node)));
    assert!([0x20, 0x40, 0x60, 0x80].iter().all(|&own| !holds(1, own, node)));
    assert!(!holds(0, 0x50, node), "nothing is about to go");
    assert!(!holds(1, 0x99, |_| [1, 0x50, 1]), "a ring ends");
}
