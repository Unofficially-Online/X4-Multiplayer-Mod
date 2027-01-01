//! When somebody next looks whom to greet, behind an opening.
extern crate std;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::greetings::{AGAIN, ROOM, Way, forget, instead, into, is_behind, looks_at, notes, takes};

/// Two tests share the list of those that wait.
static ONE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// As X4 sets it: 0.9 seconds from now and up to 0.1 more, by who it is and not by when the body was made.
#[test]
fn a_clock_is_set_as_x4_sets_it() {
    let now = 4_716.25;
    assert!((looks_at(now, 0) - now - 0.9).abs() < 1e-9);
    assert!((looks_at(now, u64::MAX) - now - 1.0).abs() < 1e-9);
    assert_ne!(looks_at(now, 7 << 40).to_bits(), looks_at(now, 9 << 50).to_bits(), "not all in one step");
}

/// THE FAULT, seated-0594, 6,691: the looker's animation ended on PC 2 in that very step, so X4 drew the time of the next look
/// behind it. The word is the one of that person and step.
#[test]
fn a_look_behind_an_animation_is_followed_by_the_same_look() {
    let (now, was, word) = (4_956.381_3, 4_956.35, 0x469f_1971_c2a8_fdce);
    let [first, second] = [0.963_133_64, 0.923_309_96];
    assert!(!is_behind(first, word), "PC 1: nothing was drawn before it");
    assert!(is_behind(second, word), "PC 2");
    assert!(first > 0.95 && second < 0.95, "19 steps later on PC 2, 20 on PC 1");
    let next = |ahead: f64| instead(was, now + ahead, now, || 7 << 40);
    assert_eq!(next(first), Some(looks_at(now, 7 << 40)));
    assert_eq!(next(first), next(second));
    assert_eq!(instead(was, was, now, || panic!("nobody is asked for")), None, "X4 did not look");
}

/// Whoever is to greet nobody for now keeps a minute and up to a half more, and nothing is said of what was drawn before.
#[test]
fn whoever_greets_nobody_waits_as_long_as_x4_has_it() {
    for number in [0, 7 << 40, u64::MAX] {
        let next = instead(10.0, 100.0 + 71.0, 100.0, || number).unwrap_or_default();
        assert!((160.0..=190.0).contains(&next), "{next}");
    }
    assert!(!is_behind(71.0, 5));
}

/// THE FAULT, rope-0567-26walk, 6,861: the crew of 1e564 kept the clocks each PC had. A sector is gone through once
/// more, `AGAIN` steps later and once; a second opening before that puts it off. Who finds no room is told.
#[test]
fn a_sector_is_gone_through_once_more() {
    let _one = alone();
    let now = 4_716.0;
    forget();
    assert!(notes(0x18653, 6_848, now));
    assert_eq!(takes(6_848 + AGAIN - 1, now), None);
    assert!(notes(0x18653, 6_850, now), "it has its place already");
    assert_eq!(takes(6_848 + AGAIN, now), None);
    assert_eq!(takes(6_850 + AGAIN, now), Some((0x18653, true)));
    assert_eq!(takes(6_850 + AGAIN, now), None, "once");
    assert!((1..=ROOM as u64).all(|own| notes(own, 1, now)));
    assert!(!notes(0x18653, 1, now), "no room");
    forget();
    assert_eq!(takes(u64::MAX, now), None);
}

/// THE FAULT, states303-0571, 6,829: X4 says nobody is near the dock 1e53c (7), but somebody is near the station it belongs to
/// (9) and the bay in it (11). The way ended at the dock, and who stood in the bay kept each PC's own clock.
#[test]
fn the_way_to_the_people_goes_through_a_dock() {
    let down = |from: Way, steps: &[(bool, bool, bool)]| {
        steps.iter().try_fold(from, |way, &(space, near, floor)| into(way, space, near, || floor))
    };
    let [zone, station, dock, bay] =
        [(true, false, false), (false, true, false), (false, false, true), (false, true, true)];
    assert_eq!(down(Way::Outside, &[zone, zone, station, dock, bay]), Some(Way::Behind));
    assert_eq!(down(Way::Outside, &[zone, zone, station, bay]), Some(Way::Near), "a control room, as before");
    assert_eq!(down(Way::Outside, &[zone, zone, station, (false, false, false)]), None, "a wall, a gun");
    assert_eq!(down(Way::Outside, &[zone, zone, dock]), None, "nobody is near the station");
    let asked = into(Way::Outside, false, false, || panic!("a rock is not asked for its floor"));
    assert_eq!(asked, None);
}

/// With X4's time sped up six times a step of 40 milliseconds is 0.24 seconds: nobody looks before the last time, for
/// no two times are 0.9 seconds apart. At the usual speed nothing is set in between.
#[test]
fn nobody_looks_before_the_last_time_when_time_is_sped_up() {
    let _one = alone();
    for (length, between) in [(0.04, 0), (0.06, 0), (0.24, 3), (0.4, 3)] {
        forget();
        assert!(notes(0x18653, 100, 0.0));
        let (mut last, mut in_between, mut last_times) = (0.0, 0, 0);
        for step in 1..=AGAIN {
            let now = length * step as f64;
            assert!(now - last < 0.9, "somebody looks in this step, {length}");
            while let Some((_, is_last)) = takes(100 + step, now) {
                last = now;
                *if is_last { &mut last_times } else { &mut in_between } += 1;
            }
        }
        assert_eq!((in_between, last_times), (between, 1), "{length}");
    }
    forget();
}
