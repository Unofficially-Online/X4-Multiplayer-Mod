//! What is told of a task a script gives a yard, and the tables X4's action reads it from.
extern crate std;
use std::{boxed::Box, vec::Vec};

use x4::Address;

use super::commands::Runs;
use super::gives::{
    Carried, End, Fate, Given, Heard, Table, Ware, Wares, amount, belongs_to, does, end_of, nodes, parts,
    takes_apart,
};
use super::records::{DOORS, GIVEN, OVER, Queue, Record, WARES};
use super::stores::{Thing, told};
use super::{Decides, lacks};

/// A ship and its yard.
const GAVE: Given = Given {
    ship: 0x55,
    yard: 0x66,
    price: [8, 0x40b3_8800_0000_0000],
    how: [true, false],
    is_apart: false,
    whose: 0x77,
};

/// `count` wares, the first `first` of them in the first table.
fn wares(first: usize, count: usize) -> Wares {
    let mut own = Wares::new();
    for i in 0..count {
        own.add(i >= first, Ware { name: 1 << 63 | i as u64 + 1, amount: 10 * i as u32 }).expect("room");
    }
    own
}

/// What a ship carries comes back as it was told, however many records it takes, once, and for that ship alone.
#[test]
fn what_a_ship_carries_is_heard() {
    let own: Vec<_> =
        (1..=7).map(|i| Thing { name: 1 << 63 | i, all: 10 * i as u32, out: i as u32 }).collect();
    let slot = Carried::new();
    told(0x55, &own, false).for_each(|numbers| slot.hear(&numbers));
    assert_eq!(slot.take(0x55).expect("it was told").all(), own);
    assert!(slot.take(0x55).is_none(), "the next task has its own");
    told(0x55, &own[..2], false).for_each(|numbers| slot.hear(&numbers));
    assert_eq!(slot.take(0x55).expect("told anew").all(), &own[..2], "nothing is left of the last one");
    told(0x55, &[], false).for_each(|numbers| slot.hear(&numbers));
    assert!(slot.take(0x55).expect("it carries nothing").all().is_empty());
    told(0x55, &own, false).for_each(|numbers| slot.hear(&numbers));
    assert!(slot.take(0x56).is_none(), "another ship");
    told(0x55, &own, false).skip(1).for_each(|numbers| slot.hear(&numbers));
    assert!(slot.take(0x55).is_none(), "the first record is missing");
}

/// The task comes back as it was told, beside the ship and the yard nothing in it is an object's key, and it is not
/// taken for a PC that lacks something.
#[test]
fn a_task_is_read_as_it_was_told() {
    for how in [[true, false], [false, true], [false, false]] {
        let own = Given { how, ..GAVE };
        let told = own.told([7, 25], 1005).expect("it can be told");
        assert_eq!(Given::of(&told), (own, [7, 25], 1005));
        assert!(told[2..].iter().all(|&number| number == 0 || number >> 63 == 1));
        assert!(!lacks::is_lacking(&told) && lacks::is_lacking(&lacks::lacking(&told)));
    }
    // For a faction with any hash, and for none.
    for whose in [0, 1, 0x7fff_ffff_ffff_ffff, 1 << 63, u64::MAX] {
        let own = Given { is_apart: whose & 1 == 0, whose, price: [0, 0], ..GAVE };
        let told = own.told([0; 2], 1005).expect("it can be told");
        assert_eq!(Given::of(&told), (own, [0; 2], 1005), "{whose:x}");
        assert!(told[2..].iter().all(|&number| number == 0 || number >> 63 == 1));
        assert!(!lacks::is_lacking(&told) && lacks::is_lacking(&lacks::lacking(&told)));
    }
    // Only that ship, and only when it is that task: missiles for it are no reason to tell it no more.
    let apart = Given { is_apart: true, ..GAVE }.told([0; 2], 1005).expect("it can be told");
    let wares = GAVE.told([1, 0], 1005).expect("it can be told");
    assert_eq!(
        [(&apart, 0x55), (&apart, 0x56), (&wares, 0x55)].map(|(own, ship)| takes_apart(own, ship)),
        [true, false, false]
    );
    for price in [[0x58, 1], [8, (-1.0f64).to_bits()]] {
        assert_eq!(Given { price, ..GAVE }.told([0, 0], 1), None);
    }
}

