//! Tests of what is told of the wrecks of those that die.
use x4::data::{celestial_body, cluster, highway, region, sector, zone};

use super::Counts;
use super::leave::by_whom;
use super::wrecks::{Words, said};

/// X4 asks in the step behind the record, or in its own: the answer told last of that key counts, and an old one never.
#[test]
fn a_wreck_stays_where_it_was_told_to() {
    let all = Words::<4>::new();
    assert_eq!(all.of(7, 100), None);
    all.note(7, true, 100);
    all.note(8, false, 100);
    assert_eq!([99, 100, 101, 102].map(|tick| all.of(7, tick)), [None, Some(true), Some(true), None]);
    assert_eq!((all.of(8, 101), all.of(9, 101), all.of(0, 0)), (Some(false), None, None));
    all.note(7, false, 101);
    assert_eq!((all.of(7, 101), all.of(7, 102)), (Some(false), Some(false)));
    // The oldest gives its place.
    (0..4).for_each(|key| all.note(20 + key, true, 102));
    assert_eq!((all.of(7, 102), all.of(20, 103), all.of(23, 103)), (None, Some(true), Some(true)));
}

/// The answer stands above X4's reason, which stays as it is, and so does whose the victim was.
#[test]
fn a_reason_says_it_and_stays_as_it_is() {
    let of = |why: u64| [7, 0x2001, why, 0, 1, 0, 0, 0];
    assert_eq!([3, 3 | 1 << 33, 3 | 1 << 34, 0xd | 1 << 32].map(said), [None, Some(true), Some(false), None]);
    assert!([3, 3 | 1 << 33, 3 | 1 << 34].iter().all(|&why| by_whom(&of(why)) == (0x2001, 3, 0)));
    assert_eq!(by_whom(&of(0xd | 1 << 32 | 1 << 34)), (0, 0xd, 0x2001));
}

/// By the rule `near` how a star system is looked at is not compared, and nothing of an owned sector is. A super highway and
/// a ship on it lie in no sector either: theirs is, and the census needs a ship's to read how it flies.
#[test]
fn the_census_leaves_out_what_is_each_pcs_own() {
    let of = |is_out: bool, kind: u32| [true, false].map(|near| Counts::of(is_out, kind, near));
    for system in [cluster::global::VTABLE, region::global::VTABLE, celestial_body::global::VTABLE] {
        assert_eq!(of(false, system.rva), [Counts::ButLevel, Counts::Whole]);
        assert_eq!(of(true, system.rva), [Counts::Not; 2]);
    }
    for other in [highway::global::VTABLE, sector::global::VTABLE, zone::global::VTABLE] {
        assert_eq!(of(false, other.rva), [Counts::Whole; 2]);
    }
}
