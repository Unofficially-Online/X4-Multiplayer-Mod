//! The number a line gives each ship.
use super::works::number_of;

/// Each piece has its own bits: one that is otherwise shows there and nowhere else.
#[test]
fn a_number_says_which_piece_is_otherwise() {
    let one = number_of([1, 2, 3]);
    assert_eq!(one, number_of([1, 2, 3]));
    for (piece, bits) in [0xfc00, 0x03e0, 0x001f].into_iter().enumerate() {
        let mut others = 0;
        for more in 10..30 {
            let mut pieces = [1, 2, 3];
            pieces[piece] = more;
            let other = number_of(pieces) ^ one;
            assert_eq!(other & !bits, 0);
            others += u32::from(other != 0);
        }
        // Some bits are the same by chance, not all twenty times.
        assert!(others > 10);
    }
}
