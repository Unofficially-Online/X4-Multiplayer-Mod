//! What a search wants of an offer, read from X4's own offer filter, and whether a container's lists hold such an
//! offer.
//!
//! X4 asks each offer a tree of filters that all have to say yes. Three kinds are read here: "sold", "bought" and "of
//! these wares". Every offer X4 would take meets what was read, whatever the other filters say, so a container
//! without such an offer adds nothing to the answer.
use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::Address;
use x4::data::trade;

/// Wares of one search that are read: a search for more is read without them.
const WARES: usize = 64;
/// Filters in filters.
const DEEPEST: u32 = 6;
/// Filters of one list that are looked at.
const PARTS: usize = 32;

/// A filter's place in its virtual table that answers for one offer.
const ANSWERS: usize = 3 * size_of::<usize>();
/// The filters that all have to say yes: a list.
const ALL_LIST: usize = 0x8;
/// The wares: a list.
const WARE_LIST: usize = 0x40;
/// Behind a list's start: how many it has room for (the first few stand in the list itself), how many it holds.
const LIST_ROOM: usize = 0x20;
/// The room a list has in itself.
const ROOM_INSIDE: usize = 4;

/// The two lists of offers of a container: those X4 keeps, those a script or a player made.
const OFFER_LISTS: [usize; 2] = [0x8f8, 0x910];

/// The offer is one to sell: a seller and no buyer yet.
const SOLD: u32 = 1;
/// The offer is one to buy: a buyer and no seller yet.
const BOUGHT: u32 = 2;

/// Where X4's filters answer, by what they ask.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Kinds {
    /// All filters of a list.
    pub(super) all: usize,
    /// One of the wares of a list.
    pub(super) ware: usize,
    /// Sold.
    pub(super) sold: usize,
    /// Bought.
    pub(super) bought: usize,
}

/// What every offer of a search's answer meets.
pub(super) struct Wanted {
    /// `SOLD`, `BOUGHT`.
    side: AtomicU32,
    /// How many wares are named; 0: any.
    count: AtomicUsize,
    /// A bit for each ware named (`mark`).
    marks: AtomicU64,
    /// The wares.
    wares: [AtomicU64; WARES],
}

/// A ware's bit: most wares not named are told by it alone.
const fn mark(ware: u64) -> u64 {
    1 << ((ware >> 4).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 58)
}

/// The entries of the list at `list`, first and count.
fn entries(list: Address) -> (Address, usize) {
    let [room, count] = list.offset(LIST_ROOM).load_plain::<[usize; 2]>();
    (if room == ROOM_INSIDE { list } else { list.load_plain::<Address>() }, count)
}

impl Wanted {
    /// Nothing read yet.
    pub(super) const fn new() -> Self {
        Self {
            side: AtomicU32::new(0),
            count: AtomicUsize::new(0),
            marks: AtomicU64::new(0),
            wares: [const { AtomicU64::new(0) }; WARES],
        }
    }

    /// What the offer filter `filter` wants; false when none of it can be read.
    pub(super) fn read(&self, filter: Address, kinds: &Kinds) -> bool {
        self.side.store(0, Relaxed);
        self.count.store(0, Relaxed);
        self.marks.store(0, Relaxed);
        if !filter.is_null() {
            self.part(filter, kinds, DEEPEST);
        }
        self.side.load(Relaxed) != 0 || self.count.load(Relaxed) != 0
    }

    /// One filter, and those in it down to `deep` lists.
    fn part(&self, filter: Address, kinds: &Kinds, deep: u32) {
        let answers = filter.load_plain::<Address>().offset(ANSWERS).load_plain::<usize>();
        if answers == kinds.sold {
            self.side.fetch_or(SOLD, Relaxed);
        } else if answers == kinds.bought {
            self.side.fetch_or(BOUGHT, Relaxed);
        } else if answers == kinds.ware {
            self.wares_of(filter.offset(WARE_LIST));
        } else if answers == kinds.all && deep != 0 {
            let (first, count) = entries(filter.offset(ALL_LIST));
            for i in 0..count.min(PARTS) {
                let inner = first.offset(i * size_of::<usize>()).load_plain::<Address>();
                if !inner.is_null() {
                    self.part(inner, kinds, deep - 1);
                }
            }
        }
    }

    /// The wares of the list at `list`; a second list of a search, an empty one and a long one say nothing here.
    fn wares_of(&self, list: Address) {
        let (first, count) = entries(list);
        if count == 0 || count > WARES || self.count.load(Relaxed) != 0 {
            return;
        }
        let mut marks = 0;
        for (i, place) in self.wares.iter().enumerate().take(count) {
            let ware = first.offset(i * size_of::<u64>()).load_plain::<u64>();
            marks |= mark(ware);
            place.store(ware, Relaxed);
        }
        self.marks.store(marks, Relaxed);
        self.count.store(count, Relaxed);
    }

    /// Whether the offer at `offer` is on the side and of a ware that was read.
    fn meets(&self, offer: Address) -> bool {
        let side = self.side.load(Relaxed);
        let [seller, buyer] = offer.offset(trade::PARTIES).load_plain::<[u64; 2]>();
        if side & SOLD != 0 && (seller == 0 || buyer != 0)
            || side & BOUGHT != 0 && (seller != 0 || buyer == 0)
        {
            return false;
        }
        let count = self.count.load(Relaxed);
        if count == 0 {
            return true;
        }
        let ware = offer.value() as u64 ^ offer.offset(trade::proposed::WARE).load_plain::<u64>();
        self.marks.load(Relaxed) & mark(ware) != 0
            && self.wares.iter().take(count).any(|named| named.load(Relaxed) == ware)
    }

    /// Whether a list of `container` holds an offer that meets the search, and how many offers were looked at. `find`
    /// is X4's own look for an offer's number; X4 passes over a number that names nothing, so do we.
    pub(super) fn offered_by(&self, container: Address, find: impl Fn(u64) -> Address) -> (bool, u64) {
        let mut looked = 0;
        for list in OFFER_LISTS {
            let [first, end] = container.offset(list).load_plain::<[usize; 2]>();
            for at in (first..end).step_by(size_of::<u64>()) {
                let number = Address::new(at).load_plain::<u64>();
                if number == 0 {
                    continue;
                }
                let offer = find(number);
                looked += 1;
                if !offer.is_null() && self.meets(offer) {
                    return (true, looked);
                }
            }
        }
        (false, looked)
    }
}

#[cfg(test)]
mod tests;
