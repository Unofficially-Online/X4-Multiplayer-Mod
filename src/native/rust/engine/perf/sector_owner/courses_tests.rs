//! Tests of the row that says where a player's autopilot goes.
use super::courses::{ASKS, BEGUN, BORDER, Course, GOAL, Goal, OVER, WAY, why, without};

/// On its way.
const FLIES: Course = Course {
    goal: Goal { what: 7, at: [1, 2, 3] },
    next: 0,
    asks: Goal { what: 7, at: [1, 2, 3] },
    ways: 1,
    sector: 11,
    points: 5,
};

/// An autopilot that goes on as it did has no row, nor has none. One that begins and one that ends have theirs.
#[test]
fn only_news_has_a_row() {
    assert_eq!(why(None, None), 0);
    assert_eq!(why(Some(FLIES), Some(FLIES)), 0);
    assert_eq!(why(None, Some(FLIES)), BEGUN);
    assert_eq!(why(Some(FLIES), None), OVER);
    // A way point passed is no news.
    assert_eq!(why(Some(FLIES), Some(Course { points: 4, ..FLIES })), 0);
}

/// Each kind of news has its own bit, and two at once have both.
#[test]
fn each_kind_of_news_is_named() {
    let goal = Goal { what: 8, ..FLIES.goal };
    let place = Goal { at: [1, 2, 4], ..FLIES.goal };
    let all = [
        (Course { goal, ..FLIES }, GOAL),
        (Course { goal: place, ..FLIES }, GOAL),
        (Course { next: 9, ..FLIES }, GOAL),
        (Course { ways: 5, ..FLIES }, GOAL),
        (Course { sector: 12, ..FLIES }, BORDER),
        (Course { asks: goal, ..FLIES }, ASKS),
        (Course { points: 0, ..FLIES }, WAY),
        (Course { sector: 12, points: 0, ..FLIES }, BORDER | WAY),
    ];
    for (now, news) in all {
        assert_eq!(why(Some(FLIES), Some(now)), news, "{now:?}");
        assert_eq!(why(Some(now), Some(FLIES)), news, "{now:?}");
    }
}

/// Looks without a way point count until one is there again.
#[test]
fn looks_without_a_way_are_counted_in_a_row() {
    let many = [0, 0, 3, 0, 0, 0, 0].into_iter().scan(0, |own, points| {
        *own = without(*own, points);
        Some(*own)
    });
    assert!(many.eq([1, 2, 0, 1, 2, 3, 4]));
}
