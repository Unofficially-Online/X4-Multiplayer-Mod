//! What still waits for the things in a sector that is nobody's, for the log of a test (check=true). X4 puts what an object
//! does later into a queue of the object's own: a station renews its offers, a zone looks whether it may go, a door opens.
//! While a sector has an owner, he and the other PCs fill these queues each by themselves, and nothing brings them together
//! when he hands it over; the sums of the same steps (`sums`) leave them out. So every PC writes a line for each kind of
//! event in the steps in which it writes those sums (`asks::waits`). A reader compares the lines of two PCs: the kinds
//! that are apart are what a hand-over has to tell. A sector that never had an owner has lines too, and they must be the
//! same.
//! Beside them, in the same form, the pairs of objects that pass through each other: a ship and the dock it is in, what is
//! dropped and who dropped it. X4 keeps these pairs apart from the objects, so no other sum has them. Those with one that
//! lies in a dock are a kind of their own, with a number one higher, for it strikes nothing there. MEASURED (hl90-loop,
//! hl89-loop-b, hl85-share): right behind 23 of 176 hand-overs the pairs of the sector's stations were not the same on both
//! PCs, at each later look they were; whether those ships lay in their docks the lines did not say.
//! And whom the radars in the sector see: a pilot chooses whom to attack from them (s74-fly parted 30 steps behind a
//! hand-over by one that saw somebody on one PC alone).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{active_gravidar_unit, component, event_queue, event_queue_node, event_source, event_system};
use x4::sync::X4Lock;
use x4::{Address, image, lockstep, registry};

use super::{asks, berths, leave, local, radars, sighted};

/// Kinds of events at most; all others are counted as one, without a number.
const KINDS: usize = 48;
/// Events of one object at most.
const EVENTS: u64 = 4096;
/// A node of X4's tree: the one above,
const UP: usize = 0;
/// the first of the two below, whose events are due before,
const LEFT: usize = 8;
/// and the other.
const RIGHT: usize = 0x10;
/// Nodes one above the other, at most.
const LEVELS: usize = 64;

/// X4's settings of its physics, a pointer (9.00 RVA).
const SETTINGS: u32 = 0x6cf_1510;
/// In them: the pairs that pass through each other, a tree with a node for each object that is the lower one of a pair.
const PAIRS: usize = 0x10;
/// The tree's first node,
const FIRST: usize = 0x20;
/// and how many it has.
const COUNT: usize = 0x28;
/// A node's object, as the low bits of its runtime ID,
const LOWER: usize = 0x20;
/// and the higher ones, numbers one after the other: where they are,
const HIGHER: usize = 0x28;
/// for how many there is room (`HERE`: they are in the place of the pointer),
const ROOM: usize = 0x30;
/// and how many there are.
const FILLED: usize = 0x38;
/// See `ROOM`.
const HERE: u64 = 2;
/// Objects that are the lower one, and numbers of one node, at most.
const PAIRS_MAX: u64 = 1 << 20;

/// The events of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Kind {
    /// The 9.00 RVA of its functions' table.
    pub(super) table: u32,
    /// How many.
    pub(super) count: u32,
    /// The keys of their objects, one laid over the other: with one event more on one PC the two differ by its key.
    pub(super) who: u64,
    /// Those of objects only this PC has.
    pub(super) strangers: u32,
    /// Who and when, as one number; the order of the events does not count.
    pub(super) when: u64,
}

/// The kinds found so far.
pub(super) struct Kinds {
    /// Their places.
    all: [Kind; KINDS + 1],
    /// How many are used, without the last place, which has all others.
    used: usize,
}

