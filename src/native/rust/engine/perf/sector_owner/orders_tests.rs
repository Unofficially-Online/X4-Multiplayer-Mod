//! A ship's orders from the owner to another PC, whose queue is an older one, in memory laid out as X4's.
extern crate std;

use std::borrow::ToOwned;
use std::cell::{Cell as Local, RefCell};
use std::vec;
use std::vec::Vec;

use x4::{Address, Cell};

use super::called_off::Kind;
use super::events_tests::{THERE, a_table, stays, string};
use super::lent;
use super::numbers::{OWN_FIRST, OWN_NEXT};
use super::orders::{self, Called, X4};
use super::points;
use super::trade::Course;
use super::values::{Maker, Reader, VALUE, Writer, letters};

/// Bytes from a ship to its queue, the index of the order at work, that of the first one done again and again, the default and
/// the planned one.
pub(super) const QUEUE: usize = 0x4b0;
/// The lines of its orders that failed, behind the queue.
const LINES: usize = QUEUE + 0x18;
/// See `QUEUE`.
const CURRENT: usize = 0x4e0;
/// See `QUEUE`.
const LOOP: usize = 0x4e8;
/// See `QUEUE`.
pub(super) const DEFAULT: usize = 0x4f8;
/// See `QUEUE`.
const PLANNED: usize = 0x500;
/// No order is done again and again.
const NEVER: u64 = u64::MAX;

/// Bytes from an order to its number, its state, its four marks behind that, what says that it failed, its trade and its
/// build.
pub(super) const NUMBER: usize = 8;
/// See `NUMBER`.
pub(super) const STATE: usize = 0x20;
/// See `STATE`.
pub(super) const TURNS: usize = 0x25;
/// See `STATE`.
const FAILED: usize = 0x27;
/// See `STATE`.
const MARKS: usize = 0x28;
/// See `STATE`.
pub(super) const TRADE: usize = 0x60;
/// See `STATE`.
const BUILD: usize = 0x68;
/// Its point: whose, four words with the number in the third; and behind that how far it is.
const POINT: usize = 0x38;

/// A trade both PCs know, by the number it has on both.
const DEAL: u64 = 0x3_0000_0007;
/// One that is not made on the other PC yet.
const EARLY: u64 = 0x3_0000_0009;

/// One whose goods move.
const RUNNING: u64 = 0x3_0000_000b;
/// One whose goods have come.
const OVER: u64 = 0x3_0000_000d;

/// Orders `REMOVE` was asked to take away that said they were about something.
static ABOUT: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

std::thread_local! {
    /// The number the next order is to have, and the next free one.
    static NEXT: [Local<u64>; 2] = const { [Local::new(0), Local::new(500)] };
    /// The numbers that stand.
    static STAND: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    /// The numbers of orders that have ended here and go on (`numbers::waits`).
    static WAITS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    /// The orders X4 told everybody were called off.
    static CALLED_OFF: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    /// The trades that ended with an order that went.
    static GONE: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    /// What the orders made were called by their owner, each behind the number it got.
    static CALLED: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
}

/// The number an order X4 makes now gets, as `numbers` has it.
fn new_number() -> u64 {
    NEXT.with(|[next, free]| match next.replace(0) {
        0 => free.replace(free.get() + 1),
        OWN_NEXT => u64::from(OWN_FIRST),
        own => {
            STAND.with_borrow_mut(|stand| stand.retain(|&other| other != own));
            own
        }
    })
}

/// An order `name` in `state` with these parameters.
pub(super) fn order(name: &str, state: u32, parameters: &[[u64; 2]]) -> Address {
    let definition = stays(&string(name));
    let first = stays(parameters.as_flattened()).value() as u64;
    let vector = stays(&[first, first + (parameters.len() * VALUE) as u64, 0]);
    let own = stays(&[0; 15]);
    own.offset(0x10).store_plain::<Address>(definition);
    own.offset(STATE).store_plain::<u32>(state);
    own.offset(0x58).store_plain::<Address>(vector);
    own
}

/// A ship with these orders, `last` when it has none left.
pub(super) fn ship(queue: &[Address], last: Option<Address>) -> Address {
    let own = stays(&[0; 0x510 / 8]);
    let list: Vec<u64> = queue.iter().map(|order| order.value() as u64).chain(vec![0; 16]).collect();
    let first = stays(&list).value() as u64;
    let end = first + queue.len() as u64 * 8;
    own.offset(QUEUE).store_plain::<[u64; 3]>([first, end, end + 128]);
    own.offset(LOOP).store_plain::<u64>(NEVER);
    own.offset(DEFAULT).store_plain::<Address>(last.unwrap_or(Address::NULL));
    own
}

/// X4's new order: one parameter more than X4's own first ones is missing, the first says 1.
extern "C" fn create(ship: Address, name: *const Called, whither: u32, _: u8) -> Address {
    assert!(name.addr().is_multiple_of(16), "X4 crashes here");
    const { assert!(align_of::<Called>() == 16) };
    let [at, length] = Address::new(name.addr()).load_plain::<[usize; 2]>();
    let name: Vec<u8> = (0..length).map(|i| Address::new(at).offset(i).load_plain::<u8>()).collect();
    if name == b"NobodyKnows" {
        return Address::NULL;
    }
    let made = order(core::str::from_utf8(&name).expect("a name"), 3, &[[1, 1], [1, 2], [1, 3]]);
    made.offset(NUMBER).store_plain::<u64>(new_number());
    if whither == 3 {
        ship.offset(PLANNED).store_plain::<Address>(made);
    } else {
        let end = ship.offset(QUEUE + 8).load_plain::<Address>();
        end.store_plain::<Address>(made);
        ship.offset(QUEUE + 8).store_plain::<Address>(end.offset(8));
    }
    made
}

/// An order goes: X4 would end what it is about.
fn gone(order: Address) {
    if [TRADE, BUILD].iter().any(|&at| order.offset(at).load_plain::<u64>() != 0) {
        ABOUT.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    }
}

