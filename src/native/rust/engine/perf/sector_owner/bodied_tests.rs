//! Tests of the number of which ships have a body.
use x4::data::jolt_body_id::proposed::INVALID;

use super::bodied::{has, kept, more, why};

/// The order of the ships does not count, each ship does, and whether it has a body.
#[test]
fn the_number_says_who_has_a_body() {
    let all = |those: [(u64, bool); 3]| {
        those.map(|(key, own)| has(key, own)).into_iter().fold(0, u64::wrapping_add)
    };
    let of = all([(0xb1395, true), (0xb0254, true), (0xb02fc, false)]);
    assert_eq!(of, all([(0xb02fc, false), (0xb1395, true), (0xb0254, true)]));
    assert_ne!(of, all([(0xb1395, false), (0xb0254, true), (0xb02fc, false)]), "as on player 2's PC");
    assert_ne!(of, all([(0xb1395, false), (0xb0254, true), (0xb02fc, true)]), "not only how many");
}

/// The same ships in another step, or once more, are another number.
#[test]
fn each_time_counts() {
    let once = more(0, 4_406, 7);
    assert_ne!(once, more(0, 4_407, 7));
    assert_ne!(once, more(once, 4_406, 7));
}

/// Each way a record leads to no body is a word of its own, apart from who got one (1) and who lost it (2).
#[test]
fn the_line_says_why_a_record_is_hollow() {
    let first = [None, Some(INVALID), Some(7)].map(|number| why(number, true, false));
    assert_eq!(first, [4, 8, 12]);
    assert_eq!(
        [None, Some(INVALID), Some(7)].map(|number| why(number, false, false)),
        first.map(|own| own | 32)
    );
    assert_eq!(why(None, true, true), 4 | 64);
}

/// Only a record that leads to nothing is let go: X4 takes the other away with its body.
#[test]
fn a_record_with_a_body_is_kept() {
    assert_eq!(kept([5, 6], [true, true], 0), [0, 0]);
    assert_eq!(kept([5, 6], [false, true], 0), [5, 0]);
    assert_eq!(kept([5, 6], [true, false], 0), [0, 6]);
}
