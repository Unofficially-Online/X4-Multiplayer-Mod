//! What C says of large ships and where they are parked.
use super::parked::{all, cut, forget, last, looked, told};

/// A ship that was parked so already counts as told alone, one that is parked now as tied, and one that is not so as `not`.
#[test]
fn ships_that_come_as_parked_are_counted_by_what_they_were_here() {
    forget();
    told(5_866, 0xc05ff, 0x84d38, false, true);
    told(5_866, 0xc0ae5, 0x84d38, true, true);
    cut(5_866, 0xfd41c, 0x84d38, 0);
    told(5_866, 0xfd715, 0x99, true, false);
    looked(2);
    assert_eq!(all(), [2, 3, 1, 1, 1]);
    let tied = Some([5_866, 0xc0ae5, 0x84d38]);
    assert_eq!(last(), (tied, Some([5_866, 0xfd41c, 0, 0x84d38]), Some([5_866, 0xfd715, 0x99])));
    forget();
    assert_eq!((all(), last()), ([0; 5], (None, None, None)));
}
