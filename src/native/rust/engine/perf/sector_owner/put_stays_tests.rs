use super::put_stays::{Pose, are_apart, is_newer, may_be_older};

/// canopy414-0585: put in 862, and the record that was done in 873 had been written some steps before that.
#[test]
fn who_was_put_since_a_turn_was_read_stays() {
    assert!(may_be_older(860, 862.0));
    assert!(may_be_older(862, 862.0));
    // put while the turn was being read: it may have read them before that
    assert!(may_be_older(900, 862.0));
    // long before it: the turn has read them where they were put
    assert!(!may_be_older(1_262, 862.0));
    assert!(!may_be_older(5_000, 862.0));
}

/// canopy427-0587: put in 884 and in 890, and a click's piece that was read between the two.
#[test]
fn who_was_put_behind_a_clicks_piece_stays() {
    assert!(is_newer(886, 890.0));
    assert!(!is_newer(886, 884.0), "the piece has read them where they were put");
    assert!(!is_newer(890, 890.0), "it is read after the step, and so after the put");
}

#[test]
fn the_fourth_number_of_a_row_is_no_place() {
    let one: Pose = core::array::from_fn(|i| i as u32);
    let with = |at: usize| {
        let mut other = one;
        other[at] = 99;
        other
    };
    assert!(!are_apart(&one, &one));
    for at in 0..16 {
        assert_eq!(are_apart(&one, &with(at)), at % 4 != 3, "{at}");
    }
}
