//! What is counted of shots in everybody's sectors: the numbers alone. That a shot comes here, and that two PCs agree, only a game
//! shows.
use super::fired::{begins, mark};

/// The same shots give the same sum in any order, and one more on one PC, another gun, shot or step gives another one.
#[test]
fn a_shot_on_one_pc_alone_is_seen() {
    let all = [(37_407, 0x5b8, 0), (37_407, 0x5b9, 0), (37_408, 0x5b8, 1)];
    let sum =
        |own: &[(u64, u64, u64)]| own.iter().fold(0_u64, |sum, &(t, g, s)| sum.wrapping_add(mark(t, g, s)));
    let turned = [all[2], all[0], all[1]];
    assert_eq!(sum(&all), sum(&turned));
    assert_ne!(sum(&all), sum(&all[..2]));
    for other in [(37_408, 0x5b8, 0), (37_407, 0x5ba, 0), (37_407, 0x5b8, 1)] {
        assert_ne!(sum(&all), sum(&[other, all[1], all[2]]));
    }
}

/// A beam that starts anew every four seconds begins once; the first shot of all and one after a long silence begin, too.
#[test]
fn a_gun_begins_after_a_silence() {
    assert!(begins(-1.0, 0.5) && begins(-1.0, 1870.0));
    assert!(!begins(1870.0, 1874.05) && !begins(1870.0, 1870.0));
    assert!(begins(1870.0, 1880.0) && begins(f64::NAN, 5.0));
}
