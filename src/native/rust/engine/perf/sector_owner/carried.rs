//! What X4 has told a ship's autopilot and not carried out yet, when the ship's state is read or written.
//! X4 keeps its orders to the autopilots in one list and carries them out late in the next step: behind its events and its
//! scripts, before the pathing. Two of them say in which zone a ship counts its place, and where it is: they wait whenever a
//! ship was hung into another zone, by X4 itself or by a turn of ours. So a ship was read, and written, in the middle of its
//! change of zone:
//! - A turn hung it into the zone it was told, by X4's own way, which orders both: the zone, and the place this PC had the
//!   ship at until then. They ran behind the turn, and the second laid that old place over the one just told. MEASURED
//!   (s82c-pairs, sector 82c78): three ships were put from one zone into another at step 3,791 and again at 3,877, for they
//!   had gone back in between.
//! - Its owner read it between the change and the order. It was told to hang in the new zone while its autopilot still
//!   counted in the old one, and on the other PCs no order came behind that. That this is why sixteen ships of that game
//!   had an autopilot in another zone than their own at step 2,250, some of them for 50 s, is an inference.
//!
//! So what waits for these ships is carried out before they are read or written, in X4's order and by X4's own code, and is
//! gone from the list. What waits for all other ships stays.
//! AND WHAT A CROSSING TOLD A SHIP'S AUTOPILOT IS CARRIED OUT IN THE CROSSING (`crossed`), by every PC in the same step. An
//! owner reads a turn from the list of ships it made when the turn began, and a ship that had crossed since was in it still:
//! on that PC alone its change of space came a pass early. MEASURED, pr85-old: the ship crossed at step 1,431, the
//! autopilot of one PC worked out its next leg in the new space and that of the other in the old one, and they flew apart;
//! x85-four, step 1,047: the owner of the old sector alone was 8 m off, of four PCs. So behind a crossing nothing waits for
//! the ship, and no turn and no look touches one that does not lie in its sector now (`sown_ao_not_here`).
//! AND SO IS WHAT A PUT TOLD IT (`put`), when a ship stays where it is and is set anew on every PC (`leave::stays`). The ship a
//! player flies gets six orders with that: its zone, its place, its speed and its way planned anew. They waited for the next
//! step, unless another ship was put behind it in the same one. But a click of that player's that names the ship waits for the
//! put (`clicks_wait`), so the ship's owner reads it for that click right behind (`quick`), and carried them out: on that PC
//! alone the ship began its new way a pass earlier. MEASURED, docks17-own1 (step 3,271) and docks17-start1 (3,182, 3,296, 3,396):
//! `sown_ao_read` six more on PC 1 and none on PC 2 at each of the four, its new way worked out in 3,272 | 3,273 and in
//! 3,183 | 3,184, and from then on the ship was one step behind on PC 2 until it docked a step later there. In the one put of
//! these games that parted nothing (3,192) another ship's put had carried the six out on both. That it was the piece for the
//! click that read the ship is an inference: such pieces were told in these spans, on PC 1 alone.
//! ONLY WHERE A DIFFERENCE FOR ONE STEP DOES NO HARM: until X4 would have carried an order out, a ship says from what its
//! controller keeps where it is and how fast, and behind it from its pathing bank. That is so in three places. An owner reads
//! a turn, or a ship that crosses: how it flies is its owner's to say. Another PC writes a turn: the pilots there stand
//! still. And the look at a hand-over: every PC does it in the same step.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{navigation_agent, pathing_manager};
use x4::{Address, Row, image};

use super::wings::{self, OrderFn};
use super::{hushed, local};
use crate::perf::v3_register::wake;

/// In the table of an order's class: what carries it out.
const CARRY: usize = 8;

/// Orders carried out before their ship was read,
static READ: AtomicU64 = AtomicU64::new(0);
/// and before its state was written. Each PC's own numbers.
static WRITTEN: AtomicU64 = AtomicU64::new(0);
/// Such orders that nobody can carry out, for the ship has no autopilot here: X4 would have passed them over, too.
static NOBODYS: AtomicU64 = AtomicU64::new(0);
/// Orders carried out in the crossing that gave them, of ships that came into a place that is everybody's: on every PC the same.
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// Those of ships that came into a sector with an owner: each PC's own number. Near its player X4 gives a ship another way to fly
/// than far from everybody, by an order more. MEASURED (recorded game I, 0533, step 5,104): 849 | 848.
static CROSSED_THERE: AtomicU64 = AtomicU64::new(0);
/// and in the put of a ship that stays. The same on every PC, too.
static PUT: AtomicU64 = AtomicU64::new(0);
/// Orders left waiting because their ship was in the list of a turn or a look and lies in another place by now. Each PC's
/// own number.
static NOT_HERE: AtomicU64 = AtomicU64::new(0);
/// Limits of an autopilot's making (the fourth copy of its flight limits: how far it looks for obstacles) that were
/// others here than told, and were written: this PC's own number.
static LIMITS: AtomicU64 = AtomicU64::new(0);
/// Those of them that say how a ship turns when it begins to fight another way: each PC's own number, too.
static TURNS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&READ, &WRITTEN, &NOBODYS, &CROSSED, &CROSSED_THERE, &PUT, &NOT_HERE, &LIMITS, &TURNS]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Orders carried out before their ship was read, until now (`in_wait`).
pub(super) fn before_reading() -> u64 {
    READ.load(Relaxed)
}

