//! Who is awake again, seen where X4 changes a ship from outside the pass.
//!
//! X4 has one place for that: PathingManager::ApplyQueuedOrders (0xeace40), on the frame thread between the end of a
//! pass and the bank swap (and in a save): new path points, context, flight model (near or far), pose, velocity,
//! formations, collisions, each an order with its ship's runtime ID. Its calls are ours: the queue is looked through
//! before X4 empties it, and every ship in it is awake, with its formation as it was before and as it is after.
//!
//! An order that waits when a pass begins counts as well: a ship set to a pose has it in the bank read at once, and
//! the order behind it. So does a ship whose flight parameters were written, which X4 does without an order (`slots`).
//!
//! Two orders name a second ship: to join a leader's formation, and to take a wingman into one's own. When such an order
//! fails, X4 marks both ships, and the next update of each tells its script so; but the second one is in no formation with
//! the first then. So it is awake, too, by its name in the order. Before, it slept with its mark until its turn, up to
//! eleven steps, and its script heard late of an order that had failed.
//!
//! And so does a ship whose state another PC sent (`told`): that is written by hand, between two steps.
//!
//! A sleeper's controller was not stamped. X4's refresh skips a controller stamped from the bank it reads now, and
//! with the banks taking turns that is every second step. A woken ship's controller is therefore stamped before the
//! swap as it would have been in this step: the refresh of the next one, and no call before it, takes what the order
//! left.
//!
//! The same calls tell `determinism::navigation::left_leader` when the orders begin and end, also with the register off.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{formation, navigation_agent, navigation_controller, pathing_manager, positional};
use x4::facts::{self, SiteKind};
use x4::guard::{self, Filter};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, image};

use super::slots;
use crate::determinism::navigation::left_leader;
use crate::determinism::navigation::path_determinism::path_of;
use crate::determinism::navigation::path_parallel::fast_cheap::{
    AGENT_FORMATION_PARENT, AGENT_PENDING_EVENTS,
};

/// X4's ApplyQueuedOrders(manager).
const APPLY: u32 = 0x00ea_ce40;
/// Its calls: the swap's, the save's, and one that only a load, a new game and an import reach (0x1071a70, behind
/// 0x120bca0), never a step. The load's own is not needed: it makes every ship new.
static CALLS: [facts::Site; 3] = [
    facts::Site::new(0x00ea_c1a9, &[], None, APPLY, SiteKind::Call, 0),
    facts::Site::new(0x009f_1a2b, &[], None, APPLY, SiteKind::Call, 0),
    facts::Site::new(0x0107_1a93, &[], None, APPLY, SiteKind::Call, 0),
];
/// ApplyQueuedOrders.
type Apply = extern "C" fn(usize) -> usize;
/// Our jumps' bytes.
const PAGE: usize = 4096;

/// The queue's first node behind its sentinel; a node's next, ship and order.
const NODE_NEXT: usize = 0;
/// The ship's runtime ID.
const NODE_SHIP: usize = 0x10;
/// The order.
const NODE_ORDER: usize = 0x18;
/// In an order's table: what carries it out.
const ORDER_WORK: usize = 8;
/// The two orders that name a second ship by its runtime ID, each by what carries it out and where the name is:
/// AddToFormationOfOrder its leader, CreateOrUpdateFormationOrder its wingman.
const NAMING: [(u32, usize); 2] = [(0xe9_7dd0, 8), (0xe9_7a70, 0x10)];
/// An Agent's mark that a formation order failed.
const ORDER_FAILED: usize = AGENT_PENDING_EVENTS + 1;
/// The manager's map of all ships: its root, a node's children, its key and its Agent.
const MAP_ROOT: usize = pathing_manager::AGENTS + 8;
/// The child with smaller keys.
const MAP_LEFT: usize = 8;
/// The child with larger keys.
const MAP_RIGHT: usize = 0x10;
/// The runtime ID.
const MAP_KEY: usize = 0x20;
/// The Agent.
const MAP_AGENT: usize = 0x28;
/// The deepest such map that is walked.
const MAP_DEPTH: u32 = 128;
/// The most orders looked at in one step; more: every ship is awake.
const ORDERS: u32 = 100_000;
/// The most ships woken in one step; more: every ship is awake.
const WOKEN: usize = 8192;
/// The most ships of one formation.
const MEMBERS: usize = 4096;
/// The step's orders whose ships are looked at again once they are carried out.
const TWICE: usize = 2048;

