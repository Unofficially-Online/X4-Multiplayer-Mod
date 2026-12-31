//! What a ship or station holds, on its way from the owner and compared, without X4.
extern crate std;

use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use super::holds::{
    BOOKINGS_MAX, Booked, Held, Move, Moves, NAMES, Of, Out, WARES_MAX, all_of, bookings_apart, wares_apart,
};
use crate::perf::sector_owner::values::Reader;

/// So much of a ware.
fn held(ware: u64, amount: u32) -> Held {
    Held { ware, amount }
}

/// Booked by hand by `who` until `until`: buys, planned.
fn by_hand(who: u64, amount: u32, until: f64) -> Booked {
    Booked { who, ware: 7, trade: 0, until: until.to_bits(), amount, marks: 5 }
}

/// Booked for a trade.
fn for_trade(who: u64, trade: u64) -> Booked {
    Booked { who, ware: 7, trade, ..Booked::default() }
}

/// What one ship or station has, for a test.
fn of(wares: &[Held], bookings: &[Booked]) -> Box<Of> {
    let mut all = Box::new(Of::NOTHING);
    for &one in wares {
        all.ware(one).expect("room");
    }
    for &one in bookings {
        all.booking(one).expect("room");
    }
    all
}

/// The number of what is held is the same in any order, and another one for any other amount, end, ship or kind.
#[test]
fn a_number_says_what_is_held() {
    let [one, two] = [held(3, 5), held(4, 6)];
    let [first, second] = [by_hand(9, 40, 100.0), for_trade(9, 12)];
    let sum = of(&[one, two], &[first, second]).sum(77);
    assert_eq!(of(&[two, one], &[second, first]).sum(77), sum);
    let others = [
        of(&[one, held(4, 7)], &[first, second]).sum(77),
        of(&[held(3, 6), held(4, 5)], &[first, second]).sum(77),
        of(&[one, two], &[by_hand(9, 40, 101.0), second]).sum(77),
        of(&[one, two], &[second]).sum(77),
        of(&[one, two], &[first, second]).sum(78),
        of(&[], &[]).sum(77),
    ];
    assert!(others.iter().all(|&other| other != sum));
    assert_ne!(of(&[], &[]).sum(77), of(&[], &[]).sum(78));
}

/// More goods in one ship than one ware's number has room for are still counted, and nothing is 0.
#[test]
fn all_wares_are_one_number() {
    assert_eq!([all_of(&[]), all_of(&[held(3, u32::MAX), held(4, 1)])], [0, 1 << 32]);
}

/// Two ships arrive as they were sent, one of them empty: an empty ship is told too, or it would keep what it has.
#[test]
fn what_is_held_arrives_as_it_was_sent() {
    let mut station = of(
        &[held(0x1_0000_0002, 5), held(3, u32::MAX)],
        &[by_hand(0x8765_4321_0000_0001, 40, 4646.12), for_trade(9, 1 << 63 | 12)],
    );
    station.updated = 4646.05f64.to_bits();
    let mut room = vec![0; 400];
    let mut out = Out { room: &mut room, used: 0 };
    station.write(0xabcd_0000_1234, &mut out).expect("room");
    of(&[], &[]).write(77, &mut out).expect("room");
    let used = out.used;
    assert_eq!(used, 24 + 2 * 12 + 2 * 40 + 24);
    let mut from = Reader(&room[..used]);
    let mut there = of(&[held(1, 1)], &[]);
    assert_eq!(there.take(&mut from), Some(0xabcd_0000_1234));
    assert_eq!((there.wares(), there.bookings()), (station.wares(), station.bookings()));
    assert_eq!(there.updated, station.updated);
    assert_eq!(there.take(&mut from), Some(77));
    assert_eq!((there.wares().len(), there.bookings().len(), from.0.len()), (0, 0, 0));
}

/// Bytes that are not whole, or say more than there is room for, are refused, and so is a room too small to write into.
#[test]
fn what_is_not_whole_is_refused() {
    let ship = of(&[held(1, 2)], &[for_trade(3, 4)]);
    let mut room = vec![0; 76];
    ship.write(5, &mut Out { room: &mut room, used: 0 }).expect("room");
    let mut there = of(&[], &[]);
    for cut in [0, 15, 23, 24, 35, 36, 75] {
        assert_eq!(there.take(&mut Reader(&room[..cut])), None, "{cut}");
    }
    assert_eq!(there.take(&mut Reader(&room)), Some(5));
    assert_eq!(ship.write(5, &mut Out { room: &mut room[..75], used: 0 }), None);
    for (at, many) in [(16, WARES_MAX), (20, BOOKINGS_MAX)] {
        let mut much = vec![0; 24 + 40 * (many + 1)];
        much[at..at + 4].copy_from_slice(&(many as u32 + 1).to_le_bytes());
        assert_eq!(there.take(&mut Reader(&much)), None, "{many}");
    }
}

