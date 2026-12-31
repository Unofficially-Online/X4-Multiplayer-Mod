//! Tests of the orders that are carried out before a ship is read or written.
extern crate std;

use core::cell::{Cell, RefCell};
use std::vec;
use std::vec::Vec;

use x4::Address;

use super::carried::{carry, is_here};

/// An order as X4 has it: its class, and what it says.
type Order = [usize; 2];
/// An entry of X4's list: the next, the one before, the ship, the order.
type Node = [usize; 4];

/// The address of a made-up thing of X4's.
fn at<T>(thing: &T) -> usize {
    core::ptr::from_ref(thing) as usize
}

/// The order puts its number behind those the autopilot has.
extern "C" fn says(order: Address, agent: Address) {
    let said = agent.load_plain::<usize>();
    agent.offset(8 * (said + 1)).store_plain::<usize>(order.offset(8).load_plain::<usize>());
    agent.store_plain::<usize>(said + 1);
}

/// The order adds the entry it names to the end of the list: before the end, whose address stands in the entry as the one
/// before.
extern "C" fn adds(order: Address, agent: Address) {
    says(order, agent);
    let more = Address::new(order.offset(8).load_plain::<usize>());
    let end = more.offset(8).load_plain::<Address>();
    let last = end.offset(8).load_plain::<Address>();
    more.store_plain::<usize>(end.value());
    more.offset(8).store_plain::<usize>(last.value());
    last.store_plain::<usize>(more.value());
    end.offset(8).store_plain::<usize>(more.value());
}

/// The entries stand in a ring behind the first, which is the list's end.
fn ring(nodes: &mut [Node]) {
    let places = nodes.iter().map(at).collect::<Vec<_>>();
    let count = places.len();
    for (i, node) in nodes.iter_mut().enumerate() {
        node[0] = places[(i + 1) % count];
        node[1] = places[(i + count - 1) % count];
    }
}

/// THE FAULT: the two orders of a ship that a turn had just hung into its zone waited, and the second laid its old place
/// over the one told. Now both have done their work before the state is written, in their order; X4 finds no ship in them any
/// more. What waits for other ships waits on, and what was struck before is no ship's.
#[test]
fn what_waits_for_these_ships_is_done_now_and_in_order() {
    let class = [0usize, says as *const () as usize];
    let orders: [Order; 5] = [1, 2, 3, 4, 5].map(|number| [at(&class), number]);
    let mut nodes: Vec<Node> = vec![[0; 4]];
    nodes.extend([7, 9, 0, 7, 8].iter().zip(&orders).map(|(&ship, order)| [0, 0, ship, at(order)]));
    ring(&mut nodes);
    let list = nodes[0].as_ptr() as usize;
    let agents = [const { [const { Cell::new(0usize) }; 8] }; 2]; // of the ships 7 and 8
    let agent = |ship: u64| (ship != 9).then(|| Address::new(at(&agents[ship as usize - 7])));
    let awake = RefCell::new(Vec::new());
    let hears = |agent: Address| awake.borrow_mut().push((agent.value(), agent.load_plain::<usize>()));
    let is_one = |ship: u64| [7, 11].contains(&ship);
    assert_eq!(carry(Address::new(at(&list)), is_one, agent, hears), [2, 0]);
    let read = |of: &[Cell<usize>; 8]| [0, 1, 2].map(|i| of[i].get());
    assert_eq!(read(&agents[0]), [2, 1, 4], "both, the first one first");
    assert_eq!(read(&agents[1]), [0, 0, 0]);
    let own = at(&agents[0]);
    assert_eq!(awake.into_inner(), [(own, 0), (own, 1), (own, 1), (own, 2)], "before and after each");
    let ships = |nodes: &[Node]| nodes[1..].iter().map(|node| node[2]).collect::<Vec<_>>();
    assert_eq!(ships(&nodes), [0, 9, 0, 0, 8]);
    assert_eq!(carry(Address::new(at(&list)), is_one, agent, |_| ()), [0, 0], "once only");
    let is_one = |ship: u64| [0, 9].contains(&ship);
    assert_eq!(carry(Address::new(at(&list)), is_one, agent, |_| ()), [0, 1], "9 has no autopilot here");
    assert_eq!(ships(&nodes), [0, 0, 0, 0, 8]);
}

