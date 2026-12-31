//! Tests of how a script that has not run a line is saved.
use super::unbegun::{Stands, without_place};

/// As X4 makes one: the first line is next, and it has never waited.
const NEW: Stands =
    Stands { next: 0, since: 0xbff0_0000_0000_0000, label: 0, wake: 0, waits: false, is_interrupted: false };

/// Held still with its wake taken back, or woken by its start alone, it has not begun.
#[test]
fn one_that_only_started_has_not_begun() {
    assert!(NEW.has_not_begun());
    assert!(Stands { wake: 1, ..NEW }.has_not_begun());
}

/// One that ran, waits, stands behind a label, was interrupted, or was woken by something else is X4's to write.
#[test]
fn all_others_are_left_to_x4() {
    let others = [
        Stands { next: 1, ..NEW },
        Stands { since: 0x40af_0000_0000_0000, ..NEW },
        Stands { label: 4, ..NEW },
        Stands { wake: 0x80, ..NEW },
        Stands { wake: 0x11, ..NEW },
        Stands { waits: true, ..NEW },
        Stands { is_interrupted: true, ..NEW },
    ];
    for own in others {
        assert!(!own.has_not_begun(), "{own:?}");
    }
}

/// An attribute with the number `name` and the text `text`, as X4 has it in memory.
fn attribute(name: u32, text: &[u8; 1]) -> [u64; 5] {
    [0xdead_beef_0000_0000 | u64::from(name), u64::from(text[0]), 0, 1, 15]
}

/// The place goes, and all others keep their order.
#[test]
fn the_place_is_taken_out() {
    let [id, name, place, order, wake] = [0x1fe, 0x24a, 0x20c, 0x2f1, 0x516].map(|own| attribute(own, b"0"));
    let mut rows = [id, name, place, order, wake];
    assert_eq!(without_place(&mut rows), Some(4));
    assert_eq!(rows[..4], [id, name, order, wake]);
    let mut last = [id, place];
    assert_eq!(without_place(&mut last), Some(1));
    assert_eq!(last[0], id);
}

/// A row that is not as we know it is left alone.
#[test]
fn an_unknown_row_stays() {
    let [id, place] = [0x1fe, 0x20c].map(|own| attribute(own, b"0"));
    let long = [place[0], 0x1000, 0, 1, 31];
    for rows in [&mut [id][..], &mut [id, attribute(0x20c, b"3")], &mut [place, id, place], &mut [id, long]] {
        let before: [u64; 5] = rows[0];
        assert_eq!(without_place(rows), None);
        assert_eq!(rows[0], before);
    }
    assert_eq!(without_place(&mut []), None);
}
