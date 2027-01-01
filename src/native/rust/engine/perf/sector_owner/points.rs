//! COORDINATION POINTS (row 489). In the map a player gives several ships' orders one point, a number: whoever has come there waits
//! until all have, or until the first has, or for a click. X4 keeps a list of the orders of each point and counts who has reached it
//! (0xbb73a0), and the last one releases them all (0x10850a0). Only orders without an end have points: wait, patrol, protect (0x1075e60).
//!
//! A click that sets a point is done on every PC. But in a sector with an owner a pilot works there alone, so he reaches it there alone;
//! and no list of orders says that one has a point (`orders::write_order`). Whenever such a queue changes, the owner tells it, and all
//! others make their copy anew (`order_lists`): without its point. So READING, no game has shown it: ship A waits for ship B in a
//! friend's sector, B is in everybody's. On the PC of A's sector two orders have the point, on the others one. B reaches it: the others
//! release B, that PC does not, and the game parts. And where a ship's orders are made anew at a border, its point was lost on every
//! PC: nobody waited for it, and it waited for nobody.
//!
//! So an order's words name its point (`told`), and the order made of them has it again. In a list for the others' maps it also says
//! that the point is reached, and X4's count there has it, too. At a border nobody has reached it: the script begins anew and says so
//! again. Who releases whom: `released`. Not covered: a click that sets or takes a point while a ship's orders are on their way
//! across a border, some steps, is done and undone on every PC; on a map the owner's next list mends it.
//!
//! `go` looks once in `EVERY` steps. `sown_pt_points`: points that players gave, `sown_pt_orders`: orders with one,
//! `sown_pt_reached`: how many have reached theirs, by X4's own count, all three as this PC has them in step `sown_pt_at`. Unlike in
//! the same step: the lists are, and one PC alone may release somebody. `sown_pt_sum`, made of every look at which there was one: who
//! has which point and how far they are, of ships that every PC works out. That one must be the same everywhere: where it is not,
//! somebody was released on some PCs alone. Who joins late has another sum with no fault.
//! `sown_pt_kept`: orders that were made anew with their point, the same on every PC, `sown_pt_kept_here`: the same for this PC's
//! copies. `sown_pt_gone`: points a ship had and has no more when its orders are made anew, by this PC's queue: an order that is over at
//! its owner takes its own along, so some are right. `sown_pt_scripts`: points of X4's own script of a fleet's attack, which makes
//! them by itself; `sown_pt_full`: looks that did not find all, must be 0.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::ai_order;
use x4::{Address, Row, image, lockstep, mem, registry};

use super::events::count;
use super::{Decides, decides, local, orders, released};

/// (the order, its point as in an order, 1: only ask whether it may have one): X4 gives an order a point, or says no.
pub(super) type GiveFn = extern "C" fn(Address, *const [u32; 4], u8) -> u8;
/// See `GiveFn`.
pub(super) const GIVE: u32 = 0x107_6fb0;
/// It with the SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 1] =
    [(GIVE, c"e83d15388f5f71ff5c0995d50c753902e03e272b3240210e2708dff37d120657")];

/// Steps from one look to the next.
pub(super) const EVERY: u64 = 16;
/// The random word's domain of the sum, "X4POINTS".
const DOMAIN: u64 = 0x5834_504f_494e_5453;

/// Where X4 takes the map of the points from, as the order that goes takes itself off: `mov r10, [rip + how far]`.
const MAP_AT: u32 = 0x107_7327;
/// That instruction, without how far.
const TAKES: [u8; 3] = [0x4c, 0x8b, 0x15];

