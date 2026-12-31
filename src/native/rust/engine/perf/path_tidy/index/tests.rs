//! Finding and taking out, against a tree built by X4's own rule: an equal key goes to the right.
use x4::Global;

use super::*;

/// Six words an entry.
const WORDS: usize = 6;
/// Entries of the first tree, of the second one.
const ENTRIES: [usize; 2] = [400, 120];

/// A head and its entries.
static TREE: Global<[usize; (ENTRIES[0] + 1) * WORDS]> = Global::new([0; (ENTRIES[0] + 1) * WORDS]);
/// The same for the second test.
static OTHER: Global<[usize; (ENTRIES[1] + 1) * WORDS]> = Global::new([0; (ENTRIES[1] + 1) * WORDS]);

/// Where entry `i` stands, 0 the head.
fn entry(head: usize, i: usize) -> usize {
    head + i * WORDS * size_of::<usize>()
}

/// Under what entry `i` stands: many share a key.
fn key(i: usize) -> usize {
    (i * 7919 % 61) * 10 + 5
}

/// `entries` entries put into the empty tree at `head`, in the order of their numbers.
fn grown(head: usize, entries: usize) -> Tree {
    put(head, PARENT, head);
    put(head, KEY, head);
    for i in 1..=entries {
        put_in(head, entry(head, i), key(i), i);
    }
    Tree(head)
}

/// `new` into the tree at `head`, under `key`, behind its equals.
fn put_in(head: usize, new: usize, key: usize, number: usize) {
    put(new, KEY, key);
    put(new, NUMBER, number);
    let (mut above, mut side) = (head, LEFT);
    while word(above, side) != 0 {
        above = word(above, side);
        side = if word(above, KEY) <= key { RIGHT } else { LEFT };
    }
    put(above, side, new);
    put(new, PARENT, above);
    let first = word(head, KEY);
    if first == head || key < word(first, KEY) {
        put(head, KEY, new);
    }
    put(head, NUMBER, word(head, NUMBER) + 1);
}

/// Every entry is found under its key and number; none that is not there.
#[test]
fn each_entry_is_found_and_no_other() {
    let head = TREE.as_ptr() as usize;
    let tree = grown(head, ENTRIES[0]);
    assert_eq!(tree.len(), ENTRIES[0]);
    for i in 1..=ENTRIES[0] {
        assert_eq!(tree.find(key(i) as u64, i), Some(entry(head, i)), "{i}");
        assert!(!is_out(entry(head, i)));
        assert_eq!(tree.find(key(i) as u64, i + ENTRIES[0]), None);
        assert_eq!(tree.find(key(i) as u64 + 1, i), None);
        let first = (1..=ENTRIES[0]).find(|&other| key(other) == key(i)).map(|other| entry(head, other));
        assert_eq!(tree.under(key(i) as u64), first);
    }
    assert_eq!([tree.find(0, 1), tree.find(u64::MAX, 1), tree.under(0), tree.under(u64::MAX)], [None; 4]);
}

/// An entry out of its tree without balancing: enough for these trees.
pub(in super::super) extern "C" fn unlink(gone: usize) {
    let [above, left, right] = [PARENT, LEFT, RIGHT].map(|at| word(gone, at));
    let mut heir = if left == 0 { right } else { left };
    if left != 0 && right != 0 {
        let mut last = left;
        while word(last, RIGHT) != 0 {
            last = word(last, RIGHT);
        }
        put(last, RIGHT, right);
        put(right, PARENT, last);
        heir = left;
    }
    if heir != 0 {
        put(heir, PARENT, above);
    }
    put(above, if word(above, LEFT) == gone { LEFT } else { RIGHT }, heir);
}

/// What is taken out is gone and free, the last one first; the others stay in order, and the head knows the first.
#[test]
fn what_is_taken_out_is_free() {
    let head = OTHER.as_ptr() as usize;
    let tree = grown(head, ENTRIES[1]);
    let mut order: [usize; ENTRIES[1]] = core::array::from_fn(|i| i + 1);
    order.sort_unstable_by_key(|&i| (key(i), i));
    for i in (1..=ENTRIES[1]).rev() {
        tree.take_out(entry(head, i), unlink);
        assert!(is_out(entry(head, i)) && tree.find(key(i) as u64, i).is_none());
        assert_eq!(tree.len(), i - 1);
        assert!(tree.free().eq((i..=ENTRIES[1]).map(|out| entry(head, out))));
        let mut at = word(head, KEY);
        for &left in order.iter().filter(|&&left| left < i) {
            assert_eq!(at, entry(head, left));
            at = tree.next(at);
        }
        assert_eq!(at, head);
    }
}

/// Words of a map up to its end.
pub(in super::super) const MAP_WORDS: usize = (INDEX + NUMBER) / size_of::<usize>() + 1;

/// An empty map at `map` in zeroed memory, with room for exactly `places` places and `connections` connections behind
/// it (`MAP_WORDS`, then six words for each place and twelve for each connection).
pub(in super::super) fn empty(map: usize, places: usize, connections: usize) {
    put(map, ROOM, INSIDE);
    let mut at = map + MAP_WORDS * size_of::<usize>();
    for (head, entries) in [(map, places), (map + INDEX, 2 * connections)] {
        put(head, PARENT, head);
        put(head, KEY, head);
        for _ in 0..entries {
            put(at, RIGHT, word(head, RIGHT));
            put(head, RIGHT, at);
            at = entry(at, 1);
        }
    }
}

/// The first free entry of the tree at `head`, no longer free.
fn fresh(head: usize) -> usize {
    let new = word(head, RIGHT);
    assert_ne!(new, 0);
    put(head, RIGHT, word(new, RIGHT));
    put(new, RIGHT, 0);
    new
}

/// A place into `map`.
pub(in super::super) fn add_place(map: usize, place: usize) {
    put_in(map, fresh(map), place, 7);
}

/// A connection into `map`, as X4 does it: at the end of the row, then under both ends.
pub(in super::super) fn connect(map: usize, ends: [usize; 2], length: usize) {
    let (head, number) = (map + INDEX, links(map));
    for (i, value) in [ends[0], ends[1], length].into_iter().enumerate() {
        put(row(map) + number * LINK, i * size_of::<usize>(), value);
    }
    put(map, COUNT, number + 1);
    ends.into_iter().for_each(|end| put_in(head, fresh(head), end, number));
}

/// X4's row closing up: the connections with the place at one end go, the others keep their order.
pub(in super::super) extern "C" fn close_up(row: usize, place: usize) -> usize {
    let (map, place) = (row - LINKS, word(place, 0));
    let count = links(map);
    let mut kept = 0;
    for i in 0..count {
        let link = [0, 1, 2].map(|at| word(row + i * LINK, at * size_of::<usize>()));
        if link[0] != place && link[1] != place {
            link.into_iter()
                .enumerate()
                .for_each(|(at, value)| put(row + kept * LINK, at * size_of::<usize>(), value));
            kept += 1;
        }
    }
    put(map, COUNT, kept);
    count - kept
}

/// X4's whole way: the place's entry, the row, then every entry of a number the row no longer has.
pub(in super::super) extern "C" fn whole(map: usize, place: u64) {
    if let Some(entry) = places(map).under(place) {
        places(map).take_out(entry, unlink);
    }
    close_up(row(map), core::ptr::from_ref(&place) as usize);
    let tree = of(map);
    let mut at = word(tree.0, KEY);
    while at != tree.0 {
        let next = tree.next(at);
        if number_of(at) >= links(map) {
            tree.take_out(at, unlink);
        }
        at = next;
    }
}
