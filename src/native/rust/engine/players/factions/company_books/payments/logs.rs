//! A company's log among X4's economy logs: made like that of a station that is gone, and found by our name in it.
//!
//! X4 keeps such a log as long as it has a row, saves it, and hangs its rows on it again behind a load, but only when it
//! lies at a real place: a cluster, not the galaxy itself. X4 throws it away with its last row, so its address is never
//! kept here.
use x4::{Address, image};

use super::stand_in::{StandIn, company};

/// X4's allocator: (size, -, -, -, alignment).
type Allocate = extern "C" fn(usize, usize, usize, usize, u32) -> usize;
/// (room, whose) -> an empty log.
type Construct = extern "C" fn(usize, usize) -> usize;
/// (log, place, 1): the log lies there.
type Put = extern "C" fn(usize, usize, u8);
/// (log, whose, kind of payment, 1): they are gone, the log stays; it gets a number and their name.
type Part = extern "C" fn(usize, usize, u32, u8);

/// Where X4's allocator is.
const ALLOCATE: u32 = 0x14b_7140;
/// Where a log is made.
const CONSTRUCT: u32 = 0x6a_ae50;
/// Where a log gets its place.
const PUT: u32 = 0x6a_a5b0;
/// Where a log loses its owner.
const PART: u32 = 0x6a_bd00;
/// A log's bytes and how they lie.
const SIZE: usize = 0xd8;
/// It begins at a multiple of this.
const ALIGNED: u32 = 16;

/// The economy log's field: the galaxy's place, in which the clusters' places lie.
const GALAXY: usize = 0x1d0;
/// A log's field: what is kept of its gone owner.
const GONE: usize = 0x18;
/// The texts of that: a name and a code.
const TEXTS: [usize; 2] = [0x18, 0x38];
/// A text's length and room.
const TEXT_SIZE: usize = 0x10;
/// A text's room.
const TEXT_ROOM: usize = 0x18;
/// The room a text has in itself.
const SHORT: u64 = 15;

/// A place's fields: the ID of what it is, and the sorted map of what lies in it: its head, the first, how many.
const ID: usize = 0x08;
/// The map's head.
const HEAD: usize = 0x20;
/// Its first node.
const FIRST: usize = 0x40;
/// How many it has.
const COUNT: usize = 0x48;
/// A map's node: the one above, the ones before and behind, what it holds.
const ABOVE: usize = 0x00;
/// The node before.
const BEFORE: usize = 0x08;
/// The node behind.
const BEHIND: usize = 0x10;
/// What it holds.
const HOLDS: usize = 0x20;

/// The address at `at` of something of X4's.
fn word(of: Address, at: usize) -> Address {
    of.offset(at).load_plain::<Address>()
}

/// The node behind `node`, the map's head behind the last.
fn behind(mut node: Address) -> Address {
    let mut next = word(node, BEHIND);
    if !next.is_null() {
        while !word(next, BEFORE).is_null() {
            next = word(next, BEFORE);
        }
        return next;
    }
    next = word(node, ABOVE);
    while word(next, BEFORE) != node {
        (node, next) = (next, word(next, ABOVE));
    }
    next
}

/// What lies in `place`: other places and logs, in the order of their addresses.
fn within(place: Address) -> impl Iterator<Item = Address> {
    let count = place.offset(COUNT).load_plain::<usize>();
    let first = (count != 0).then(|| word(place, FIRST));
    core::iter::successors(first, |&node| Some(behind(node)))
        .take(count)
        .take_while(move |&node| node != place.offset(HEAD))
        .map(|node| word(node, HOLDS))
}

/// The clusters' places: of the same make as the galaxy's.
fn clusters(economy: Address) -> impl Iterator<Item = Address> {
    let galaxy = word(economy, GALAXY);
    let galaxy = (!galaxy.is_null()).then_some(galaxy);
    galaxy
        .into_iter()
        .flat_map(|galaxy| within(galaxy).filter(move |&place| word(place, 0) == word(galaxy, 0)))
}

/// The cluster a company's log is put into: the one with the lowest ID, on every PC the same.
fn home(economy: Address) -> Option<Address> {
    clusters(economy).min_by_key(|place| place.offset(ID).load_plain::<u64>())
}

/// Whether `log` is that of company `number`.
fn is_of(log: Address, number: u8) -> bool {
    let gone = word(log, GONE);
    !gone.is_null()
        && TEXTS.into_iter().any(|at| {
            let text = gone.offset(at);
            let name = company(number);
            text.offset(TEXT_ROOM).load_plain::<u64>() == SHORT
                && text.offset(TEXT_SIZE).load_plain::<u64>() == name.len() as u64
                && text.load_plain::<[u8; 16]>().starts_with(&name)
        })
}

/// Company `number`'s log in `place`.
fn in_place(place: Address, number: u8) -> Option<Address> {
    let make = word(place, 0);
    within(place).find(|&log| word(log, 0) != make && is_of(log, number))
}