/// Whoever ends a ship's order, the task it is about goes on all PCs in one step: one PC tells it, or all do, or X4 takes it
/// back where every PC ends the order alike.
#[test]
fn a_task_ends_everywhere_in_one_step() {
    let of_all = |lies: [Option<Decides>; 3]| lies.map(|lies| end_of(Runs::Everyone, lies));
    let owners = [Decides::Here, Decides::Elsewhere, Decides::Elsewhere].map(Some);
    assert_eq!(of_all(owners), [End::Told, End::Left, End::Left]);
    assert_eq!(of_all([Some(Decides::Everyone); 3]), [End::X4s; 3]);
    assert_eq!(of_all([None; 3]), [End::Told; 3]);
    for lies in [None, Some(Decides::Here), Some(Decides::Elsewhere), Some(Decides::Everyone)] {
        assert_eq!((end_of(Runs::Here, lies), end_of(Runs::Elsewhere, lies)), (End::Told, End::Left));
    }
}

/// The wares go in records of three and come back in the same tables, in the same order.
#[test]
fn wares_arrive_in_their_order() {
    let heard = Heard::new();
    for (first, count) in [(0, 0), (1, 1), (0, 2), (3, 3), (2, 7), (32, 32)] {
        let own = wares(first, count);
        let told: Vec<_> = parts(GAVE.ship, &own).collect();
        assert_eq!(told.len(), count.div_ceil(3));
        for numbers in &told {
            heard.hear(numbers);
        }
        if count > 0 {
            assert_eq!(heard.take(GAVE.ship, own.counts), Some(own));
        }
        assert_eq!(heard.take(GAVE.ship, [1, 0]), None, "they are taken once");
    }
    assert_eq!(wares(9, 32).add(true, Ware::default()), None);
    // A ship that is taken apart comes without a record of wares, and leaves those of another task where they are.
    let recycles = Given { is_apart: true, ship: 0x77, ..GAVE };
    assert_eq!((heard.with(&GAVE, [0; 2]), heard.with(&recycles, [0; 2])), (None, Some(Wares::new())));
    parts(GAVE.ship, &wares(1, 1)).for_each(|numbers| heard.hear(&numbers));
    assert_eq!(heard.with(&recycles, [0; 2]), Some(Wares::new()));
    assert_eq!(heard.with(&GAVE, [1, 0]), Some(wares(1, 1)));
}

/// Without one of its records, or for another ship, nobody gives a task.
#[test]
fn half_a_task_is_none() {
    let own = wares(4, 7);
    let told: Vec<_> = parts(GAVE.ship, &own).collect();
    for lost in 0..told.len() {
        let heard = Heard::new();
        for (_, numbers) in told.iter().enumerate().filter(|part| part.0 != lost) {
            heard.hear(numbers);
        }
        assert_eq!(heard.take(GAVE.ship, own.counts), None);
    }
    let heard = Heard::new();
    told.iter().for_each(|numbers| heard.hear(numbers));
    assert_eq!(heard.take(GAVE.yard, own.counts), None);
}