/// X4 takes the queue away, but for an order at a critical point, and tells of those that were at work.
extern "C" fn remove_all(ship: Address, _: u8, _: u8) -> u64 {
    let state = |order: &Address| order.offset(STATE).load_plain::<u32>();
    let numbers = orders::queue(ship).filter(|order| state(order) > 4);
    CALLED_OFF
        .with_borrow_mut(|told| told.extend(numbers.map(|order| order.offset(NUMBER).load_plain::<u64>())));
    let stay: Vec<_> = orders::queue(ship).filter(|order| state(order) == 6).collect();
    orders::queue(ship).filter(|order| state(order) != 6).for_each(gone);
    let first = ship.offset(QUEUE).load_plain::<Address>();
    stay.iter().enumerate().for_each(|(i, &order)| first.offset(i * 8).store_plain::<Address>(order));
    ship.offset(QUEUE + 8).store_plain::<Address>(first.offset(stay.len() * 8));
    1
}

/// X4 takes one order away: the default one, or the last of the queue.
extern "C" fn remove(ship: Address, order: Address, _: u8, _: u64, _: u32) -> u64 {
    gone(order);
    if ship.offset(DEFAULT).load_plain::<Address>() == order {
        ship.offset(DEFAULT).store_plain::<Address>(Address::NULL);
    } else {
        assert_eq!(orders::queue(ship).last(), Some(order));
        let end = ship.offset(QUEUE + 8).load_plain::<u64>();
        ship.offset(QUEUE + 8).store_plain::<u64>(end - 8);
    }
    1
}

/// X4's vector of values, longer: those that were there stay.
extern "C" fn resize(vector: Address, count: usize) {
    let [first, end] = vector.load_plain::<[usize; 2]>();
    let mut words: Vec<u64> =
        (0..(end - first) / 8).map(|i| Address::new(first).offset(i * 8).load_plain()).collect();
    words.resize(count * 2, 0);
    let first = stays(&words).value();
    vector.store_plain::<[usize; 2]>([first, first + count * VALUE]);
}

/// A counted value is let go.
extern "C" fn release(_: Address) {}

/// X4's point for an order: it says no to one that is at work.
extern "C" fn point(order: Address, point: *const [u32; 4], _: u8) -> u8 {
    assert!(order.offset(STATE).load_plain::<u32>() < 5, "X4 would begin it anew");
    order.offset(POINT).store_plain::<[u32; 4]>(Address::new(point.addr()).load_plain());
    1
}

/// The other PC.
pub(super) const OTHER: X4 = X4 {
    maker: Maker { resize, ..THERE },
    create,
    remove_all,
    remove,
    release,
    point,
    key: |_| None,
    trade: |name| (name != EARLY).then_some(name),
    course,
    end: |_, deal| GONE.with_borrow_mut(|gone| gone.push(deal)),
    stand: |number| {
        STAND.with_borrow_mut(|stand| stand.push(number));
        true
    },
    waits: |number| {
        let waits = WAITS.with_borrow(|waits| waits.contains(&number));
        if waits {
            STAND.with_borrow_mut(|stand| stand.push(number));
        }
        waits
    },
    name_next: |next| NEXT.with(|[own, _]| own.set(next)),
    named: || {
        let left = NEXT.with(|[own, _]| own.replace(0));
        STAND.with_borrow_mut(|stand| stand.retain(|&other| other != left));
    },
    nameless: orders::name_nameless,
    called: |number, name| CALLED.with_borrow_mut(|called| called.push((number, name))),
};

/// The words the owner writes for `ship`; no other PC has an object of its.
fn sent(ship: Address) -> Vec<u8> {
    sent_with(ship, |_| None)
}

/// The words the owner writes for `ship`; `key` gives an object its name.
fn sent_with(ship: Address, key: fn(u64) -> Option<u64>) -> Vec<u8> {
    let room = [const { Cell::new(0) }; 512];
    let mut to = Writer::new(&room, key, |_| ());
    orders::write(ship, &mut to, course).expect("orders");
    room[..to.end().expect("room")].iter().flat_map(|word| word.get().to_le_bytes()).collect()
}

/// How far a deal has come: two that run, one whose goods have come, and the others are promised.
fn course(deal: u64) -> Course {
    match deal {
        RUNNING => Course::UnderWay,
        OVER => Course::Done,
        _ => Course::Promised,
    }
}

/// The name, state, turns and marks, trade, build and parameters of `order`.
pub(super) fn seen(order: Address) -> (Vec<u8>, u32, [u8; 2], u32, [u64; 2], Vec<[u64; 2]>) {
    let name = letters(order.offset(0x10).load_plain::<Address>(), 0).expect("a name").bytes().to_owned();
    let [first, end] = order.offset(0x58).load_plain::<Address>().load_plain::<[usize; 2]>();
    let values = (first..end).step_by(VALUE).map(|at| Address::new(at).load_plain::<[u64; 2]>()).collect();
    (
        name,
        order.offset(STATE).load_plain(),
        order.offset(TURNS).load_plain(),
        order.offset(MARKS).load_plain(),
        [TRADE, BUILD].map(|at| order.offset(at).load_plain()),
        values,
    )
}

/// An order has the point a player gave it again when it is made anew, and it has still to come there. The point of a script of X4's
/// does not go with it.
#[test]
fn a_players_point_goes_with_its_order() {
    let with = |whose: u64, number: u64| {
        let own = order("Wait", 5, &[[1, 7]]);
        own.offset(POINT).store_plain::<[u64; 3]>([whose, number, 3]);
        own
    };
    let owners = ship(&[with(0, 4), with(0x1230, 0), with(0, 0)], None);
    let other = ship(&[], None);
    OTHER.anew(other, &mut Reader(&sent(owners))).expect("orders");
    let points: Vec<[u64; 3]> = orders::queue(other).map(|own| own.offset(POINT).load_plain()).collect();
    assert_eq!(points, [[0, 4, 0], [0; 3], [0; 3]]);
}

/// A ship's orders are made anew from the count before to the count behind, or until nobody waits for that any more: so long no point
/// of theirs is full.
#[test]
fn points_wait_while_orders_are_made_anew() {
    let own = ship(&[], None);
    let had = points::had(own);
    assert!(points::are_anew());
    points::has_here(own, had);
    assert!(!points::are_anew());
    drop(points::had(own));
    assert!(!points::are_anew());
}