/// In the map: its first node. X4 has it as a tree, in the order of `OF` and `NUMBER`.
pub(super) const TOP: usize = 8;
/// In a node: the two below it,
pub(super) const BELOW: [usize; 2] = [8, 0x10];
/// the order whose script made the point, null: a player gave it,
pub(super) const OF: usize = 0x20;
/// its number, for a player's,
pub(super) const NUMBER: usize = 0x28;
/// whether the last one to come releases all, and whether the first one does,
pub(super) const BY_ITSELF: [usize; 2] = [0x30, 0x31];
/// how many have reached it,
pub(super) const REACHED: usize = 0x34;
/// and its orders, first and behind the last.
pub(super) const ORDERS: [usize; 2] = [0x38, 0x40];
/// In an order: which point it has, as in a node: the order that made it and the number, both 0: none;
pub(super) const ITS: [usize; 2] = [0x38, 0x40];
/// and how far it is: 1 not at work, 2 on its way, 3 reached, 4 released.
pub(super) const HOW_FAR: usize = 0x48;
/// See `HOW_FAR`.
pub(super) const IS_THERE: u32 = 3;
/// In the word an order's list has about its point, beside the number: it is reached.
const SAYS_THERE: u32 = 1 << 31;

/// A tree of X4's is never as deep.
const DEEP: usize = 64;
/// Points, and orders of one, at most: more is no map.
const MOST: usize = 1 << 12;

/// A ship's orders are made anew: the old ones leave their points, and the new ones come back to them.
static ARE_ANEW: AtomicBool = AtomicBool::new(false);
/// See the head.
static POINTS: AtomicU64 = AtomicU64::new(0);
static TIED: AtomicU64 = AtomicU64::new(0);
static CAME: AtomicU64 = AtomicU64::new(0);
static AT: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static GONE: AtomicU64 = AtomicU64::new(0);
static KEPT: AtomicU64 = AtomicU64::new(0);
static KEPT_HERE: AtomicU64 = AtomicU64::new(0);
static SCRIPTS: AtomicU64 = AtomicU64::new(0);
static FULL: AtomicU64 = AtomicU64::new(0);

/// X4's functions are the ones we know.
pub(super) fn prepared() -> bool {
    let is_known = |&(rva, digest): &(u32, &CStr)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    };
    CALLED.iter().all(is_known) && released::prepared()
}

/// Another session begins.
pub(super) fn forget() {
    for own in [&POINTS, &TIED, &CAME, &AT, &SUM, &GONE, &KEPT, &KEPT_HERE, &SCRIPTS, &FULL] {
        own.store(0, Relaxed);
    }
    released::forget();
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pt_points", POINTS.load(Relaxed)).u64("sown_pt_orders", TIED.load(Relaxed));
    row.u64("sown_pt_reached", CAME.load(Relaxed)).u64("sown_pt_at", AT.load(Relaxed));
    row.hex_u64("sown_pt_sum", SUM.load(Relaxed));
    row.u64("sown_pt_kept", KEPT.load(Relaxed)).u64("sown_pt_kept_here", KEPT_HERE.load(Relaxed));
    row.u64("sown_pt_gone", GONE.load(Relaxed));
    released::fields(row);
    row.u64("sown_pt_scripts", SCRIPTS.load(Relaxed)).u64("sown_pt_full", FULL.load(Relaxed));
}

/// One point, as X4 keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Point {
    /// X4's node.
    pub(super) node: Address,
    /// The order whose script made it; null: a player gave it.
    pub(super) of: Address,
    /// Its number, for a player's.
    pub(super) number: u32,
    /// The last one to come releases all; the first one does.
    pub(super) by_itself: [bool; 2],
    /// How many have reached it, by X4's count.
    pub(super) reached: u32,
    /// Its orders: where the first stands in X4's list, and where the list ends.
    orders: [usize; 2],
}

impl Point {
    /// Of the live `node`.
    fn read(node: Address) -> Self {
        let long = |at: usize| node.offset(at).load_plain::<usize>();
        let word = |at: usize| node.offset(at).load_plain::<u32>();
        let is = |at: usize| node.offset(at).load_plain::<u8>() != 0;
        Self {
            node,
            of: Address::new(long(OF)),
            number: word(NUMBER),
            by_itself: BY_ITSELF.map(is),
            reached: word(REACHED),
            orders: ORDERS.map(long),
        }
    }

