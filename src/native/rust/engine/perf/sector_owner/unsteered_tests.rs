//! Tests of when two numbers of how fast a ship can be part the guns.
use super::unsteered::is_apart;

/// One that can move and one that can not: X4 takes anything below a ten thousandth for none.
#[test]
fn what_can_move_and_what_can_not() {
    let [none, hardly, slow, fast] = [0.0_f32, 0.00005, 0.5, 131.2].map(f32::to_bits);
    assert!(is_apart(none, slow) && is_apart(fast, hardly));
    assert!(!is_apart(slow, fast) && !is_apart(none, hardly) && !is_apart((-0.0_f32).to_bits(), none));
}