/// A trader at its critical point whose goods move, or have come, begins with its next order on every PC, and the deal is not
/// ended with the order. So does one whose deal has ended already, which X4 lets stand without it. Before that point, with a
/// deal that is only promised or with another order nothing changes.
#[test]
fn a_running_deal_goes_on_without_its_order() {
    let about = |name: &str, state: u32, deal: u64| {
        let own = order(name, state, &[[0xb, deal]]);
        own.offset(TRADE).store_plain::<u64>(deal);
        own
    };
    let next = || about("TradePerform", 3, DEAL);
    let left = |first: Address, current: u64| {
        let ship = ship(&[first, next()], None);
        ship.offset(CURRENT).store_plain::<u64>(current);
        let before = ABOUT.load(core::sync::atomic::Ordering::Relaxed);
        let words = sent(ship);
        assert_eq!(OTHER.anew(ship, &mut Reader(&words)), Some(()));
        assert_eq!(ABOUT.load(core::sync::atomic::Ordering::Relaxed), before, "X4 would call the deal off");
        assert_eq!(ship.offset(CURRENT).load_plain::<u64>(), 0);
        (orders::queue(ship).count(), GONE.take())
    };
    // Goods that have come: X4 left the deal to its order, so it ends with it, booking and all.
    for (deal, ended) in [(RUNNING, vec![]), (OVER, vec![OVER])] {
        for current in [0, 1] {
            assert_eq!(left(about("TradePerform", 6, deal), current), (1, ended.clone()));
        }
        for (name, state) in [("TradePerform", 5), ("TradeExchange", 6)] {
            assert_eq!(left(about(name, state, deal), 0).0, 2);
        }
    }
    assert_eq!(left(about("TradePerform", 6, DEAL), 0), (2, vec![]));
    for (name, state, orders) in [("TradePerform", 6, 1), ("TradePerform", 5, 2), ("Undock", 6, 2)] {
        let without = about(name, state, OVER);
        without.offset(TRADE).store_plain::<u64>(0);
        assert_eq!(left(without, 0), (orders, vec![]));
    }
}

/// THE FAULT (s4-0557b-25-ring, 9,255): the goods of a trader began to move while the list of its orders was on its way. The order
/// that bought them stood in the list and was made again, with a deal one PC had just ended and the other had not. It is done:
/// every PC begins with the sale, whether its copy of the ship had that order or not, and only one that had asks for the end of
/// the deal. A deal that is still promised is carried out as ever, and so is an order whose deal was called off before its point.
#[test]
fn an_order_whose_goods_moved_meanwhile_is_done() {
    let about = |state: u32, deal: u64| {
        let own = order("TradePerform", state, &[[0xb, deal]]);
        own.offset(TRADE).store_plain::<u64>(deal);
        own
    };
    let with = |state: u32, deal: u64| ship(&[about(state, deal), about(4, DEAL)], None);
    let now = |deal: u64| (deal != DEAL + 1).then(|| course(deal));
    let after = |own: Address, words: &[u8]| {
        let mut left = 0;
        GONE.take();
        let is_off = |order: Kind, deal| deal != 0 && orders::is_done(now(deal), order.is_critical);
        assert_eq!(OTHER.anew_without(own, &mut Reader(words), is_off, &mut left), Some(()));
        assert_eq!(own.offset(CURRENT).load_plain::<u64>(), 0);
        let deals: Vec<_> = orders::queue(own).map(|order| seen(order).4[0]).collect();
        (left, deals, GONE.take())
    };
    for (state, deal, is_left) in [
        (6, RUNNING, true),
        (6, OVER, true),
        (5, RUNNING, true),
        (5, OVER, true),
        (6, DEAL + 1, true),
        (5, DEAL + 1, false),
        (6, DEAL + 3, false),
    ] {
        let room = [const { Cell::new(0) }; 512];
        let mut to = Writer::new(&room, |_| None, |_| ());
        orders::write(with(state, deal), &mut to, |_| Course::Promised).expect("orders");
        let words: Vec<u8> =
            room[..to.end().expect("room")].iter().flat_map(|word| word.get().to_le_bytes()).collect();
        let made = if is_left { vec![DEAL] } else { vec![deal, DEAL] };
        let ended = if deal == OVER { vec![OVER] } else { vec![] };
        let left = u64::from(is_left);
        assert_eq!(after(with(6, deal), &words), (left, made.clone(), ended), "{state} {deal:x}");
        assert_eq!(after(ship(&[], None), &words), (left, made, vec![]), "{state} {deal:x}");
    }
}

/// The owner's ship trades, then waits; the other PC still has an older queue with a trade of its own in it. Afterwards
/// both have the same orders, and the old trade was not ended with its order.
#[test]
fn the_queue_is_the_owners() {
    let done = order("DockAndWait", 7, &[]);
    let table = a_table(true).value() as u64;
    let deal = order("TradePerform", 6, &[[1, 5], [0xb, DEAL], [0x58, table], [1, 8], [0xc, 12]]);
    deal.offset(TRADE).store_plain::<u64>(DEAL);
    deal.offset(BUILD).store_plain::<u64>(12);
    deal.offset(TURNS).store_plain::<[u8; 2]>([1, 0]);
    deal.offset(MARKS).store_plain::<u32>(0x0100_0001);
    let wait = order("Wait", 3, &[[7, 0.5f64.to_bits()]]);
    let last = order("TradeRoutine", 4, &[[1, 6], [0, 0]]);
    let owner = ship(&[done, deal, wait], Some(last));
    owner.offset(CURRENT).store_plain::<u64>(1);

    let old = order("TradePerform", 5, &[]);
    old.offset(TRADE).store_plain::<u64>(DEAL + 1);
    let planned = order("Patrol", 2, &[]);
    let other = ship(&[old], Some(order("MiningRoutine", 5, &[])));
    other.offset(PLANNED).store_plain::<Address>(planned);

    let words = sent(owner);
    NEXT.with(|[_, free]| free.set(500));
    assert_eq!(OTHER.anew(other, &mut Reader(&words)), Some(()));
    assert_eq!(old.offset(STATE).load_plain::<u32>(), 4);
    let queue: Vec<_> = orders::queue(other).map(seen).collect();
    // The table stays what X4 made it; the trade is this PC's number, the build task the one all have.
    let values = vec![[1, 5], [0xb, DEAL], [1, 3], [1, 8], [0xc, 12]];
    assert_eq!(queue[0], (b"TradePerform".to_vec(), 4, [1, 0], 0x0100_0001, [DEAL, 12], values));
    let values = vec![[7, 0.5f64.to_bits()], [1, 2], [1, 3]];
    assert_eq!(queue[1], (b"Wait".to_vec(), 3, [0, 0], 0, [0, 0], values));
    assert_eq!(queue.len(), 2);
    let default = seen(other.offset(DEFAULT).load_plain::<Address>());
    assert_eq!(
        (default.0, default.1, default.5),
        (b"TradeRoutine".to_vec(), 4, vec![[1, 6], [0, 0], [1, 3]])
    );
    assert_eq!(other.offset(PLANNED).load_plain::<Address>(), planned);
    // The order at work was the second of three; the first is not sent.
    assert_eq!([CURRENT, LOOP].map(|at| other.offset(at).load_plain::<u64>()), [0, NEVER]);

    // The owner makes its own anew the same way.
    NEXT.with(|[_, free]| free.set(500));
    assert_eq!(OTHER.anew(owner, &mut Reader(&words)), Some(()));
    assert_eq!(orders::queue(owner).map(seen).collect::<Vec<_>>(), queue);
    assert_eq!(sent(owner), sent(other));
    assert_eq!(ABOUT.load(core::sync::atomic::Ordering::Relaxed), 0);
}