    /// Of the node of which X4 hands on what stands from `BY_ITSELF` on.
    pub(super) fn behind(has: Address) -> Self {
        Self::read(Address::new(has.value() - BY_ITSELF[0]))
    }

    /// Its orders, in X4's order.
    pub(super) fn orders(&self) -> impl Iterator<Item = Address> {
        let [first, end] = self.orders;
        let all = (first..end).step_by(size_of::<Address>()).take(MOST);
        all.map(|at| Address::new(at).load_plain::<Address>())
    }

    /// How many.
    pub(super) fn count(&self) -> usize {
        self.orders[1].saturating_sub(self.orders[0]) / size_of::<Address>()
    }
}

/// `each` gets every point of the map at `map`. False: not all, this is no map of X4's.
pub(super) fn each(map: Address, mut each: impl FnMut(&Point)) -> bool {
    let mut waits = [Address::NULL; DEEP];
    waits[0] = map.offset(TOP).load_plain::<Address>();
    let (mut count, mut met) = (1, 0);
    while count > 0 {
        count -= 1;
        let node = waits[count];
        if node.is_null() {
            continue;
        }
        met += 1;
        let Some(room) = waits.get_mut(count..count + BELOW.len()).filter(|_| met <= MOST) else {
            return false;
        };
        for (to, at) in room.iter_mut().zip(BELOW) {
            *to = node.offset(at).load_plain::<Address>();
        }
        count += BELOW.len();
        each(&Point::read(node));
    }
    true
}

/// X4's map, by X4's own instruction; None: that is another one, or there is no map yet.
fn map() -> Option<Address> {
    if !image::mapped(MAP_AT) {
        return None;
    }
    let at = image::address(MAP_AT);
    let [a, b, c, far @ ..] = at.read::<[u8; 7]>()?;
    if [a, b, c] != TAKES {
        return None;
    }
    let from = at.value().wrapping_add(7).wrapping_add_signed(i32::from_le_bytes(far) as isize);
    Address::new(from).read::<Address>().filter(|map| !map.is_null())
}

/// How far `order` is.
pub(super) fn how_far(order: Address) -> u32 {
    order.offset(HOW_FAR).load_plain::<u32>()
}

/// The point `order` has: the order that made it and the number, as in a node. None: it has none.
pub(super) fn its(order: Address) -> Option<(Address, u32)> {
    let [of, number] = ITS;
    let own = (order.offset(of).load_plain::<Address>(), order.offset(number).load_plain::<u32>());
    (own != (Address::NULL, 0)).then_some(own)
}

/// One number for the orders of `point` that `named` has a number for: which point, whose, how far. X4 has the orders as they came into
/// the list, which is each PC's own, so they are added up. 0: none.
pub(super) fn number_of(point: &Point, named: impl Fn(Address) -> Option<u64>) -> u64 {
    let own = |order: Address| {
        let name = named(order)?;
        Some(lockstep::seed(DOMAIN, point.number.into(), name, how_far(order).into(), 0, 0))
    };
    point.orders().filter_map(own).fold(0, u64::wrapping_add)
}

/// Who works out the ship of `order`; None: it is gone.
pub(super) fn decided(order: Address) -> Option<Decides> {
    let ship = registry::find(order.offset(ai_order::proposed::SHIP).load_plain::<u64>()).map(Address::of)?;
    Some(decides(local::sector_key(ship.value())))
}

/// The number of `order` when every PC works its ship out.
pub(super) fn everybodys(order: Address) -> Option<u64> {
    (decided(order) == Some(Decides::Everyone)).then(|| orders::number(order))
}

