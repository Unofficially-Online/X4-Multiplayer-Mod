//! The builds a yard's script asked for too early: which are kept, how long, and what is paid for them.
extern crate std;
use std::vec::Vec;

use super::records::Numbers;
use super::too_early::{Owed, Wish, Wishes};

/// The build `task` for the slot `slot`, asked for in step `since`.
const fn wish(slot: u64, task: u64, since: u64) -> Wish {
    Wish { slot, task, soon: 0, since, owed: None }
}

/// The record of a payment of `money` for the station `station`.
const fn payment(station: u64, money: u64) -> Numbers {
    [station, 0, 0, 0, money, 0, 0, 0]
}

/// The build `task` is kept.
fn has(own: &Wishes, task: u64) -> bool {
    let mut is_there = false;
    own.keep(|one| {
        is_there |= one.task == task;
        true
    });
    is_there
}

/// Each is asked once a step, in the order they came in; one that is done or let go is none any longer.
#[test]
fn a_wish_is_kept_until_it_is_told() {
    let own = Wishes::new();
    let all = [wish(5, 50, 1), wish(6, 60, 2), wish(7, 70, 3)];
    assert!(all.into_iter().all(|one| own.add(one)));
    assert!(has(&own, 60) && own.is_for(6) && !has(&own, 6) && !own.is_for(60));
    let mut seen = Vec::new();
    own.keep(|one| {
        seen.push(one);
        one.task != 60
    });
    assert_eq!(seen, all);
    assert!(!has(&own, 60) && !own.is_for(6) && has(&own, 50) && own.is_for(7));
    own.keep(|_| false);
    assert!(!has(&own, 50) && !has(&own, 70));
    assert!(own.add(all[1]) && has(&own, 60));
    own.clear();
    assert!(!has(&own, 60));
}

/// There is an end to the room and to the patience.
#[test]
fn not_every_wish_is_kept() {
    let own = Wishes::new();
    let kept = (1..1000).take_while(|&i| own.add(wish(i, i, 0))).count() as u64;
    assert_eq!(kept, 128);
    assert!(has(&own, kept) && !has(&own, kept + 1));
    assert!(!wish(1, 1, 40).is_old(40) && !wish(1, 1, 40).is_old(239) && wish(1, 1, 40).is_old(240));
}

/// A script pays at every look, and looks a step later again. What it pays goes to the build it asks for next: each of two
/// stations whose looks take turns, and each of two builds of one station that cost the same.
#[test]
fn a_payment_belongs_to_its_build() {
    let (owed, own) = (Owed::new(), Wishes::new());
    let mut paid = Vec::new();
    // Builds 10 and 11 at station 1 and build 20 at station 2; the first of a station is begun after some looks.
    for tick in 0..30 {
        for (station, tasks) in [(1, [10, 11]), (2, [20, 0])] {
            let next =
                tasks.into_iter().find(|&task| task != 0 && !paid.iter().any(|&(done, _)| done == task));
            let Some(task) = next else { continue };
            owed.keep(station, tick, payment(station, 500));
            let now = owed.take(station, tick);
            assert_eq!(now, Some(payment(station, 500)));
            if !own.renew(task, now) {
                assert!(own.add(Wish { owed: now, ..wish(station, task, tick) }));
            }
        }
        own.keep(|one| {
            let begins = tick >= one.since + 7;
            if begins {
                paid.push((one.task, one.owed));
            }
            !begins
        });
    }
    paid.sort_unstable();
    assert_eq!(paid, [(10, Some(payment(1, 500))), (11, Some(payment(1, 500))), (20, Some(payment(2, 500)))]);
}

/// The newest amount counts; one whose build was not asked for in its step, or at another station, is paid by nobody, and
/// neither is that of a build that is let go.
#[test]
fn a_payment_without_its_build_is_none() {
    let (owed, own) = (Owed::new(), Wishes::new());
    owed.keep(1, 5, payment(1, 500));
    assert_eq!(owed.take(1, 6), None);
    owed.keep(1, 7, payment(1, 500));
    assert_eq!(owed.take(2, 7), None);
    assert_eq!(owed.take(1, 7), None);
    owed.keep(1, 8, payment(1, 500));
    owed.keep(1, 8, payment(1, 400));
    assert_eq!((owed.take(1, 8), owed.take(1, 8)), (Some(payment(1, 400)), None));
    // A build is let go and its yard's next one, which owes nothing, is asked for in the same step.
    owed.keep(1, 9, payment(1, 500));
    let (_let_go, next) = (owed.take(1, 9), owed.take(1, 9));
    assert_eq!(next, None);
    owed.keep(1, 9, payment(1, 500));
    owed.clear();
    assert_eq!(owed.take(1, 9), None);

    assert!(own.add(Wish { owed: Some(payment(1, 500)), ..wish(3, 30, 1) }));
    assert!(own.renew(30, None) && !own.renew(31, None));
    let mut kept = Vec::new();
    own.keep(|one| {
        kept.push(one.owed);
        !one.is_old(201)
    });
    assert_eq!((kept, has(&own, 30)), (std::vec![None], false));
}
