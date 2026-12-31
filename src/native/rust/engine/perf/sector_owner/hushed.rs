//! What a ship raised and nobody has heard yet when it leaves an owned sector. X4 delivers such an event in the step after
//! the one it is raised in. The ships of an owned sector fly on, on every PC, so each PC's copy of a ship raises its own.
//! While it is in that sector its owner's counts and the others are deaf (`news`). But what is raised in the last step
//! before the crossing is delivered behind it, to the pilot who has just begun anew, and then on one PC only.
//! MEASURED (s69-long): the miner 575dc touched its gate again on one PC in the very step it crossed in. There its pilot
//! heard that it had entered a gate, looked for work at once and took four runtime IDs more than on the other PC (step
//! 2,367). Of 40 crossings in three games 8 had an order's end (`AIOrderCancelledEvent`) on one PC only: each PC takes away
//! the orders its own copy of the ship had, and the owner's come instead (`orders::rebuild`).
//! So in the step of the crossing every PC forgets what waits of the old way and of the old orders. Nobody misses it: the
//! owner's gate, the one the ship left by, was heard while the ship waited for its record; and an order made anew was
//! never called off. The same for the ways of all ships of a sector that is nobody's from this step on, behind the end of
//! the scripts there, which raises such an end once more.
//! The same with what the end of a pilot's scripts has told the ship's autopilot: to give its way up, to look out for others
//! again, to fly as ever. X4 keeps that in one list and carries it out in the next step, behind the crossing, over the
//! state every PC has just been told (session/own_snap/speed_of.h empties the list before that). The owner's scripts are at
//! work and clean up so, a copy's stand still: MEASURED in q70-first, of 193 crossings alone in their step the owner had
//! more in the list at 129 and less at 30, 'look out for others' 257 | 69 times. What the crossing itself tells the
//! autopilot, and the pilot when he begins anew, comes after it and is the same everywhere.
//! And the same when the scripts of a sector end because it is handed over (`travel`): for whoever came in after its people
//! were told no turn puts right what each PC's list then does. MEASURED: up to the partings of m76-fly, m76-late, m78-fly,
//! m78-late, s76-fly and s77-fly the ships of a sector flew otherwise right behind its hand-over in 4 of the 6 spans with such
//! an end, and in none without one. That this list is why is an inference: `sown_hu_waited_sum` shows it.
//! The owner's own list is carried out all the same, and the last turn tells what came of it: the ships give their ways up,
//! brake and stand until the sector opens. X4 does so whenever a pilot's scripts end, and has the next ones at work in the same
//! moment; here they begin when all PCs are alike. For a ship with a player in it that is no small thing: their autopilot
//! stops because somebody else comes near. MEASURED (docks09-land2, kit 0509): player 2's ship braked at step 1,049 and stood
//! until about 2,110. So the owner, too, forgets what the end told such a ship (`handing_over`), and it flies on by the way it
//! has. That way is given up by the scripts that begin when the sector opens: X4's autopilot script always asks for that with its
//! first order to fly (READING). Not so for everybody else: a ship that stands is found alike sooner (INFERENCE).
//! Not forgotten: a change of zone or sector and a way point reached, which X4 itself listens to, and the end of a travel
//! mode, which is due later: each PC has its own.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{event_source, pathing_manager, std_list_node, x4_map};
use x4::{Address, Row, image, lockstep};

/// X4's cancel: whose events, the number of their kind, the time from which on; -1: all of them.
type CancelFn = extern "C" fn(Address, i32, f64);

/// What waits for a source of events stands here, in one of X4's maps; 0: there never was any (its cancel reads it).
const WAITING: usize = 0x20;
/// X4's numbers of what a flight tells the pilot's scripts: a way point is near, a boost has stopped, an anomaly entered, a gate
/// entered, the target is none. Only scripts listen to these five, and missiles to the first. The end of a pilot's scripts stops a
/// boost, too, and the pilot who begins anew behind it would hear of that on his owner's PC alone (`ends`).
const FLIGHT: [i32; 5] = [0x15, 0x36, 0xad, 0xae, 0x1d4];
/// An order was called off, and one may begin: heard by scripts alone, but by some of X4's missions, too (a scout's, a patrol):
/// what a ship raised in the very step of its crossing they hear on no PC.
const ORDERS: [i32; 2] = [CALLED_OFF, 0x0e];
/// The first of these.
const CALLED_OFF: i32 = 0x0b;
/// All.
const FOREVER: f64 = -1.0;
/// In a node of X4's list of what the autopilots are told: the next one,
const NEXT: usize = 0;
/// and the runtime ID of the ship it is for. X4 looks the ship up when it carries the list out; one it does not find is
/// passed over, and the entry freed like the others (0xeace40).
pub(super) const SHIP: usize = 0x10;
/// and the order, an object of X4's: its first word says of which class.
pub(super) const ORDER: usize = 0x18;
/// The class of the one that puts an autopilot where its ship is (`U::Path::SetOffsetOrder`). X4 tells it that anew in each step
/// for a ship a player flies by hand, and behind a hand-over it waits only on the PCs that took the owner's word for where the
/// ship is. MEASURED (near17-meet, test-meets-0517): at each of six hand-overs the others had just this one more, for the
/// owner's player's ship, and the ship flew alike on both PCs from the next step on. So it is not counted.
pub(super) const STANDS_THERE: u64 = 0x2c5_14b8;
/// Entries looked through at most: more than ever wait.
pub(super) const ENTRIES: usize = 65_536;

