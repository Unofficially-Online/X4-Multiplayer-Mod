//! Stand-ins for the two lists of filters X4 hands to a search for offers: they ask the same filters in the same order and
//! stop at the same one, and note which it was.
//!
//! X4 keeps such a list as an object of its own (READING, 0x892260 and 0x991b60): its filters are asked one after the
//! other by their fourth virtual function, and the first no ends it. It goes to the search by address, so a copy with a
//! table of ours stands in for it. X4's own objects are only read. A list inside a list is gone through here as well, or
//! its no would have no name. All on the thread that runs the step, one search at a time.
use x4::data::{component, trade};
use x4::hook::Code;
use x4::{Address, Cell, image};

use super::offers_sum::mix;
use crate::determinism::creation::world_identity;

/// The list of what a station must be.
pub(super) const STATIONS: usize = 0;
/// The list of what an offer must be.
pub(super) const OFFERS: usize = 1;
/// X4's tables of the two.
const TABLES: [u32; 2] = [0x02a3_6658, 0x02a8_5128];
/// X4's table of the filter that asks whether the trader and the offer's station may trade.
const MAY_TRADE: u32 = 0x02c1_0368;
/// [that filter]: the trader's number of this run (8 bytes).
const TRADER: usize = 0x40;
/// Words of a table we copy: the one before it, which names the class, and eight functions.
const TABLE: usize = 9;
/// The question's place in it.
const QUESTION: usize = 4;

/// A list as it lies in memory: its table, its filters or where they are, how many fit, how many there are, two flags.
type List = [usize; 8];
/// Its table.
const OF: usize = 0;
/// Its filters when they fit, else the first word of these is where they are.
const ITEMS: usize = 1;
/// How many fit.
const ROOM: usize = 5;
/// How many there are.
const COUNT: usize = 6;
/// Filters a list holds in itself.
const INLINE: usize = 4;
/// Filters in one list, at most; X4 has a handful.
const FILTERS: usize = 64;
/// Lists within lists, at most.
const DEPTH: usize = 6;
/// Filters noted in one search, at most.
const NOTED: usize = 10;

/// A filter's question: itself, the station or the offer.
type Question = extern "C" fn(usize, usize) -> u8;

/// The no of one filter in one search.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct No {
    /// The filter's table, from the image's start: its class.
    pub class: u32,
    /// How often.
    pub times: u32,
    /// Over the stations it was said of.
    pub sum: u64,
}

/// What a search was told.
#[derive(Clone, Copy)]
pub(super) struct Answers {
    /// The filters that said no, in the order they did first.
    pub said: [No; NOTED],
    /// How many of them.
    pub count: usize,
    /// The offers nobody said no to: how many, and over their stations. X4 has tests of its own behind this list.
    pub passed: (u32, u64),
}

impl Answers {
    /// Nothing asked yet.
    pub(super) const NEW: Self =
        Self { said: [No { class: 0, times: 0, sum: 0 }; NOTED], count: 0, passed: (0, 0) };

    /// Nobody said no to an offer of `station`.
    fn pass(&mut self, station: u64) {
        let (count, sum) = self.passed;
        self.passed = (count + 1, sum.wrapping_add(mix(station)));
    }

    /// A filter of class `class` said no to `station`.
    fn note(&mut self, class: u32, station: u64) {
        let known = self.said[..self.count].iter().position(|no| no.class == class);
        let at = known.unwrap_or(self.count);
        let Some(no) = self.said.get_mut(at) else { return };
        if known.is_none() {
            self.count += 1;
            *no = No { class, times: 0, sum: 0 };
        }
        no.times += 1;
        no.sum = no.sum.wrapping_add(mix(station));
    }
}

/// Where X4's two tables are now, found once for every search: a search asks thousands of times.
static X4S: Cell<[usize; 2]> = Cell::new([0; 2]);
/// Our tables, X4's but for the question.
static OURS: [Cell<[usize; TABLE]>; 2] = [const { Cell::new([0; TABLE]) }; 2];
/// What this search has been told so far: of stations, of offers.
static ANSWERS: Cell<[Answers; 2]> = Cell::new([Answers::NEW; 2]);

/// The key of the station an object is, or an offer is made by.
fn station_of(kind: usize, object: usize) -> u64 {
    let at = Address::new(object);
    let runtime =
        if kind == STATIONS { at.offset(component::RUNTIME_ID.offset).read::<u64>() } else { maker(at) };
    runtime.map_or(0, world_identity::portable_key)
}

