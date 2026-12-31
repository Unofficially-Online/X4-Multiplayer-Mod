//! When missiles look that were put alike.
extern crate std;
use std::{vec, vec::Vec};

use x4::Address;

use super::missiles::looked;

/// Where a missile has the time of its last look, in words.
const LOOKED: usize = 0x420 / 8;
/// Seconds of a step.
const STEP: f64 = 0.05;

/// The next `count` steps from `first` in which a missile looks that has looked at `last`, by X4's rule.
fn looks(mut last: f64, first: u32, count: u32) -> Vec<u32> {
    let now = |step: u32| f64::from(step) * STEP;
    let is_look = |step: &u32| {
        let is_due = now(*step) > last + STEP;
        if is_due {
            last = now(*step);
        }
        is_due
    };
    (first..first + count).filter(is_look).collect()
}

/// Three PCs where the same missile looked at other times, and never yet on one, look in the same steps behind a hand-over,
/// and not in the first one; without that they do not. At many a time, as rounding has its part.
#[test]
fn the_same_steps_on_every_pc() {
    let mut is_other = 0;
    for step in [901u32, 2_849, 4_165, 90_001] {
        let now = f64::from(step) * STEP;
        let had = [now, now - STEP, -1.0];
        let [own, late, _] = had.map(|last| looks(last, step + 1, 40));
        is_other += u32::from(own != late);
        let all = had.map(|last| {
            let mut missile = vec![0u64; LOOKED + 1];
            missile[LOOKED] = last.to_bits();
            looked(Address::new(missile.as_mut_ptr() as usize), now);
            looks(f64::from_bits(missile[LOOKED]), step + 1, 40)
        });
        assert!(all[0] == all[1] && all[1] == all[2]);
        assert_eq!(all[0][0], step + 2, "the place it had may be wrong in the first");
    }
    assert!(is_other > 0, "nothing to put right");
}
