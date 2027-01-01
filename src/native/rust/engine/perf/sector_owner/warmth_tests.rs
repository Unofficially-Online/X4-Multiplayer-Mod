//! What a test's log says of a gun's heat, its last shot and its aim.
extern crate std;
use std::vec::Vec;

use super::level::{Aim, Gun, Heat};
use super::warmth::{parts, told, with};

/// A time as its bits; X4 has -1 for never.
fn at(time: f64) -> u64 {
    time.to_bits()
}

/// A cold gun that never shot and that nothing aims says nothing, and neither does one that knows no heat.
#[test]
fn a_gun_at_rest_says_nothing() {
    let cold = Gun { key: 7, aim: None, heat: Some(Heat(0, at(5.0), at(-1.0))) };
    assert_eq!(parts(&cold, [at(-1.0), 30], [0; 2]), [0; 4]);
    assert_eq!(parts(&Gun { heat: None, ..cold }, [at(-1.0), 0], [0; 2]), [0; 4]);
    assert_eq!(told(7, [0; 4]).count(), 0);
}

/// Each part is of its own things alone.
#[test]
fn every_part_has_its_own() {
    let own =
        Gun { key: 7, aim: Some(Aim(1, at(2.0), at(-1.0), 0)), heat: Some(Heat(90, at(5.0), at(-1.0))) };
    let all = parts(&own, [at(4.0), 30], [9, 8]);
    assert!(!all.contains(&0));
    let hotter = parts(&Gun { heat: Some(Heat(91, at(5.0), at(-1.0))), ..own }, [at(4.0), 30], [9, 8]);
    let later = parts(&own, [at(4.5), 30], [9, 8]);
    let nearer = parts(&own, [at(4.0), 30], [9, 9]);
    let aimed = parts(&Gun { aim: Some(Aim(1, at(2.0), at(-1.0), 1)), ..own }, [at(4.0), 30], [9, 8]);
    for (which, other) in [hotter, later, aimed, nearer].into_iter().enumerate() {
        let unlike: Vec<usize> = (0..4).filter(|&part| all[part] != other[part]).collect();
        assert_eq!(unlike, [which]);
    }
    let too_hot = parts(&Gun { heat: Some(Heat(0, at(5.0), at(6.0))), ..own }, [at(4.0), 30], [9, 8]);
    assert_ne!(too_hot[0], 0, "too hot until then, whatever its number is");
}

/// The names of the parts keep the key, and the order of the guns does not count.
#[test]
fn names_and_order() {
    let names: Vec<u64> = told(0x10750, [1 << 20, 0, 1 << 20, 0]).map(|(name, _)| name).collect();
    assert_eq!(names, [0x10750, 0x2000_0000_0001_0750]);
    let levels = parts(&Gun::default(), [at(-1.0), 0], [9, 8]);
    assert_eq!(told(7, levels).collect::<Vec<_>>(), [(7 | 3 << 60, 0x908)]);
    let two = [(7, [1, 2, 3, 4]), (8, [0, 2, 3, 4])];
    let sum = |all: [(u64, [u64; 4]); 2]| all.into_iter().fold(0, |sum, (key, own)| with(sum, key, own));
    assert_eq!(sum(two), sum([two[1], two[0]]));
    assert_ne!(sum(two), sum([(8, [1, 2, 3, 4]), (7, [0, 2, 3, 4])]), "whose it is counts");
}
