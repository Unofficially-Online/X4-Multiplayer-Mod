//! Tests of what waits in a sector: the numbers of a kind, and the way through X4's tree.
use x4::Address;

use super::pending::{Kinds, after, each_pair, given};

/// The order does not count, one event more shows whose it is, and another time shows in the last number alone.
#[test]
fn one_event_more_names_its_object() {
    let sum = |all: &[(Option<u64>, f64)]| {
        let mut kinds = Kinds::new();
        all.iter().for_each(|&(key, due)| kinds.add(0x25_0000, key, due));
        *kinds.found().next().expect("a kind")
    };
    let (one, other) = ((Some(0x3f8e4), 910.5), (Some(0x51), 911.0));
    assert_eq!(sum(&[one, other]), sum(&[other, one]));
    let more = sum(&[one, other, (Some(0x77), 950.0)]);
    assert_eq!((more.count, more.who ^ sum(&[one, other]).who), (3, 0x77));
    let later = sum(&[one, (other.0, 912.0)]);
    assert_eq!((later.count, later.who), (2, sum(&[one, other]).who));
    assert_ne!(later.when, sum(&[one, other]).when);
    assert_eq!(sum(&[one, (None, 1.0)]).strangers, 1);
}

/// More kinds than places are one kind without a number.
#[test]
fn the_kinds_have_an_end() {
    let mut kinds = Kinds::new();
    (1..=60).for_each(|table| kinds.add(table, Some(1), 1.0));
    kinds.add(1, Some(1), 1.0);
    assert_eq!(
        (kinds.found().count(), kinds.found().last().map(|kind| (kind.table, kind.count))),
        (49, Some((0, 12)))
    );
    assert_eq!(kinds.found().next().map(|kind| kind.count), Some(2));
}

/// Nodes 0 to 4 in their order: 1 is on top, 0 and 3 below it, 2 and 4 below 3.
#[test]
fn the_tree_is_walked_in_order() {
    let mut nodes = [[0usize; 3]; 5];
    let at: [usize; 5] = core::array::from_fn(|i| &raw const nodes[i] as usize);
    nodes[0] = [at[1], 0, 0];
    nodes[1] = [0, at[0], at[3]];
    nodes[2] = [at[3], 0, 0];
    nodes[3] = [at[1], at[2], at[4]];
    nodes[4] = [at[3], 0, 0];
    let way = core::iter::successors(Some(Address::new(at[0])), |&node| {
        Some(after(node)).filter(|own| !own.is_null())
    });
    assert!(way.map(Address::value).eq(at));
}

/// Object 7 with 9 and 12, whose numbers are in the node, and object 20 with three that are elsewhere. What lies on the
/// tree's right side of the top, X4's own list of free nodes, is not walked.
#[test]
fn every_pair_once() {
    let far = [21u32, 22, 25];
    let mut nodes = [[0usize; 8]; 3];
    let at: [usize; 3] = core::array::from_fn(|i| &raw const nodes[i] as usize);
    nodes[0] = [0, at[1], 0xdead_0000, 0, at[1], 2, 0, 0];
    nodes[1] = [at[0], 0, at[2], 0, 7, 12 << 32 | 9, 2, 2];
    nodes[2] = [at[1], 0, 0, 0, 20, far.as_ptr() as usize, 4, 3];
    let (mut found, mut count) = ([(0, 0); 6], 0);
    each_pair(Address::new(at[0]), |lower, higher| {
        found[count] = (lower, higher);
        count += 1;
    });
    assert_eq!((count, found), (5, [(7, 9), (7, 12), (20, 21), (20, 22), (20, 25), (0, 0)]));
}

/// X4's common queue: of an insert the walk tells whose event it is, and it ends where the list does.
#[test]
fn events_on_their_way_are_found() {
    let mut nodes = [[0usize; 8]; 4];
    let at = |own: &[usize; 8]| core::ptr::from_ref(own) as usize;
    let all: [usize; 4] = core::array::from_fn(|index| at(&nodes[index]));
    // Node 0 is the one that is none; 2 is something else X4 is to do.
    for (index, [does, whose, event]) in
        [[0, 0, 0], [3, 0x52905, 0x1000], [5, 0x77, 0x2000], [3, 0x78, 0x3000]].into_iter().enumerate()
    {
        nodes[index][0] = all[(index + 1) % 4];
        nodes[index][2..5].copy_from_slice(&[does, whose, event]);
    }
    let found = |many: usize| {
        let queue = [all[0], many];
        let (mut count, mut last) = (0, (0, 0));
        given(Address::new(at_of(&queue)), &mut |whose, event| {
            count += 1;
            last = (whose, event.value());
        });
        (count, last)
    };
    assert_eq!(
        [found(3), found(1), found(9)],
        [(2, (0x78, 0x3000)), (1, (0x52905, 0x1000)), (2, (0x78, 0x3000))]
    );
}

/// Where the two words stand.
fn at_of(words: &[usize; 2]) -> usize {
    core::ptr::from_ref(words) as usize
}
