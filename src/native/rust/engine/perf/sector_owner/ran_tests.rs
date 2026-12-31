//! Tests of what a ship's people did since it crossed.
use super::asks::NAMED;
use super::ran::{Ran, word};

/// A word says step, script, how and action, each in digits of its own.
#[test]
fn a_run_is_one_word() {
    assert_eq!(word(33, 0x0012_3456_789a_bcde, 1, 0x159), 0x0021_bcde_1000_0159);
    assert_eq!(word(0x1_0002, 0, 0xf, 0x0e9_7dd0), 0x0002_0000_f0e9_7dd0);
    assert_ne!(word(1, 2, 3, 0x1_0000_0000), word(1, 2, 3, 0), "an action's upper half counts");
}

/// The first ones are named, the others only counted; the number sees their order.
#[test]
fn the_first_runs_are_named() {
    let ran = |words: &[u64]| {
        words.iter().fold(Ran::NONE, |mut all, &word| {
            all.add(word);
            all
        })
    };
    let words: [u64; NAMED + 2] = core::array::from_fn(|i| i as u64 + 1);
    let all = ran(&words);
    assert_eq!((all.count as usize, all.named), (NAMED + 2, NAMED));
    assert_eq!(all.first[..], words[..NAMED]);
    assert_ne!(ran(&[1, 2]).sum, ran(&[2, 1]).sum);
    assert_ne!(all.sum, ran(&words[..NAMED + 1]).sum, "one that is not named is in the number");
}
