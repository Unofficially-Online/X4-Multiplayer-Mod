//! The names stations go by, their list and the head of their piece (`forts`). What is read of the guns and set is C's
//! (session/own_snap/tests/test_aims_of.h, 2a), and no test has X4's objects.
extern crate std;

use super::forts::{Found, begins, is_piece, name_of, read};

#[test]
fn a_station_has_a_name_that_is_no_key_and_no_group() {
    // One of a save, one that was made in the session, in the step 5,000.
    for key in [0x50627, 1 << 63 | 5_000 << 40 | 0x12_3456_789a_u64] {
        assert_ne!(name_of(key), key);
        assert_eq!(name_of(name_of(key)), key);
        // Below lie the groups of ships and of things (`equal::is_of_things`), and the keys of a save.
        assert!(name_of(key) > 1 << 40);
    }
}

#[test]
fn each_station_is_met_once_and_no_more_than_there_is_room_for() {
    let mut found = Found::<3>::new();
    for own in [7, 7, 5, 7, 5, 9, 11, 9] {
        found.meets(own);
    }
    assert_eq!(found.all(), [7, 5, 9]);
}

#[test]
fn a_piece_is_known_and_cut_as_it_was_written() {
    let mut piece = [0u8; 24 + 5 + 2];
    piece[24..].copy_from_slice(&[1, 2, 3, 4, 5, 8, 9]);
    begins(&mut piece[..24], 0x50627, 5);
    assert_eq!(read(&piece), Some((0x50627, &[1, 2, 3, 4, 5][..], &[8, 9][..])));
    assert!(is_piece(&piece));
    // Nothing is loaded; then it is cut short, and then a ship's, which begins with a key.
    assert_eq!(read(&piece[..29]), Some((0x50627, &[1, 2, 3, 4, 5][..], &[][..])));
    assert!(!is_piece(&piece[..28]) && !is_piece(&piece[..20]) && !is_piece(&[]));
    piece[0] ^= 1;
    assert!(!is_piece(&piece));
}
