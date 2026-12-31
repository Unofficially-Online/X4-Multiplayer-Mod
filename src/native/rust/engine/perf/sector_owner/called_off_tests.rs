//! Orders called off while the owner's list of them was on its way.
extern crate std;
use std::vec::Vec;

use super::called_off::{KEPT, Kind, Queues, Which};

/// Neither has it a trade, nor did it go in front, and it may be ended.
const PLAIN: Kind = Kind { trades: false, is_urgent: false, is_critical: false };
/// An order with a trade, one that went in front, and one that is neither.
const KINDS: [Kind; 3] = [Kind { trades: true, ..PLAIN }, Kind { is_urgent: true, ..PLAIN }, PLAIN];
/// Those with a trade.
const TRADES: Which = Which { only_trades: true, only_urgent: false, ends_loop: false };

/// Which of `KINDS` in a list of the ship `ship` from step `tick` are not made again.
fn gone(own: &Queues<KEPT>, ship: u64, tick: u64) -> [bool; 3] {
    KINDS.map(|order| own.takes(ship, tick, order))
}

/// A list from before the step in which a player claimed the ship is older than that; one written after that step, or of
/// another ship, stands.
#[test]
fn what_was_called_off_behind_the_list_is_not_made() {
    let own = Queues::new();
    assert_eq!((gone(&own, 7, 0), own.has(7, 0)), ([false; 3], false));
    own.add(7, 100, Which::ALL);
    own.add(8, 104, Which::ALL);
    assert_eq!(
        [90, 99, 100, 101].map(|tick| gone(&own, 7, tick)),
        [[true; 3], [true; 3], [false; 3], [false; 3]]
    );
    assert_eq!([99, 100].map(|tick| own.has(7, tick)), [true, false]);
    assert_eq!(
        (gone(&own, 9, 90), gone(&own, 8, 103), gone(&own, 8, 104)),
        ([false; 3], [true; 3], [false; 3])
    );
}

/// X4 calls off the orders with a trade alone, or those that went in front: the rest is made. Both one after the other take
/// what each of them took.
#[test]
fn only_those_of_a_kind_go() {
    let own = Queues::new();
    own.add(7, 100, TRADES);
    assert_eq!(gone(&own, 7, 99), [true, false, false]);
    own.add(7, 101, Which { only_trades: false, only_urgent: true, ends_loop: false });
    assert_eq!(
        [99, 100, 101].map(|tick| gone(&own, 7, tick)),
        [[true, true, false], [false, true, false], [false; 3]]
    );
    own.add(9, 101, Which { only_urgent: true, ..TRADES });
    assert_eq!(gone(&own, 9, 0), [false; 3], "it has a trade and went in front, or it stays");
    assert!(own.takes(9, 0, Kind { trades: true, is_urgent: true, is_critical: false }));
}

/// X4 lets a ship finish what nobody may end. Only another owner ends what it does again and again.
#[test]
fn what_nobody_may_end_stays() {
    let own = Queues::<KEPT>::new();
    own.add(7, 100, Which::ALL);
    own.add(8, 100, TRADES);
    let critical = Kind { trades: true, is_urgent: true, is_critical: true };
    assert!([7, 8].iter().all(|&ship| own.has(ship, 99) && !own.takes(ship, 99, critical)));
    assert_eq!(
        [(7, 99), (7, 100), (8, 99)].map(|(ship, tick)| own.ends_loop(ship, tick)),
        [true, false, false]
    );
}

/// The newest are kept, whatever came before.
#[test]
fn the_newest_are_kept() {
    let own = Queues::<KEPT>::new();
    let ships: Vec<u64> = (1..=KEPT as u64 + 3).collect();
    ships.iter().for_each(|&ship| own.add(ship, 1_000 + ship, Which::ALL));
    let kept: Vec<u64> = ships.iter().copied().filter(|&ship| own.has(ship, 0)).collect();
    assert_eq!(kept, ships[3..]);
}
