//! `banks`.
use super::banks::{is_elsewhere, marked};

#[test]
fn a_bank_is_written_anew_in_what_the_radars_read() {
    // Bit 0x2: X4 marks the children itself; 0x40, the attention, and all above it stay as they are.
    assert_eq!(marked(0), 0x19);
    assert_eq!(marked(0x20_0042), 0x20_005b);
}

#[test]
fn a_ship_is_seen_where_it_is_within_a_metre() {
    let here = [40_000.0, -3.0, 7.0];
    assert!(!is_elsewhere(here, here) && !is_elsewhere(here, [40_000.5, -3.5, 7.0]));
    assert!(is_elsewhere(here, [40_000.0, -3.0, 8.5]));
    assert!(is_elsewhere(here, [f32::NAN, -3.0, 7.0]), "no place is another one");
}
