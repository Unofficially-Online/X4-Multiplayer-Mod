//! Tests of what an event brings of whom a radar saw.
extern crate std;

use std::vec::Vec;

use super::happened;
use super::sights::{First, LOOKED, MOST, Sights, split};

/// A ship whose radar saw these.
fn ship(seen: &[u64]) -> Sights {
    let mut own = Sights { ship: 0x16f355, many: seen.len(), ..Sights::NONE };
    own.seen[..seen.len()].copy_from_slice(seen);
    own
}

/// `own` as it is told, with a word behind it.
fn told(own: &Sights) -> Vec<u8> {
    let mut bytes = Vec::new();
    own.put(|word| bytes.extend(word.to_le_bytes()));
    bytes.extend(7u32.to_le_bytes());
    bytes
}

/// It comes out as it went in, nobody and a full list, too, and what stands behind it is left.
#[test]
fn whom_a_radar_saw_comes_out_as_it_went_in() {
    let full = core::array::from_fn::<_, MOST, _>(|at| at as u64 + 1 << 40);
    for own in [Sights::NONE, ship(&[]), ship(&[u64::MAX, 5]), ship(&full)] {
        assert_eq!(split(LOOKED, &told(&own)), Some((own, &7u32.to_le_bytes()[..])));
    }
}

/// Every other event has nothing of it in front of its values.
#[test]
fn only_a_radars_round_tells_of_it() {
    let bytes = told(&ship(&[5]));
    assert_eq!(split(LOOKED + 1, &bytes), Some((Sights::NONE, &bytes[..])));
}

/// One that is cut short, or says it has more than there can be, is none.
#[test]
fn half_of_it_is_none() {
    let mut bytes = told(&ship(&[5, 6]));
    assert!((0..bytes.len() - 4).all(|end| split(LOOKED, &bytes[..end]).is_none()));
    bytes[8] = MOST as u8 + 1;
    bytes.resize(4096, 0);
    assert!(split(LOOKED, &bytes).is_none());
}

/// Whom the faction does not know comes first, each once and by its key, whatever order this PC's radar has them in; what has
/// no room is the last of those it knows.
#[test]
fn whom_it_does_not_know_comes_first() {
    let mut own = First::NONE;
    [(true, 3), (false, 9), (true, 1), (false, 4), (false, 9)].map(|(known, key)| own.add(known, key));
    assert_eq!(own.of(7).all(), [4, 9, 1, 3]);
    assert_eq!((own.of(7).ship, own.over), (7, 0));
    for key in (100..100 + MOST as u64).rev() {
        own.add(true, key);
    }
    own.add(false, 2);
    assert_eq!((own.of(7).many, own.over), (MOST, 5));
    assert_eq!(own.of(7).all()[..6], [2, 4, 9, 1, 3, 100]);
    assert_eq!(own.of(7).all()[MOST - 1], 100 + MOST as u64 - 6);
}

/// With the most it can tell the event still goes at once: beside it are its own four words, hull and shield of four things
/// with their count, and four values of up to three words.
#[test]
fn a_full_one_goes_at_once() {
    let mut words = 0;
    ship(&[1; MOST]).put(|_| words += 1);
    assert_eq!(words, 4 + 2 * MOST);
    assert!(happened::goes(LOOKED, words + 5 + 1 + 4 * 8 + 4 * 3));
}
