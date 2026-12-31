//! ORDERS CALLED OFF WHILE THEIR SHIP'S ORDERS WERE ON THEIR WAY. A ship crosses a border, or its sector goes to another
//! owner: the owner writes down its orders, and 8 to 12 steps later every PC makes the ship's queue anew from that list
//! (`orders::rebuild`). In between every PC may have taken the whole queue away. X4 does so when a ship gets another true
//! owner, by a player's claim or a mission, and when a mission or a click in the map calls all orders off (READING). The list
//! was older than that and brought them back: the ship a player had claimed went on with what the pirate had in mind (no game
//! has shown it).
//!
//! So each PC notes, when X4 takes a queue away in work that is everybody's, whose it was and in which step. What stands in a
//! list from before that is not made again, on any PC. What the ship was ordered since then its owner tells as ever
//! (`newer`). What it does without an order stays in the list: X4 leaves that alone, too. So does an order at a point where
//! nobody may end it: X4 lets the ship finish that one, with its trade or its yard's task. X4 can also call off the orders
//! with a trade alone, or those that went in front of the others: then the rest is made.
//!
//! Rows: `sown_off_ships` counts the queues that were made anew without some of their orders, `sown_off_orders` these orders,
//! and `sown_off_sum` is made of both: the same on every PC. `sown_off_noted` is each PC's own.
//! One that comes to such a point only behind the list, and is called off then, goes with the others, and its owner tells the
//! end of its trade. (Not where the ship's sector is everybody's already in that step: then the trade stays until X4's own
//! time limit, the same on every PC.)
//! Not covered: ONE order that is called off by itself comes back, and has to be called off once more. A yard keeps the task
//! of such a late one, the same on every PC. An order given behind the list that has come to that point by then comes back
//! once more (`newer`). What the pilot of before kept in mind goes to the one who sits there now, as the list has it.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, guard, lockstep};

use super::commands::{self, Runs};
use super::orders::RemoveAllFn;
use super::trade::sites::{self, Site};
use super::{leave, local};

/// A ship has another true owner: the ship, whose it was, whose it is. X4 takes its queue away with that, what failed and the
/// end of what it does again and again.
pub(super) type OwnerFn = extern "C" fn(Address, Address, Address);

/// Queues taken away that are kept in mind: more than every PC takes away in the steps a list is on its way.
pub(super) const KEPT: usize = 256;
/// The random word's domain of `SUM`, "X4LCALLO".
const DOMAIN: u64 = 0x5834_4c43_414c_4c4f;

/// What an order is, as far as X4 asks for it when it calls orders off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Kind {
    /// It has a trade.
    pub(super) trades: bool,
    /// It went in front of the others.
    pub(super) is_urgent: bool,
    /// It has come to a point where nobody may end it.
    pub(super) is_critical: bool,
}

/// Which orders of a queue X4 took away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Which {
    /// Only those with a trade.
    pub(super) only_trades: bool,
    /// Only those that went in front.
    pub(super) only_urgent: bool,
    /// None is done again and again from now on.
    pub(super) ends_loop: bool,
}

impl Which {
    /// All of them, for the ship has another owner.
    pub(super) const ALL: Self = Self { only_trades: false, only_urgent: false, ends_loop: true };

    /// An order of this kind went with them.
    const fn takes(self, order: Kind) -> bool {
        !order.is_critical && (order.trades || !self.only_trades) && (order.is_urgent || !self.only_urgent)
    }
}

/// The queues X4 took away last: the ship's key, the step, and which orders.
pub(super) struct Queues<const N: usize> {
    /// The newest is behind the others, and then at the front again.
    all: [Cell<(u64, u64, Which)>; N],
    /// How many there were.
    count: AtomicUsize,
}

