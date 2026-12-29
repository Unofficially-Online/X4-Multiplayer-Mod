//! Who is visited, from the table of the ships' states and turns.
extern crate std;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::vec::Vec;

use super::*;

/// `ORDER` and the first rows of the tables are one test's at a time.
pub(super) fn lock() -> MutexGuard<'static, ()> {
    static ALONE: Mutex<()> = Mutex::new(());
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A step visits the ships awake and the sleepers whose turn it is, in the tasks' order; over twelve steps every
/// sleeper once.
#[test]
fn a_step_visits_the_awake_and_the_due() {
    let _alone = lock();
    let table = &TABLES[1];
    let ships = 600u32;
    for i in 0..ships {
        table.turn.set_at(i as usize, (i * 5 % 12) as u8);
    }
    let mut due = [0; 600];
    for turn in 0..TURN as u8 {
        for i in 0..ships as usize {
            table.state.set_at(i, if i % 4 == 1 { AWAKE } else { ASLEEP });
        }
        let n = put_in_order(1, turn, ships);
        let order: Vec<u32> = (0..n).map(|s| place(&ORDER, s).load_plain::<u32>()).collect();
        assert!(order.is_sorted());
        for i in 0..ships {
            let mine = table.turn.at(i as usize) == turn;
            let awake = i % 4 == 1;
            assert_eq!(order.contains(&i), awake || mine, "ship {i}, turn {turn}");
            let state = if awake {
                AWAKE
            } else if mine {
                DUE
            } else {
                ASLEEP
            };
            assert_eq!(table.state.at(i as usize), state);
            due[i as usize] += u32::from(!awake && mine);
        }
    }
    assert!((0..ships as usize).all(|i| due[i] == u32::from(i % 4 != 1)));
}

/// The word of a formation place goes with its ship into the table written; a ship without a row has none.
#[test]
fn a_word_goes_with_its_ship() {
    let [mine, other] = [SHIPS as u32 - 9, SHIPS as u32 - 8]; // nobody else's
    let word = |table: usize, i: u32| TABLES[table].word.at(i as usize);
    TABLES[0].word.set_at(mine as usize, 5);
    TABLES[1].word.set_at(mine as usize, 6);
    // another list: the ship's row moved
    assert_eq!((carry([0, 1], Some(mine), other), word(1, other)), (5, 5));
    assert_eq!((carry([0, 1], None, mine), word(1, mine)), (0, 0));
    // the same list: the row stays, and what the update writes there is the next pass's
    assert_eq!((carry([0, 0], Some(mine), mine), word(0, mine)), (5, 5));
    let words = place(&TABLES[0].word, 0);
    remember(Address::NULL, mine, Address::NULL, Address::NULL);
    words.offset(mine as usize * size_of::<u64>()).store_plain::<u64>(7);
    assert_eq!(carry([0, 1], Some(mine), mine), 7);
}

/// After a late join no pass of the round is the register's, on whichever PC; the gate's stop ends the round.
#[test]
fn after_a_late_join_the_register_stays_out() {
    SWITCHED.store(ON, Relaxed); // as set; nobody else's test asks
    assert_eq!(value(), ON);
    DONE.set(Some(1));
    joined(7_200);
    assert_eq!((value(), DONE.get(), mode()), (0, None, ON));
    joined(9_600); // a second one
    assert_eq!((value(), JOINED.load(Relaxed)), (0, 9_600));
    assert!(restore());
    assert_eq!(value(), ON);
    SWITCHED.store(UNREAD, Relaxed);
}

/// The end of the walk leaves out sleepers only, wakes the one whose turn it is after all, and writes every turn down.
#[test]
fn only_cheap_sleepers_are_left_out() {
    let table = &TABLES[0];
    let at = SHIPS as u32 - 4; // nobody else's
    let pass = |mode| Pass { mode, ..Pass::NONE };
    let key = 77;
    for (mode, left) in [(ON, [false, true, false, false]), (VERIFY, [false; 4])] {
        for (i, state) in [AWAKE, ASLEEP, ASLEEP, AWAKE].into_iter().enumerate() {
            table.state.set_at(at as usize + i, state);
        }
        let mut turns = Turns { pass: pass(mode), left: 0 };
        let leaves = [(true, true), (true, true), (true, false), (false, false)];
        for (i, (far, cheap)) in leaves.into_iter().enumerate() {
            assert_eq!(turns.leaves(at + i as u32, far, key, cheap), left[i], "mode {mode}, ship {i}");
        }
        assert_eq!(table.state.at(at as usize + 1), ASLEEP);
        assert_eq!(table.state.at(at as usize + 2), AWAKE);
        assert_eq!(table.turn.at(at as usize), (lockstep::mix(key) % 12) as u8);
        assert_eq!(table.turn.at(at as usize + 3), EVERY);
    }
    let mut off = Turns { pass: Pass::NONE, left: 0 };
    assert!(!off.leaves(at + 1, true, key, true));
}

/// While no pass of the register came to its end, no new ship is looked for: 13,192 of them cost no look-up. After one
/// each is looked for once.
#[test]
fn the_first_pass_looks_for_nobody() {
    let looks = std::cell::Cell::new(0u32);
    let look = |found: Option<u32>| {
        looks.set(looks.get() + 1);
        found
    };
    assert!((0..13_192).all(|i| row_of(None, || look(Some(i))).is_none()) && looks.get() == 0);
    assert_eq!((row_of(Some(1), || look(Some(7))), row_of(Some(0), || look(None))), (Some((1, 7)), None));
    assert_eq!(looks.get(), 2);
}
