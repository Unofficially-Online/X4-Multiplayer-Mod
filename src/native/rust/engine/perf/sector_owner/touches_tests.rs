//! Tests of the lines about ships that touch.
use super::touches::line;

/// Two PCs name the same record alike, whichever ship X4 has first, and the last word says which.
#[test]
fn a_record_has_one_line_whichever_ship_is_first() {
    let [(key, one), (same, other)] = [[7, 9], [9, 7]].map(|keys| line(keys, 4.25));
    assert_eq!((key, same), (7, 7));
    assert_eq!(one[..3], [9, 4.25_f64.to_bits(), 1]);
    assert_eq!(other[..3], [9, 4.25_f64.to_bits(), 0]);
    assert_ne!(line([7, 9], 4.0).1[1], one[1], "another time to go is another line");
}
