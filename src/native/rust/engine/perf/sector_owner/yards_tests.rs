//! What the owner tells of ships that wait in a yard.
use super::records::{self, Record};
use super::yards::{Asked, Fitted, NO_KEY, STEERED, WITH_PARTS, told};

/// What X4's script gives a ship: one level, nothing left to chance.
const FITTED: Fitted = Fitted {
    key: 9,
    asked: Asked {
        macro_: 0x1234,
        whose: 0x811c_9dc5_0000_0001,
        level: 0x3f00_0000,
        other: 0x3f00_0000,
        marks: 5,
    },
    steered: STEERED,
    marks: 7,
};

/// The level goes alone when nothing was made for that ship, else with all that was asked for.
#[test]
fn a_level_goes_with_its_loadout() {
    let level = u64::from(0.5f32.to_bits());
    assert_eq!(told(9, None, 0.5), [9, level, 0, 0, 0, 0, 0, 0]);
    let with = told(9, Some(FITTED), 0.5);
    let asked = FITTED.asked;
    assert_eq!(
        with,
        [9, level | WITH_PARTS | STEERED, asked.whose, asked.level, asked.other, 5 | 7 << 32, 0, 0]
    );
    assert_eq!(f32::from_bits(with[1] as u32), 0.5);
}

/// A record about a task or a ship keeps what is told next about the same waiting, and nothing else.
#[test]
fn what_is_on_its_way_is_known() {
    let queue = records::Queue::new();
    let put = |kind, numbers| queue.add(Record { kind, numbers }, 1);
    assert!(put(records::BACK_FROM_YARD, [3, 0x78_0c2 | NO_KEY, 4, 0, 0, 0, 0, 0]));
    assert!(put(records::LEVEL, told(9, Some(FITTED), 0.25)));
    assert!(queue.has(0x78_0c2 | NO_KEY) && queue.has(9) && !queue.has(0x78_0c2) && !queue.has(10));
}
