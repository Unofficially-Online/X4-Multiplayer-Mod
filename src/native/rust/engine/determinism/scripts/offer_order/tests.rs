//! Offers put in order, without X4: made-up trades, wares and a made-up tree.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use x4::data::{std_string, ware};

use super::*;

/// Words of a made-up trade.
const TRADE_WORDS: usize = 12;
/// Bytes of a made-up ware.
const WARE_BYTES: usize = ware::ID + 0x20;

/// Eight bytes at a time, so that every word lies where X4 has it.
fn put(bytes: &mut [u64], at: usize, value: u64) {
    bytes[at / 8] = value;
}

/// A ware with the ID `id`, which fits into the string itself.
fn ware_of(id: &[u8]) -> Box<[u64; WARE_BYTES / 8]> {
    let mut words = [0u64; WARE_BYTES / 8];
    let mut text = [0u8; 16];
    text[..id.len()].copy_from_slice(id);
    let half = |from: usize| u64::from_le_bytes(text[from..from + 8].try_into().unwrap());
    put(&mut words, ware::ID, half(0));
    put(&mut words, ware::ID + 8, half(8));
    put(&mut words, ware::ID + std_string::SIZE, id.len() as u64);
    put(&mut words, ware::ID + std_string::CAPACITY, 15);
    Box::new(words)
}

/// A trade of `station` as X4 hides it: seller or buyer, the ware, its price, both amounts.
fn trade_of(
    station: u64,
    buys: bool,
    ware: Address,
    price: u64,
    [own, others]: [u32; 2],
) -> Box<[u64; TRADE_WORDS]> {
    let mut words = Box::new([0u64; TRADE_WORDS]);
    let hidden = ware.value() as u64 ^ words.as_ptr() as u64;
    let hide = |amount: u32| u64::from(amount ^ hidden as u32 & HIDES);
    put(&mut *words, trade::PARTIES + if buys { 8 } else { 0 }, station);
    put(&mut *words, trade::proposed::WARE, hidden);
    put(&mut *words, trade::proposed::WARE + 8, price ^ hidden);
    put(&mut *words, trade::proposed::AMOUNT, hide(others));
    put(&mut *words, OWN_AMOUNT, hide(own));
    words
}

/// Where `it` stands.
fn at<T>(it: &T) -> Address {
    Address::new(core::ptr::from_ref(it) as usize)
}

/// An offer of `ware` that buys, needed `need`, under `number`.
fn entry(need: f32, ware: u32, number: u64) -> Entry {
    let rank = Rank { is_gone: false, station: 7, buys: true, ware, price: 100, amounts: [5, 5] };
    Entry { need: Value { kind: 3, pad: 0, payload: need.to_bits().into() }, rank, number }
}

/// The words of a trade are read as X4 hides them; a seller comes before a buyer, a trade that is gone behind all.
#[test]
fn a_trade_is_read() {
    let ore = ware_of(b"ore");
    let key_of = |runtime: u64| runtime + 1000;
    let buying = trade_of(5, true, at(&*ore), 777, [30, 20]);
    let read = rank(at(&*buying), key_of);
    assert!(!read.is_gone && read.buys);
    assert_eq!((read.station, read.price, read.amounts), (1005, 777, [30, 20]));
    assert_eq!(Some(read.ware), wares::key_of(at(&*ore)));
    let selling = rank(at(&*trade_of(5, false, at(&*ore), 777, [30, 20])), key_of);
    assert!(!selling.buys && selling < read && selling.sum() != read.sum());
    assert_eq!(rank(Address::NULL, key_of), Rank::GONE);
    assert!(read < Rank::GONE);
}

/// Two PCs whose offers have other numbers list them alike; by the numbers they would not.
#[test]
fn the_order_does_not_hang_on_the_numbers() {
    let listed = |numbers: [u64; 4]| {
        let mut entries: Vec<Entry> =
            [30, 10, 40, 20].iter().zip(numbers).map(|(&ware, number)| entry(1.5, ware, number)).collect();
        entries.sort_unstable_by_key(|entry| entry.number); // as X4's tree has them
        let by_number: Vec<u32> = entries.iter().map(|entry| entry.rank.ware).collect();
        entries.sort_unstable_by_key(|entry| (entry.rank, entry.number));
        (by_number, entries.iter().map(|entry| entry.rank.ware).collect::<Vec<u32>>())
    };
    let (here, ours_here) = listed([1, 2, 3, 4]);
    let (there, ours_there) = listed([4, 2, 3, 1]);
    assert_ne!(here, there);
    assert_eq!(ours_here, ours_there);
    assert_eq!(ours_here, [10, 20, 30, 40]);
}

