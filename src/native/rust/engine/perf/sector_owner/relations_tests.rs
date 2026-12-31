//! Whose change of what two factions think of each other is told, and what its record says.
use super::Decides::{Elsewhere, Everyone, Here};
use super::relations::{change_of, is_told, numbers, scope_of};

/// Only the work of an owned sector is told, by its owner; a mission's script (None) and a sector without an owner work
/// on every PC, so X4 does it there at once.
#[test]
fn the_owner_alone_tells_what_its_sector_does() {
    let of = [None, Some(Everyone), Some(Here), Some(Elsewhere)].map(is_told);
    assert_eq!(of, [None, None, Some(true), Some(false)]);
}

/// Each PC adds the same bits: a small loss for a hit, and what a trade gives.
#[test]
fn a_record_says_how_much_and_why() {
    for (more, reason) in [(-0.0032_f32, 6), (0.000_16, 0x41), (-1.0, u32::MAX)] {
        let told = numbers([0x77, 0x88], more, reason, 2, 1_200);
        assert_eq!((told[0], told[1], told[7]), (0x77, 0x88, 1_200));
        let (own, why) = change_of(&told);
        assert_eq!((own.to_bits(), why), (more.to_bits(), reason));
        assert_eq!((scope_of(&told), scope_of(&numbers([1, 2], more, reason, 0, 7))), (2, 0));
    }
}
