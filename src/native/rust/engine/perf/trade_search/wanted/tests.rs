extern crate std;
use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use super::*;

/// The address of `value`.
fn at<T: ?Sized>(value: &T) -> Address {
    Address::new(core::ptr::from_ref(value).cast::<u8>() as usize)
}

/// The kinds of the stand-in tables.
const KINDS: Kinds = Kinds { all: 0x10, ware: 0x20, sold: 0x30, bought: 0x40 };

/// A filter's table that answers at `answers`.
fn table(answers: usize) -> [usize; 6] {
    [1, 2, 3, answers, 5, 6]
}

/// A filter: its table, and one list whose start is word `list`; up to four entries stand in it, more elsewhere.
fn filter(table: &[usize; 6], list: usize, held: &[usize]) -> [usize; 14] {
    let mut words = [0; 14];
    words[0] = at(table).value();
    if held.len() <= ROOM_INSIDE {
        words[list..list + held.len()].copy_from_slice(held);
        words[list + 4] = ROOM_INSIDE;
    } else {
        words[list] = at(held).value();
        words[list + 4] = held.len() + 1;
    }
    words[list + 5] = held.len();
    words
}

/// An offer: seller, buyer and its ware, hidden as X4 hides it.
fn offer(seller: u64, buyer: u64, ware: u64) -> Box<[u64; 9]> {
    let mut words = Box::new([0u64; 9]);
    (words[2], words[3]) = (seller, buyer);
    words[5] = ware ^ at(&*words).value() as u64;
    words
}

/// Side and wares are found in lists of filters, and an unknown filter adds nothing.
#[test]
fn side_and_wares_are_read_from_nested_filters() {
    let (all, ware, sold, other) = (table(0x10), table(0x20), table(0x30), table(0x99));
    let sold = filter(&sold, 1, &[]);
    let wares = [0x1000usize, 0x2000, 0x3000, 0x4000, 0x5000];
    let named = filter(&ware, 8, &wares);
    let unknown = filter(&other, 1, &[]);
    let inner = filter(&all, 1, &[at(&unknown).value(), at(&named).value()]);
    let outer = filter(&all, 1, &[at(&sold).value(), 0, at(&inner).value()]);
    let wanted = Wanted::new();
    assert!(wanted.read(at(&outer), &KINDS));
    assert_eq!((wanted.side.load(Relaxed), wanted.count.load(Relaxed)), (SOLD, 5));
    assert!(wanted.meets(at(&*offer(7, 0, 0x5000))));
    assert!(!wanted.meets(at(&*offer(0, 7, 0x5000))));
    assert!(!wanted.meets(at(&*offer(7, 8, 0x5000))));
    assert!(!wanted.meets(at(&*offer(7, 0, 0x6000))));
    assert!(!wanted.read(at(&unknown), &KINDS) && !wanted.read(Address::NULL, &KINDS));
}

/// Too many wares are left out, and the side alone is asked; the one before leaves nothing behind.
#[test]
fn a_long_list_of_wares_says_nothing() {
    let (all, ware, bought) = (table(0x10), table(0x20), table(0x40));
    let short = filter(&ware, 8, &[0x1000]);
    let many: Vec<usize> = (1..=WARES + 1).map(|i| i << 12).collect();
    let long = filter(&ware, 8, &many);
    let bought = filter(&bought, 1, &[]);
    let wanted = Wanted::new();
    assert!(wanted.read(at(&short), &KINDS));
    assert!(!wanted.meets(at(&*offer(7, 0, 0x9_0000))));
    let both = filter(&all, 1, &[at(&long).value(), at(&bought).value()]);
    assert!(wanted.read(at(&both), &KINDS));
    assert!(wanted.meets(at(&*offer(0, 7, 0x9_0000))) && !wanted.meets(at(&*offer(7, 0, 0x9_0000))));
}

/// Both lists of a container are looked through; empty numbers and numbers that name nothing are passed over.
#[test]
fn a_container_is_known_by_its_offers() {
    let ware = table(0x20);
    let named = filter(&ware, 8, &[0x2000]);
    let wanted = Wanted::new();
    assert!(wanted.read(at(&named), &KINDS));
    let offers = [offer(7, 0, 0x1000), offer(7, 0, 0x2000)];
    let find = |number: u64| offers.get(number as usize - 1).map_or(Address::NULL, |offer| at(&**offer));
    let mut container = vec![0usize; 0x930 / 8];
    let mut lists = |kept: &[u64], made: &[u64]| {
        for (list, numbers) in OFFER_LISTS.into_iter().zip([kept, made]) {
            container[list / 8] = at(numbers).value();
            container[list / 8 + 1] = at(numbers).value() + 8 * numbers.len();
        }
        wanted.offered_by(at(&container[..]), find)
    };
    assert_eq!(lists(&[], &[]), (false, 0));
    assert_eq!(lists(&[0, 1, 9], &[1]), (false, 3));
    assert_eq!(lists(&[1], &[0, 2, 1]), (true, 2));
    assert_eq!(lists(&[2, 1], &[]), (true, 1));
}