/// X4's calls, patched.
static SITES: [Site; CALLS.len()] = [const { Site::new() }; CALLS.len()];
/// Their jumps to `apply` (kept across sessions).
static STUBS: [Cell<Option<Stub<PAGE>>>; CALLS.len()] = [const { Cell::new(None) }; CALLS.len()];
/// 0 not tried, 1 the calls are ours, 2 refused.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The Agents woken since the last pass (more than `WOKEN`: some are lost).
static N: AtomicU32 = AtomicU32::new(0);
/// They, some more than once.
static AT: Cell<[usize; WOKEN]> = Cell::new([0; WOKEN]);
/// The Agents of this step's orders.
static ORDERED: Cell<[usize; TWICE]> = Cell::new([0; TWICE]);
/// The second ships of this step's orders,
static NAMED: Cell<[usize; TWICE]> = Cell::new([0; TWICE]);
/// Orders seen; ships woken; steps with too many; controllers set to the other bank; ships whose state another PC sent;
/// second ships of failed orders that slept.
static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

/// `agent` is awake in the next pass.
pub(super) fn wake(agent: Address) {
    let i = N.fetch_add(1, Relaxed) as usize;
    if i < WOKEN {
        AT.set_at(i, agent.value());
    }
}

/// The ships of `formation`, each to `each`.
fn members(formation: Address, each: &mut impl FnMut(Address)) {
    if formation.is_null() {
        return;
    }
    let begin = formation.offset(formation::MEMBERS).load_plain::<usize>();
    let end = formation.offset(formation::MEMBERS + 8).load_plain::<usize>();
    if begin == 0 || end < begin {
        return;
    }
    let n = (end - begin) / size_of::<usize>();
    if n > MEMBERS {
        N.fetch_add(WOKEN as u32, Relaxed); // not a formation we know: everybody
        return;
    }
    for k in 0..n {
        each(Address::new(begin).offset(k * size_of::<usize>()).load_plain::<Address>());
    }
}

/// `agent` and its formations (the one it flies in, the one it leads) to `each`.
pub(super) fn with_formation(agent: Address, each: &mut impl FnMut(Address)) {
    if agent.is_null() {
        return;
    }
    each(agent);
    let flies = agent.offset(navigation_agent::FORMATION).load_plain::<Address>();
    let leads = agent.offset(AGENT_FORMATION_PARENT).load_plain::<Address>();
    members(flies, each);
    if leads != flies {
        members(leads, each);
    }
}

/// The Agent of runtime ID `id` in the manager's map (NULL: none).
pub(crate) fn agent_of(manager: Address, id: u64) -> Address {
    let mut node = manager.offset(MAP_ROOT).load_plain::<Address>();
    for _ in 0..MAP_DEPTH {
        if node.is_null() {
            break;
        }
        let key = node.offset(MAP_KEY).load_plain::<u64>();
        if key == id {
            return node.offset(MAP_AGENT).load_plain::<Address>();
        }
        node = node.offset(if key < id { MAP_RIGHT } else { MAP_LEFT }).load_plain::<Address>();
    }
    Address::NULL
}

/// Every Agent in the manager's map to `each`, by the runtime IDs of their ships. False: the map is deeper than `MAP_DEPTH`, and
/// not all were found.
pub(crate) fn each_agent(manager: Address, mut each: impl FnMut(Address)) -> bool {
    let mut above = [Address::NULL; MAP_DEPTH as usize];
    let mut depth = 0;
    let mut node = manager.offset(MAP_ROOT).load_plain::<Address>();
    loop {
        while !node.is_null() {
            let Some(place) = above.get_mut(depth) else { return false };
            *place = node;
            depth += 1;
            node = node.offset(MAP_LEFT).load_plain::<Address>();
        }
        if depth == 0 {
            return true;
        }
        depth -= 1;
        each(above[depth].offset(MAP_AGENT).load_plain::<Address>());
        node = above[depth].offset(MAP_RIGHT).load_plain::<Address>();
    }
}

