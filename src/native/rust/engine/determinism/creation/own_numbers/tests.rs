//! One of X4's lists with X4's insert and remove in Rust: a look leaves the shared numbers as they are.
extern crate std;
use std::{boxed::Box, vec, vec::Vec};

use x4::Address;

use super::bank::{self, Bank, OWN_BANK, OWN_FIRST, OWN_LAST, Place};
use super::evened::{self, Even};
use super::{exchange, watch};

/// Bytes from a list's start to its banks' words, and from there to the words the module exchanges.
const BANKS: usize = 0x58;
/// See `BANKS`.
const WORDS_AT: usize = 0x38;

/// One of X4's lists with a first bank of 32,768 numbers.
struct List {
    /// X4's object: words, then the banks.
    map: Box<[u64; 0x98 / 8]>,
    /// The first bank, and room for the own one.
    banks: [Vec<u64>; 2],
}

impl List {
    /// The first bank's numbers up to `numbers`, all free.
    fn new(numbers: u32) -> Self {
        let banks = [vec![0u64; 0x55560 / 8], vec![0u64; 0x55560 / 8]];
        let list = Self { map: Box::new([0; 0x98 / 8]), banks };
        list.at().offset(BANKS).store_plain::<usize>(list.banks[0].as_ptr() as usize);
        for number in 1..=numbers {
            let after = if number == numbers { 0 } else { number + 1 };
            list.link(number).store_plain::<[u32; 2]>([number - 1, after]);
        }
        list.at().offset(WORDS_AT).store_plain::<[u32; 8]>([0, 0, 0, numbers, 0, 0, 1, numbers]);
        list
    }

    /// X4's object.
    fn at(&self) -> Address {
        Address::new(self.map.as_ptr() as usize)
    }

    /// Its words.
    fn words(&self) -> [u32; 8] {
        bank::words(self.at())
    }

    /// The link of `number`.
    fn link(&self, number: u32) -> Address {
        let (bank, i) = ((number as usize - 1) >> 15, (number as usize - 1) & 0x7fff);
        let bank = self.at().offset(BANKS + bank * 8).load_plain::<usize>();
        Address::new(bank + i / 3 * 0x20 + i % 3 * 8)
    }

    /// X4's Insert of `number`, without its generation.
    fn insert(&self, number: u32, place: &Place) -> u64 {
        assert_eq!(place.group + place.entry * 8, self.link(number).value());
        let [before, after] = self.link(number).load_plain::<[u32; 2]>();
        let mut words = self.words();
        assert_eq!((words[6], before), (number, 0));
        words[6] = after;
        if after == 0 {
            words[7] = 0;
        } else {
            self.link(after).store_plain::<u32>(0);
        }
        (words[0], words[2], words[3]) = (words[0] + 1, words[2] + 1, words[3] - 1);
        self.at().offset(WORDS_AT).store_plain(words);
        self.set_used(number, true);
        u64::from(number)
    }

    /// Whether an object has `number`, as X4 marks it: a bit in the last word of its group.
    fn set_used(&self, number: u32, on: bool) {
        let which = (number as usize - 1) % 0x8000 % 3;
        let word = Address::new(self.link(number).value() - which * 8 + 0x1c);
        let bit = 1 << (0x10 + which * 4);
        let others = word.load_plain::<u32>() & !bit;
        word.store_plain::<u32>(if on { others | bit } else { others });
    }

    /// X4's Remove of `handle`: to the end of the free ones.
    fn remove(&self, handle: u64) -> u8 {
        let number = handle as u32;
        let mut words = self.words();
        self.link(number).store_plain::<[u32; 2]>([words[7], 0]);
        if words[7] == 0 {
            words[6] = number;
        } else {
            self.link(words[7]).offset(4).store_plain::<u32>(number);
        }
        (words[7], words[2], words[3]) = (number, words[2].wrapping_sub(1), words[3].wrapping_add(1));
        self.at().offset(WORDS_AT).store_plain(words);
        self.set_used(number, false);
        1
    }

    /// The simulation takes the next shared number.
    fn take(&self) -> u64 {
        let number = self.words()[6];
        let i = (number as usize - 1) % 3;
        self.insert(number, &Place { group: self.link(number).value() - i * 8, entry: i })
    }

    /// A look takes a number.
    fn look(&self, own: &Bank) -> Option<u64> {
        assert!(own.put_in(self.at(), || self.banks[1].as_ptr() as usize));
        own.take(self.at(), |number, place| self.insert(number, place))
    }

    /// Whoever it is gives `handle` back; whether it went to the own ones.
    fn give_back(&self, own: &Bank, handle: u64) -> bool {
        let to_own = own.give_back(self.at(), handle, || self.remove(handle)).is_some();
        if !to_own {
            self.remove(handle);
        }
        to_own
    }

    /// The simulation has taken the first `count` numbers; `back` are given back, in that order.
    fn used(self, count: u32, back: &[u64]) -> Self {
        (0..count).for_each(|_| {
            self.take();
        });
        back.iter().for_each(|&number| {
            self.remove(number);
        });
        self
    }

