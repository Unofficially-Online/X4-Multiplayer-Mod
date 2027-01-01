//! How a list of X4's gets empty, and how a dock rests, with a list and a dock of our own.
extern crate std;

use std::boxed::Box;
use std::vec::Vec;

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Address;
use x4::data::{event_queue, event_queue_node, event_source};

use super::books::{
    KIND, LISTS, MAY_STORE, OTHER, RESTS, STATE, TOUCH, TOUCHES, empty, events_of, first, is_let_go, rest,
    settle, touch_all, waiting,
};

/// A list as X4 keeps it: a ring of places, the first one is no ship's; each has the next, the one before and a ship.
struct Ring {
    places: Vec<Box<[u64; 3]>>,
    /// What stands in the station: the ring's own place.
    head: Box<u64>,
}

impl Ring {
    /// The ships `ships` wait.
    fn new(ships: &[u64]) -> Self {
        let places: Vec<Box<[u64; 3]>> =
            core::iter::once(&0).chain(ships).map(|&ship| Box::new([0, 0, ship])).collect();
        let head = Box::new(places[0].as_ptr() as u64);
        let mut own = Self { places, head };
        own.tie();
        own
    }

    /// Every place has the next one and the one before.
    fn tie(&mut self) {
        let at: Vec<u64> = self.places.iter().map(|place| place.as_ptr() as u64).collect();
        for (i, place) in self.places.iter_mut().enumerate() {
            place[0] = at[(i + 1) % at.len()];
            place[1] = at[(i + at.len() - 1) % at.len()];
        }
    }

    /// Where the station has it.
    fn list(&self) -> Address {
        Address::new(core::ptr::from_ref(&*self.head) as usize)
    }

    /// As X4 takes a ship out: the first place that has it.
    fn remove(&mut self, ship: u64) {
        if let Some(at) = (1..self.places.len()).find(|&at| self.places[at][2] == ship) {
            self.places.remove(at);
            self.tie();
        }
    }
}

/// Everybody goes, in the order they wait, also who waits twice.
#[test]
fn everybody_goes_out_of_a_list() {
    let mut ring = Ring::new(&[7, 9, 7, 8]);
    let list = ring.list();
    assert_eq!(waiting(list).collect::<Vec<_>>(), [7, 9, 7, 8]);
    let mut gone = Vec::new();
    let count = empty(list, |ship| {
        gone.push(ship);
        ring.remove(ship);
    });
    assert_eq!((count, gone.as_slice()), (Some(4), [7, 9, 7, 8].as_slice()));
    assert_eq!((first(list), waiting(list).next()), (None, None));
    assert_eq!(empty(list, |_| unreachable!()), Some(0));
}

/// A list nobody can be taken out of does not hold the step for ever.
#[test]
fn a_list_that_does_not_get_empty() {
    let ring = Ring::new(&[5]);
    assert_eq!(empty(ring.list(), |_| ()), None);
}

/// An empty dock takes its next ship at once; one with a ship lets it down some seconds from now.
#[test]
fn a_dock_rests() {
    let mut dock = Box::new([0u32; 0x380 / 4]);
    let own = Address::new(dock.as_mut_ptr() as usize);
    let state =
        |own: Address| (own.offset(STATE).load_plain::<u32>(), own.offset(MAY_STORE).load_plain::<u8>());
    own.offset(STATE).store_plain::<u32>(6);
    assert!(rest(own, None::<fn()>));
    assert_eq!(state(own), (RESTS, 1));
    let mut later = None;
    assert!(!rest(own, Some(|| later = Some(state(own)))));
    assert_eq!((later, state(own)), (Some((RESTS, 0)), (RESTS, 0)), "X4 looks at the mark first");
}

/// A store that was busy when its events went rests, takes whoever comes, and lets nobody down later; a dock does.
#[test]
fn a_store_rests_too() {
    let mut dock = Box::new([0u32; 0x380 / 4]);
    let own = Address::new(dock.as_mut_ptr() as usize);
    for is_store in [true, false] {
        own.offset(STATE).store_plain::<u32>(2);
        own.offset(MAY_STORE).store_plain::<u8>(1);
        let mut goes_down = false;
        settle(own, is_store, Some(|| goes_down = true));
        let state = (own.offset(STATE).load_plain::<u32>(), own.offset(MAY_STORE).load_plain::<u8>());
        assert_eq!((state, goes_down), ((RESTS, u8::from(is_store)), !is_store));
    }
}