/// A table with nothing in it is made anew as one, so that a script may ask what is in it; a full one stays what X4 made.
#[test]
fn an_empty_table_is_one_again() {
    let [empty, full] = [false, true].map(|is_full| a_table(is_full).value() as u64);
    let owner = ship(&[order("Repair", 3, &[[0x58, empty], [0x58, full]])], None);
    let other = ship(&[], None);
    assert_eq!(OTHER.anew(other, &mut Reader(&sent(owner))), Some(()));
    let values = seen(orders::queue(other).next().expect("an order")).5;
    let [kind, made] = values[0];
    assert_eq!((kind, values[1]), (0x58, [1, 2]));
    let made = Address::new(made as usize);
    assert_eq!(made.offset(0x40).load_plain::<Address>(), made.offset(0x20));
}

/// THE FAULT: a ship that lays mines has its faction's plan in its order, and behind a hand-over it had none, on every PC. A
/// table that was lent a ship goes by that ship's key, by the lowest when it was lent to two.
#[test]
fn a_plan_goes_with_the_order() {
    let [plan, strange] = [(); 2].map(|()| a_table(true).value() as u64);
    for ship in [9, 4, 6] {
        lent::lend(ship, Address::new(plan as usize));
    }
    assert_eq!(lent::name_of(Address::new(plan as usize)), Some(4));
    let owner = ship(&[order("Deploy", 3, &[[0x58, plan], [0x58, strange]])], None);
    let other = ship(&[], None);
    assert_eq!(OTHER.anew(other, &mut Reader(&sent(owner))), Some(()));
    let values = seen(orders::queue(other).next().expect("an order")).5;
    assert_eq!(values[..2], [[0x58, plan], [1, 2]]);
    assert_eq!(Address::new(plan as usize).load_plain::<u32>(), 1 + 3 + 1, "held by the new order too");
}

/// THE FAULT (board50-ways, 0550f): a ship's order to board had no boarding behind the opening of its sector, on every PC, and
/// it never let its pods go. The number of one that all PCs have goes with the order; one this PC alone has does not.
#[test]
fn an_order_to_board_keeps_its_boarding() {
    const BOARDING: u64 = 0x7_0000_0011;
    let mine = u64::from(OWN_FIRST) + 5;
    let before = orders::boardings();
    let owner = ship(&[order("Board", 3, &[[0xd, BOARDING], [0xd, mine], [0xd, 0]])], None);
    let other = ship(&[], None);
    assert_eq!(OTHER.anew(other, &mut Reader(&sent(owner))), Some(()));
    let values = seen(orders::queue(other).next().expect("an order")).5;
    assert_eq!(values[..3], [[0xd, BOARDING], [1, 2], [1, 3]]);
    assert_eq!(orders::boardings(), before + 1);
}

/// An order that failed has its mark on every PC when it is made anew, as its owner says, and no copy of its own word: X4 marks
/// it where the ship's script runs. The mark a line of this PC's list hangs on stays, for X4 takes the line away by it.
#[test]
fn an_order_that_failed_is_marked_so_on_every_pc() {
    let (recon, dock, wait) = (3 << 18 | 71, 3 << 18 | 72, 3 << 18 | 73);
    let with = |name: &str, number: u64, failed: u8| {
        let own = order(name, 4, &[]);
        own.offset(NUMBER).store_plain::<u64>(number);
        own.offset(FAILED).store_plain::<u8>(failed);
        own
    };
    let queue = |marks: [u8; 3]| {
        let own =
            [with("Recon", recon, marks[0]), with("Dock", dock, marks[1]), with("Wait", wait, marks[2])];
        ship(&own, None)
    };
    let (owner, other, listed) = (queue([1, 0, 0]), queue([0, 1, 0]), queue([0, 1, 1]));
    // A line of X4's: its number, and that of its order.
    let line = stays(&[0, 1, 0, dock, 0]);
    let first = stays(&[line.value() as u64]).value() as u64;
    listed.offset(LINES).store_plain::<[u64; 3]>([first, first + 8, first + 8]);

    let words = sent(owner);
    let marks = [owner, other, listed].map(|ship| {
        assert_eq!(OTHER.anew(ship, &mut Reader(&words)), Some(()));
        orders::queue(ship).map(|order| order.offset(FAILED).load_plain::<u8>()).collect::<Vec<_>>()
    });
    assert_eq!(marks, [vec![1, 0, 0], vec![1, 0, 0], vec![1, 1, 0]]);
}