/// X4 goes through a table of ours in the order the wares were told, and through its own from left to right.
#[test]
fn a_table_is_read_in_order() {
    let read = |table: Address| {
        nodes(table)
            .map(|at| [0x20, 0x28, 0x30, 0x38].map(|part| at.offset(part).load_plain::<u64>()))
            .collect::<Vec<_>>()
    };
    for count in [0, 1, 2, 32] {
        let own = (1..=count).map(|i| (Address::new(i * 0x100), i as u32 * 5)).collect::<Vec<_>>();
        let mut table = Table::new();
        let at = table.hold(own.iter().copied());
        assert_eq!((at.value() & 15, at.load_plain::<u32>()), (0, 1));
        let there: Vec<_> = (1..=count as u64).map(|i| [0x47, i * 0x100, 1, i * 5]).collect();
        assert_eq!(read(at), there);
    }
    // 4 above 2 above 1 and 3: each with its parent, its left and its right; the anchor's are the root.
    let mut head = [0u64; 10];
    let mut tree = [[0u64; 8]; 5];
    let own = Address::new(head.as_mut_ptr().expose_provenance());
    let all = Address::new(tree.as_mut_ptr().expose_provenance());
    let node = |i: usize| if i == 0 { own.offset(0x20) } else { all.offset(i * 64) };
    let link = |i: usize| if i == 0 { Address::NULL } else { node(i) };
    for (i, above, left, right) in [(1, 2, 0, 0), (2, 4, 1, 3), (3, 2, 0, 0), (4, 0, 2, 0)] {
        node(i).store_plain::<[Address; 3]>([node(above), link(left), link(right)]);
    }
    own.offset(0x20).store_plain::<[Address; 2]>([node(4), node(4)]);
    own.offset(0x40).store_plain::<Address>(node(1));
    assert_eq!(nodes(own).collect::<Vec<_>>(), [1, 2, 3, 4].map(node));
}

/// A number of a table says how many as X4 reads it.
#[test]
fn an_amount_is_read_as_x4_does() {
    assert_eq!(amount(1, 0xffff_ffff_0000_0007), Some(7));
    assert_eq!(amount(4, u64::from(12.9f32.to_bits())), Some(12));
    assert_eq!(amount(9, 40.0f64.to_bits()), Some(40));
    assert!([0, 0xa, 0x47, 0x54, 0x58].iter().all(|&kind| amount(kind, 7).is_none()));
}

/// Both records have one door, and a ship whose task is told is on its way until that is done.
#[test]
fn a_told_ship_is_on_its_way() {
    for kind in [WARES, GIVEN, OVER] {
        assert_eq!(DOORS.iter().filter(|door| (door.first..=door.last).contains(&kind)).count(), 1);
    }
    let queue = Box::new(Queue::new());
    let part = parts(GAVE.ship, &wares(1, 1)).next().expect("one");
    assert!(queue.add(Record { kind: WARES, numbers: part }, 1) && !queue.has(GAVE.ship));
    let numbers = GAVE.told([1, 0], 1).expect("it can be told");
    assert!(queue.add(Record { kind: GIVEN, numbers }, 1) && queue.has(GAVE.ship) && queue.has(GAVE.yard));
}

/// A ship that is to be taken apart is never left waiting for an order: when the record gave it none, whatever old task about it
/// the yard has, it is sent off, once. One that lacks missiles is never sent off.
#[test]
fn a_ship_without_an_order_is_sent_off() {
    let mut sent = 0;
    assert_eq!(does(true, true, || true, || sent += 1), Fate::Done);
    assert_eq!([true, false].map(|gives| does(true, false, || gives, || sent += 1)), [Fate::Done; 2]);
    assert_eq!(sent, 0);
    assert_eq!(does(true, true, || false, || sent += 1), Fate::SentOff);
    assert_eq!(sent, 1);
}

/// A player claims it between the owner's word and the record: no yard gets a task about it, and nobody sends it off.
#[test]
fn a_claimed_ship_is_left_alone() {
    let mut ship = std::vec![0_usize; 0x1000];
    let at = Address::new(ship.as_mut_ptr().expose_provenance());
    let owner = at.offset(x4::data::object::TRUE_OWNER);
    let [faction, player] = [0x10_000, 0x20_000].map(Address::new);
    owner.store_plain::<Address>(faction);
    assert!(belongs_to(at, faction));
    owner.store_plain::<Address>(player);
    let is_theirs = belongs_to(at, faction);
    for is_apart in [true, false] {
        let fate = does(is_theirs, is_apart, || panic!("a task"), || panic!("sent off"));
        assert_eq!(fate, Fate::LeftAlone);
    }
}
