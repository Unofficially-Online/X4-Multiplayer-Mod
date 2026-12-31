//! How a find waits in the ring: whose it is and how well that player knows the object, in one number. And whose wares go
//! when a player has gone too far from a station.
use super::known::Finds;
use super::scans::{is_emptied, split, with_level};

/// Both come back as they went in.
#[test]
fn a_player_and_a_level_go_in_one_number() {
    for (player, level) in [(1, 0), (0x20_9488, 1), (0xff_ffff_ffff_ffff, 3), (7, 255)] {
        assert_eq!(with_level(player, level).map(split), Some((player, level as u32)));
    }
}

/// What does not fit is not told as something else.
#[test]
fn what_does_not_fit_is_refused() {
    assert_eq!(with_level(1 << 56, 1), None);
    assert_eq!((with_level(1, -1), with_level(1, 256)), (None, None));
}

/// The finds come out in the order they went in; one too many is refused and disturbs none of them.
#[test]
fn finds_come_in_order() {
    let finds = Finds::<2>::new();
    let own = |level| with_level(5, level).unwrap_or_default();
    assert!(finds.add(10, own(1)) && finds.add(11, own(2)) && !finds.add(12, own(3)));
    assert_eq!(finds.take().map(|(object, with)| (object, split(with))), Some((10, (5, 1))));
    assert_eq!(finds.take().map(|(object, with)| (object, split(with))), Some((11, (5, 2))));
    assert_eq!(finds.take(), None);
}

/// The wares of the station the player left go, and what lies there of none; those of a station that came since stay.
#[test]
fn only_the_wares_of_the_station_left_go() {
    assert!(is_emptied(7, Some(7)) && is_emptied(0, Some(7)) && is_emptied(0, None));
    assert!(!is_emptied(8, Some(7)) && !is_emptied(8, None));
}