/// A ship with a copy of its queue on two PCs, where another order is at work on each: the owner has gone on to the
/// second, which a mission waits for by its number; on the other PC the first one still is at a critical point. Nobody
/// hears on either that an order was called off, each keeps its number, and one the owner's script gave gets a new one.
#[test]
fn an_order_made_anew_is_the_same_order() {
    let with = |own: Address, number: u64| {
        own.offset(NUMBER).store_plain::<u64>(number);
        own
    };
    let numbers = |ship: Address| -> Vec<u64> {
        let last = ship.offset(DEFAULT).load_plain::<Address>();
        orders::queue(ship).chain([last]).map(|order| order.offset(NUMBER).load_plain::<u64>()).collect()
    };
    let (first, recon, last) = (1 << 18 | 70, 3 << 18 | 71, 72);
    let default = |state| Some(with(order("Patrol", state, &[]), last));
    let own = with(order("Wait", 3, &[]), u64::from(OWN_FIRST) + 5);
    let owner = ship(&[with(order("Recon", 6, &[]), recon), own], default(4));
    let other = ship(&[with(order("Dock", 6, &[]), first), with(order("Recon", 4, &[]), recon)], default(5));
    other
        .offset(QUEUE)
        .load_plain::<Address>()
        .offset(8)
        .load_plain::<Address>()
        .offset(FAILED)
        .store_plain::<u8>(1);

    let words = sent(owner);
    let made = [owner, other].map(|ship| {
        NEXT.with(|[_, free]| free.set(500));
        assert_eq!(OTHER.anew(ship, &mut Reader(&words)), Some(()));
        numbers(ship)
    });
    assert_eq!(made, [vec![recon, 500, last], vec![recon, 500, last]]);
    assert_eq!(CALLED_OFF.with_borrow(Vec::len), 0, "nobody hears of it");
    assert_eq!(STAND.with_borrow(Vec::len), 0, "no number is left without an order");
    let failed = |ship| orders::queue(ship).next().map(|order| order.offset(FAILED).load_plain::<u8>());
    assert_eq!([owner, other].map(failed), [Some(0), Some(0)], "its owner has it at work again");

    // The number the owner names is nobody's here: the order gets one of this PC's own, the shared list stays as it is.
    let without = ship(&[], default(4));
    NEXT.with(|[_, free]| free.set(500));
    assert_eq!(OTHER.anew(without, &mut Reader(&words)), Some(()));
    assert_eq!(numbers(without), [u64::from(OWN_FIRST), 500, last]);
    let mut out = [0; 256];
    let mut row = x4::Row::begin(&mut out);
    orders::unlike_fields(&mut row);
    let length = row.len();
    let text = std::string::String::from_utf8_lossy(&out[..length]).into_owned();
    assert!(text.contains(&std::format!(":{recon:x}")), "and the log names it: {text}");

    // They have ended here since the owner wrote them: they go on under the numbers all PCs know, as everywhere.
    WAITS.with_borrow_mut(|waits| waits.extend([recon, last]));
    let ended = ship(&[], None);
    NEXT.with(|[_, free]| free.set(500));
    assert_eq!(OTHER.anew(ended, &mut Reader(&words)), Some(()));
    assert_eq!((numbers(ended), STAND.with_borrow(Vec::len)), (vec![recon, 500, last], 0));
    WAITS.with_borrow_mut(Vec::clear);

    // X4 does not know the order: its number does not stay in use.
    let strange = ship(&[with(order("NobodyKnows", 4, &[]), first)], None);
    let words = sent(strange);
    assert_eq!(OTHER.anew(strange, &mut Reader(&words)), Some(()));
    assert_eq!((orders::queue(strange).count(), STAND.with_borrow(Vec::len)), (0, 0));
}

/// A docked trader: the order that flies there, the one that waits there and the trade name each other by their numbers. Made
/// anew each names the same order again, also one that gets another number, one that comes behind it and the default one.
/// What names an order of another ship keeps that number, if all PCs share it; one that only the owner has is not named.
#[test]
fn orders_name_each_other_again() {
    let with = |own: Address, number: u64| {
        own.offset(NUMBER).store_plain::<u64>(number);
        own
    };
    let (mine, deal, last, others) = (u64::from(OWN_FIRST) + 5, 3 << 18 | 71, 72, 9 << 18 | 1);
    let dock = with(order("DockAt", 4, &[[0x10, mine + 1], [0x10, deal], [0x10, last]]), mine);
    let waits = [[0x10, deal], [0x10, mine], [0x10, others], [0x10, mine + 9], [0x10, 0]];
    let wait = with(order("DockAndWait", 4, &waits), mine + 1);
    let trade = with(order("TradePerform", 4, &[[0xb, DEAL], [0xb, DEAL + 8], [0xb, EARLY]]), deal);
    trade.offset(TRADE).store_plain::<u64>(DEAL);
    let default = || Some(with(order("TradeRoutine", 4, &[]), last));
    let owner = ship(&[dock, wait, trade], default());
    let other = ship(&[with(order("TradePerform", 4, &[]), deal)], default());
    let words = sent(owner);
    for ship in [owner, other] {
        NEXT.with(|[_, free]| free.set(500));
        assert_eq!(OTHER.anew(ship, &mut Reader(&words)), Some(()));
        let made: Vec<_> = orders::queue(ship).map(|order| seen(order).5).collect();
        assert_eq!(made[0], [[0x10, 501], [0x10, deal], [0x10, last]]);
        assert_eq!(made[1], [[0x10, deal], [0x10, 500], [0x10, others], [0, 0], [0, 0]]);
        // Its own deal, another one, and one that is still on its way: that stays as X4 made it.
        assert_eq!(made[2], [[0xb, DEAL], [0xb, DEAL + 8], [1, 3]]);
    }
    assert_eq!(sent(owner), sent(other));

    // The trade is still on its way: nobody names it, and the others still name each other.
    let trade = with(order("TradePerform", 4, &[]), deal);
    trade.offset(TRADE).store_plain::<u64>(EARLY);
    let dock = with(order("DockAt", 4, &[[0x10, deal], [0x10, mine + 1]]), mine);
    let owner = ship(&[trade, dock, with(order("Wait", 3, &[]), mine + 1)], None);
    let other = ship(&[], None);
    NEXT.with(|[_, free]| free.set(500));
    assert_eq!(OTHER.anew(other, &mut Reader(&sent(owner))), Some(()));
    let made: Vec<_> = orders::queue(other).map(seen).collect();
    let numbers: Vec<u64> = orders::queue(other).map(|order| order.offset(NUMBER).load_plain()).collect();
    assert_eq!((made.len(), &made[0].5[..2]), (2, &[[1, 1], [0x10, numbers[1]]][..]));
}