/// Between two steps, when no pathing is at work: what waits for the ships among `runtimes` is carried out now. `told`:
/// their state is about to be written, else to be read. `sector`: only for those that lie in it now, NULL: wherever they are.
fn first(runtimes: &mut [u64], told: bool, sector: Address) {
    let Some(list) = list() else { return };
    runtimes.sort_unstable();
    let is_one = |ship: u64| {
        let is_named = runtimes.binary_search(&ship).is_ok();
        let goes = is_named && is_here(sector, || sector_of(ship));
        NOT_HERE.fetch_add(u64::from(is_named && !goes), Relaxed);
        goes
    };
    // Each PC has orders of its own, so what X4 makes or draws in them is this PC's own, too.
    let [done, nobodys] = local::by_some(|| carry(list, is_one, wings::agent_of, wake::formation_ends));
    let count = if told { &WRITTEN } else { &READ };
    count.fetch_add(done, Relaxed);
    NOBODYS.fetch_add(nobodys, Relaxed);
}

/// Every PC in the record's step, behind a crossing: what waits for a ship that `is_one`, by its runtime ID, the one that
/// crossed or one docked in it, is carried out now. All do the same, so it is no PC's own. `is_everybodys`: where it is now.
pub(super) fn crossed(is_everybodys: bool, is_one: impl Fn(u64) -> bool) {
    by_all(is_one, if is_everybodys { &CROSSED } else { &CROSSED_THERE });
}

/// The same behind the put of a ship that stays where it is, for it and those docked in it.
pub(super) fn put(is_one: impl Fn(u64) -> bool) {
    by_all(is_one, &PUT);
}

/// See `crossed`; `count` has how many orders these were.
fn by_all(is_one: impl Fn(u64) -> bool, count: &AtomicU64) {
    let Some(list) = list() else { return };
    let [done, nobodys] = carry(list, is_one, wings::agent_of, wake::formation_ends);
    count.fetch_add(done, Relaxed);
    NOBODYS.fetch_add(nobodys, Relaxed);
}

/// X4's list of its orders to the autopilots; None: X4 has no pathing yet.
fn list() -> Option<Address> {
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    (!manager.is_null()).then(|| manager.offset(pathing_manager::ORDERS))
}

/// A ship that `lies` in a sector, None: in none, is one of those asked for: every one when `sector` is NULL, else what lies
/// in that.
pub(super) fn is_here(sector: Address, lies: impl FnOnce() -> Option<Address>) -> bool {
    sector.is_null() || lies() == Some(sector)
}

/// The sector the ship with the runtime ID `ship` lies in; None: in none, or it has no autopilot.
fn sector_of(ship: u64) -> Option<Address> {
    let object = wings::agent_of(ship)?.offset(navigation_agent::COMPONENT).read::<usize>()?;
    local::sector_of(object)
}

/// Every order in X4's `list` for a ship that `is_one`, by its runtime ID, is carried out by the autopilot `agent` has for
/// it, and struck: also one that such an order adds. `awake` hears of the autopilot before and after, for an order may change
/// its formation. How many were carried out, and how many could not be.
pub(super) fn carry(
    list: Address,
    is_one: impl Fn(u64) -> bool,
    agent: impl Fn(u64) -> Option<Address>,
    awake: impl Fn(Address),
) -> [u64; 2] {
    let mut count = [0; 2];
    let mut next = hushed::first_of(list);
    for _ in 0..hushed::ENTRIES {
        let Some(node) = next else { break };
        let ship = node.offset(hushed::SHIP).load_plain::<u64>();
        if ship != 0 && is_one(ship) {
            node.offset(hushed::SHIP).store_plain::<u64>(0);
            let order = node.offset(hushed::ORDER).load_plain::<Address>();
            let agent = agent(ship).filter(|_| !order.is_null());
            if let Some(agent) = agent {
                let own = order.load_plain::<Address>().offset(CARRY).load_plain::<Address>();
                awake(agent);
                own.as_c_fn::<OrderFn>().expect("sector_owner: an order's own function")(order, agent);
                awake(agent);
            }
            count[usize::from(agent.is_none())] += 1;
        }
        next = hushed::behind(list, node); // looked up only now, for the order may have added one
    }
    count
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ao_read", READ.load(Relaxed));
    row.u64("sown_ao_written", WRITTEN.load(Relaxed));
    row.u64("sown_ao_nobodys", NOBODYS.load(Relaxed));
    row.u64("sown_ao_crossed", CROSSED.load(Relaxed));
    row.u64("sown_ao_not_here", NOT_HERE.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ao_crossed_there", CROSSED_THERE.load(Relaxed));
}

/// So many limits of a crossing ship were set as its owner has them, `turns` of them how it turns.
fn limits_put(count: u64, turns: u64) {
    LIMITS.fetch_add(count, Relaxed);
    TURNS.fetch_add(turns, Relaxed);
}

/// The part of the `PERF_LAST` row.
pub(super) fn last_fields(row: &mut Row<'_>) {
    row.u64("sown_ao_limits", LIMITS.load(Relaxed));
    row.u64("sown_ao_put", PUT.load(Relaxed));
}

/// The part of the `PERF_NOW` row. Above 0: ships had been made here with another way to turn in a fight than on their owner's PC,
/// and have his since (0593, row 450).
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_ao_turns", TURNS.load(Relaxed));
}

/// Before a ship is read or written there (session/own_snap/zone_of.h), and behind that.
mod to_c {
    x4::c_api_function! {
        [] x4sown limits_put(count: u64, turns: u64) = super::limits_put(count, turns)
    }
    x4::c_api_function! {
        [] x4sown orders_first(runtimes: *mut u64, count: usize, told: i32, sector: usize) =
            super::first(x4::c::slice_mut(runtimes, count), told != 0, x4::Address::new(sector))
    }
}
