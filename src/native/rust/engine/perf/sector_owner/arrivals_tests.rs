//! How long a player waits before a teleport, and for which sector. Which dice it has for the room it ends in.
use x4::lockstep;

use super::arrivals::{Going, word_of};

/// It waits from the first click on and asks every step. Once the sector is everybody's it waits no longer, but the
/// player counts as being there; the next click is a new one.
#[test]
fn a_teleport_waits_for_its_sector() {
    let first = Going::default().asks(0x23ed0, true, 1940);
    assert_eq!(first, Going { sector: 0x23ed0, since: 1940, last: 1940, waits: true });
    let later = first.asks(0x23ed0, true, 1941);
    assert_eq!(later, Going { sector: 0x23ed0, since: 1940, last: 1941, waits: true });
    let there = later.asks(0x23ed0, false, 1942);
    assert_eq!((there.sector, there.last, there.waits), (0x23ed0, 1942, false));
    let again = there.asks(0x23ed0, true, 9000);
    assert_eq!(again, Going { sector: 0x23ed0, since: 9000, last: 9000, waits: true });
}

/// The ship it goes to flies on into another sector: the wait for that one is a new one.
#[test]
fn a_ship_that_leaves_is_waited_for_elsewhere() {
    let first = Going::default().asks(0x23ed0, true, 1940);
    let other = first.asks(0x4fa79, true, 1960);
    assert_eq!(other, Going { sector: 0x4fa79, since: 1960, last: 1960, waits: true });
    assert!(!first.asks(0x4fa79, false, 1960).waits);
}

/// Two players who go to the same station in one step do not throw the same dice, nor does one who goes there again later.
/// Every PC has the same: only the step, the station and the player's slot are in the word.
#[test]
fn each_teleport_has_dice_of_its_own() {
    let word = |tick, station, slot| lockstep::seed(1, tick, station, word_of(slot), 0, 0);
    let first = word(842, 0x1ec3f, 1);
    assert_eq!(first, word(842, 0x1ec3f, 1));
    let others = [word(842, 0x1ec3f, 2), word(843, 0x1ec3f, 1), word(842, 0x1ec40, 1)];
    assert!(others.iter().all(|&other| other != first));
    assert_ne!(word_of(0), word_of(1));
}