/// Equal needs are counted and the first are named; unequal needs, and offers alike in all that PCs know, are not.
#[test]
fn equal_needs_are_counted() {
    let mut apart = [entry(1.0, 10, 2), entry(0.5, 20, 1)];
    assert_eq!(ties(&mut apart), (0, 0, None));
    let mut alike = [entry(1.5, 20, 9), entry(1.5, 10, 3), entry(0.5, 5, 1)];
    assert_eq!(ties(&mut alike), (1, 0, Some([7, 10, 20])));
    let mut even = [entry(1.5, 10, 3), entry(1.5, 10, 9)];
    assert_eq!(ties(&mut even), (0, 1, None));
}

/// The sum of X4's own order is unlike only where the numbers turn two equal needs.
#[test]
fn the_numbers_show_in_x4s_own_order() {
    let sum = |needs: [f32; 3], numbers: [u64; 3]| {
        let mut entries = [0, 1, 2].map(|n| entry(needs[n], 10 + n as u32, numbers[n]));
        as_x4_would(0, &mut entries)
    };
    let tied = [1.5, 1.5, 0.5];
    assert_eq!(sum(tied, [1, 2, 3]), sum(tied, [4, 9, 2]), "other numbers, the same order");
    assert_ne!(sum(tied, [1, 2, 3]), sum(tied, [2, 1, 3]), "two equal needs the other way round");
    assert_eq!(sum([1.5, 1.0, 0.5], [1, 2, 3]), sum([1.5, 1.0, 0.5], [3, 2, 1]), "nothing equal");
}

/// Words of a node.
const NODE_WORDS: usize = (VALUE + size_of::<Value>()) / 8;

/// A tree is walked as X4 walks it, and its values come to the right keys; other keys than the tree's are refused.
#[test]
fn a_table_is_walked() {
    // 4 above 2 and 6, 2 above 1 and 3: node n has the key n and the value 10 * n
    let mut nodes = [[0u64; NODE_WORDS]; 7];
    let place = |nodes: &[[u64; NODE_WORDS]; 7], n: usize| nodes[n].as_ptr() as u64;
    for (n, above, left, right) in [(4, 0, 2, 6), (2, 4, 1, 3), (6, 4, 0, 0), (1, 2, 0, 0), (3, 2, 0, 0)] {
        let below = |n: usize| if n == 0 { 0 } else { place(&nodes, n) };
        let [up, left, right] = [place(&nodes, above), below(left), below(right)];
        let node = &mut nodes[n];
        put(node, ABOVE, up);
        put(node, LEFT, left);
        put(node, RIGHT, right);
        put(node, KEY, OFFER as u64);
        put(node, KEY + 8, n as u64);
        put(node, VALUE, 3 | 0xdead << 32);
        put(node, VALUE + 8, 10 * n as u64);
    }
    // the tree itself: the topmost node on its left side, the first node
    let (root, first) = (place(&nodes, 4), place(&nodes, 1));
    put(&mut nodes[0], LEFT, root);
    put(&mut nodes[0], FIRST, first);
    let key = |payload: u64| Value { kind: OFFER, pad: 0, payload };
    let keys = [1, 2, 3, 4, 6].map(key);
    let tree = at(&nodes[0]);
    let mut entries = [Entry::NONE; 5];
    assert!(look(&keys, tree, |_| Rank::GONE, &mut entries));
    assert_eq!(
        entries.map(|entry| (entry.number, entry.need.payload)),
        [(1, 10), (2, 20), (3, 30), (4, 40), (6, 60)]
    );
    assert!(entries.iter().all(|entry| entry.need.kind == 3 && entry.need.pad == 0));
    assert!(!look(&[1, 2, 4, 3, 6].map(key), tree, |_| Rank::GONE, &mut entries));
    let mut longer = [Entry::NONE; 6];
    assert!(!look(&[1, 2, 3, 4, 6, 7].map(key), tree, |_| Rank::GONE, &mut longer));
}
