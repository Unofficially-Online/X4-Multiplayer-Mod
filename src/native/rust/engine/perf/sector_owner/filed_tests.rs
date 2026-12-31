//! Loaded things and the numbers they have in the file, on a list of our own that is laid out as X4's.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;

use super::filed::{Filing, number_in, number_of, shared_banks};
use super::numbers::{OWN_BANK, OWN_FIRST, bank_of, entry, generation, group, in_use};

/// Bytes from the list's start to its words and to its banks.
const WORDS_AT: usize = 0x38;
/// See `WORDS_AT`.
const BANKS: usize = 0x58;
/// The words of one bank.
const BANK: usize = 0x55560 / 8;
/// The first spare number.
const SPARE: u32 = 6 * 0x8000 + 1;
/// How often a number was given before stands from this bit on.
const TIMES: u32 = 18;

/// X4's list as it is when a world is gone: no bank yet.
struct List {
    /// The words, then where the banks are.
    map: Box<[u64; 0x98 / 8]>,
    /// The memory of the banks 0 and 1, the spare one and this PC's own.
    banks: [Vec<u64>; 4],
}

/// A thing with a number: its class, its number.
type Thing = Box<[u64; 2]>;

impl List {
    fn new() -> Self {
        Self { map: Box::new([0; 0x98 / 8]), banks: core::array::from_fn(|_| vec![0; BANK]) }
    }

    fn at(&self) -> Address {
        Address::new(self.map.as_ptr() as usize)
    }

    /// The memory of bank `bank`.
    fn memory(&self, bank: usize) -> usize {
        self.banks[[0, 1, 9, 9, 9, 9, 2, 3][bank]].as_ptr() as usize
    }

    fn begun(&self) -> Filing {
        let filing = Filing::new();
        assert!(filing.begin(self.at(), || self.memory(6)));
        filing
    }

    /// First and last free number, how many are free, how many in use, the highest count of reuse.
    fn words(&self) -> [u32; 5] {
        let words = self.at().offset(WORDS_AT).load_plain::<[u32; 8]>();
        [words[6], words[7], words[3], words[2], words[5]]
    }

    /// X4 makes a thing of class `class`: it gets the first free number.
    fn make(&self, class: u64) -> Thing {
        let mut words = self.at().offset(WORDS_AT).load_plain::<[u32; 8]>();
        let number = words[6];
        let [_, after] = entry(self.at(), number).load_plain::<[u32; 2]>();
        words[6] = after;
        if after != 0 {
            entry(self.at(), after).store_plain::<u32>(0);
        }
        (words[2], words[3]) = (words[2] + 1, words[3] - 1);
        self.at().offset(WORDS_AT).store_plain(words);
        let handle = u64::from(generation(self.at(), number)) << TIMES | u64::from(number);
        let thing = Box::new([class, handle]);
        entry(self.at(), number).store_plain::<usize>(at(&thing).value());
        let (group, which) = group(self.at(), number);
        let flags = group.offset(0x1c);
        flags.store_plain::<u32>(flags.load_plain::<u32>() | 1 << (0x10 + which * 4));
        thing
    }

    /// `thing` gets the number `wanted` of the file.
    fn place(&self, filing: &Filing, thing: &Thing, wanted: u64) -> bool {
        filing.place(self.at(), at(thing), wanted, |bank| match bank {
            OWN_BANK => {
                // Its place is behind those X4 counts: no other one comes with it.
                self.at().offset(BANKS + OWN_BANK * 8).store_plain::<usize>(self.memory(OWN_BANK));
                true
            }
            _ => shared_banks(self.at(), bank, |bank| self.memory(bank)),
        })
    }

    /// The free numbers, from the first to the last.
    fn free(&self) -> Vec<u32> {
        let (mut free, mut before, mut now) = (vec![], 0, self.words()[0]);
        while now != 0 {
            let [back, next] = entry(self.at(), now).load_plain::<[u32; 2]>();
            assert_eq!(back, before);
            free.push(now);
            (before, now) = (now, next);
        }
        assert_eq!(self.words()[1], before);
        assert_eq!(self.words()[2] as usize, free.len());
        free
    }
}