/// Events forgotten of flights,
static FLIGHTS: AtomicU64 = AtomicU64::new(0);
/// and of orders,
static ORDERED: AtomicU64 = AtomicU64::new(0);
/// and what autopilots were told by scripts that ended. Each PC's own numbers.
static WAYS: AtomicU64 = AtomicU64::new(0);
/// The same of scripts that ended because their sector is handed over.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Of these what the owner's own scripts told ships with a player in them.
static THEIRS: AtomicU64 = AtomicU64::new(0);
/// What waited for the ships of a sector behind its hand-over, all of them together, and which ships and orders these were.
/// The same on every PC. Without `STANDS_THERE`.
static WAITED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Another session begins.
pub(super) fn forget() {
    FLIGHTS.store(0, Relaxed);
    ORDERED.store(0, Relaxed);
    WAYS.store(0, Relaxed);
    ENDED.store(0, Relaxed);
    THEIRS.store(0, Relaxed);
    WAITED.iter().for_each(|own| own.store(0, Relaxed));
}

/// The last of what X4's autopilots are told in the next step; null: there is no list.
pub(super) fn last_told() -> Address {
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if manager.is_null() { Address::NULL } else { last_of(manager.offset(pathing_manager::ORDERS)) }
}

/// Every PC in the step of a crossing, between two steps, when no pathing is at work: of what came behind `last` in the
/// list nothing for a ship `is_one` says yes to is ever carried out.
pub(super) fn told_since(last: Address, is_one: impl Fn(u64) -> bool) {
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if !manager.is_null() {
        WAYS.fetch_add(forget_ways(manager.offset(pathing_manager::ORDERS), last, is_one), Relaxed);
    }
}

/// Between two steps: `ends` stops scripts, and of what they tell autopilots by it nothing is ever carried out, whichever
/// ship it is for. What was in the list before stays: what a crossing in this step told is the same on every PC.
pub(super) fn ending<T>(ends: impl FnOnce() -> T) -> T {
    ending_for(ends, |ship| ship != 0, &ENDED)
}

/// The owner of a sector that is handed over, between two steps: `ends` stops its people's scripts. What they tell autopilots by
/// it goes with the last turn, but nothing for the ships `is_theirs` says yes to is ever carried out: those fly on.
pub(super) fn handing_over(ends: impl FnOnce(), is_theirs: impl Fn(u64) -> bool) {
    ending_for(ends, |ship| ship != 0 && is_theirs(ship), &THEIRS);
}

/// See `ending`: for the ships `is_one` says yes to; `count` has how many orders these were.
fn ending_for<T>(ends: impl FnOnce() -> T, is_one: impl Fn(u64) -> bool, count: &AtomicU64) -> T {
    let last = last_told();
    let done = ends();
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if !manager.is_null() {
        count.fetch_add(forget_ways(manager.offset(pathing_manager::ORDERS), last, is_one), Relaxed);
    }
    done
}

/// Every PC, behind all that is done in the step of a hand-over: what waits for the ships `key` has a key for is counted.
pub(super) fn count_waiting(key: impl Fn(u64) -> Option<u64>) {
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if manager.is_null() {
        return;
    }
    let class = |order: Address| order.read::<Address>().map_or(0, |table| image::rva900_of(table) as u64);
    let found = waiting_for(manager.offset(pathing_manager::ORDERS), key, class);
    WAITED.iter().zip(found).for_each(|(own, more)| {
        own.fetch_add(more, Relaxed);
    });
}

