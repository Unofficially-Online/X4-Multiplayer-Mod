//! X4's map of gates as its path search keeps it: the places in a sorted tree, the connections in a row, and an index
//! of the connections, a sorted tree with two entries for each, one under each end. Entries of the same end stand in the
//! order of their numbers: X4 puts a new one behind them, and a new connection has the highest number.
use x4::Address;

/// The connections: a row of `Link`s in the map itself, or its address when there are more than fit.
const LINKS: usize = 0x24050;
/// For how many there is room.
const ROOM: usize = 0x30050;
/// So many lie in the map itself.
const INSIDE: usize = 0x800;
/// How many connections there are.
const COUNT: usize = 0x30058;
/// The index's head; the head of the places is the map's beginning.
const INDEX: usize = 0x30060;
/// Bytes of a connection: its two ends, its length.
const LINK: usize = 24;

/// An entry's parent; none in the head.
const PARENT: usize = 0;
/// An entry's left child; the head's: the root.
const LEFT: usize = 0x8;
/// An entry's right child, a free one's next; the head's: the first free one.
const RIGHT: usize = 0x10;
/// What an entry stands under; the head's: the first entry.
const KEY: usize = 0x20;
/// The number of its connection; the head's: how many entries.
const NUMBER: usize = 0x28;

/// A word at `at` behind `base`.
fn word(base: usize, at: usize) -> usize {
    Address::new(base).offset(at).load_plain()
}

/// `value` there.
fn put(base: usize, at: usize, value: usize) {
    Address::new(base).offset(at).store_plain(value);
}

/// How many connections `map` has.
pub(super) fn links(map: usize) -> usize {
    word(map, COUNT)
}

/// The two ends of connection `i`.
pub(super) fn ends(map: usize, i: usize) -> [u64; 2] {
    let row = if word(map, ROOM) == INSIDE { map + LINKS } else { word(map, LINKS) };
    Address::new(row).offset(i * LINK).load_plain()
}

/// The row of connections as X4's own function takes it.
pub(super) fn row(map: usize) -> usize {
    map + LINKS
}

/// The index of `map`.
pub(super) fn of(map: usize) -> Tree {
    Tree(map + INDEX)
}

/// The places of `map`, each under its number.
pub(super) fn places(map: usize) -> Tree {
    Tree(map)
}

/// X4's own: an entry out of its tree, which is balanced again; the entry itself and the head's numbers stay.
pub(super) type Unlink = extern "C" fn(usize);

/// A sorted tree of X4's, by its head.
#[derive(Clone, Copy)]
pub(super) struct Tree(usize);

impl Tree {
    /// How many entries.
    pub(super) fn len(self) -> usize {
        word(self.0, NUMBER)
    }

    /// The entry behind `entry` in the tree's order; the head behind the last one.
    fn next(self, entry: usize) -> usize {
        let mut at = word(entry, RIGHT);
        if at != 0 {
            loop {
                match word(at, LEFT) {
                    0 => return at,
                    left => at = left,
                }
            }
        }
        let mut below = entry;
        at = word(entry, PARENT);
        while word(at, LEFT) != below {
            below = at;
            at = word(at, PARENT);
        }
        at
    }

    /// The first entry that does not stand before `key` and `number`; the head: none.
    fn first_from(self, key: u64, number: usize) -> usize {
        let (mut at, mut first) = (word(self.0, LEFT), self.0);
        while at != 0 {
            if (word(at, KEY) as u64, number_of(at)) < (key, number) {
                at = word(at, RIGHT);
            } else {
                first = at;
                at = word(at, LEFT);
            }
        }
        first
    }

    /// The entry under `key` for connection `number`.
    pub(super) fn find(self, key: u64, number: usize) -> Option<usize> {
        let entry = self.first_from(key, number);
        (entry != self.0 && word(entry, KEY) as u64 == key && number_of(entry) == number).then_some(entry)
    }

    /// The first entry under `key`.
    pub(super) fn under(self, key: u64) -> Option<usize> {
        let entry = self.first_from(key, 0);
        (entry != self.0 && word(entry, KEY) as u64 == key).then_some(entry)
    }

    /// `entry` out of the tree and in front of the free ones, as X4 does it.
    pub(super) fn take_out(self, entry: usize, unlink: Unlink) {
        if word(self.0, KEY) == entry {
            put(self.0, KEY, self.next(entry));
        }
        unlink(entry);
        put(entry, PARENT, 0);
        put(entry, LEFT, 0);
        put(entry, RIGHT, word(self.0, RIGHT));
        put(self.0, NUMBER, self.len() - 1);
        put(self.0, RIGHT, entry);
    }

    /// The free entries, the last one taken out first.
    pub(super) fn free(self) -> impl Iterator<Item = usize> {
        // the successor is asked for before the entry is handed out: nothing may be read behind the last one
        let entry_at = |at: usize| Some(word(at, RIGHT)).filter(|&entry| entry != 0);
        core::iter::successors(entry_at(self.0), move |&entry| entry_at(entry))
    }
}

/// The number of an entry's connection.
fn number_of(entry: usize) -> usize {
    Address::new(entry).offset(NUMBER).load_plain::<u32>() as usize
}

/// Whether X4 has taken `entry` out: it then has no parent and no left child.
pub(super) fn is_out(entry: usize) -> bool {
    word(entry, PARENT) == 0 && word(entry, LEFT) == 0
}

#[cfg(test)]
pub(super) mod tests;
