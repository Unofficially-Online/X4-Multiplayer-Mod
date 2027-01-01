//! Tests of what a guided missile's line says.
use super::guided::{counts, packed};

/// Each of the four has its own letters, so a line that is otherwise says which of them it was.
#[test]
fn a_line_says_which_of_the_four_was_otherwise() {
    let own = packed([0xaaaa_1111, 0xbbbb_2222, 0xcccc_3333, 0xdddd_4444]);
    assert_eq!(own, 0x1111_2222_3333_4444);
    for (at, shift) in [48, 32, 16, 0].into_iter().enumerate() {
        let mut other = [0x1111, 0x2222, 0x3333, 0x4444];
        other[at] ^= 1;
        assert_eq!(packed(other) ^ own, 1 << shift, "the one at {at} alone");
        // The sum has the first two alone: each PC has its own of the others.
        assert_eq!(counts(packed(other)) != counts(own), at < 2, "the one at {at} counts");
    }
}
