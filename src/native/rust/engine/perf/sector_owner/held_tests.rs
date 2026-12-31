//! What is held in a sector by its numbers, without X4.
use super::held::{PARTS, SUMS, TOLD, part_of, parts_apart};

/// The bytes an owner tells: a step and its numbers.
fn told(step: u64, sums: [u64; SUMS]) -> [u8; TOLD] {
    let mut bytes = [0; TOLD];
    for (room, number) in bytes.chunks_exact_mut(8).zip(core::iter::once(step).chain(sums)) {
        room.copy_from_slice(&number.to_le_bytes());
    }
    bytes
}

/// A number that is not the owner's names its part; numbers of two different steps, or none, say nothing.
#[test]
fn a_part_that_is_apart_is_named() {
    let own = (1800, core::array::from_fn(|number| number as u64 + 1));
    assert_eq!(parts_apart(&told(1800, own.1), own), Some(0));
    let mut others = own.1;
    (others[2], others[7]) = (9, 0);
    assert_eq!(parts_apart(&told(1800, others), own), Some(0b1000_0100));
    others[PARTS + 1] = 0; // and who leads whom, in the second part
    assert_eq!(parts_apart(&told(1800, others), own), Some(0b10_1000_0100));
    assert_eq!(parts_apart(&told(1200, own.1), own), None);
    assert_eq!(parts_apart(&told(0, own.1), (0, own.1)), None);
    assert_eq!(parts_apart(&told(1800, own.1)[..TOLD - 1], own), None);
}

/// Every part gets its share of the objects, whatever their keys look like.
#[test]
fn the_parts_are_about_equal() {
    for first in [0x1000, 0x8003_002f_0000_0000] {
        let mut counts = [0; PARTS];
        for key in first..first + 800 {
            counts[part_of(key)] += 1;
        }
        assert!(counts.iter().all(|&count| (60..140).contains(&count)), "{counts:?}");
    }
}