/// Two PCs loaded the same save: behind a short number stands what was in each one's memory. They tell the same, and long
/// ones stay whole.
#[test]
fn what_stands_behind_a_short_number_is_not_told() {
    let with = |rest: u64| {
        let short = [1, 4, 5, 6, 0x15, 0x46].map(|kind| [kind, rest << 32 | 7]);
        sent(ship(&[order("Wait", 3, &short)], None))
    };
    assert_eq!(with(0), with(0xdead_beef));
    let long =
        |number: u64| sent(ship(&[order("Wait", 3, &[2, 3, 7, 8, 9].map(|kind| [kind, number]))], None));
    assert_ne!(long(7), long(1 << 32 | 7));
}

/// An order about a trade that is still on its way is not made: the trade brings its own. One X4 does not know is left
/// out as well, and those behind it still come.
#[test]
fn what_is_not_here_is_left_out() {
    let early = order("TradePerform", 4, &[[0xb, EARLY], [1, 4]]);
    early.offset(TRADE).store_plain::<u64>(EARLY);
    let strange = order("NobodyKnows", 3, &[[1, 1]]);
    let owner = ship(&[early, strange, order("Wait", 3, &[])], None);
    owner.offset(CURRENT).store_plain::<u64>(2);
    owner.offset(LOOP).store_plain::<u64>(3);
    let other = ship(&[], None);
    assert_eq!(OTHER.anew(other, &mut Reader(&sent(owner))), Some(()));
    let names: Vec<_> = orders::queue(other).map(|order| seen(order).0).collect();
    assert_eq!(names, [b"Wait".to_vec()]);
    let first = orders::queue(other).next().expect("the order that waits");
    assert_eq!(seen(first).2, [1, 0], "it is its turn now");
    assert_eq!([CURRENT, LOOP].map(|at| other.offset(at).load_plain::<u64>()), [0, 3]);
    assert!(other.offset(DEFAULT).load_plain::<Address>().is_null());
}

/// A pirate's list was on its way when a player claimed the ship: every PC took its orders away then, and none of the list
/// comes back but what it does without one. Their numbers are free again, also where one of them could not be ended yet.
#[test]
fn what_was_called_off_since_is_not_made() {
    let numbered = |name: &str, state: u32, number: u64| {
        let own = order(name, state, &[[1, 5], [1, 6]]);
        own.offset(NUMBER).store_plain::<u64>(number);
        own
    };
    let list = |first: u32| {
        let deal = numbered("TradePerform", first, 71);
        deal.offset(TRADE).store_plain::<u64>(DEAL);
        let others = [numbered("Plunder", 5, 72), numbered("Wait", 3, 73)];
        let owner = ship(&[deal, others[0], others[1]], Some(numbered("Patrol", 4, 74)));
        owner.offset(CURRENT).store_plain::<u64>(1);
        owner.offset(LOOP).store_plain::<u64>(3);
        sent(owner)
    };
    let names = |own: Address| orders::queue(own).map(|order| seen(order).0).collect::<Vec<_>>();
    let default = |own: Address| {
        let last = own.offset(DEFAULT).load_plain::<Address>();
        (seen(last).0, last.offset(NUMBER).load_plain::<u64>())
    };
    let make = |own: Address, words: &[u8], is_off: fn(Kind, u64) -> bool| {
        let mut left = 0;
        STAND.take();
        GONE.take();
        assert_eq!(OTHER.anew_without(own, &mut Reader(words), is_off, &mut left), Some(()));
        assert!(STAND.take().is_empty(), "a number waits for an order that is not made");
        assert!(GONE.take().is_empty(), "only the owner of its sector ends a deal, for all");
        left
    };
    let ends = |own: Address| [CURRENT, LOOP].map(|at| own.offset(at).load_plain::<u64>());
    let without = || ship(&[], Some(numbered("Patrol", 4, 74)));
    // On this PC all were taken away; on the owner's one has come to a point behind the list where nobody may end it.
    let critical = || {
        let own = numbered("TradePerform", 6, 71);
        own.offset(TRADE).store_plain::<u64>(DEAL);
        ship(&[own], Some(numbered("Patrol", 4, 74)))
    };
    let words = list(5);
    let deal = |own: Address| orders::promised(own, |number| number == 72, course);
    assert_eq!([deal(critical()), deal(without())], [DEAL, 0]);
    for [state, number, about] in [[5, 71, DEAL], [6, 72, DEAL], [6, 71, RUNNING], [6, 71, OVER], [6, 71, 0]]
    {
        let own = numbered("TradePerform", state as u32, number);
        own.offset(TRADE).store_plain::<u64>(about);
        assert_eq!(deal(ship(&[own], None)), 0);
    }
    for own in [without(), critical()] {
        assert_eq!(make(own, &words, |_, _| true), 3);
        assert_eq!((names(own), default(own), ends(own)), (vec![], (b"Patrol".to_vec(), 74), [0, 0]));
        assert!(!orders::is_about(own, DEAL), "nobody carries it out: its owner tells that");
    }
    // Only the trades: the next one is at work, one place further in front, and so is the mark for what is done again and again.
    let own = without();
    assert_eq!(make(own, &words, |order, _| order.trades), 1);
    assert_eq!((names(own), ends(own)), (vec![b"Plunder".to_vec(), b"Wait".to_vec()], [0, 2]));
    // A trader that buys and sells again and again: one of the two is done, and what is left goes round as before.
    let round = without();
    let words = sent({
        let deal = numbered("TradePerform", 5, 71);
        deal.offset(TRADE).store_plain::<u64>(DEAL);
        let owner = ship(&[deal, numbered("Wait", 4, 73)], None);
        owner.offset(LOOP).store_plain::<u64>(0);
        owner
    });
    assert_eq!(make(round, &words, |order, _| order.trades), 1);
    assert_eq!((names(round), ends(round)), (vec![b"Wait".to_vec()], [0, 0]));
    let words = list(5);
    // Nothing was called off: as ever.
    let own = critical();
    assert_eq!(make(own, &words, |_, _| false), 0);
    assert_eq!((names(own).len(), ends(own)), (3, [1, 3]));
    // It was at that point in the list: X4 lets the ship finish it, and so does every PC, where it begins anew as ever.
    let words = list(6);
    for own in [without(), critical()] {
        assert_eq!(make(own, &words, |order, _| !order.is_critical), 2);
        assert_eq!((names(own), ends(own)), (vec![b"TradePerform".to_vec()], [0, 1]));
        let order = orders::queue(own).next().expect("it");
        assert_eq!((seen(order).1, seen(order).2, seen(order).4), (orders::READY, [1, 0], [DEAL, 0]));
        assert!(orders::is_about(own, DEAL));
    }
}

