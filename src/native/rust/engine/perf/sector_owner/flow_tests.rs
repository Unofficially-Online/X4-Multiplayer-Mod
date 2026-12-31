//! When a sector goes on for its turn, and what a script may ask of it meanwhile.
use super::flow::{Flows, covers, goes_beside};

/// One turn in `round` needs a stop; without the switch every one does.
#[test]
fn one_turn_in_a_round_stands_still() {
    for (round, on) in [(0, 0), (1, 0), (2, 1), (8, 7)] {
        let all = Flows::<2>::new();
        let mut turns = 0;
        while all.go_on(1, round) {
            all.call(1);
            assert!(all.is_due(1) && !all.is_due(0));
            all.begin(1);
            assert!(all.is_under_way(1), "it does not stand still before every PC has that");
            all.end(1);
            turns += 1;
        }
        assert_eq!(turns, on, "in {round}");
        all.leave(1);
        assert_eq!(all.go_on(1, round), on > 0, "it stood still, and the round begins anew");
    }
}

/// The turn comes round again before every PC has the last one: that one is not lost, and none is begun beside it.
#[test]
fn one_turn_at_a_time() {
    let all = Flows::<1>::new();
    all.call(0);
    all.begin(0);
    all.call(0);
    assert!(all.is_under_way(0) && !all.is_due(0));
    all.end(0);
    assert!(!all.is_under_way(0));
}

/// Who was called first has waited longest, wherever it stands in the plan; a call while it waits changes nothing.
#[test]
fn who_waits_longest_is_known() {
    let all = Flows::<3>::new();
    [2, 0, 2, 1].into_iter().for_each(|place| all.call(place));
    let mut waiting = [0, 1, 2];
    waiting.sort_by_key(|&place| all.called(place));
    assert_eq!(waiting, [2, 0, 1]);
    all.begin(2);
    all.end(2);
    all.call(2);
    assert!(all.called(2) > all.called(1));
}

/// Where a ship is and how it flies was told; its hull, its threat and whether it is there still were not.
#[test]
fn only_what_is_told_is_answered_at_once() {
    let [distance, sector, speed] = [0x131, 0x48d, 0x4c4];
    assert!([distance, sector, speed].into_iter().all(covers));
    let [exists, hull, shield, threat, contested] = [0x160, 0x1f4, 0x49c, 0x4fe, 0x23d];
    assert!(![exists, hull, shield, threat, contested].into_iter().any(covers));
    let [core_position, destination] = [0xf0, 0x123];
    assert!(
        ![core_position, destination].into_iter().any(covers),
        "X4 takes the place it keeps for the picture"
    );
}

/// Beside a player a turn goes on, but for a script that waits; nobody asks for one elsewhere.
#[test]
fn a_turn_beside_a_player_goes_on() {
    assert!(goes_beside(true, || false));
    assert!(!goes_beside(true, || true));
    assert!(!goes_beside(false, || unreachable!()));
}