/// Where X4 sees `thing`.
fn at(thing: &Thing) -> Address {
    Address::new(thing.as_ptr() as usize)
}

/// The class of the thing at `object`, as the test has it.
fn class(object: usize) -> u32 {
    Address::new(object).load_plain::<u64>() as u32
}

/// Each loaded thing has the file's number, whatever the order in the file, and with it what was given before; a bank
/// is there as soon as the file wants it. The free numbers are the others, in rising order.
#[test]
fn loaded_things_have_the_files_numbers() {
    let list = List::new();
    let filing = list.begun();
    let own = u64::from(OWN_FIRST) + 4;
    let wanted = [2, 1, 5 << TIMES | 3, 0x8000 + 7, 0xffff << TIMES | 0x8000, own, 9];
    let things = wanted.map(|number| {
        let thing = list.make(0x77);
        assert_eq!(slot(thing[1]), SPARE, "the spare number is there again for the next thing");
        assert!(list.place(&filing, &thing, number));
        thing
    });
    for (thing, wanted) in things.iter().zip(wanted) {
        assert_eq!(thing[1], wanted);
        assert!(in_use(list.at(), slot(wanted)));
        assert_eq!(entry(list.at(), slot(wanted)).load_plain::<usize>(), at(thing).value());
        assert_eq!(u64::from(generation(list.at(), slot(wanted))), wanted >> TIMES);
    }
    assert!(filing.end(list.at(), class));
    assert_eq!(filing.counts(), [7, 0, 0, 0, 0]);
    assert_eq!(bank_of(list.at(), SPARE), 0, "the spare bank is out of the list");
    let taken = [1, 2, 3, 9, 0x8000, 0x8007];
    let free: Vec<u32> = (1..=0x1_0000).filter(|number| !taken.contains(number)).collect();
    assert_eq!(list.free(), free);
    assert_eq!(
        list.words()[3..],
        [6, 0xffff],
        "in use without this PC's own ones, and the highest count of reuse"
    );
}

/// The file wants a number of the second bank and none of the first: both are there, for X4 has none without those before
/// it. Without memory for the first the second is not made either.
#[test]
fn no_bank_is_left_out() {
    let list = List::new();
    let filing = list.begun();
    let things = [list.make(0x77), list.make(0x77)];
    let there = || [1, 0x8001].map(|number| bank_of(list.at(), number));
    assert!(!filing.place(list.at(), at(&things[0]), 0x8007, |bank| shared_banks(list.at(), bank, |_| 0)));
    assert_eq!(there(), [0, 0]);
    assert!(list.place(&filing, &things[1], 0x8007));
    assert_eq!(there(), [0, 1].map(|bank| list.memory(bank)));
    assert!(list.place(&filing, &things[0], 0x8008) && in_use(list.at(), 0x8007), "no bank is made twice");
}

/// Which number a handle is.
fn slot(handle: u64) -> u32 {
    handle as u32 & ((1 << TIMES) - 1)
}

/// A spare number's handle finds nobody once its thing has the file's.
#[test]
fn a_spare_number_is_never_the_same_again() {
    let list = List::new();
    let filing = list.begun();
    let handles = [1, 2, 3].map(|number| {
        let thing = list.make(0x77);
        let spare = thing[1];
        assert!(list.place(&filing, &thing, number));
        spare
    });
    assert_eq!(handles, [0, 1, 2].map(|times| times << TIMES | u64::from(SPARE)));
}

/// The four bits X4 keeps for `number`.
fn bits(list: &List, number: u32) -> u32 {
    let (group, which) = group(list.at(), number);
    group.offset(0x1c).load_plain::<u32>() >> (0x10 + which * 4) & 0xf
}

