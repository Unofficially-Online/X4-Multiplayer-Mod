//! How often a sector goes to and fro.
use super::to_and_fro::{given, longer, look_anew, opens, stays, steps_to, was_longer};
use super::travel::STAYS;

/// Soon is within three minutes of 20 steps a second; a sector that has had no owner yet is not everybody's again.
#[test]
fn a_sector_is_everybodys_again_soon_or_not() {
    assert_eq!(steps_to(0, 700), None, "it had no owner");
    assert_eq!(steps_to(1_000, 2_200), Some(1_200));
    assert_eq!(steps_to(1_000, 4_600), Some(3_600));
    assert_eq!(steps_to(1_000, 4_601), None);
}

/// Somebody comes to a gate once in 95 seconds, and is seen to come for 30 of them: from the second time on what lies behind it stays
/// everybody's. Who comes after it was its owner's for longer than three minutes begins anew, and so does a join.
#[test]
fn who_comes_and_goes_has_it_stay_for_longer() {
    const PLACE: usize = 159;
    look_anew();
    assert_eq!([0, 1, 2, 3, 9].map(longer), [1, 2, 4, 8, 8].map(|times| times * STAYS));
    let (mut handed, mut is_owned) = (0, true);
    given(PLACE, 0, 100);
    for comes in (1..=12).map(|round| round * 1900) {
        if is_owned {
            opens(PLACE, comes);
        }
        let last_seen = comes + 600;
        is_owned = last_seen + stays(PLACE) < comes + 1900;
        if is_owned {
            handed += 1;
            given(PLACE, 0, last_seen + stays(PLACE));
        }
    }
    assert_eq!((handed, is_owned, stays(PLACE)), (0, false, 2 * STAYS));
    given(PLACE, 0, 40_000);
    opens(PLACE, 40_900);
    assert_eq!(stays(PLACE), 4 * STAYS);
    given(PLACE, 0, 50_000);
    opens(PLACE, 53_601);
    assert_eq!(stays(PLACE), STAYS, "nobody came for three minutes");
    given(PLACE, 0, 60_000);
    opens(PLACE, 60_900);
    look_anew();
    assert_eq!(stays(PLACE), STAYS, "somebody joined");
}

/// Only a stay that ran out counts as a longer one: not who was near alone and gets the sector at once, nor a plain one.
#[test]
fn a_longer_stay_is_one_that_ran_out() {
    assert!(was_longer(2 * STAYS + 20, longer(1)));
    assert!(!was_longer(80, longer(1)));
    assert!(!was_longer(STAYS + 20, longer(0)));
}
