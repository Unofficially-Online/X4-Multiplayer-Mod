//! What the switch means, and that no answer is another.
use super::less::{Part, is_counted, parse};

/// Parts that are not there are left out, and only a `c` behind them has them compared; anything else is off.
#[test]
fn the_switch_names_the_parts() {
    assert_eq!([b"" as &[u8], b"0", b"0c", b"c", b"x", b"1 ", b"1000"].map(parse), [0; 7]);
    assert_eq!([b"1" as &[u8], b"2", b"15", b"46", b"63", b"255"].map(parse), [1, 2, 15, 46, 63, 63]);
    assert_eq!([b"1c" as &[u8], b"3c"].map(parse), [0x1_0001, 0x1_0003]);
}

/// What is seldom asked is counted each time, what is asked all the time in every 64th step.
#[test]
fn the_answers_are_counted() {
    let counted = |part| (1..=640).filter(|&tick| is_counted(part, tick)).count();
    let parts = [Part::News, Part::Marks, Part::Words, Part::Plan, Part::Climb];
    assert_eq!(parts.map(counted), [640, 640, 640, 10, 10]);
}
