//! Pods that were let go, and what is held until they are heard of.
use super::asks::NAME;
use super::boarding_pods::{APPROACH, INFILTRATION, Look, PATIENCE, Pod, Seen, look_of, seen};

/// `name` as `looks` gives the names of scripts.
fn named(name: &[u8]) -> [u8; NAME] {
    let mut own = [0; NAME];
    own[..name.len()].copy_from_slice(name);
    own
}

/// THE RED: board50-ways, 0550f: twelve pods of step 1,893 had said nothing in 1,913, and X4 took them for landed. One is followed
/// until its boarding has it among those on their way, and from there to the hull.
#[test]
fn a_pod_is_followed_from_its_start_to_the_hull() {
    let on = |_| true;
    let new = Pod::Unheard(1893);
    assert_eq!(seen(new, 1893, None, true, on), Seen::AsBefore);
    assert_eq!(seen(new, 1913, None, true, on), Seen::AsBefore);
    assert_eq!(seen(new, 1914, Some(7), true, on), Seen::Heard(7));
    let flying = Pod::Flying(7);
    assert_eq!(seen(flying, 2000, Some(7), true, on), Seen::AsBefore);
    assert_eq!(seen(flying, 2290, None, true, |number| number == 7), Seen::Landed);
}

/// One that is shot, one whose boarding ends first, and one that nobody ever hears of: none is waited for for good.
#[test]
fn no_pod_is_waited_for_for_good() {
    let nobody = |_| -> bool { panic!("nobody asks for its boarding") };
    let new = Pod::Unheard(100);
    assert_eq!(seen(new, 101, None, false, nobody), Seen::Lost);
    assert_eq!(seen(new, 100 + PATIENCE, None, true, nobody), Seen::AsBefore);
    assert_eq!(seen(new, 101 + PATIENCE, None, true, nobody), Seen::GivenUp);
    let flying = Pod::Flying(7);
    assert_eq!(seen(flying, 9999, None, false, nobody), Seen::Died);
    assert_eq!(seen(flying, 9999, None, true, |_| false), Seen::Ended);
}

/// X4's two looks go by their whole names, which fit into the room for one; its other looks are left alone.
#[test]
fn two_looks_of_the_boarding_can_be_held() {
    assert!(APPROACH.len() < NAME && INFILTRATION.len() < NAME);
    assert_eq!(look_of(&named(APPROACH)), Some(Look::Approach));
    assert_eq!(look_of(&named(INFILTRATION)), Some(Look::Infiltration));
    for other in [
        &b"Boarding.Phase_Pre_Infiltration_Check_Conditions"[..],
        b"Boarding.Phase_Approach_Check_Conditions2",
        b"Boarding.Phase_Approach",
        b"Mine.Phase_Approach_Check_Conditions",
        b"",
    ] {
        assert_eq!(look_of(&named(other)), None);
    }
}
