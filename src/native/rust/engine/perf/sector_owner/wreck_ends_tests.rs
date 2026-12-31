//! The end of a wreck in a sector with an owner.
use super::Decides;
use super::undone::STEPS;
use super::wreck_ends::{Asked, End, becomes};

/// Who works the sector out.
const WHO: [Decides; 3] = [Decides::Everyone, Decides::Here, Decides::Elsewhere];

/// A wreck's own moment is told by the owner and left out by the others; in everybody's sector X4 goes on as ever.
#[test]
fn the_owner_tells_when_a_wreck_goes() {
    assert_eq!(WHO.map(|who| becomes(false, who)), [End::Comes, End::IsTold, End::IsHeld]);
}

/// What a record had X4 post comes on every PC.
#[test]
fn what_a_record_ends_goes_everywhere() {
    assert_eq!(WHO.map(|who| becomes(true, who)), [End::Comes; 3]);
}

/// A record's end comes in its step or in the next ones; one that comes later is the wreck's own again.
#[test]
fn an_end_is_the_records_for_some_steps() {
    let own = Asked::<2>::new();
    assert!(!own.has(0, 0) && !own.has(7, 100));
    own.add(7, 100);
    assert_eq!(
        [99, 100, 101, 100 + STEPS, 101 + STEPS].map(|at| own.has(7, at)),
        [false, true, true, true, false]
    );
    assert!(!own.has(8, 100));
    own.add(8, 102);
    own.add(9, 102);
    assert_eq!([7, 8, 9].map(|whose| own.has(whose, 102)), [false, true, true]);
}
