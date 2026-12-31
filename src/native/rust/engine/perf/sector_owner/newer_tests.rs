//! Orders given while those of the owner were on their way, in memory laid out as X4's.
extern crate std;

use std::cell::Cell as Local;
use std::string::String;
use std::vec::Vec;

use x4::{Address, Cell};

use super::newer::{Begins, clear, give, write};
use super::orders;
use super::orders_tests::{DEFAULT, NUMBER, OTHER, QUEUE, STATE, TRADE, TURNS, order, seen, ship};
use super::values::Reader;

/// Orders with this number or a higher one were given since.
const SINCE: u64 = 700;

std::thread_local! {
    /// Orders whose pilot heard that they are ready.
    static READY: Local<u32> = const { Local::new(0) };
}

/// X4 moves an order and lets it begin, but not to where one at a critical point stands.
extern "C" fn moves(queue: Address, from: u64, to: u64, begins: u8, others: u8, look: u8, _: u64) -> u64 {
    assert_eq!((begins, others, look), (1, 1, 0));
    let at = |place: u64| queue.load_plain::<Address>().offset(place as usize * 8);
    let own = at(from).load_plain::<Address>();
    if to != from && at(to).load_plain::<Address>().offset(STATE).load_plain::<u32>() == 6 {
        return 0;
    }
    for place in (to..from).rev() {
        at(place + 1).store_plain::<Address>(at(place).load_plain::<Address>());
    }
    at(to).store_plain::<Address>(own);
    assert_eq!(own.offset(STATE).load_plain::<u32>(), 3, "X4 tells of one that was not ready before");
    own.offset(STATE).store_plain::<u32>(4);
    1
}

/// X4 tells the pilot.
extern "C" fn is_ready(_: Address) {
    READY.set(READY.get() + 1);
}

/// They.
const BEGINS: Begins = Begins { to: moves, ready: is_ready };

/// An order `name` in `state` with the number `number`.
fn numbered(name: &str, state: u32, number: u64) -> Address {
    let own = order(name, state, &[[1, number]]);
    own.offset(NUMBER).store_plain::<u64>(number);
    own
}

/// `order` was given since.
fn is_newer(order: Address) -> bool {
    order.offset(NUMBER).load_plain::<u64>() >= SINCE
}

/// What the owner of `ship` tells, behind the ship's key and the step: whether instead, and the words from how many on.
fn told(ship: Address) -> (bool, u32, Vec<u8>) {
    let room = [const { Cell::new(0) }; 512];
    let (words, orders) = write(ship, [7, 100], true, is_newer, &room).expect("room");
    let all: Vec<u32> = room[..words].iter().map(Cell::get).collect();
    assert_eq!(all[..5], [words as u32 - 1, 7, 0, 100, 0]);
    assert_eq!(all[6], orders as u32);
    (all[5] != 0, all[6], all[7..].iter().flat_map(|word| word.to_le_bytes()).collect())
}

/// The names of the orders in the queue of `ship`.
fn names(ship: Address) -> Vec<String> {
    orders::queue(ship).map(|order| String::from_utf8(seen(order).0).expect("letters")).collect()
}

/// Every PC gives them where they stood: before the one at work, between two others and at the end; the one by default takes
/// the place of the other, and its pilot hears of it.
#[test]
fn they_go_where_they_stood() {
    let theirs = ship(
        &[
            numbered("First", 4, 701),
            numbered("Work", 5, 11),
            numbered("Between", 4, 702),
            numbered("Next", 4, 12),
            numbered("Last", 4, 703),
        ],
        Some(numbered("Mine", 4, 704)),
    );
    let (instead, many, bytes) = told(theirs);
    assert_eq!((instead, many), (false, 4));

    let here = |state: u32| {
        ship(&[numbered("Work", state, 11), numbered("Next", 4, 12)], Some(numbered("Wait", 4, 13)))
    };
    let own = here(5);
    READY.set(0);
    assert_eq!(give(&OTHER, own, many, &mut Reader(&bytes), &BEGINS), Some(()));
    assert_eq!(names(own), ["First", "Work", "Between", "Next", "Last"]);
    assert_eq!(seen(own.offset(DEFAULT).load_plain::<Address>()).0, b"Mine");
    assert_eq!(READY.get(), 1);
    assert!(orders::queue(own).filter(|&order| seen(order).0 != b"Work").all(|order| seen(order).1 == 4));

    // X4 lets nobody stand before one at a critical point: the first goes right behind it, and the others keep their places.
    let own = here(6);
    assert_eq!(give(&OTHER, own, many, &mut Reader(&bytes), &BEGINS), Some(()));
    assert_eq!(names(own), ["Work", "First", "Between", "Next", "Last"]);
}

/// A plan stays one, and an order of a ship that has none left is the one at work.
#[test]
fn a_plan_stays_a_plan() {
    let (_, many, bytes) = told(ship(&[numbered("Work", 5, 11), numbered("Plan", 3, 701)], None));
    let own = ship(&[numbered("Work", 5, 11)], None);
    assert_eq!(give(&OTHER, own, many, &mut Reader(&bytes), &BEGINS), Some(()));
    let last = orders::queue(own).last().expect("the plan");
    assert_eq!((names(own).len(), seen(last).1, last.offset(TURNS).load_plain::<u8>()), (2, 3, 0));

    let own = ship(&[], None);
    assert_eq!(give(&OTHER, own, many, &mut Reader(&bytes), &BEGINS), Some(()));
    let alone = orders::queue(own).next().expect("the plan");
    assert_eq!(alone.offset(TURNS).load_plain::<u8>(), 1);
}

/// A plain click takes all other orders away. So do they, but for one with a deal and one at a critical point.
#[test]
fn a_plain_click_is_instead() {
    let theirs = ship(&[numbered("Fly", 4, 701)], Some(numbered("Wait", 4, 13)));
    let (instead, many, _) = told(theirs);
    assert_eq!((instead, many), (true, 1));

    let deal = numbered("TradePerform", 4, 12);
    deal.offset(TRADE).store_plain::<u64>(5);
    let own = ship(&[numbered("Undock", 6, 11), deal, numbered("Patrol", 5, 14)], None);
    clear(&OTHER, own, |order| !is_newer(order));
    assert_eq!(names(own), ["Undock", "TradePerform"]);
}

/// Nothing was given since: nothing is told.
#[test]
fn most_ships_have_none() {
    let room = [const { Cell::new(0) }; 8];
    let own = ship(&[numbered("Work", 5, 11)], Some(numbered("Wait", 4, 13)));
    assert_eq!(write(own, [7, 100], true, is_newer, &room), Some((0, 0)));
    let own = ship(&[numbered("Fly", 4, 701)], None);
    assert_eq!(write(own, [7, 100], true, is_newer, &room), None, "no room");
    assert!(own.offset(QUEUE).load_plain::<u64>() != 0);
}
