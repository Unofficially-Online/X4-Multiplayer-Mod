//! When what a script asks for is told, and when it is on its way already.
use super::lacks;
use super::records::{self, FLEET, POST, RADAR, WANTED};
use super::wishes::{UnderWay, told};

#[test]
fn an_ask_on_its_way_is_not_told_again() {
    let asks = UnderWay::new();
    let first = told([7, 0x10b, 3, 0], 1, 4_000);
    assert!(!lacks::is_lacking(&first));
    assert!(!asks.has(WANTED, &first));
    assert!(asks.add(WANTED, &first));
    // The same step: the station lacks two of them.
    let second = told([7, 0x10b, 3, 0], 2, 4_000);
    assert_ne!(first, second);
    assert!(!asks.has(WANTED, &second));
    assert!(asks.add(WANTED, &second));
    // Later: it asks again for what is on its way. Another job, another station or a fleet is something else.
    let later = told([7, 0x10b, 3, 0], 3, 4_009);
    assert!(asks.has(WANTED, &later));
    assert!(!asks.has(WANTED, &told([7, 0x10c, 3, 0], 3, 4_009)));
    assert!(!asks.has(WANTED, &told([8, 0x10b, 3, 0], 3, 4_009)));
    assert!(!asks.has(FLEET, &later));
    asks.done(WANTED, &first);
    assert!(asks.has(WANTED, &later), "the second one is still on its way");
    asks.done(WANTED, &second);
    assert!(!asks.has(WANTED, &later));
}

#[test]
fn what_has_no_room_is_not_told() {
    let asks = UnderWay::new();
    let ask = |serial: u64| told([serial, 1, 2, 0], serial, 9);
    let room = (1..=records::ROOM as u64).take_while(|&serial| asks.add(WANTED, &ask(serial))).count() as u64;
    assert!(room > 0 && !asks.add(WANTED, &ask(room + 1)));
    asks.done(WANTED, &ask(room));
    assert!(asks.add(WANTED, &ask(room + 1)));
}

/// X4's yard script asks a second time for a pilot of any race when the first ask found nobody, in the same step.
#[test]
fn one_post_is_asked_for_once() {
    let asks = UnderWay::new();
    let first = told([7, 0x91, 0xa, 0x5], 1, 4_000);
    assert!(asks.add(POST, &first));
    assert!(asks.has(POST, &told([7, 0x91, 0xb, 0x5], 2, 4_000)));
    assert!(asks.has(POST, &told([7, 0x91, 0xa, 0x5], 2, 4_003)));
    // Another post, another ship, or its radar is something else.
    assert!(!asks.has(POST, &told([7, 0x92, 0xa, 0x5], 2, 4_000)));
    assert!(!asks.has(POST, &told([8, 0x91, 0xa, 0x5], 2, 4_000)));
    assert!(!asks.has(RADAR, &told([7, 0, 0, 0], 2, 4_000)));
    asks.done(POST, &first);
    assert!(!asks.has(POST, &told([7, 0x91, 0xa, 0x5], 3, 4_010)));
}
