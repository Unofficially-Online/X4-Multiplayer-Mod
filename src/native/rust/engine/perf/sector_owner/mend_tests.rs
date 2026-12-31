//! Tests of the look at a sector that goes on.
extern crate std;
use std::{vec, vec::Vec};

use super::mend::{Heard, Look, Pass, Read, mark, names_none, part_of};
use super::{pieces, records};

/// All that is read until nobody has anything to read, as every PC does it.
fn reads(pass: &mut Pass) -> Vec<Read> {
    core::iter::from_fn(|| {
        let next = pass.next()?;
        pass.did(next);
        Some(next)
    })
    .collect()
}

/// A pass reads each group once, waits for what the others told, and is clean when all of them were the same.
#[test]
fn a_clean_pass_ends_by_itself() {
    let mut pass = Pass::new(3);
    assert_eq!(reads(&mut pass), [Read::Group(0), Read::Group(1), Read::Group(2)]);
    pass.hears(0, true);
    pass.hears(2, true);
    assert_eq!(pass.end(), None, "nobody knows yet of the second group");
    pass.hears(1, true);
    assert_eq!(pass.end(), Some(true));
}

/// The ships of a group that is otherwise are read before the next group is, all in the same steps, and the pass is not over
/// before the judge has said his last word of it. Then it was not clean: another one follows.
#[test]
fn what_is_otherwise_goes_first() {
    let mut pass = Pass::new(3);
    pass.did(Read::Group(0));
    pass.did(Read::Group(1));
    pass.hears(1, false);
    pass.hears(1, true); // told and weighed once
    assert_eq!(
        reads(&mut pass),
        [Read::Ships(1, 0), Read::Ships(1, 1), Read::Ships(1, 2), Read::Ships(1, 3), Read::Group(2)]
    );
    pass.hears(0, true);
    pass.hears(2, true);
    assert!(pass.waits_for(1) && !pass.waits_for(0));
    assert_eq!(pass.end(), None);
    pass.ends(1);
    assert_eq!(pass.end(), Some(false));
}

/// While the ships of one group are read another one may turn out to be otherwise: it comes behind that, whole.
#[test]
fn two_groups_do_not_mix() {
    let mut pass = Pass::new(64);
    (0..64).for_each(|group| pass.did(Read::Group(group)));
    pass.hears(63, false);
    pass.did(pass.next().expect("its ships"));
    pass.hears(5, false);
    let all = reads(&mut pass);
    assert_eq!(all[..4], [Read::Ships(63, 1), Read::Ships(63, 2), Read::Ships(63, 3), Read::Ships(5, 0)]);
    assert_eq!(all.len(), 7);
}

/// A group is weighed when everybody who plays has told; who has left is not waited for.
#[test]
fn everybody_is_heard_first() {
    let mut heard = Heard::default();
    assert_eq!(heard.verdict(0b11), None);
    heard.hears(2, 7);
    assert_eq!(heard.verdict(0b11), None);
    assert_eq!(heard.verdict(0b10), Some(true), "the first has left");
    heard.hears(1, 7);
    assert_eq!(heard.verdict(0b11), Some(true));
    heard.hears(3, 8);
    assert_eq!(heard.verdict(0b111), Some(false));
}

/// A record says of which group of which pass over which sector it is.
#[test]
fn a_look_is_one_number() {
    for look in [
        Look { place: 0, since: 0, pass: 1, group: 0 },
        Look { place: 319, since: 1_023, pass: 40, group: 63 },
    ] {
        assert_eq!(Look::of(look.code()), look);
    }
}

/// Only what a PC has of single ships, and a ship as it is to be, come as a piece; a ship that could not be written has none.
#[test]
fn some_records_name_a_piece() {
    let with = |more: u64, bytes: u64| {
        let mut numbers = [0; records::NUMBERS];
        (numbers[pieces::MORE], numbers[pieces::BYTES_AT]) = (more, bytes);
        names_none(&numbers)
    };
    assert!(with(1, 0) && with(4, 0), "a number, and a last word");
    assert!(!with(2, 0), "a list may be empty, and is a piece all the same");
    assert!(!with(3 | 5 << 4, 900) && with(3 | 5 << 4, 0));
}

/// A number is never nothing, and says how many ships it is of; the ships of a group are spread over the steps they are read in.
#[test]
fn numbers_and_parts() {
    assert_ne!(mark(1, 0), 0);
    assert_ne!(mark(9, 3), mark(9, 4));
    let mut of_part = vec![0; 4];
    (0..400).for_each(|key| of_part[part_of(0x8000_0000_0000 + key) as usize] += 1);
    assert!(of_part.iter().all(|&ships| (60..140).contains(&ships)), "{of_part:?}");
}
