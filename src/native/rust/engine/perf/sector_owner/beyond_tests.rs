//! Where a way goes on behind a highway.
use super::exits::bits_of;
use super::roads::{BEGINNING, goes_back};

/// The place of the end of a highway as a gate sees it: X4 adds where the highway's frame lies and how far the end is from there.
fn seen_by(gate: f32, frame: f32, end: f64) -> f32 {
    ((end - f64::from(frame)) as f32 + frame) - gate
}

/// Some 300 km out: from the frame next to a player the end of the highway is a 32nd of a metre off as the gate sees it, as in the
/// game that showed it, and so is the point in the gate. From the beginning of the way it is one place for all.
#[test]
fn a_gate_sees_the_end_of_a_highway_at_one_place() {
    let (gate, end) = (300_500.0_f32, 299_999.989_f64);
    let (beginning, player) = (BEGINNING, -54_049.71_f32);
    let (one, other) = (seen_by(gate, beginning, end), seen_by(gate, player, end));
    assert_eq!(one.to_bits(), (-500.0_f32).to_bits());
    assert_eq!((one - other).abs().to_bits(), 0.03125_f32.to_bits());
    let lies = |at: f32| if goes_back(at) { BEGINNING } else { at };
    assert_eq!(seen_by(gate, lies(player), end).to_bits(), one.to_bits());
    // And the sum of all these places tells the two apart.
    assert_ne!(bits_of([one, -500.0, 0.0]), bits_of([other, -500.0, 0.0]));
}