/// The formations of `agent`'s ship end now, by hand and without an order (`sector_owner::wings`): it and who flies with it
/// are awake, each with the stamp a ship with an order has (`apply`).
pub(crate) fn formation_ends(agent: Address) {
    if !watching() {
        return;
    }
    let (now, bank) = super::step_stamp();
    with_formation(agent, &mut |agent| {
        if super::unvisited(agent) {
            stamp(agent, now, bank);
        }
        wake(agent);
    });
}

/// The runtime ID of the second ship `order` names, if it is one of `naming`; 0: none.
fn second_of(order: Address, naming: &[(Address, usize)]) -> u64 {
    if order.is_null() {
        return 0;
    }
    let work = order.load_plain::<Address>().offset(ORDER_WORK).load_plain::<Address>();
    let own = naming.iter().find(|(own, _)| *own == work);
    own.map_or(0, |&(_, at)| order.offset(at).load_plain::<u64>())
}

/// The ships of the orders that wait in `manager`'s queue, each to `each` with the second one its order names (`naming`;
/// NULL: none); false: the queue has no end.
fn waiting(manager: Address, naming: &[(Address, usize)], mut each: impl FnMut(Address, Address)) -> bool {
    let sentinel = manager.offset(pathing_manager::ORDERS).load_plain::<Address>();
    if sentinel.is_null() {
        return true;
    }
    let mut node = sentinel.offset(NODE_NEXT).load_plain::<Address>();
    for _ in 0..ORDERS {
        if node == sentinel || node.is_null() {
            return true;
        }
        COUNTS[0].fetch_add(1, Relaxed);
        let second = match second_of(node.offset(NODE_ORDER).load_plain::<Address>(), naming) {
            0 => Address::NULL,
            id => agent_of(manager, id),
        };
        each(agent_of(manager, node.offset(NODE_SHIP).load_plain::<u64>()), second);
        node = node.offset(NODE_NEXT).load_plain::<Address>();
    }
    false
}

/// The queue looked through under its lock; false: everybody is awake.
fn look(manager: Address, each: impl FnMut(Address, Address)) -> bool {
    let naming = NAMING.map(|(work, at)| (image::address(work), at));
    X4Lock::at(manager.offset(pathing_manager::ORDER_LOCK))
        .plain(|| guard::catch(Filter::Any, || waiting(manager, &naming, each)).unwrap_or(false))
}

/// Whom an order for `agent` wakes: it, its formations, and the `second` ship the order names (NULL: none).
fn ordered(agent: Address, second: Address) {
    with_formation(agent, &mut wake);
    if !second.is_null() {
        wake(second);
    }
}

/// A woken ship's controller, before the banks change places, gets the stamp of this step (`now`, the bank read
/// `bank`), so that the refresh of the next step takes what the order left in the other one.
fn stamp(agent: Address, now: f64, bank: u32) -> bool {
    if agent.is_null() {
        return false;
    }
    let object = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    if object.is_null() {
        return false;
    }
    let own = image::address(navigation_controller::global::VTABLE.rva);
    let first = object.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    let (controller, _) = path_of(first, own, |at| at.load_plain());
    if controller.is_null()
        || controller.load_plain::<Address>() != own
        || controller.offset(navigation_controller::AGENT).load_plain::<Address>() != agent
    {
        return false;
    }
    stamp_words(controller, now, bank)
}

/// The two words of `controller`'s stamp; false: they are this step's.
fn stamp_words(controller: Address, now: f64, bank: u32) -> bool {
    let time = controller.offset(navigation_controller::proposed::REFRESH_TIME);
    let of = controller.offset(navigation_controller::REFRESHED_BANK);
    let old = time.load_plain::<f64>() < now;
    let was = of.load_plain::<u32>();
    if was > 1 || (was == bank && !old) {
        return false;
    }
    if old {
        time.store_plain::<f64>(now);
    }
    of.store_plain::<u32>(bank);
    true
}