/// The number of this run of the station that makes the offer at `at`.
pub(super) fn maker(at: Address) -> Option<u64> {
    at.offset(trade::PARTIES)
        .read::<[u64; 2]>()
        .map(|[seller, buyer]| if seller != 0 { seller } else { buyer })
}

/// The filters of `list`, which lies at `at`.
fn filters(list: &List, at: Address) -> impl Iterator<Item = Address> + use<> {
    let inside = list[ROOM] == INLINE;
    let first = if inside { at.offset(ITEMS * size_of::<usize>()) } else { Address::new(list[ITEMS]) };
    (0..list[COUNT].min(FILTERS)).map(move |i| first.offset(i * size_of::<usize>()).load_plain::<Address>())
}

/// Asks the list at `at` about `object` as X4 does; the filter that said no, None when none did. `lists` is the table of
/// a list in this list.
fn refused(lists: Address, at: Address, object: usize, depth: usize) -> Option<Address> {
    filters(&at.load_plain::<List>(), at).find_map(|filter| {
        let table = filter.load_plain::<Address>();
        if depth < DEPTH && table == lists {
            return refused(lists, filter, object, depth + 1);
        }
        let ask = table.offset((QUESTION - 1) * size_of::<usize>()).load_plain::<Address>();
        let yes = ask.as_c_fn::<Question>().is_none_or(|ask| ask(filter.value(), object) != 0);
        (!yes).then_some(filter)
    })
}

/// In the place of a list's own question.
extern "C" fn question<const KIND: usize>(at: usize, object: usize) -> u8 {
    let lists = Address::new(X4S.at(KIND));
    let no = refused(lists, Address::new(at), object, 0);
    if no.is_none() && KIND == STATIONS {
        return 1; // its offers are asked next
    }
    let station = station_of(KIND, object);
    ANSWERS.with_mut(|answers| match no {
        Some(filter) => {
            let class = filter.load_plain::<usize>().wrapping_sub(image::base().addr()) as u32;
            answers[KIND].note(class, station);
        }
        None => answers[KIND].pass(station),
    });
    u8::from(no.is_none())
}

/// What stands in for X4's list at `at`; None when that is no such list.
pub(super) fn stand_in(kind: usize, at: usize) -> Option<List> {
    let mut list = Address::new(at).read::<List>()?;
    let x4s = image::address(TABLES[kind]);
    if x4s.is_null() || list[OF] != x4s.value() {
        return None;
    }
    let ours = &OURS[kind];
    if ours.at(QUESTION) == 0 {
        let mut table = Address::new(x4s.value() - size_of::<usize>()).read::<[usize; TABLE]>()?;
        let ask: Question = if kind == STATIONS { question::<STATIONS> } else { question::<OFFERS> };
        table[QUESTION] = Code::of(ask).address().value();
        ours.set(table);
    }
    X4S.set_at(kind, x4s.value());
    list[OF] = ours.as_ptr() as usize + size_of::<usize>();
    Some(list)
}

/// A search begins.
pub(super) fn begin() {
    ANSWERS.set([Answers::NEW; 2]);
}

/// It is over: what it was told of stations and of offers.
pub(super) fn told() -> [Answers; 2] {
    ANSWERS.get()
}

/// The number of this run of the trader the offers of the list at `at` are for; None when the search is for nobody.
pub(super) fn trader(at: usize) -> Option<u64> {
    trader_in(image::address(TABLES[OFFERS]), image::address(MAY_TRADE), Address::new(at), 0)
}