/// The other PCs hear that an order has come to a point where nobody may end it. A number the PCs compare does not say it, for
/// that is how far a script has come.
#[test]
fn a_critical_order_is_told_as_one() {
    let written = |state: u32, is_compared: bool| {
        let room = [const { Cell::new(0) }; 512];
        let to = Writer::new(&room, |_| None, |_| ());
        let mut to = if is_compared { to.for_comparing() } else { to };
        let known = order("Wait", state, &[]);
        known.offset(NUMBER).store_plain::<u64>(77); // one that only its owner knows is told with its name, too
        orders::write(ship(&[known], None), &mut to, course).expect("orders");
        room[..to.end().expect("room")].iter().map(Cell::get).collect::<Vec<_>>()
    };
    assert_eq!(written(5, true), written(6, true));
    assert_eq!(written(5, false), written(5, true));
    let [ready, critical] = [5, 6].map(|state| written(state, false));
    let unlike: Vec<_> = ready.iter().zip(&critical).filter(|(one, other)| one != other).collect();
    assert_eq!(unlike, [(&0, &(1 << 16))]);
}

/// THE FAULT: a target that had ended on both PCs stood in the owner's order by its number and as nothing in the one that was made by
/// his word, so the two were unlike for good. What one PC still has stays unlike, and so does all that is no order's.
#[test]
fn what_has_ended_counts_as_nothing_where_orders_are_compared() {
    const GONE: u64 = 0x8001_0000_0000_0007;
    const THERE_STILL: u64 = 0x8001_0000_0000_0008;
    let object = u64::from(x4::data::value::TYPE_COMPONENT);
    let words = |name: &str, targets: [[u64; 2]; 2], leaves_out: bool| {
        let room = [const { Cell::new(0) }; 512];
        let to = Writer::new(&room, Some, |_| ()).for_comparing();
        let mut to = if leaves_out { to.without(|_, key| key == GONE) } else { to };
        orders::write(ship(&[order(name, 5, &targets)], None), &mut to, course).expect("orders");
        room[..to.end().expect("room")].iter().map(Cell::get).collect::<Vec<_>>()
    };
    for name in ["Attack", "SalvageCrush"] {
        let of = |first: [u64; 2], leaves_out| words(name, [first, [1, 4]], leaves_out);
        let [gone, there, none] = [[object, GONE], [object, THERE_STILL], [0, 0]];
        assert_ne!(of(gone, false), of(none, false), "{name}");
        assert_eq!(of(gone, true), of(none, true), "{name}");
        assert_ne!(of(there, true), of(none, true), "{name}");
        assert_eq!(of(there, true), of(there, false), "{name}");
    }
    let room = [const { Cell::new(0) }; 8];
    let mut notes = Writer::new(&room, Some, |_| ()).without(|_, key| key == GONE);
    assert_eq!(notes.namer()(GONE), None);
    notes.with_all();
    assert_eq!(notes.namer()(GONE), Some(GONE));
}

/// THE OTHER HALF: what was shot off has ended, too, while something of one PC's still holds it and X4 finds it there.
#[test]
fn a_dead_one_that_x4_still_finds_has_gone() {
    let own = x4::Address::new(0x1000);
    assert!(orders::has_gone(None, |_| panic!("nobody was found")));
    assert!(orders::has_gone(Some(own), |found| found == own));
    assert!(!orders::has_gone(Some(own), |_| false));
}

/// A name of this session's ends with its object, but for a rock's, which goes by its place; a number of the save's stays.
#[test]
fn only_a_name_of_this_session_ends() {
    use crate::determinism::creation::world_created::by_place;
    assert!(orders::ends_with_it(0x8001_9bff_5051_8302));
    assert!(!orders::ends_with_it(by_place(0x58ea_4caa)) && !orders::ends_with_it(0xffff_ff58_ea4c_aacf));
    assert!(!orders::ends_with_it(0x1_d6ce));
}

/// The kind of an order stands in a row as one word, whatever a mod has called it.
#[test]
fn a_kind_is_one_word() {
    assert!(orders::kind_shown(b"Attack").starts_with(b"Attack\0"));
    assert!(orders::kind_shown(b"my mod=1:2").starts_with(b"my_mod_1_2\0"));
    assert!(orders::kind_shown(&[b'a'; 200]).iter().all(|&letter| letter == b'a'));
}

/// A ship takes a wreck apart that X4 made on its PC alone: the order is not sent, the next one has its turn. One whose
/// wreck all PCs have is, and so is any other order about an object the others lack.
#[test]
fn a_wreck_only_the_owner_has_is_left() {
    const KNOWN: u64 = 0x7001;
    let left = |name: &str, about: [u64; 2]| {
        let owner = ship(&[order(name, 6, &[about, [1, 4]]), order("Wait", 3, &[])], None);
        let words = sent_with(owner, |runtime| (runtime == KNOWN).then_some(runtime));
        let other = ship(&[], None);
        assert_eq!(OTHER.anew(other, &mut Reader(&words)), Some(()));
        orders::queue(other).map(|order| seen(order).0).collect::<Vec<_>>()
    };
    let [wait, crush, attack] = ["Wait", "SalvageCrush", "Attack"].map(|name| name.as_bytes().to_vec());
    let object = u64::from(x4::data::value::TYPE_COMPONENT);
    for gone in [[object, 0x7002], [object, 0], [0, 0]] {
        assert_eq!(left("SalvageCrush", gone), [wait.clone()]);
    }
    assert_eq!(left("SalvageCrush", [object, KNOWN]), [crush, wait.clone()]);
    assert_eq!(left("Attack", [object, 0x7002]), [attack, wait]);
}