/// In the place of X4's three calls, and of ours at a join (frame thread): who has an order is awake.
extern "C" fn apply(manager: usize) -> usize {
    let own = || {
        left_leader::orders_start(Address::new(manager));
        let result = image::address(APPLY).as_c_fn::<Apply>().map_or(0, |own| own(manager));
        left_leader::orders_done();
        result
    };
    if ARMED.load(Relaxed) != 1 {
        return own();
    }
    let at = Address::new(manager);
    crate::perf::sector_owner::orders_wait(at);
    let from = N.load(Relaxed);
    let mut n = 0;
    let mut whole = look(at, |agent, second| {
        if agent.is_null() {
            return;
        }
        if n < TWICE {
            ORDERED.set_at(n, agent.value());
            NAMED.set_at(n, second.value());
        }
        n += 1;
        ordered(agent, second);
    });
    whole &= n <= TWICE;
    let result = own();
    let (now, _) = super::step_stamp();
    let bank = image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_READ);
    let after = guard::catch(Filter::Any, || {
        for k in 0..n.min(TWICE) {
            with_formation(Address::new(ORDERED.at(k)), &mut wake);
            let second = Address::new(NAMED.at(k));
            let slept = !second.is_null()
                && second.offset(ORDER_FAILED).load_plain::<u8>() != 0
                && super::unvisited(second);
            COUNTS[5].fetch_add(u64::from(slept), Relaxed);
        }
        let to = N.load(Relaxed).min(WOKEN as u32);
        let mut set = 0;
        for k in from.min(to)..to {
            let agent = Address::new(AT.at(k as usize));
            set += u64::from(super::unvisited(agent) && stamp(agent, now, bank));
        }
        COUNTS[3].fetch_add(set, Relaxed);
    });
    if !whole || after.is_err() {
        N.fetch_add(WOKEN as u32, Relaxed);
    }
    result
}

/// X4's ApplyQueuedOrders for a call of ours: the join's, after its step and before the save (frame thread, no pass
/// runs, the banks have not changed places), session/join/join/path_orders.h.
pub(super) fn apply_orders(manager: usize) {
    let _ = apply(manager);
}

/// The Agents of `runtimes` in `manager`'s map, each to `written`; when all of them were, each once more with its
/// formation to `each`.
fn told_in(
    manager: Address,
    runtimes: &[u64],
    mut written: impl FnMut(Address),
    mut each: impl FnMut(Address),
) {
    for agent in runtimes.iter().map(|&id| agent_of(manager, id)).filter(|agent| !agent.is_null()) {
        written(agent);
    }
    for &id in runtimes {
        with_formation(agent_of(manager, id), &mut each);
    }
}

/// The ships of `runtimes` were written by hand, stamps and all: they are awake, and count as visited. Who flies with
/// them is awake, too, and has the last step's stamp as a ship with an order has (`apply`). False: everybody is awake.
pub(super) fn told(runtimes: &[u64]) -> bool {
    let manager = image::load_value::<usize>(&pathing_manager::global::INSTANCE);
    let (now, bank) = super::step_stamp();
    manager != 0
        && guard::catch(Filter::Any, || {
            let written = |agent| {
                COUNTS[4].fetch_add(1, Relaxed);
                super::visited(agent);
            };
            told_in(Address::new(manager), runtimes, written, |agent| {
                if super::unvisited(agent) {
                    stamp(agent, now, bank);
                }
                wake(agent);
            });
        })
        .is_ok()
}

/// The pathing thread, before a pass: the ships woken since the last one, those whose flight parameters were written
/// into the bank it reads, and those whose orders wait now (`wanted`: somebody asks for them). How many; None: every
/// ship is awake.
pub(super) fn take(wanted: bool) -> Option<u32> {
    let all = slots::take(|agent| {
        if wanted {
            wake(agent);
        }
    });
    if !all {
        N.fetch_add(WOKEN as u32 + 1, Relaxed);
    }
    if wanted {
        let manager = image::load_value::<usize>(&pathing_manager::global::INSTANCE);
        if manager == 0 || !look(Address::new(manager), ordered) {
            N.store(0, Relaxed);
            return None;
        }
    }
    let n = N.swap(0, Relaxed);
    if n as usize > WOKEN {
        COUNTS[2].fetch_add(1, Relaxed);
        return None;
    }
    COUNTS[1].fetch_add(u64::from(n), Relaxed);
    Some(n)
}