    /// The free shared numbers, from the first to the last; the way back is the same.
    fn free(&self) -> Vec<u64> {
        let ahead: Vec<u64> = bank::queue(self.at(), true).collect();
        let mut back: Vec<u64> = bank::queue(self.at(), false).collect();
        back.reverse();
        assert_eq!(ahead, back);
        ahead
    }
}

/// A page takes thirteen numbers and gives them back, in play and with another page's between them: the simulation's next
/// number and the order behind it are those of a PC where nobody looked.
#[test]
fn a_look_leaves_the_shared_list_alone() {
    let ([here, there], own) = ([(); 2].map(|()| List::new(40)), Bank::new());
    let mut held = vec![];
    for step in 0..60u64 {
        let looks: Vec<u64> = (0..13).map(|_| here.look(&own).expect("free")).collect();
        assert!(looks.iter().all(|&handle| bank::is_own(handle)));
        assert_eq!(here.take(), there.take());
        assert_eq!(here.free(), there.free());
        held.push(here.take());
        assert_eq!(held.last(), Some(&there.take()));
        let shared = held.remove(step as usize % held.len());
        assert!(!here.give_back(&own, shared) && !there.give_back(&Bank::new(), shared));
        // the page's list is thrown away by whoever comes next: each number finds its own way home
        assert!(looks.iter().rev().all(|&handle| here.give_back(&own, handle)));
        assert_eq!((here.words(), here.free()), (there.words(), there.free()));
        if here.words()[3] < 4 {
            break;
        }
    }
}

/// The own bank ends where a handle's room does; then a look finds none, and the shared list is still as it was.
#[test]
fn own_numbers_end() {
    let (list, own) = (List::new(9), Bank::new());
    let before = list.words();
    let taken: Vec<u64> = std::iter::from_fn(|| list.look(&own)).collect();
    assert_eq!((taken[0], taken[taken.len() - 1]), (OWN_FIRST.into(), OWN_LAST.into()));
    assert_eq!((taken.len(), own.has_free(), list.words()), (0x7fff, false, before));
    assert!(list.give_back(&own, taken[7]) && own.has_free());
    assert_eq!(list.look(&own), Some(taken[7]));
}

/// Our load lays X4's lists anew when nothing above the first bank is in use: the own bank goes out of the list at the end of
/// a session, whoever still has a number of it, and comes back with all numbers free.
#[test]
fn the_own_bank_goes_at_the_end() {
    let (list, own) = (List::new(9), Bank::new());
    let word = || list.at().offset(BANKS + OWN_BANK * 8).load_plain::<usize>();
    let taken = [(); 2].map(|()| list.look(&own).expect("free"));
    list.give_back(&own, taken[0]);
    assert!(word() != 0 && own.is_in(list.at()));
    assert_eq!(own.take_out(list.at()), 1);
    assert!(word() == 0 && !own.is_in(list.at()));
    assert_eq!(own.take_out(list.at()), 0);
    // a number of a bank that is gone is X4's to refuse
    assert_eq!(own.give_back(list.at(), taken[1], || 1), None);
    assert_eq!(list.look(&own), Some(OWN_FIRST.into()));
}

/// A bank X4 has put there itself stays X4's.
#[test]
fn x4s_own_bank_stays() {
    let (list, own) = (List::new(9), Bank::new());
    list.at().offset(BANKS + OWN_BANK * 8).store_plain::<usize>(0x1000);
    assert!(!own.put_in(list.at(), || list.banks[1].as_ptr() as usize));
    assert_eq!(own.take(list.at(), |_, _| 1), None);
    assert_eq!(own.give_back(list.at(), OWN_FIRST.into(), || 1), None);
}

/// What the check of every step has of a list moves when the simulation takes a number: not by a look's own one, not by one
/// that is given back.
#[test]
fn the_next_number_moves_when_one_is_taken() {
    let (list, own) = (List::new(20), Bank::new());
    let before = watch::head(list.at());
    let taken = list.take();
    let after = watch::head(list.at());
    assert_ne!(before, after);
    list.look(&own);
    assert_eq!(watch::head(list.at()), after);
    list.give_back(&own, taken);
    assert_eq!(watch::head(list.at()), after);
}

/// The sum sees the order, not only which numbers are free.
#[test]
fn the_sum_is_of_the_order() {
    let [one, other] = [[1u64, 2, 3], [1, 3, 2]].map(|numbers| watch::sum(numbers.into_iter()));
    assert_ne!(one, other);
    assert_eq!(watch::sum((1..=1024).chain([7])), watch::sum(1..=1024));
}

/// Two PCs take the same numbers in the same order, one of them a step later: that is no longer the same. When a number is
/// given back does not count.
#[test]
fn a_number_taken_later_is_seen() {
    let all = |steps: [u64; 3]| {
        let done = [(watch::TAKEN, 5), (watch::TAKEN, 6), (watch::GIVEN, 5)];
        done.into_iter()
            .zip(steps)
            .fold(0, |sum, ((kind, number), step)| watch::with(sum, kind, number, step))
    };
    assert_ne!(all([100, 100, 101]), all([100, 101, 101]));
    assert_eq!(all([100, 100, 101]), all([100, 100, 102]));
}

