//! What one PC draws in an action does not reach the next one.
extern crate std;

use std::vec::Vec;

use x4::data::random::proposed::{PCG_INCREMENT, PCG_MULTIPLIER, STEP_ROTATE_BITS};
use x4::{Address, Cell};

use super::dice::{behind, drawn_in, lay, put_back, scope_begins, word_of_steer};

/// One throw of X4's from the word in `word`.
fn throw(word: &Cell<u64>) -> u64 {
    let next =
        word.get().wrapping_mul(PCG_MULTIPLIER).wrapping_add(PCG_INCREMENT).rotate_right(STEP_ROTATE_BITS);
    word.set(next);
    next
}

/// A run makes `ships` ships, each an action of `PICKS` throws; X4 throws `more(ship)` times more on this PC. What was picked.
fn made(ships: u32, more: impl Fn(u32) -> u32) -> Vec<u64> {
    const PICKS: usize = 5;
    let word = Cell::new(0x1234_5678_9abc_def0);
    let mut picked = Vec::new();
    for ship in 0..ships {
        lay(Address::new(word.as_ptr() as usize), || {
            picked.extend((0..PICKS).map(|_| throw(&word)));
            (0..more(ship)).for_each(|_| _ = throw(&word));
        });
    }
    picked
}

/// Both PCs make the same ships, however many throws the owner's PC adds to each, and no two ships are the same.
#[test]
fn what_one_pc_throws_more_reaches_no_other_ship() {
    let ships = made(6, |_| 0);
    assert_eq!(ships, made(6, |ship| 7 * ship + 1));
    let mut once = ships.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), ships.len(), "ships picked with the same dice");
}

/// Where the word is not laid anew X4's own steps count the draws, and no scope has a number here, however deep it is.
#[test]
fn a_scope_is_noted_only_where_the_word_is_laid() {
    for depth in [0, 3, 63, 64, 9999] {
        scope_begins(depth);
        assert_eq!(drawn_in(depth), None, "{depth}");
    }
}

/// The word is laid also where nobody drew, and is none X4 comes to by itself soon.
#[test]
fn the_word_behind_is_another_stream() {
    let word = Cell::new(99);
    let told = lay(Address::new(word.as_ptr() as usize), || ());
    assert_eq!((told, word.get()), ([99, 99], behind(99)));
    let own = Cell::new(99);
    assert!((0..5000).all(|_| throw(&own) != behind(99)));
}

/// A PC that makes three steering models more than another has the same word behind them.
#[test]
fn a_steering_model_leaves_the_steps_word() {
    let word = Cell::new(0x597e);
    let at = Address::new(word.as_ptr() as usize);
    for _ in 0..3 {
        let before = word.get();
        throw(&word);
        throw(&word);
        assert!(put_back(at, before));
    }
    assert_eq!((put_back(at, 0x597e), word.get()), (false, 0x597e));
}

/// A behaviour is made with the same word on every PC, and with another one for each ship, kind and step.
#[test]
fn a_behaviour_has_a_word_of_its_own() {
    let own = word_of_steer(4_982, 0x9b8c6, 0xf);
    assert_eq!(own, word_of_steer(4_982, 0x9b8c6, 0xf));
    let others = [(4_983, 0x9b8c6, 0xf), (4_982, 0x9c029, 0xf), (4_982, 0x9b8c6, 0x10), (4_982, 0, 0xf)];
    assert!(others.into_iter().all(|(tick, key, kind)| word_of_steer(tick, key, kind) != own));
}
