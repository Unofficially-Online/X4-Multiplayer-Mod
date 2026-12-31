//! How long a sector that is handed over goes on.
use super::loose::Passes;

/// The sector goes on until every PC has the first pass, and the second when the first was not small.
#[test]
fn a_sector_goes_on_until_little_is_left_to_tell() {
    for (first, passes) in [(400, 1), (90_000, 2)] {
        let all = Passes::new();
        let mut done = 0;
        while all.are_due() {
            all.begin();
            assert!(all.go_on() && !all.are_due(), "one at a time");
            all.sent(if done == 0 { first } else { 60_000 });
            assert!(all.go_on(), "it is on its way");
            all.end();
            done += 1;
        }
        assert_eq!((done, all.go_on()), (passes, false));
    }
}

/// The next sector begins with none, also when the last one was given up in the middle of a pass.
#[test]
fn another_sector_begins_anew() {
    let all = Passes::new();
    all.begin();
    all.sent(90_000);
    all.clear(false);
    assert!(all.are_due());
    all.begin();
    all.sent(10);
    all.end();
    assert!(!all.go_on());
}

/// A sector a player may come into at any moment stands still at once.
#[test]
fn a_player_next_door_is_not_kept_waiting() {
    let all = Passes::new();
    all.clear(true);
    assert!(!all.go_on() && !all.are_due());
}