/// The point `number` a player gave; None: no order has it here.
pub(super) fn with_number(number: u32) -> Option<Point> {
    let mut found = None;
    each(map()?, |point| {
        if point.of.is_null() && point.number == number {
            found = Some(*point);
        }
    });
    found
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    if !tick.is_multiple_of(EVERY) {
        return;
    }
    let Some(map) = map() else { return };
    let [mut points, mut tied, mut came, mut scripts, mut sum] = [0u64; 5];
    let is_whole = each(map, |point| {
        released::look(point);
        if point.count() == 0 {
            return; // X4 keeps one for its two switches
        }
        if !point.of.is_null() {
            scripts += 1;
            return;
        }
        points += 1;
        tied += point.count() as u64;
        came += u64::from(point.reached);
        sum = sum.wrapping_add(number_of(point, everybodys));
    });
    if !is_whole {
        count(&FULL);
    }
    for (to, own) in [(&POINTS, points), (&TIED, tied), (&CAME, came), (&AT, tick), (&SCRIPTS, scripts)] {
        to.store(own, Relaxed);
    }
    if sum != 0 {
        SUM.store(lockstep::seed(SUM.load(Relaxed), tick, sum, 0, 0, 0), Relaxed);
    }
}

/// What the list of a ship's orders says of the point of `order`: the number of one a player gave, and in a list for the others'
/// maps (`is_shown`) whether it is reached. 0: nothing. The points of X4's own script are made by it once more.
pub(super) fn told(order: Address, is_shown: bool) -> u32 {
    let players = its(order).filter(|&(of, number)| of.is_null() && number < SAYS_THERE);
    let is_there = is_shown && how_far(order) == IS_THERE;
    players.map_or(0, |(_, number)| number | if is_there { SAYS_THERE } else { 0 })
}

/// Give `order`, which is made anew and not at work, the point its list `told` of.
pub(super) fn give(give: GiveFn, order: Address, told: u32) {
    let number = told & !SAYS_THERE;
    if number != 0 {
        give(order, &[0, 0, number, 0], 0);
    }
}

/// The copy `order` has reached its point, when its list `told` so: X4's script does not say it here.
pub(super) fn comes(order: Address, told: u32) {
    if told & SAYS_THERE == 0 || its(order).is_none() {
        return;
    }
    let Some(map) = map() else { return };
    counts_in(map, order);
}

/// The same, with X4's map.
pub(super) fn counts_in(map: Address, order: Address) {
    each(map, |point| {
        if its(order) == Some((point.of, point.number)) {
            order.offset(HOW_FAR).store_plain::<u32>(IS_THERE);
            point.node.offset(REACHED).store_plain::<u32>(point.reached + 1);
        }
    });
}

/// How many orders in the queue of `ship` have a point a player gave.
fn in_queue(ship: Address) -> u64 {
    orders::queue(ship).filter(|&order| told(order, false) != 0).count() as u64
}

/// So many had one before the orders of a ship are made anew; as long as this is there, they are.
pub(super) struct Had(u64);

impl Drop for Had {
    fn drop(&mut self) {
        ARE_ANEW.store(false, Relaxed);
    }
}

/// The orders of `ship` are made anew from now on. Until they are, its points release nobody (`released`): between the old order that
/// goes and the new one that comes, whoever waits there stands alone and looks like all.
pub(super) fn had(ship: Address) -> Had {
    ARE_ANEW.store(true, Relaxed);
    Had(in_queue(ship))
}

/// See `had`.
pub(super) fn are_anew() -> bool {
    ARE_ANEW.load(Relaxed)
}

/// The orders of `ship`, of which so many `had` one, have been made anew, on every PC.
pub(super) fn has(ship: Address, had: Had) {
    counts(&KEPT, ship, had);
}

/// The same for a copy, on this PC.
pub(super) fn has_here(ship: Address, had: Had) {
    counts(&KEPT_HERE, ship, had);
}

/// See `has`: `kept` counts those that have theirs again.
fn counts(kept: &AtomicU64, ship: Address, had: Had) {
    let has = in_queue(ship);
    kept.fetch_add(has, Relaxed);
    GONE.fetch_add(had.0.saturating_sub(has), Relaxed);
}
