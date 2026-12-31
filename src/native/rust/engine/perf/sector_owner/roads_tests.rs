//! Where the frame of a highway inside a sector lies behind an opening.
use super::roads::{BEGINNING, aside, goes_back, is_left};

/// X4's rule: the frame that lies at `at` is laid at `next` when that is a ten-thousandth of the way or more from there.
fn laid(at: f32, next: f32) -> f32 {
    if (next - at).abs() >= 0.0001 { next } else { at }
}

/// Two PCs whose frames lay a little apart keep them apart by X4's rule, however long the player there stands; from the
/// beginning of the way both take the same place.
#[test]
fn two_that_lay_apart_lie_at_one_place() {
    let (one, other, player) = (0.500_02_f32, 0.499_97_f32, 0.5_f32);
    let stands = |at: f32| (0..100).fold(at, |at, _| laid(at, player));
    assert_ne!(stands(one), stands(other));
    let opens = |at: f32| if goes_back(at) { BEGINNING } else { at };
    assert_eq!(stands(opens(one)), player);
    assert_eq!(stands(opens(one)), stands(opens(other)));
    // At the very beginning of the way both stay there.
    assert_eq!(laid(opens(one), 0.000_05), laid(opens(other), 0.000_05));
}

/// X4 tells of the section of the way that begins at `border` when the frame goes ahead over it.
fn tells(at: f32, next: f32, border: f32) -> bool {
    at <= border && border <= next
}

/// A player rides at 0.6: the PC whose frame went along with them tells of no new section in the next step, one whose frame
/// stayed behind tells of that at 0.5. From the beginning both tell of it.
#[test]
fn a_ridden_one_tells_the_same_everywhere() {
    let (one, other, rider, border) = (0.599_f32, 0.2_f32, 0.6_f32, 0.5_f32);
    assert_ne!(tells(one, rider, border), tells(other, rider, border));
    let opens = |at: f32| if goes_back(at) { BEGINNING } else { at };
    assert!(tells(opens(one), rider, border) && tells(opens(other), rider, border));
    assert!(goes_back(1.0) && !goes_back(BEGINNING));
}

/// X4's rule: from a highway whose frame lies at `at` one sees a zone with this section of the way.
fn sees(at: f32, [begin, end]: [f32; 2]) -> bool {
    begin <= at && at <= end
}

/// A player comes onto a highway at `rider`, whose frame lies at `at` on this PC: X4 asks who sees the zone with this `section`,
/// lays the frame beside them, and asks again when it told of a new section. What this PC has then.
fn comes(at: f32, rider: f32, section: [f32; 2]) -> bool {
    let tells = section.iter().any(|&border| tells(at, rider, border));
    sees(if tells { rider } else { at }, section)
}

/// A sector is handed over and flies, and a player comes onto its highway. The frame of the owner's PC lay in the section of a
/// zone, that of another one far ahead: one of them sees the zone, the other does not, and nothing puts it right. With both at
/// the beginning since the hand-over each sees it as it is, before the zone's section, in it and behind it.
#[test]
fn who_comes_onto_one_sees_the_same_everywhere() {
    let (owner, other, section) = (0.4_f32, 0.9_f32, [0.3_f32, 0.5_f32]);
    assert_ne!(comes(owner, 0.35, section), comes(other, 0.35, section));
    let flies = |at: f32| if goes_back(at) { BEGINNING } else { at };
    for rider in [0.1_f32, 0.35, 0.7] {
        assert_eq!(comes(flies(owner), rider, section), sees(rider, section));
        assert_eq!(comes(flies(other), rider, section), sees(rider, section));
    }
}

/// The last player leaves a sector, and on one PC X4 laid the frame beside them once more than on the other: nobody lays it again,
/// so whatever comes off the highway later is rounded by two frames. Laid back when they left, both have one.
#[test]
fn behind_the_last_player_all_lie_at_one_place() {
    let (one, other) = (laid(0.387_1, 0.387_7), 0.387_1_f32);
    assert_ne!(one, other);
    let (sector, elsewhere, tick) = (0x98fcb_u64, 0x9e573_u64, 5_340_u64);
    let left = |at: f32, tick: u64, owner: u32, players: [u64; 2]| {
        if is_left(sector, 5_340, tick, owner, players.into_iter()) && goes_back(at) { BEGINNING } else { at }
    };
    assert_eq!(left(one, tick, 0, [elsewhere; 2]), left(other, tick, 0, [elsewhere; 2]));
    // One that a PC lays a step later goes back in the next one.
    assert_eq!(left(one, tick + 1, 0, [elsewhere, 0]), BEGINNING);
    // Another player is still there or somebody comes back: X4 lays it beside them. An owner's stay as they are.
    assert_eq!(left(one, tick, 0, [elsewhere, sector]), one);
    assert_eq!(left(one, tick, 2, [elsewhere; 2]), one);
    assert_eq!(left(one, tick + 1_000, 0, [elsewhere; 2]), one);
}

/// The frame the test help lays aside lies elsewhere for sure, inside the way, and the rule lays it back.
#[test]
fn the_test_help_lays_a_frame_aside() {
    for at in [BEGINNING, 0.000_1, 0.387_1, 1.0] {
        let next = aside(at);
        assert!((next - at).abs() > 0.000_1 && (0.0..=1.0).contains(&next));
        assert!(goes_back(next));
    }
}
