//! The names stations go by, their list and the head of their piece (`forts`). What is read of the guns and set is C's
//! (session/own_snap/tests/test_aims_of.h, 2a), and no test has X4's objects.
extern crate std;

use x4::Cell;

use super::forts::{FIELDS, Found, TAIL, begins, is_piece, name_of, place_for, read, unlike};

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

/// The last piece of a station takes the place of the one before; another one takes a free place, or none.
#[test]
fn the_last_piece_of_a_station_is_the_one_that_is_kept() {
    let kept = [(3, 0x50, 9), (0, 0, 0), (4, 0x60, 9)].map(Cell::new);
    assert_eq!(place_for(&kept, 0x60), Some(2));
    assert_eq!(place_for(&kept, 0x70), Some(1));
    kept[1].set((4, 0x70, 9));
    assert_eq!(place_for(&kept, 0x80), None);
    assert_eq!(place_for(&kept, 0x50), Some(0));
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

/// The guns with these records, as C writes them down.
fn guns<const N: usize>(all: [[u64; FIELDS]; N]) -> std::vec::Vec<u8> {
    all.into_iter().flatten().flat_map(u64::to_le_bytes).chain([0; TAIL]).collect()
}

/// Which gun has which word otherwise: a gun has more than one record, and one that is not there says so once.
#[test]
fn a_gun_that_is_otherwise_is_named_with_its_word() {
    let [one, two] = [[7, 1, 2, 3, 4, 5, 6, 8], [9, 1, 2, 3, 4, 5, 6, 8]];
    let [mut aimed, mut later] = [one, one];
    (aimed[4], later[7]) = (0, 80);
    let told = guns([one, two, one]);
    assert_eq!(unlike(&told, &told).count(), 0);
    assert!(unlike(&told, &guns([two, aimed, later])).eq([(7, 4, [4, 0]), (7, FIELDS + 7, [8, 80])]));
    assert!(unlike(&told, &guns([one, one])).eq([(9, 0, [9, 0])]));
}
