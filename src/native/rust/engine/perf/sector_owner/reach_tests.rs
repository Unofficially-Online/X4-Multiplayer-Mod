//! Which sector ahead a player can be in first.
use super::reach::{flies, is_due, looks_to_go, nearest, soon};
use super::travel::LOOK_EVERY;

/// The gate one flies to counts, not the one behind, though that is nearer still.
#[test]
fn the_gate_ahead_is_nearer_than_the_one_behind() {
    // 30 km behind the gate it came by, 100 km from the next one, 8 km a second: 2.67 km in ten steps
    let at = soon([27_330.0, 0.0, 0.0], [30_000.0, 0.0, 0.0]);
    let (behind, ahead) = ([0.0; 3], [130_000.0, 0.0, 0.0]);
    let far = |gate| nearest(at, [(true, gate)].into_iter()).unwrap();
    assert!(far(ahead) < far(behind), "{at:?}: {} {}", far(ahead), far(behind));
}

/// Who comes on at 8 km a second is at a gate 100 km ahead in 38 looks of ten steps. Who flies away from it, stands
/// still near it or comes slowly does not go through soon.
#[test]
fn who_flies_to_a_gate_is_behind_it_soon() {
    let gate = [130_000.0, 0.0, 0.0];
    let at = |x: f32| [x, 0.0, 0.0];
    assert_eq!(looks_to_go(at(27_330.0), at(30_000.0), gate), Some(37));
    assert_eq!(looks_to_go(at(30_000.0), at(27_330.0), gate), None);
    assert_eq!(looks_to_go(at(129_000.0), at(129_000.0), gate), None);
    assert_eq!(looks_to_go(at(100_000.0), at(100_100.0), gate), None);
}

/// A flight is held against the look `LOOK_EVERY` steps before. Whoever is seen to come waits from the next step on, which
/// looks again: that one, and any other in between, does not count, or the next that does would have none to be held against.
#[test]
fn a_look_in_between_forgets_no_flight() {
    let looks = (0..60).filter(|step| step % LOOK_EVERY <= 1).filter(|&step| is_due(step));
    assert!(looks.eq([0, 10, 20, 30, 40, 50]));
}

/// Who was put elsewhere does not fly on that way; ten steps are a third of a second of the game, six times that with SETA, and
/// who travels at 10 km a second has flown. Without a clock it is 20 km, as it always was.
#[test]
fn who_was_put_there_has_not_flown() {
    let far = |metres: f32, seconds| flies([0.0; 3], [metres, 0.0, 9.0], seconds);
    assert!(far(3_400.0, 0.34) && far(19_900.0, 0.34) && !far(20_100.0, 0.34));
    assert!(far(20_100.0, 2.0) && far(68_000.0, 2.0) && !far(250_000.0, 2.0));
    assert!(far(19_900.0, 0.0) && !far(20_100.0, 0.0) && !far(20_100.0, -4.0));
}

/// The sector a gate leads to goes before the others of its cluster.
#[test]
fn the_sector_behind_the_gate_goes_first() {
    let gate = [40_000.0, 0.0, 30_000.0];
    let very = nearest([0.0; 3], [(true, gate)].into_iter());
    let other = nearest([0.0; 3], [(false, gate)].into_iter());
    assert_eq!((very, other), (Some(50), Some(350)));
    assert_eq!(nearest([0.0; 3], core::iter::empty()), None);
}