/// Only what differs is touched; what is too much goes first, so that there is room for the rest.
#[test]
fn wares_that_differ_are_named_with_both_amounts() {
    let own = [held(1, 10), held(2, 20), held(3, 30)];
    let told = [held(4, 4), held(1, 15), held(2, 20)];
    let mut all = Vec::new();
    wares_apart(&own, &told, |ware, there, wanted| all.push((ware, there, wanted)));
    assert_eq!(all, [(3, 30, 0), (4, 0, 4), (1, 10, 15)]);
    all.clear();
    let other_order = [held(3, 30), held(2, 20), held(1, 10)];
    wares_apart(&own, &other_order, |ware, there, wanted| all.push((ware, there, wanted)));
    assert!(all.is_empty(), "another order is no difference");
}

/// A booking with another amount or end is set, not taken away: X4 puts the new one in its place.
#[test]
fn bookings_that_differ_go_or_come() {
    let own = [by_hand(1, 10, 50.0), by_hand(2, 10, 50.0), for_trade(3, 30), for_trade(4, 40)];
    let told = [by_hand(1, 12, 50.0), by_hand(2, 10, 50.0), for_trade(4, 40), for_trade(3, 31)];
    let mut all = Vec::new();
    bookings_apart(&own, &told, |booked, wanted| all.push((*booked, wanted)));
    assert_eq!(all, [(for_trade(3, 30), false), (by_hand(1, 12, 50.0), true), (for_trade(3, 31), true)]);
    all.clear();
    bookings_apart(&own, &own, |booked, wanted| all.push((*booked, wanted)));
    assert!(all.is_empty());
}

/// What a record did in the holder 7.
fn did(stamp: u64, ware: u64, by: i64) -> Move {
    Move { stamp, key: 7, ware, by }
}

/// What was done behind a telling comes on top of the word, each ware once, also one the word does not name; nothing goes
/// below none.
#[test]
fn a_word_goes_on_with_what_was_done_since() {
    let mut told = of(&[held(1, 10), held(2, 20), held(3, 30)], &[]);
    let moves = [did(8, 1, 5), did(8, 2, -20), did(9, 1, -7), did(9, 4, 6), did(9, 3, -31), did(9, 0, 0)];
    told.goes_on(moves.into_iter()).expect("room");
    assert_eq!(told.wares(), [held(1, 8), held(2, 0), held(3, 0), held(4, 6)]);
}

/// Only what is behind the telling counts; when some of that may be forgotten nobody can say any longer.
#[test]
fn moves_are_remembered_for_a_while() {
    let moves = Moves::<3>::new();
    let since = |stamp: u64| moves.since(stamp).map(|all| all.map(|own| own.stamp).collect::<Vec<_>>());
    assert_eq!(since(0), Some(vec![]));
    [5, 6, 6].into_iter().for_each(|stamp| moves.add(did(stamp, 1, 1)));
    assert_eq!([since(6), since(5), since(0)], [Some(vec![]), Some(vec![6, 6]), Some(vec![6, 6, 5])]);
    moves.add(did(9, 1, 1));
    assert_eq!([since(6), since(5), since(4)], [Some(vec![9]), None, None]);
}

/// Only a station that has made something behind the telling keeps what it has; one that is behind the word itself does not,
/// nor a ship, which makes nothing.
#[test]
fn a_station_that_went_on_is_later() {
    let at = |time: f64| {
        let mut own = Of::NOTHING;
        own.updated = time.to_bits();
        own
    };
    let told = at(4646.05);
    assert_eq!([4646.05, 4646.1, 4646.0].map(|time| at(time).is_later(&told)), [false, true, false]);
    assert!(!Of::NOTHING.is_later(&Of::NOTHING));
}

/// A booking by hand whose time is over is no longer told, nor one for a trade that is done; one without an end stays.
#[test]
fn a_booking_ends_on_its_way() {
    let [over, stays, endless] = [by_hand(1, 10, 50.0), by_hand(2, 10, 60.0), by_hand(3, 10, -1.0)];
    let mut told = of(&[], &[over, stays, for_trade(4, 40), for_trade(4, 41), endless]);
    told.is_now(55.0, |trade| trade == 41);
    assert_eq!(told.bookings(), [stays, for_trade(4, 40), endless]);
}

/// The row's names, by hand: C asks for some of them by their place.
#[test]
fn the_counters_have_their_places() {
    let asked = [0, 1, 2, 3, 4, 7].map(|at: usize| NAMES[at]);
    let names = ["sent", "compared", "wares", "bookings", "missing", "refused"];
    assert!(asked.iter().zip(names).all(|(own, name)| own.strip_prefix("sown_hd_") == Some(name)));
}