impl Kinds {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [Kind { table: 0, count: 0, who: 0, strangers: 0, when: 0 }; KINDS + 1], used: 0 }
    }

    /// An event of the object with this key (None: only this PC has it), due at `due`.
    pub(super) fn add(&mut self, table: u32, key: Option<u64>, due: f64) {
        let known = self.all[..self.used].iter().position(|kind| kind.table == table);
        let place = known.unwrap_or(self.used);
        if known.is_none() && place < KINDS {
            self.all[place].table = table;
            self.used += 1;
        }
        let kind = &mut self.all[place];
        kind.count += 1;
        kind.strangers += u32::from(key.is_none());
        if let Some(key) = key {
            kind.who ^= key;
            kind.when = kind.when.wrapping_add(lockstep::mix(key ^ lockstep::mix(due.to_bits())));
        }
    }

    /// Those with an event.
    pub(super) fn found(&self) -> impl Iterator<Item = &Kind> {
        self.all.iter().filter(|kind| kind.count != 0)
    }
}

/// The node after `node`; null: none.
pub(super) fn after(node: Address) -> Address {
    let to = |node: Address, way: usize| node.offset(way).load_plain::<Address>();
    let right = to(node, RIGHT);
    if !right.is_null() {
        let below =
            core::iter::successors(Some(right), |&node| Some(to(node, LEFT)).filter(|own| !own.is_null()));
        return below.last().unwrap_or(right);
    }
    let mut node = node;
    for _ in 0..LEVELS {
        let up = to(node, UP);
        if up.is_null() || to(up, RIGHT) != node {
            return up;
        }
        node = up;
    }
    Address::NULL
}

/// Every event that waits for the object at `source`, with its time.
pub(super) fn events(source: Address, mut found: impl FnMut(Address, f64)) {
    let queue = source.offset(event_source::QUEUE).load_plain::<Address>();
    if queue.is_null() {
        return;
    }
    let count = queue.offset(event_queue::COUNT).load_plain::<u64>().min(EVENTS);
    let mut node = queue.offset(event_queue::FIRST).load_plain::<Address>();
    for _ in 0..count {
        if node.is_null() {
            return;
        }
        let event = node.offset(event_queue_node::EVENT).load_plain::<Address>();
        if !event.is_null() {
            found(event, node.offset(event_queue_node::TIME).load_plain::<f64>());
        }
        node = after(node);
    }
}

/// X4's common queue of what is to be done to its events, a list with one node that is none: a node's next one stands at its
/// beginning. Of the queue: how many there are.
const COMMANDS: usize = 8;
/// Of a node: what is to be done,
const DOES: usize = 0x10;
/// to whose event, by runtime ID,
const WHOSE: usize = 0x18;
/// and the event.
const EVENT: usize = 0x20;
/// An event goes into the queue of its object (READING, 0x99a720).
const INSERTS: u32 = 3;
/// Nodes of it, at most.
const COMMANDS_MAX: u64 = 1 << 20;

/// Every event X4 was given on any of its threads and has not put into the queue of its object yet (`events` has the others): `each`
/// gets whose it is, by runtime ID, and the event.
pub(super) fn on_their_way(mut each: impl FnMut(u64, Address)) {
    let queue = image::address(event_system::global::COMMAND_QUEUE.rva);
    X4Lock::at(image::address(event_system::global::COMMAND_QUEUE_LOCK.rva))
        .plain(|| given(queue, &mut each));
}

/// See `on_their_way`: of the queue at `queue`.
pub(super) fn given(queue: Address, each: &mut impl FnMut(u64, Address)) {
    let end = queue.load_plain::<Address>();
    if end.is_null() {
        return;
    }
    let mut node = end.load_plain::<Address>();
    for _ in 0..queue.offset(COMMANDS).load_plain::<u64>().min(COMMANDS_MAX) {
        if node.is_null() || node == end {
            return;
        }
        let event = node.offset(EVENT).load_plain::<Address>();
        if node.offset(DOES).load_plain::<u32>() == INSERTS && !event.is_null() {
            each(node.offset(WHOSE).load_plain::<u64>(), event);
        }
        node = node.load_plain::<Address>();
    }
}