/// See `count_waiting`: how many, and their sum in whatever order they stand.
pub(super) fn waiting_for(
    list: Address,
    key: impl Fn(u64) -> Option<u64>,
    class: impl Fn(Address) -> u64,
) -> [u64; 2] {
    let end = list.load_plain::<Address>();
    let next = |node: Address| Some(node.offset(NEXT).load_plain::<Address>()).filter(|&next| next != end);
    if end.is_null() {
        return [0; 2];
    }
    core::iter::successors(next(end), |&node| next(node)).take(ENTRIES).fold([0; 2], |[count, sum], node| {
        let ship = node.offset(SHIP).load_plain::<u64>();
        let Some(key) = Some(ship).filter(|&ship| ship != 0).and_then(&key) else { return [count, sum] };
        let class = class(node.offset(ORDER).load_plain::<Address>());
        if class == STANDS_THERE {
            return [count, sum];
        }
        let one = lockstep::mix(lockstep::mix(key) ^ class);
        [count + 1, sum.wrapping_add(one)]
    })
}

/// The first node of X4's `list`; None: nothing waits, or there is no list.
pub(super) fn first_of(list: Address) -> Option<Address> {
    Some(list.load_plain::<Address>()).filter(|end| !end.is_null()).and_then(|end| behind(list, end))
}

/// The node behind `node` in X4's `list`; None: that was the last.
pub(super) fn behind(list: Address, node: Address) -> Option<Address> {
    let next = node.offset(NEXT).load_plain::<Address>();
    Some(next).filter(|&next| next != list.load_plain::<Address>())
}

/// The last node of X4's `list`; its end when it is empty.
pub(super) fn last_of(list: Address) -> Address {
    let end = list.load_plain::<Address>();
    if end.is_null() { end } else { end.offset(std_list_node::PREV).load_plain::<Address>() }
}

/// See `told_since`; how many they were.
pub(super) fn forget_ways(list: Address, last: Address, is_one: impl Fn(u64) -> bool) -> u64 {
    let end = list.load_plain::<Address>();
    let next = |node: Address| Some(node.offset(NEXT).load_plain::<Address>()).filter(|&next| next != end);
    if end.is_null() || last.is_null() {
        return 0;
    }
    core::iter::successors(next(last), |&node| next(node)).take(ENTRIES).fold(0, |gone, node| {
        let ship = node.offset(SHIP);
        let own = is_one(ship.load_plain::<u64>());
        if own {
            ship.store_plain::<u64>(0);
        }
        gone + u64::from(own)
    })
}

/// Every PC in the same step: nobody hears what the way of `ship` raised until now.
pub(super) fn flight(ship: Address) {
    FLIGHTS.fetch_add(hush(ship, &FLIGHT, x4s_cancel), Relaxed);
}

/// Every PC in the same step: nobody hears what became of the orders of `ship` until now.
pub(super) fn orders(ship: Address) {
    ORDERED.fetch_add(hush(ship, &ORDERS, x4s_cancel), Relaxed);
}

/// The orders this PC's copy of `ship` had were taken away and the owner's made: nobody hears that they were called off.
pub(super) fn made_anew(ship: Address) {
    ORDERED.fetch_add(hush(ship, &[CALLED_OFF], x4s_cancel), Relaxed);
}

/// Every PC in the same step: nobody hears what of these `kinds` waits at `source`. How many there were.
pub(super) fn all_of(source: Address, kinds: &[i32]) -> u64 {
    hush(source, kinds, x4s_cancel)
}

/// See `CancelFn`.
fn x4s_cancel(source: Address, kind: i32) {
    let cancel: CancelFn = event_source::proposed::function::CANCEL_PENDING_EVENTS_99A870.as_c_fn();
    cancel(source, kind, FOREVER);
}

/// The events of these `kinds` that wait at `source` are gone; how many there were. X4 is asked even when nothing waits:
/// its cancel first brings in what a helper raised and what is not in the map yet (that is not counted).
pub(super) fn hush(source: Address, kinds: &[i32], cancel: impl Fn(Address, i32)) -> u64 {
    let before = waiting(source);
    kinds.iter().for_each(|&kind| cancel(source, kind));
    before.saturating_sub(waiting(source))
}

/// How many events wait at `source`.
fn waiting(source: Address) -> u64 {
    let map = source.offset(WAITING).load_plain::<Address>();
    if map.is_null() { 0 } else { map.offset(x4_map::SIZE).load_plain::<u64>() }
}

/// The part of the `PERF_MORE` row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_hu_flights", FLIGHTS.load(Relaxed));
    row.u64("sown_hu_orders", ORDERED.load(Relaxed));
    row.u64("sown_hu_ways", WAYS.load(Relaxed));
    row.u64("sown_hu_ended", ENDED.load(Relaxed));
    row.u64("sown_hu_theirs", THEIRS.load(Relaxed));
    row.u64("sown_hu_waited", WAITED[0].load(Relaxed));
    row.hex_u64("sown_hu_waited_sum", WAITED[1].load(Relaxed));
}