/// X4 marks a trade's number before it notes the loaded trade, and finds no trade by a number without that mark: it
/// goes along, for that number alone, and the spare one is free of it.
#[test]
fn a_trades_mark_goes_along() {
    let list = List::new();
    let filing = list.begun();
    let trade = list.make(0x77);
    let (group, which) = group(list.at(), SPARE);
    let flags = group.offset(0x1c);
    flags.store_plain::<u32>(flags.load_plain::<u32>() | 2 << (0x10 + which * 4));
    assert!(list.place(&filing, &trade, 3 << TIMES | 6));
    assert_eq!([6, SPARE].map(|number| bits(&list, number)), [3, 0]);
    let order = list.make(0x78);
    assert!(list.place(&filing, &order, 5));
    assert_eq!([4, 5, 6].map(|number| bits(&list, number)), [0, 1, 3]);
    assert_eq!([5, 6].map(|number| generation(list.at(), number)), [0, 3], "it stands beside the marks");
    assert!(filing.end(list.at(), class));
}

/// A thing had its number from the file and is gone before the end, as X4's Remove leaves it: the number is free here,
/// and in use on the PCs that play. The answer is no.
#[test]
fn what_is_gone_again_is_counted() {
    let list = List::new();
    let filing = list.begun();
    let things = [4, 5].map(|number| {
        let thing = list.make(0x77);
        assert!(list.place(&filing, &thing, number));
        thing
    });
    let (group, which) = group(list.at(), slot(things[0][1]));
    let flags = group.offset(0x1c);
    flags.store_plain::<u32>(flags.load_plain::<u32>() & !(0xf << (0x10 + which * 4)));
    assert!(!filing.end(list.at(), class));
    assert_eq!(filing.counts(), [2, 0, 0, 0, 1]);
    assert_eq!(list.free()[..5], [1, 2, 3, 4, 6]);
}

/// What the load makes without a number in the file sits on none that the file wants. If it is still there at the
/// end, the answer is no, its class is named, and X4's list is whole all the same.
#[test]
fn what_only_this_pc_has_is_named() {
    let list = List::new();
    let filing = list.begun();
    let strangers = [0x51, 0x52, 0x51].map(|class| list.make(class));
    let thing = list.make(0x77);
    assert!(list.place(&filing, &thing, 1));
    assert!(!filing.end(list.at(), class));
    assert_eq!(filing.counts(), [1, 0, 0, 3, 0]);
    assert_eq!(filing.classes(), [0x51, 0x52, 0, 0]);
    assert_eq!(list.free(), (2..=0x8000).collect::<Vec<u32>>());
    assert_eq!(list.words()[3], 4);
    for stranger in &strangers {
        let number = slot(stranger[1]);
        assert!(in_use(list.at(), number));
        assert_eq!(entry(list.at(), number).load_plain::<usize>(), at(stranger).value());
    }
}

/// A number stands twice in the file: the first thing has it, the second keeps its spare one, and is one too many.
#[test]
fn a_number_is_given_once() {
    let list = List::new();
    let filing = list.begun();
    let [first, second] = [0x77, 0x78].map(|class| list.make(class));
    assert!(list.place(&filing, &first, 5) && !list.place(&filing, &second, 5));
    assert_eq!((first[1], slot(second[1])), (5, SPARE + 1));
    assert_eq!(entry(list.at(), 5).load_plain::<usize>(), at(&first).value());
    assert!(!filing.end(list.at(), class));
    assert_eq!(filing.counts(), [1, 1, 0, 1, 0]);
}

/// No number in the file, one that is none, one of the spare bank, no memory for its bank, or a thing that had no spare
/// number: nothing is changed, and the answer is no.
#[test]
fn what_does_not_fit_is_left_alone() {
    let list = List::new();
    let filing = list.begun();
    let thing = list.make(0x77);
    let had = thing[1];
    for wanted in [0, 1 << TIMES, 1 << 40 | 5, u64::from(SPARE) + 9] {
        assert!(!list.place(&filing, &thing, wanted));
    }
    assert!(!filing.place(list.at(), at(&thing), 5, |_| false));
    assert_eq!(thing[1], had);
    let foreign: Thing = Box::new([0x77, 7]);
    assert!(!list.place(&filing, &foreign, 6));
    let copy: Thing = Box::new([0x77, had]);
    assert!(!list.place(&filing, &copy, 6), "another one has that spare number");
    assert_eq!(filing.counts(), [0, 0, 7, 0, 0]);
    assert!(list.place(&filing, &thing, 5));
    assert!(!filing.end(list.at(), class), "all have a number, but not all had one of the file");
}