impl<const N: usize> Queues<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0, Which::ALL)) }; N], count: AtomicUsize::new(0) }
    }

    /// In step `tick` the queue of `ship` went, or `which` of it.
    pub(super) fn add(&self, ship: u64, tick: u64, which: Which) {
        let count = self.count.fetch_add(1, Relaxed);
        self.all[count % N].set((ship, tick, which));
    }

    /// What went of the queue of `ship` behind the step `tick`.
    fn since(&self, ship: u64, tick: u64) -> impl Iterator<Item = Which> + '_ {
        let count = self.count.load(Relaxed);
        let last = (count.saturating_sub(N)..count).rev().map(|at| self.all[at % N].get());
        last.take_while(move |own| own.1 > tick).filter(move |own| own.0 == ship).map(|own| own.2)
    }

    /// Something went of the queue of `ship` behind the step `tick`.
    pub(super) fn has(&self, ship: u64, tick: u64) -> bool {
        self.since(ship, tick).next().is_some()
    }

    /// An order of the ship `ship` in a list written behind the step `tick` has gone since.
    pub(super) fn takes(&self, ship: u64, tick: u64, order: Kind) -> bool {
        self.since(ship, tick).any(|which| which.takes(order))
    }

    /// What `ship` does again and again has ended behind the step `tick`.
    pub(super) fn ends_loop(&self, ship: u64, tick: u64) -> bool {
        self.since(ship, tick).any(|which| which.ends_loop)
    }

    /// None any longer.
    fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// See `Queues`: those every PC took away.
static QUEUES: Queues<KEPT> = Queues::new();
/// We take a queue away ourselves, to make it anew (`by_us`).
static BY_US: AtomicBool = AtomicBool::new(false);
/// Queues noted: each PC's own.
static NOTED: AtomicU64 = AtomicU64::new(0);
/// Queues made anew without some of their orders: the same on every PC.
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// These orders: the same on every PC.
static ORDERS: AtomicU64 = AtomicU64::new(0);
/// Which ships, and in which step: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    QUEUES.clear();
    [&NOTED, &SHIPS, &ORDERS, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// We take a queue away: nobody has called these orders off.
pub(super) fn by_us<R: Default>(run: impl FnOnce() -> R) -> R {
    BY_US.store(true, Relaxed);
    guard::finally(run, || BY_US.store(false, Relaxed))
}

/// What X4 does now every PC does in this step: a mission's script, a click or a record, and no script of an owner's.
fn is_everybodys() -> bool {
    super::requested()
        && gate::boot_phase() == 3
        && (gate::on_frame_thread() || leave::is_as_is())
        && commands::tells() == Runs::Everyone
        && !leave::is_owners_work()
        && !local::in_sector()
        && !local::here()
}

/// X4 takes the queue of `ship` away, or `which` of it.
fn note(ship: Address, which: Which) {
    if BY_US.load(Relaxed) || !is_everybodys() {
        return;
    }
    let runtime = ship.offset(component::RUNTIME_ID.offset).read::<u64>();
    if let Some(key) = runtime.and_then(leave::key_told) {
        QUEUES.add(key, gate::tick(), which);
        NOTED.fetch_add(1, Relaxed);
    }
}

/// X4 calls the orders of `ship` off: only those with a trade (not 0), and only those that went in front (not 0).
pub(super) extern "C" fn on_all(ship: Address, only_trades: u8, only_urgent: u8) -> u64 {
    let which = Which { only_trades: only_trades != 0, only_urgent: only_urgent != 0, ends_loop: false };
    note(ship, which);
    sites::original::<RemoveAllFn>(Site::AllOff)(ship, only_trades, only_urgent)
}

/// See `OwnerFn`.
pub(super) extern "C" fn on_owner(ship: Address, before: Address, now: Address) {
    note(ship, Which::ALL);
    sites::original::<OwnerFn>(Site::NewOwner)(ship, before, now);
}

/// Every PC has called off orders of the ship `ship`, a key, behind the step `tick`.
pub(super) fn has(ship: u64, tick: u64) -> bool {
    QUEUES.has(ship, tick)
}

/// An order of the ship `ship`, a key, that stands in a list written behind the step `tick` was called off since, on every PC.
pub(super) fn takes(ship: u64, tick: u64, order: Kind) -> bool {
    QUEUES.takes(ship, tick, order)
}

/// The ship `ship`, a key, has another owner since the step `tick`: X4 has it do nothing again and again.
pub(super) fn ends_loop(ship: u64, tick: u64) -> bool {
    QUEUES.ends_loop(ship, tick)
}

/// Every PC in a record's step: the queue of the ship `ship`, a key, was made anew without `count` of its orders.
pub(super) fn left(ship: u64, count: u64) {
    if count == 0 {
        return;
    }
    SHIPS.fetch_add(1, Relaxed);
    ORDERS.fetch_add(count, Relaxed);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), ship, count, 0, 0), Relaxed);
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_off_ships", SHIPS.load(Relaxed));
    row.u64("sown_off_orders", ORDERS.load(Relaxed));
    row.hex_u64("sown_off_sum", SUM.load(Relaxed));
    row.u64("sown_off_noted", NOTED.load(Relaxed));
}
