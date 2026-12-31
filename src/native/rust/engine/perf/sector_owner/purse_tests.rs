//! What a player's trader pays with: what it will have when all that is told of its account is done.
extern crate std;
use std::vec;

use x4::Address;

use super::purse::{
    BACK, CALLED, CLOSE, CLOSE_FOR, CLOSES, FOR_NOBODY, NEED, OPEN, OPENS, PAYS, SETTLE, behind, numbers,
    numbers_in, once,
};
use super::records::Numbers;

/// The record of a ship that does `what` with `amount`.
fn told(what: u64, amount: u64) -> Numbers {
    numbers([7, 0, amount, what, 9], 5, 100)
}

/// What a ship has at the end of `records`, when it has `now`.
fn end(now: Option<i64>, records: &[Numbers]) -> Option<i64> {
    records.iter().fold(now, |has, numbers| behind(has, numbers))
}

/// An order opens the account and fills it, the next one adds what it lacks, the first deal's end gives back what is too
/// much, and the last one closes it: the owner knows all of that before anybody has done it.
#[test]
fn an_account_is_known_before_it_is_there() {
    let first = told(OPENS | PAYS, 50_000);
    assert_eq!(end(None, &[first]), Some(50_000));
    let more = [first, told(PAYS, 20_000), told(BACK, 5_000)];
    assert_eq!(end(None, &more), Some(65_000));
    let [first, second, third] = more;
    assert_eq!(end(None, &[first, second, third, told(CLOSES, 0)]), None);
    assert_eq!(
        end(None, &[told(CLOSES | FOR_NOBODY, 0), told(OPENS | PAYS, 300)]),
        Some(300),
        "the next trip"
    );
}

/// An order that only sells opens the account and pays nothing; one that is there already keeps what it has.
#[test]
fn an_open_account_keeps_what_it_has() {
    assert_eq!(end(None, &[told(OPENS, 0)]), Some(0));
    assert_eq!(end(Some(700), &[told(OPENS, 0)]), Some(700));
    assert_eq!(end(None, &[told(PAYS, 700)]), None, "with none of its own its company pays for each deal");
    assert_eq!(end(None, &[told(BACK, 700)]), None);
}

/// The scope a record was told in stands above what it does, and changes nothing of it.
#[test]
fn a_scope_is_no_part_of_what_is_done() {
    let scope = 3 << 8;
    for what in [OPENS, OPENS | PAYS, BACK, CLOSES, CLOSES | FOR_NOBODY] {
        assert!(what < 1 << 8);
        assert_eq!(end(Some(900), &[told(what | scope, 40)]), end(Some(900), &[told(what, 40)]));
    }
}

/// Money moves once, also when there is no player any more in whose scope it was to.
#[test]
fn what_is_told_is_done_once() {
    let times = core::cell::Cell::new(0);
    let run = || {
        times.set(times.get() + 1);
        times.get()
    };
    assert_eq!(once(|run| run(), run), 1, "the scope opened");
    assert_eq!(times.get(), 1);
    assert_eq!(once(|_| (), run), 2, "it did not");
    assert_eq!(times.get(), 2);
}

/// X4 hides what an account holds with the account's own address.
#[test]
fn an_account_says_what_it_holds() {
    let mut memory = vec![0u64; 8];
    let account = Address::new(memory.as_mut_ptr().expose_provenance());
    let hides = account.value() as u64 ^ 0x7fff_ffff;
    for (at, own) in [(0x10, 123_400u64), (0x18, 0), (0x20, 7_000)] {
        account.offset(at).store_plain::<u64>(own ^ hides);
    }
    assert_eq!(numbers_in(account), [123_400, 0, 7_000]);
}

/// Each of X4's functions that is called here is looked at before.
#[test]
fn what_is_called_is_known() {
    for own in [OPEN, NEED, SETTLE, CLOSE, CLOSE_FOR] {
        assert_eq!(CALLED.iter().filter(|(rva, _)| *rva == own).count(), 1, "{own:x}");
    }
    assert!(CALLED.iter().all(|(_, sum)| sum.to_bytes().len() == 64));
}