/// Each pair in the tree at `pairs`, the lower number first.
pub(super) fn each_pair(pairs: Address, mut found: impl FnMut(u32, u32)) {
    let mut node = pairs.offset(FIRST).load_plain::<Address>();
    for _ in 0..pairs.offset(COUNT).load_plain::<u64>().min(PAIRS_MAX) {
        if node.is_null() || node == pairs {
            return;
        }
        let lower = node.offset(LOWER).load_plain::<u32>();
        let own = node.offset(HIGHER);
        let is_here = node.offset(ROOM).load_plain::<u64>() == HERE;
        let all = if is_here { own } else { own.load_plain::<Address>() };
        for index in 0..node.offset(FILLED).load_plain::<u64>().min(PAIRS_MAX) as usize {
            found(lower, all.offset(size_of::<u32>() * index).load_plain::<u32>());
        }
        node = after(node);
    }
}

/// The pairs in the sector with this key, by the class of the one with the lower key and by whether one of them lies in a
/// dock: whose they are is that one, and "when" is the other. A number X4 kept of an object that is gone may be another
/// object's by now: such a pair differs though nothing is wrong.
fn pairs_in(sector: u64) -> Kinds {
    let mut kinds = Kinds::new();
    let settings = image::address(SETTINGS).load_plain::<Address>();
    let Some(map) = registry::map().filter(|_| !settings.is_null()) else { return kinds };
    let object = |number: u32| registry::numbered(map, number).map(Address::of);
    let key = |own: Address| leave::key_of(own.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
    each_pair(settings.offset(PAIRS), |lower, higher| {
        let Some(one) = object(lower).filter(|own| local::sector_key(own.value()) == sector) else { return };
        let Some(other) = object(higher) else { return };
        let (one, other) = ((key(one), one), (key(other), other));
        let (first, second) = if one.0 <= other.0 { (one, other) } else { (other, one) };
        let lies_in_a_dock = |own: Address| {
            let place = own.offset(component::PARENT.offset).load_plain::<Address>();
            !place.is_null() && berths::is_dock(place)
        };
        let is_docked = lies_in_a_dock(one.1) || lies_in_a_dock(other.1);
        let table = image::rva900_of(first.1.load_plain::<Address>()) as u64 + u64::from(is_docked);
        kinds.add(u32::try_from(table).unwrap_or(0), first.0, f64::from_bits(second.0.unwrap_or(0)));
    });
    kinds
}

/// Whom the radars of the objects `runtimes` see, under the number of X4's radars: whose they are is who looks, and "when" is
/// whom it sees. By name they stand in lines of their own (`sighted`).
fn sights(sector: u64, runtimes: &[u64]) -> Kinds {
    let mut kinds = Kinds::new();
    sighted::begins();
    radars::each_sight(runtimes, |own, other| {
        let [own, other] = [own, other].map(leave::key_of);
        sighted::add(own, other);
        let other = f64::from_bits(other.unwrap_or(0));
        kinds.add(active_gravidar_unit::global::VTABLE.rva, own, other);
    });
    sighted::ends(sector);
    kinds
}

/// The sector whose sums this PC writes now; 0: none.
static SECTOR: AtomicU64 = AtomicU64::new(0);

/// The sums of `sector` come next.
pub(super) fn begins(sector: u64) {
    SECTOR.store(sector, Relaxed);
}

/// These objects are all that is in that sector.
pub(super) fn note(runtimes: &[u64]) {
    let sector = SECTOR.swap(0, Relaxed);
    if sector == 0 || !asks::wanted() {
        return;
    }
    let mut kinds = Kinds::new();
    for &runtime in runtimes {
        let Some(object) = registry::find(runtime).map(Address::of) else { continue };
        let key = leave::key_of(runtime);
        events(object, |event, due| {
            let table = image::rva900_of(event.load_plain::<Address>());
            kinds.add(u32::try_from(table).unwrap_or(0), key, due);
        });
    }
    kinds.found().for_each(|kind| asks::waits(sector, kind));
    pairs_in(sector).found().for_each(|kind| asks::waits(sector, kind));
    sights(sector, runtimes).found().for_each(|kind| asks::waits(sector, kind));
}