/// Company `number`'s log, None while it has none.
pub(super) fn find(economy: Address, number: u8) -> Option<Address> {
    let at_home = home(economy).and_then(|place| in_place(place, number));
    at_home.or_else(|| clusters(economy).find_map(|place| in_place(place, number)))
}

/// A new log for company `number`; `who` stands for it meanwhile.
pub(super) fn make(economy: Address, number: u8, who: &StandIn) -> Option<Address> {
    let place = home(economy)?;
    let allocate = image::address(ALLOCATE).as_c_fn::<Allocate>()?;
    let construct = image::address(CONSTRUCT).as_c_fn::<Construct>()?;
    let put = image::address(PUT).as_c_fn::<Put>()?;
    let part = image::address(PART).as_c_fn::<Part>()?;
    let room = allocate(SIZE, 0, 0, 0, ALIGNED);
    if room == 0 {
        return None;
    }
    let log = construct(room, who.with(number, Address::NULL));
    put(log, place.value(), 1);
    part(log, who.with(number, Address::new(log)), 0, 1);
    let log = Address::new(log);
    is_of(log, number).then_some(log)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::boxed::Box;

    use super::*;

    /// A place or a log with its node, words of X4's layout.
    #[repr(C)]
    struct Thing {
        words: [usize; 12],
        node: [usize; 5],
        gone: [usize; 11],
    }

    impl Thing {
        /// Of the make `make`, with the ID `id`.
        fn new(make: usize, id: usize) -> Box<Self> {
            let mut thing = Box::new(Self { words: [0; 12], node: [0; 5], gone: [0; 11] });
            thing.words[0] = make;
            thing.words[ID / 8] = id;
            thing.node[HOLDS / 8] = thing.at();
            thing
        }

        fn at(&self) -> usize {
            self.words.as_ptr() as usize
        }

        fn head(&self) -> usize {
            self.at() + HEAD
        }

        fn node(&self) -> usize {
            self.node.as_ptr() as usize
        }

        /// A log whose owner is gone, by its name.
        fn named(name: &[u8]) -> Box<Self> {
            let mut log = Self::new(LOG, 0);
            let mut text = [0; 16];
            text[..name.len()].copy_from_slice(name);
            let at = TEXTS[0] / 8;
            log.gone[at] = usize::from_le_bytes(text[..8].try_into().expect("eight"));
            log.gone[at + 1] = usize::from_le_bytes(text[8..].try_into().expect("eight"));
            (log.gone[at + 2], log.gone[at + 3]) = (name.len(), SHORT as usize);
            log.words[GONE / 8] = log.gone.as_ptr() as usize;
            log
        }

        /// It holds `things`, the middle one on top.
        fn hold(&mut self, mut things: [&mut Thing; 3]) {
            let (head, [a, b, c]) = (self.head(), [0, 1, 2].map(|i| things[i].node()));
            things[1].node[..3].copy_from_slice(&[head, a, c]);
            things[0].node[0] = b;
            things[2].node[0] = b;
            (self.words[HEAD / 8], self.words[HEAD / 8 + 1]) = (head, b);
            (self.words[FIRST / 8], self.words[COUNT / 8]) = (a, 3);
        }
    }

    const PLACE: usize = 1;
    const LOG: usize = 2;

    /// A company's log is found by its name, wherever it lies; the home is the cluster with the lowest ID.
    #[test]
    fn a_companys_log_is_found_by_its_name() {
        let (mut galaxy, mut x, mut y) = (Thing::new(PLACE, 1), Thing::new(PLACE, 9), Thing::new(PLACE, 5));
        let mut station = Thing::new(LOG, 77);
        let [mut two, mut three, mut other] =
            [&b"x4lan_player2"[..], b"x4lan_player3", b"ABC-123"].map(Thing::named);
        let (mut sector, mut plain) = (Thing::new(PLACE, 6), Thing::new(LOG, 78));
        let mut last = Thing::named(b"x4lan_player22");
        x.hold([&mut other, &mut two, &mut plain]);
        y.hold([&mut sector, &mut last, &mut three]);
        galaxy.hold([&mut x, &mut station, &mut y]);
        let mut words = [0_usize; GALAXY / 8 + 1];
        let economy = Address::new(words.as_ptr() as usize);
        assert!(find(economy, 2).is_none());
        words[GALAXY / 8] = galaxy.at();
        let economy = Address::new(words.as_ptr() as usize);
        assert_eq!(clusters(economy).map(Address::value).collect::<std::vec::Vec<_>>(), [x.at(), y.at()]);
        assert_eq!(home(economy).map(Address::value), Some(y.at()));
        assert_eq!(find(economy, 2).map(Address::value), Some(two.at()));
        assert_eq!(find(economy, 3).map(Address::value), Some(three.at()));
        assert!(find(economy, 4).is_none());
    }
}