/// `trader`, with the tables of a list and of the filter that knows it.
fn trader_in(lists: Address, knows: Address, at: Address, depth: usize) -> Option<u64> {
    filters(&at.read::<List>()?, at).find_map(|filter| {
        let table = filter.read::<Address>()?;
        if table == knows {
            return filter.offset(TRADER).read::<u64>();
        }
        (depth < DEPTH && table == lists).then(|| trader_in(lists, knows, filter, depth + 1))?
    })
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

    use super::*;

    /// [a filter]: its own first two words.
    const OWN: usize = 0x40;

    /// The filters asked, by their own first word, in the order they were: a digit each (one test asks).
    static ASKED: AtomicU64 = AtomicU64::new(0);

    /// A filter: its table, seven words, its own two.
    type Filter = [u64; 10];

    /// Notes that it was asked and says `yes` to every number but its second own word.
    extern "C" fn asked(filter: usize, object: usize) -> u8 {
        let [name, no] = Address::new(filter).offset(OWN).load_plain::<[u64; 2]>();
        ASKED.store(ASKED.load(Relaxed) << 4 | name, Relaxed);
        u8::from(no != object as u64)
    }

    /// Where something of a test lies.
    fn at<T>(of: &T) -> usize {
        core::ptr::from_ref(of) as usize
    }

    /// A table with the question in its place.
    fn table() -> [usize; TABLE - 1] {
        let mut table = [0; TABLE - 1];
        table[QUESTION - 1] = asked as Question as usize;
        table
    }

    /// A filter named `name` that says no to `no`.
    fn filter(table: &[usize; TABLE - 1], name: u64, no: u64) -> Filter {
        let mut filter = [0; 10];
        filter[0] = at(table) as u64;
        filter[OWN / 8] = name;
        filter[OWN / 8 + 1] = no;
        filter
    }

    /// The names asked since the last call.
    fn names() -> u64 {
        ASKED.swap(0, Relaxed)
    }

    /// Every filter is asked in its order, one in a list within the list too, and none behind the first no.
    #[test]
    fn it_asks_as_x4_does() {
        let own = table();
        let [one, two, three, four] = [(1, 70), (2, 80), (3, 90), (4, 80)].map(|(n, no)| filter(&own, n, no));
        let lists = 0x1000usize;
        // the inner one keeps its filters elsewhere, as X4 does when there are more than fit
        let far = [at(&two), at(&three)];
        let inner: List = [lists, at(&far), 0, 0, 0, 8, 2, 0];
        let outer: List = [lists, at(&one), at(&inner), at(&four), 0, INLINE, 3, 0];
        let ask =
            |object| refused(Address::new(lists), Address::new(at(&outer)), object, 0).map(Address::value);
        assert_eq!((ask(5), names()), (None, 0x1234));
        assert_eq!((ask(70), names()), (Some(at(&one)), 0x1));
        assert_eq!((ask(80), names()), (Some(at(&two)), 0x12));
        assert_eq!((ask(90), names()), (Some(at(&three)), 0x123));
    }

    /// The trader is found in a list within the list, and only there where its filter is.
    #[test]
    fn the_trader_is_found() {
        let (lists, knows, own) = (0x1000usize, [0; TABLE - 1], table());
        let (other, may) = (filter(&own, 1, 0), filter(&knows, 0x77, 0));
        let inner: List = [lists, at(&may), 0, 0, 0, INLINE, 1, 0];
        let outer: List = [lists, at(&other), at(&inner), 0, 0, INLINE, 2, 0];
        let find =
            |list: &List| trader_in(Address::new(lists), Address::new(at(&knows)), Address::new(at(list)), 0);
        assert_eq!(find(&outer), Some(0x77));
        let without: List = [lists, at(&other), 0, 0, 0, INLINE, 1, 0];
        assert_eq!(find(&without), None);
    }

    /// Noes of one class stand together, and the order of the stations does not matter.
    #[test]
    fn noes_are_counted_by_class() {
        let told = |stations: [u64; 2]| {
            let mut answers = Answers::NEW;
            for station in stations {
                answers.note(5, station);
            }
            answers.note(6, 9);
            answers
        };
        let (a, b) = (told([1, 2]), told([2, 1]));
        assert_eq!(a.count, 2);
        assert_eq!((a.said[0].class, a.said[0].times), (5, 2));
        assert_eq!((a.said[1].class, a.said[1].times), (6, 1));
        assert_eq!(a.said, b.said);
        assert_ne!(a.said[0].sum, told([1, 3]).said[0].sum);
    }

    /// What passed is counted beside the noes, whatever the order of the stations.
    #[test]
    fn the_passed_are_counted() {
        let passed = |stations: &[u64]| {
            let mut answers = Answers::NEW;
            stations.iter().for_each(|&station| answers.pass(station));
            (answers.count, answers.passed)
        };
        assert_eq!(passed(&[]), (0, (0, 0)));
        assert_eq!(passed(&[1, 2]), passed(&[2, 1]));
        assert_eq!(passed(&[1, 2]).1.0, 2);
        assert_ne!(passed(&[1, 2]), passed(&[1, 3]));
    }
}
