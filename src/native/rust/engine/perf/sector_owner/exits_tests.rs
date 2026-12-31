//! Where a way comes off a highway.
use super::exits::{CALL, POINT, bits_of};
use super::roads::{BEGINNING, goes_back};

/// X4 has a place from a frame that lies at `frame`: how far it is from there, and where the frame is.
fn seen_from(frame: f32, place: f64) -> f32 {
    (place - f64::from(frame)) as f32 + frame
}

/// The end of a ring some 400 km long, far from the middle of its sector: from where player 1 looks on it is another place
/// than from the beginning of the way, a step of a 32-bit number or more; from the beginning it is one on both PCs.
#[test]
fn from_one_frame_it_is_one_place() {
    let (place, beginning, player) = (188_727.012_3_f64, -104_747.094_f32, 94_232.3_f32);
    let (one, other) = (seen_from(player, place), seen_from(beginning, place));
    assert_ne!(one.to_bits(), other.to_bits());
    assert!((one - other).abs() <= 0.0625);
    let lies = |at: f32| if goes_back(at) { BEGINNING } else { at };
    assert_eq!(lies(0.547_794_34), lies(0.0));
}

/// The sum tells two places apart that differ by the last bit of one number, whichever it is.
#[test]
fn the_sum_sees_the_last_bit() {
    let place = [-500.0_f32, 0.0, 306_241.25];
    for at in 0..3 {
        let mut other = place;
        other[at] = f32::from_bits(other[at].to_bits() ^ 1);
        assert_ne!(bits_of(place), bits_of(other));
    }
    assert_ne!(bits_of([-500.0, 0.0, 1.0]), bits_of([-499.968_75, 0.0, 1.0]));
}

/// The call that is taken over is the one of the function that is called instead.
#[test]
fn the_call_is_that_of_the_point() {
    let at = (POINT.offset() as u32).to_le_bytes();
    assert_eq!(CALL, [0xff, 0x90, at[0], at[1], at[2], at[3]]);
}