/// The `k`th of them.
pub(super) fn woken(k: u32) -> usize {
    AT.at(k as usize)
}

/// X4's calls are ours (the pathing thread asks before every pass: a call that was changed ends the register's work).
pub(super) fn armed() -> bool {
    ARMED.load(Relaxed) == 1 && SITES.iter().all(Site::owned) && slots::owned()
}

/// They were when the session began (any thread of the step).
pub(super) fn watching() -> bool {
    ARMED.load(Relaxed) == 1
}

/// The three calls, once a session, at its first step (frame thread, no pass runs). What the last session of this
/// process left is forgotten: X4 made every ship new since, some where others were.
pub(super) fn arm() {
    if ARMED.load(Relaxed) != 0 {
        return;
    }
    super::forget();
    let taken = order_calls() && slots::arm();
    if !taken {
        let _ = if left_leader::wanted() { slots::restore() } else { put_back() };
    }
    N.store(0, Relaxed);
    ARMED.store(if taken { 1 } else { 2 }, Relaxed);
}

/// X4's three calls are ours, or go to `apply` from now on; false: one cannot (frame thread, no pass runs).
pub(crate) fn order_calls() -> bool {
    (0..CALLS.len()).all(call)
}

/// They still are.
pub(crate) fn order_calls_ours() -> bool {
    SITES.iter().all(Site::owned)
}