/// A page opened, looked at and shut; another pair; a page open while an apply asks: the applies' words are never those
/// of a page, and a page finds its own again. (One test: the pages' words are one static.)
#[test]
fn a_page_and_an_apply_have_a_list_each() {
    let player = vec![0u64; (exchange::WORDS + 40) / 8];
    let at = Address::new(player.as_ptr() as usize + exchange::WORDS);
    let words = || at.load_plain::<[usize; 5]>();
    let page_offers = [OWN_FIRST.into(), u64::from(OWN_FIRST) + 1, 0];
    let first = page_offers.as_ptr() as usize;
    exchange::forget();
    assert!(!exchange::is_open());
    // nothing there yet: the page makes its list
    exchange::with_pages(at, || {
        assert!(exchange::is_open());
        assert_eq!((words(), exchange::offers().count()), ([0; 5], 0));
        at.store_plain::<[usize; 5]>([first, first + 24, first + 24, 7, 8]);
    });
    assert!(!exchange::is_open());
    assert_eq!(words(), [0; 5]);
    assert_eq!(exchange::offers().collect::<Vec<u64>>(), page_offers[..2]);
    // an apply asks for the same pair and makes its own
    at.store_plain::<[usize; 5]>([0x10, 0x20, 0x20, 7, 8]);
    let answer = exchange::with_pages(at, || {
        assert_eq!(words(), [first, first + 24, first + 24, 7, 8]);
        at.store_plain::<[usize; 5]>([first, first + 8, first + 24, 9, 8]);
        5
    });
    assert_eq!((answer, words()), (5, [0x10, 0x20, 0x20, 7, 8]));
    assert_eq!(exchange::offers().collect::<Vec<u64>>(), page_offers[..1]);
    exchange::forget();
    assert_eq!(exchange::offers().count(), 0);
}

/// Two PCs have the same numbers in use and gave them back in another order, and one has loaded the save: right behind the
/// save's step the free ones are put in order, and then the lists are the same.
#[test]
fn whoever_joins_gets_the_same_list() {
    let pcs = [[2, 5, 3], [3, 2, 5]].map(|back| List::new(0x8000).used(6, &back));
    let sum = |list: &List| evened::sum(list.at());
    let none = || -> usize { unreachable!("no bank is wanted") };
    assert_ne!(sum(&pcs[0]), sum(&pcs[1]));
    let evens = pcs.each_ref().map(|list| evened::even_out(list.at(), None, none).expect("in order"));
    assert_eq!(evens, [Even { banks: 1, count: 1 }; 2]);
    assert_eq!(sum(&pcs[0]), sum(&pcs[1]));
    assert_eq!(pcs[0].free()[..5], [2, 3, 5, 7, 8].map(|number| 1 << 18 | number));
    assert_eq!(pcs[0].words()[2..6], [3, 0x8000 - 3, 0, 1]);

    let joined = List::new(0x8000).used(6, &[5, 3, 2]);
    assert_ne!(sum(&joined), sum(&pcs[0]), "its free numbers were given less often");
    let came = Even::of(evens[0].word());
    assert_eq!(evened::even_out(joined.at(), came, none), came);
    assert_eq!(sum(&joined), sum(&pcs[0]));
    assert_eq!(joined.take(), pcs[0].take());
    // X4 says of a number that it is a trade's: a PC that does not is another.
    let says = Address::new(joined.link(1).value() + 0x1c);
    says.store_plain::<u32>(says.load_plain::<u32>() | 2 << 0x10);
    assert_ne!(sum(&joined), sum(&pcs[0]));
}

/// The save's list has a bank more than the loaded one: it is made, unless there is no memory. One less: it goes when nobody
/// has a number of it. What cannot be changes nothing.
#[test]
fn the_saves_banks_are_there() {
    let list = List::new(0x8000).used(6, &[5, 3, 2]);
    let even = |banks, count, memory: usize| {
        let even = Even { banks, count };
        evened::even_out(list.at(), Some(even), || memory).inspect(|made| assert_eq!(*made, even)).is_some()
    };
    let before = (list.words(), list.free());
    let bank = list.banks[1].as_ptr() as usize;
    assert!(!even(2, 5, 0) && !even(0, 7, bank) && !even(7, 7, bank) && !even(1, 0x1_0000, bank));
    assert_eq!((list.words(), list.free()), before);
    assert!(even(2, 5, bank));
    assert_eq!(list.words()[2..6], [3, 0x1_0000 - 3, 0, 5]);
    list.set_used(0x8001, true);
    assert!(!even(1, 6, 0), "somebody has a number of the second bank");
    list.set_used(0x8001, false);
    assert!(even(1, 6, 0));
    assert_eq!(list.free().len(), 0x8000 - 3);
}

/// The word of the package: 0 is a host without it.
#[test]
fn the_word_goes_there_and_back() {
    for even in [Even { banks: 1, count: 1 }, Even { banks: 6, count: 0xffff }] {
        assert_eq!(Even::of(even.word()), Some(even));
    }
    assert_eq!(Even::of(0), None);
}