/// An order for the same ship that the last one adds is done as well: else it would run behind what is told.
#[test]
fn what_an_order_adds_is_done_too() {
    let classes = [[0usize, says as *const () as usize], [0, adds as *const () as usize]];
    let last: Order = [at(&classes[0]), 6];
    let mut nodes: Vec<Node> = vec![[0; 4]; 2];
    ring(&mut nodes);
    let list = nodes[0].as_ptr() as usize;
    let more: Node = [0, list, 7, at(&last)];
    let first: Order = [at(&classes[1]), at(&more)];
    nodes[1][2] = 7;
    nodes[1][3] = at(&first);
    let agent = [const { Cell::new(0usize) }; 8];
    let done = carry(Address::new(at(&list)), |ship| ship == 7, |_| Some(Address::new(at(&agent))), |_| ());
    assert_eq!(done, [2, 0]);
    assert_eq!(agent[2].get(), 6);
}

/// THE FAULT: the put of the ship a player flies told its autopilot six things on every PC, and one PC read the ship behind that
/// and carried them out before the next pass, the others behind it. Now the put does it, and a read finds nothing to do.
#[test]
fn what_a_put_told_is_left_to_no_read() {
    let class = [0usize, says as *const () as usize];
    let orders: [Order; 6] = [1, 2, 3, 4, 5, 6].map(|number| [at(&class), number]);
    let pc = |puts: bool, reads: bool| {
        let mut nodes: Vec<Node> = vec![[0; 4]];
        nodes.extend(orders.iter().map(|order| [0, 0, 7, at(order)]));
        ring(&mut nodes);
        let list = nodes[0].as_ptr() as usize;
        let agent = [const { Cell::new(0usize) }; 8];
        let carries = |does: bool| {
            let is_one = |ship: u64| does && ship == 7;
            carry(Address::new(at(&list)), is_one, |_| Some(Address::new(at(&agent))), |_| ())[0]
        };
        let [_, by_read] = [puts, reads].map(carries);
        (by_read, agent[0].get()) // what the read did, and what the autopilot knows before the next pass
    };
    assert_ne!(pc(false, true), pc(false, false), "as it was: one PC a pass early");
    assert_eq!([pc(true, true), pc(true, false)], [(0, 6); 2]);
}

/// No list, or nothing in it.
#[test]
fn nothing_waits() {
    let mut alone: Vec<Node> = vec![[0; 4]];
    ring(&mut alone);
    for list in [0, alone[0].as_ptr() as usize] {
        assert_eq!(carry(Address::new(at(&list)), |_| true, |_| None, |_| ()), [0, 0]);
    }
}

/// THE FAULT: a turn's list of ships is as old as the turn, and one of them had crossed since. Its owner alone carried out the
/// change of space the crossing had ordered, a pass before all others. What a turn or a look asks for is now left alone when
/// it lies elsewhere, or nowhere; and who asks for no sector gets all.
#[test]
fn a_ship_that_has_left_the_sector_waits_on() {
    let [sector, other] = [0x1000usize, 0x2000].map(Address::new);
    let class = [0usize, says as *const () as usize];
    let orders: [Order; 3] = [1, 2, 3].map(|number| [at(&class), number]);
    let mut nodes: Vec<Node> = vec![[0; 4]];
    nodes.extend([7, 8, 9].iter().zip(&orders).map(|(&ship, order)| [0, 0, ship, at(order)]));
    ring(&mut nodes);
    let list = nodes[0].as_ptr() as usize;
    let agent = [const { Cell::new(0usize) }; 8];
    let lies = |ship: u64| [Some(sector), Some(other), None][ship as usize - 7];
    let waits = |of: Address| {
        carry(
            Address::new(at(&list)),
            |ship| is_here(of, || lies(ship)),
            |_| Some(Address::new(at(&agent))),
            |_| (),
        )
    };
    assert_eq!(waits(sector), [1, 0]);
    assert_eq!([agent[0].get(), agent[1].get()], [1, 1], "the one that is there");
    assert_eq!(waits(sector), [0, 0], "the others wait on");
    assert_eq!(waits(Address::NULL), [2, 0], "wherever they are");
}