/// X4's call number `n` goes to `apply` through a jump of ours.
fn call(n: usize) -> bool {
    let (site, fact) = (&SITES[n], &CALLS[n]);
    if site.installed() {
        return true;
    }
    let code = Code::of(apply as Apply);
    site.aim_call(fact, c"v3_register", None);
    let stub = STUBS[n].get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    STUBS[n].set(Some(stub));
    site.aim_call(fact, c"v3_register", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// X4's calls back.
fn put_back() -> bool {
    SITES.iter().fold(slots::restore(), |back, site| (!site.installed() || site.restore()) && back)
}

/// At the gate's stop.
pub(super) fn restore() -> bool {
    ARMED.store(0, Relaxed);
    put_back()
}

/// The status row's fields: 1 the calls are ours, 2 refused; then the counts.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("v3_armed", ARMED.load(Relaxed));
    for (name, count) in ["v3_orders", "v3_woken", "v3_all_woken", "v3_bank_set", "v3_told", "v3_named"]
        .into_iter()
        .zip(&COUNTS)
    {
        row.u64(name, count.load(Relaxed));
    }
    slots::fields(row);
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;

    /// The address of a made-up record.
    fn at<const N: usize>(record: &[usize; N]) -> Address {
        Address::new(record.as_ptr() as usize)
    }

    /// A sleeper's stamp becomes the step's, whichever bank it names; the step's own and one never made stay.
    #[test]
    fn a_woken_ship_has_the_steps_stamp() {
        let controller = [0usize; 0x100 / 8];
        let c = at(&controller);
        let time = c.offset(navigation_controller::proposed::REFRESH_TIME);
        let of = c.offset(navigation_controller::REFRESHED_BANK);
        for (stamp, set) in [((3.0, 0), true), ((3.0, 1), true), ((5.0, 1), false), ((5.0, 0), true)] {
            time.store_plain::<f64>(stamp.0);
            of.store_plain::<u32>(stamp.1);
            assert_eq!(stamp_words(c, 5.0, 1), set, "{stamp:?}");
            assert_eq!((time.load_plain::<f64>(), of.load_plain::<u32>()), (5.0, 1));
        }
        of.store_plain::<u32>(2);
        assert!(!stamp_words(c, 6.0, 0));
        assert_eq!((time.load_plain::<f64>(), of.load_plain::<u32>()), (5.0, 2));
    }

    /// Three ships in X4's map (5 at the root, 2 and 9 below it), orders for 9, for one that is gone and for 2: both
    /// are named, 2 with the two others of its formation, 9 with the leader it asks to join; the queue is left as it is.
    #[test]
    fn who_has_an_order_is_found_with_its_formation() {
        let agents = [[0usize; 0xf90 / 8]; 3];
        let agent = |i: usize| at(&agents[i]);
        let members = [agent(0).value(), agent(1).value(), agent(2).value()];
        let formation = [0usize; 0x80 / 8];
        at(&formation).offset(formation::MEMBERS).store_plain::<usize>(members.as_ptr() as usize);
        at(&formation).offset(formation::MEMBERS + 8).store_plain::<usize>(members.as_ptr() as usize + 24);
        agent(0).offset(navigation_agent::FORMATION).store_plain::<Address>(at(&formation));

        let nodes = [[0usize; 6]; 3];
        for (i, id) in [2u64, 5, 9].into_iter().enumerate() {
            at(&nodes[i]).offset(MAP_KEY).store_plain::<u64>(id);
            at(&nodes[i]).offset(MAP_AGENT).store_plain::<Address>(agent(i));
        }
        at(&nodes[1]).offset(MAP_LEFT).store_plain::<Address>(at(&nodes[0]));
        at(&nodes[1]).offset(MAP_RIGHT).store_plain::<Address>(at(&nodes[2]));
        let manager = [0usize; 0x180 / 8];
        at(&manager).offset(MAP_ROOT).store_plain::<Address>(at(&nodes[1]));
        assert_eq!(
            [2, 5, 9, 1, 7].map(|id| agent_of(at(&manager), id)),
            [agent(0), agent(1), agent(2), Address::NULL, Address::NULL]
        );
        let mut all = Vec::new();
        assert!(each_agent(at(&manager), |ship| all.push(ship)));
        assert!(all == [agent(0), agent(1), agent(2)]);

        let orders = [[0usize; 4]; 4]; // the sentinel first
        for (i, id) in [(1usize, 9u64), (2, 7), (3, 2)] {
            at(&orders[i - 1]).store_plain::<Address>(at(&orders[i]));
            at(&orders[i]).offset(NODE_SHIP).store_plain::<u64>(id);
        }
        at(&orders[3]).store_plain::<Address>(at(&orders[0]));
        at(&manager).offset(pathing_manager::ORDERS).store_plain::<Address>(at(&orders[0]));
        // 9 asks to join 5, the one that is gone to join 2; what 2 has to do names nobody
        let tables = [[0usize, 0x11], [0, 0x22]];
        let [join, other] = [0, 1].map(|i| [at(&tables[i]).value(), if i == 0 { 5 } else { 9 }]);
        let gone = [join[0], 2];
        for (i, order) in [(1, &join), (2, &gone), (3, &other)] {
            at(&orders[i]).offset(NODE_ORDER).store_plain::<Address>(at(order));
        }
        let naming = [(Address::new(0x11), 8), (Address::new(0x33), 0x10)];
        assert_eq!([&join, &gone, &other].map(|order| second_of(at(order), &naming)), [5, 2, 0]);
        assert_eq!(second_of(Address::NULL, &naming), 0);
        let (mut named, mut seconds) = (Vec::new(), Vec::new());
        assert!(waiting(at(&manager), &naming, |ship, second| {
            named.push(ship);
            seconds.push(second);
        }));
        assert!(named == [agent(2), Address::NULL, agent(0)]);
        assert!(seconds == [agent(1), agent(0), Address::NULL]);
        let mut with = Vec::new();
        for ship in named {
            with_formation(ship, &mut |ship| with.push(ship));
        }
        assert!(with == [agent(2), agent(0), agent(0), agent(1), agent(2)]);
        // a state from another PC for 9, for one that is not here and for 2: first the two, then each with its formation
        let named = std::cell::RefCell::new(Vec::new());
        let name = |from: u8| {
            let named = &named;
            move |ship: Address| named.borrow_mut().push((from, ship))
        };
        told_in(at(&manager), &[9, 7, 2], name(0), name(1));
        let [a, b, c] = [0, 1, 2].map(agent);
        assert!(named.take() == [(0, c), (0, a), (1, c), (1, a), (1, a), (1, b), (1, c)]);
        // an empty queue names nobody
        at(&orders[0]).store_plain::<Address>(at(&orders[0]));
        assert!(waiting(at(&manager), &naming, |_, _| panic!()));
    }
}