/// THE FAULT: a store stayed the own of a ship that lies in it. A dock is let go only where nobody lies in it.
#[test]
fn a_store_belongs_to_nobody() {
    assert!(is_let_go(true, true, true), "the ship that lies there would not get out");
    assert!(is_let_go(true, false, true) && is_let_go(false, false, true));
    assert!(!is_let_go(false, true, true), "a ship keeps the dock it lies in");
    for (is_store, lies) in [(false, false), (false, true), (true, false), (true, true)] {
        assert!(!is_let_go(is_store, lies, false));
    }
}

/// An object without a queue waits for nothing, one with a queue for as many as the queue says.
#[test]
fn what_an_object_waits_for_is_counted() {
    let (mut object, mut queue) = (Box::new([0u64; 16]), Box::new([0u64; 16]));
    let at = |own: &mut [u64; 16]| Address::new(own.as_mut_ptr() as usize);
    let (own, its) = (at(&mut object), at(&mut queue));
    assert_eq!(events_of(own), 0);
    own.offset(event_source::QUEUE).store_plain::<Address>(its);
    its.offset(event_queue::COUNT).store_plain::<u64>(3);
    assert_eq!(events_of(own), 3);
}

/// Of two events the one that ends the passing through is heard now, with the other object's number.
#[test]
fn a_pair_touches_again() {
    static HEARD: AtomicU64 = AtomicU64::new(0);
    extern "C" fn touches(_: Address) -> i32 {
        TOUCHES
    }
    extern "C" fn another(_: Address) -> i32 {
        TOUCHES + 1
    }
    extern "C" fn hears(own: Address, source: Address, _: f64, other: u64) {
        assert_eq!(own.value(), source.value());
        HEARD.fetch_add(other, Relaxed);
    }
    let at = |own: &mut [u64]| Address::new(own.as_mut_ptr() as usize);
    let mut classes = [Box::new([0u64; 2]), Box::new([0u64; 2])];
    let mut own_class = std::vec![0u64; TOUCH.0 as usize + 1];
    let (mut object, mut queue) = (Box::new([0u64; 16]), Box::new([0u64; 16]));
    let (mut events, mut nodes) = (Box::new([[0u64; 4]; 2]), Box::new([[0u64; 8]; 2]));
    let kinds = [touches as extern "C" fn(Address) -> i32, another];
    own_class[TOUCH.0 as usize] = hears as extern "C" fn(Address, Address, f64, u64) as usize as u64;
    for (i, kind) in kinds.into_iter().enumerate() {
        classes[i][KIND.0 as usize] = kind as usize as u64;
        let (event, node) = (at(&mut events[i]), at(&mut nodes[i]));
        event.store_plain::<Address>(at(&mut classes[i][..]));
        event.offset(OTHER).store_plain::<u64>(70 + i as u64);
        node.offset(event_queue_node::EVENT).store_plain::<Address>(event);
    }
    // The second one is the first one's right neighbour in the tree.
    let (first, second) = (at(&mut nodes[0]), at(&mut nodes[1]));
    first.offset(0x10).store_plain::<Address>(second);
    second.store_plain::<Address>(first);
    let (own, its) = (at(&mut object[..]), at(&mut queue[..]));
    own.store_plain::<Address>(at(&mut own_class));
    assert_eq!(touch_all(own), 0);
    own.offset(event_source::QUEUE).store_plain::<Address>(its);
    its.offset(event_queue::COUNT).store_plain::<u64>(2);
    its.offset(event_queue::FIRST).store_plain::<Address>(first);
    assert_eq!((touch_all(own), HEARD.load(Relaxed)), (1, 70));
}

/// The lists are three of one form, side by side in a station.
#[test]
fn three_lists() {
    assert!(LISTS.windows(2).all(|two| two[1].0 - two[0].0 == 0x10));
}