/// Words that end too early, or count more than there can be, are no orders.
#[test]
fn half_an_order_is_none() {
    let words = sent(ship(&[order("Wait", 3, &[[1, 1]])], None));
    for length in (0..words.len()).step_by(4) {
        assert_eq!(OTHER.anew(ship(&[], None), &mut Reader(&words[..length])), None, "{length}");
    }
    let mut many = words;
    many[0] = 200;
    assert_eq!(OTHER.anew(ship(&[], None), &mut Reader(&many)), None);
}

/// Each ship's words are found by its key; a ship that was not sent has none, and one without orders has empty ones.
#[test]
fn a_ship_finds_its_own() {
    let bytes: Vec<u8> =
        [7, 0, 2, 1, 2, 8, 1, 0, 9, 0, 1, 5].iter().flat_map(|word: &u32| word.to_le_bytes()).collect();
    assert_eq!(orders::words_of(&bytes, 7).map(<[u8]>::len), Some(8));
    assert_eq!(orders::words_of(&bytes, 1 << 32 | 8), Some(&[][..]));
    assert_eq!(orders::words_of(&bytes, 9), Some(&[5, 0, 0, 0][..]));
    assert_eq!((orders::words_of(&bytes, 8), orders::words_of(&bytes[..44], 9)), (None, None));
}

/// What only its owner knows an order by goes with it: every PC hears it with the number it gives the order. So does the
/// number all others share when this PC had to take another one. An order that keeps its number has no other name, and none
/// goes into a number that PCs compare.
#[test]
fn an_order_brings_its_name() {
    let with = |own: Address, number: u64| {
        own.offset(NUMBER).store_plain::<u64>(number);
        own
    };
    let private = u64::from(OWN_FIRST) + 5;
    let owner = || {
        let queue = [with(order("Wait", 3, &[]), private), with(order("Recon", 4, &[]), 71)];
        ship(&queue, Some(with(order("Patrol", 4, &[]), 72)))
    };
    let words = sent(owner());
    let other = ship(&[with(order("Recon", 4, &[]), 71)], None);
    NEXT.with(|[_, free]| free.set(500));
    CALLED.take();
    assert_eq!(OTHER.anew(other, &mut Reader(&words)), Some(()));
    // The default order's number is nobody's here.
    let without_slot = |(number, name): (u64, u64)| (number, name << 8 >> 8);
    let called: Vec<_> = CALLED.take().into_iter().map(without_slot).collect();
    assert_eq!(called, [(500, private), (71, 71), (u64::from(OWN_FIRST), 72)]);

    let room = [const { Cell::new(0) }; 512];
    let mut to = Writer::new(&room, |_| None, |_| ()).for_comparing();
    orders::write(owner(), &mut to, course).expect("orders");
    assert_eq!(to.count() + 2, words.len() / 4, "two words less");
}

/// For the maps of the others an order has the state it has where it is done, and one whose goods move is among them; where
/// the orders are made to be done again it begins anew, and that one is left out.
#[test]
fn what_is_shown_has_its_state() {
    let owner = || {
        let deal = order("TradePerform", 6, &[[0xb, RUNNING]]);
        deal.offset(TRADE).store_plain::<u64>(RUNNING);
        ship(&[deal, order("Recon", 5, &[]), order("Wait", 2, &[])], Some(order("Patrol", 4, &[])))
    };
    let made = |words: &[u8]| -> Vec<(Vec<u8>, u32)> {
        let other = ship(&[], None);
        assert_eq!(OTHER.anew(other, &mut Reader(words)), Some(()));
        orders::queue(other).chain(orders::default_of(other)).map(seen).map(|own| (own.0, own.1)).collect()
    };
    let room = [const { Cell::new(0) }; 512];
    let mut to = Writer::new(&room, |_| None, |_| ()).for_showing();
    let still = |deal| if deal == RUNNING { Course::Promised } else { course(deal) };
    orders::write(owner(), &mut to, still).expect("orders");
    let words: Vec<u8> =
        room[..to.end().expect("room")].iter().flat_map(|word| word.get().to_le_bytes()).collect();
    let named = |all: &[(&str, u32)]| -> Vec<(Vec<u8>, u32)> {
        all.iter().map(|&(name, state)| (name.as_bytes().to_vec(), state)).collect()
    };
    assert_eq!(made(&words), named(&[("TradePerform", 6), ("Recon", 5), ("Wait", 2), ("Patrol", 4)]));
    assert_eq!(made(&sent(owner())), named(&[("Recon", 4), ("Wait", 2), ("Patrol", 4)]));
}

/// Each change in a queue gives another glance, and the same queue the same one.
#[test]
fn a_glance_sees_a_change() {
    let make = || ship(&[order("Wait", 4, &[[7, 1]]), order("Recon", 3, &[])], Some(order("Patrol", 4, &[])));
    let own = make();
    let before = orders::glance(own);
    assert_eq!(orders::glance(own), before);
    let [first, second] = [0, 1].map(|at| orders::queue(own).nth(at).expect("an order"));
    let last = orders::default_of(own).expect("an order");
    let values = Address::new(orders::parameters(first)[0]);
    for (at, value) in [
        (first.offset(STATE), 5),
        (second.offset(NUMBER), 9),
        (values.offset(8), 2),
        (own.offset(CURRENT), 1),
        (own.offset(LOOP), 2),
        (last.offset(NUMBER), 12),
    ] {
        let was = at.load_plain::<u64>();
        at.store_plain::<u64>(value);
        assert_ne!(orders::glance(own), before);
        at.store_plain::<u64>(was);
    }
    assert_eq!(orders::glance(own), before);
    let fewer = own.offset(QUEUE + 8);
    fewer.store_plain::<u64>(fewer.load_plain::<u64>() - 8);
    assert_ne!(orders::glance(own), before);
}
