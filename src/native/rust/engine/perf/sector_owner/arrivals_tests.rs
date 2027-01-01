//! How long a player waits before a teleport, and for which sector. Which dice it has for the room it ends in.
use x4::lockstep;

use super::arrivals::{Going, goes_home, holds, home_after, word_of};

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

/// Who is dead waits for the sector of the next ship from the first step on, and counts as being there when it is open. Where
/// nobody else has it nothing is asked for, whatever that player went to before.
#[test]
fn a_new_ship_has_its_sector_asked_for() {
    let away = Going { sector: 0x787, since: 3000, last: 3040, waits: false };
    let first = goes_home(away, 0xb96, true, 3766).unwrap();
    assert_eq!(first, Going { sector: 0xb96, since: 3766, last: 3766, waits: true });
    let later = goes_home(first, 0xb96, true, 3767).unwrap();
    assert_eq!((later.since, later.last, later.waits), (3766, 3767, true));
    let open = goes_home(later, 0xb96, false, 3768).unwrap();
    assert_eq!((open.sector, open.last, open.waits), (0xb96, 3768, false));
    assert_eq!(goes_home(open, 0xb96, false, 3769).map(|own| own.last), Some(3769));
    assert_eq!(goes_home(away, 0xb96, false, 3766), None);
    assert_eq!(goes_home(away, 0x787, false, 3766), None);
    assert_eq!(goes_home(away, 0, true, 3766), None);
}

/// A new ship that is due waits as long as its sector is another PC's or flies, but not for ever. In an open one and in one of its
/// player's own PC it comes at once.
#[test]
fn a_new_ship_waits_for_its_sector() {
    assert!(holds(true, false, 0) && holds(true, true, 299));
    assert!(holds(false, true, 161), "its own PC had the sector, and it flies for another player");
    assert!(!holds(true, true, 300), "it has waited long enough");
    assert!(!holds(false, false, 0) && !holds(false, false, 200), "the sector is open");
}

/// Who joins sees a player in 0x787 who began in 0xb96: behind the join both PCs ask for the same sector at a death. Who was not
/// seen alive on either comes into the sector that both see first.
#[test]
fn who_joins_has_the_same_home_for_everybody() {
    let (saved, seen) = (0xb96, 0x787);
    let joined = home_after(seen, saved);
    let asks = |home| goes_home(Going::default(), home, true, 9000);
    assert_eq!(asks(joined), asks(saved));
    assert_eq!(home_after(seen, 0), seen);
    assert_eq!(home_after(0, 0), 0);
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