/// X4 uses the spare bank itself, or gives no memory: nothing begins and nothing is written.
#[test]
fn without_a_spare_bank_nothing_begins() {
    let list = List::new();
    assert!(!Filing::new().begin(list.at(), || 0));
    assert_eq!((list.words(), bank_of(list.at(), SPARE)), ([0; 5], 0));
    list.at().offset(BANKS + 6 * 8).store_plain::<usize>(list.memory(6));
    assert!(!Filing::new().begin(list.at(), || list.memory(6)));
    assert_eq!(list.words(), [0; 5]);
}

/// The next join on this PC begins with a spare bank that is empty again.
#[test]
fn a_second_file_begins_anew() {
    let list = List::new();
    let filing = list.begun();
    let _stranger = list.make(0x51);
    assert!(!filing.end(list.at(), class));
    let next = List::new();
    assert!(filing.begin(next.at(), || unreachable!("it has its memory")));
    assert!(!in_use(next.at(), SPARE));
    assert_eq!(next.free().len(), 0x8000);
}

/// One of X4's texts with `letters`: in itself up to 15, else elsewhere.
fn text(letters: &str) -> ([u64; 4], Box<[u8; 32]>) {
    let mut far = Box::new([0u8; 32]);
    far[..letters.len()].copy_from_slice(letters.as_bytes());
    let word = |at: usize| u64::from_le_bytes(far[at..at + 8].try_into().expect("eight"));
    let length = letters.len() as u64;
    let own = if length > 15 { [far.as_ptr() as u64, 0, length, 31] } else { [word(0), word(8), length, 15] };
    (own, far)
}

/// A number is read as X4 writes it, short or long; anything else is none.
#[test]
fn a_number_is_read_as_x4_writes_it() {
    let read = |letters: &str| {
        let (text, _far) = text(letters);
        number_in(Address::new(text.as_ptr() as usize))
    };
    assert_eq!(read("[0x4cf2]"), 0x4cf2);
    assert_eq!(read("[0xFfffffffFFFFFFFF]"), u64::MAX);
    assert_eq!(read("[0x7e00038001]"), 0x7e_0003_8001);
    for none in ["", "[0x]", "4cf2", "[4cf2]", "[0x4cg2]", "[0x4cf2", "[0x+4f2]", "[0xfffffffffffffffff]"] {
        assert_eq!(read(none), 0, "{none}");
    }
}

/// A node keeps up to four attributes in itself, more of them elsewhere; the one named "id" is its number.
#[test]
fn a_node_has_its_number_in_its_id() {
    let attribute = |name: u64, letters: &str| {
        let (text, _) = text(letters);
        [name, text[0], text[1], text[2], text[3]]
    };
    let all = [attribute(0x20, "[0x9]"), attribute(0x1fe, "[0x4cf2]"), attribute(0x21, "[0x8]")].concat();
    let mut node = [0u64; 0xc8 / 8];
    node[3..18].copy_from_slice(&all);
    (node[0xb8 / 8], node[0xc0 / 8]) = (4, 3);
    let number = |node: &[u64; 0xc8 / 8]| number_of(Address::new(node.as_ptr() as usize));
    assert_eq!(number(&node), 0x4cf2);
    node[0xc0 / 8] = 1;
    assert_eq!(number(&node), 0, "it has no id");
    node[3..18].fill(0);
    (node[3], node[0xb8 / 8], node[0xc0 / 8]) = (all.as_ptr() as u64, 8, 3);
    assert_eq!(number(&node), 0x4cf2);
}
