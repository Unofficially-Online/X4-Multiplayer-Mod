//! What C says of controllers before the one that steers a ship.
use super::fronts::{When, all, all_free, forget, freed, is_not, off};

/// Each controller that went is counted, and each ship that nothing steers, one that has ended by itself; a new session begins at 0.
#[test]
fn what_went_and_what_stays_are_counted() {
    forget();
    off(6_419, 0x95ad3, 1, false);
    off(6_559, 0x95ad3, 2, true);
    is_not(6_584, 0x95ad3, [0x2c3_f090, 0, 1]);
    is_not(6_590, 0xa2f4d, [0x2c3_f5f0, 0, 3]);
    let last = (Some([6_559, 0x95ad3, 2, 1]), Some([6_584, 0x95ad3, 0x2c3_f090, 0, 1]));
    assert_eq!(all(), ([3, 1, 1], last.0, last.1));
    forget();
    assert_eq!(all(), ([0; 3], None, None));
    what_every_pc_takes_off_is_one_number(); // here, for both count in the same places
}

/// One that every PC has in front is counted with whose it was and when, and one that came while the sector had an owner by
/// itself: that is in no number the PCs hold side by side.
fn what_every_pc_takes_off_is_one_number() {
    forget();
    freed(664, 0xe6bfc, 0, When::Taken);
    assert_eq!(all_free(), ([0; 3], None));
    freed(664, 0xe6bfc, 1, When::Taken);
    let [one, sum, late] = all_free().0;
    assert_eq!((one, late, all_free().1), (1, 0, Some([664, 0xe6bfc, 1, 0])));
    freed(700, 0x95ad3, 2, When::Crosses);
    freed(6_451, 0x95ad3, 1, When::Opens);
    let both = all_free();
    assert_eq!((both.0[0], both.0[2], both.1), (3, 1, Some([700, 0x95ad3, 2, 1])));
    forget();
    freed(700, 0x95ad3, 2, When::Crosses);
    freed(664, 0xe6bfc, 1, When::Taken);
    assert_eq!(all_free().0[1], both.0[1], "whoever came first");
    assert_ne!(both.0[1], sum);
    forget();
    freed(665, 0xe6bfc, 1, When::Taken);
    assert_ne!(all_free().0[1], sum, "in another step");
    forget();
}
