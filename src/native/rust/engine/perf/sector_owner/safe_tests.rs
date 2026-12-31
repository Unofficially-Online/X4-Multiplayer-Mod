//! What X4 looks at around a safe place on the other side of a border, and what it does there.
use super::Decides;
use super::commands::Runs;
use super::safe::{Way, around, is_call, is_one_side, takes_own, way};

/// On one side of a border everything is as in X4.
#[test]
fn a_place_on_one_side_is_x4s() {
    assert_eq!(way(Runs::Everyone, Decides::Everyone), Way::X4s);
    assert_eq!(way(Runs::Here, Decides::Here), Way::X4s);
    assert_eq!(way(Runs::Elsewhere, Decides::Elsewhere), Way::X4s);
}

/// A script every PC runs gets the same place on each, whoever decides for the sector.
#[test]
fn every_pc_looks_at_the_same_in_an_owned_sector() {
    assert_eq!(way(Runs::Everyone, Decides::Here), Way::Common);
    assert_eq!(way(Runs::Everyone, Decides::Elsewhere), Way::Common);
}

/// The script of an owned sector changes nothing in a sector that is not its own.
#[test]
fn an_owned_sector_only_looks_outside() {
    for runs in [Runs::Here, Runs::Elsewhere] {
        assert_eq!(way(runs, Decides::Everyone), Way::Looks);
    }
    assert_eq!(way(Runs::Here, Decides::Elsewhere), Way::Looks);
    assert_eq!(way(Runs::Elsewhere, Decides::Here), Way::Looks);
}

/// Our own answers serve a script on its own side alone, and only where the sector is known.
#[test]
fn our_answers_stay_on_one_side() {
    let all = [Decides::Everyone, Decides::Here, Decides::Elsewhere];
    for (own, runs) in [Runs::Everyone, Runs::Here, Runs::Elsewhere].into_iter().enumerate() {
        for (i, lies) in all.into_iter().enumerate() {
            assert_eq!(is_one_side(7, runs, lies), i == own, "{runs:?} in {lies:?}");
            assert!(!is_one_side(0, runs, lies), "no sector");
        }
    }
}

/// Places kept by others count only where every PC has the same ones, and so does what the script leaves out.
#[test]
fn what_differs_from_pc_to_pc_is_not_in_the_way() {
    let asked = [1, 0x1000, 0x2000];
    assert_eq!(around(Way::Common, asked, || 0x3000), [0, 0, 0x3000]);
    for own in [Way::X4s, Way::Looks] {
        assert_eq!(around(own, asked, || 0x3000), asked);
    }
}

/// A call is known by its first byte and by where it goes, forwards and backwards.
#[test]
fn a_call_goes_where_it_says() {
    let to = |code: u8, far: i32| {
        let [a, b, c, d] = far.to_le_bytes();
        [code, a, b, c, d]
    };
    assert!(is_call(to(0xe8, 0x20), 0x1005, 0x1025) && is_call(to(0xe8, -0x20), 0x1005, 0xfe5));
    assert!(!is_call(to(0xe9, 0x20), 0x1005, 0x1025) && !is_call(to(0xe8, 0x21), 0x1005, 0x1025));
}

/// A zone in an owned sector never takes a number all PCs share, whoever makes it there; elsewhere X4's way stays.
#[test]
fn a_zone_in_an_owned_sector_takes_no_shared_number() {
    for lies in [Decides::Here, Decides::Elsewhere] {
        assert!(takes_own(false, lies), "a script or a record of every PC");
        assert!(!takes_own(true, lies), "the owner's work has its own list already");
    }
    assert!(!takes_own(false, Decides::Everyone) && !takes_own(true, Decides::Everyone));
}
