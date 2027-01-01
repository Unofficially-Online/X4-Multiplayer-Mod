//! A formation never reaches across the border of a sector with an owner. X4 lets a leader go through a gate while its
//! wingmen are still on their way, and lets them join it again from there. The scripts of an owned sector run on one PC
//! alone, so that PC knew other wingmen of a leader who had crossed than the others did; and a leader with wingmen flies
//! otherwise than one without (its flag in the formation bank, taken by the flight parameters): the ship was apart some
//! steps after its crossing (MEASURED: three crossings of 89, all three of leaders).
//! So a ship that crosses such a border, one way or the other, leaves its formation and lets go its wingmen, on every PC in
//! the same step, and X4's two orders that join a formation fail when leader and wingman are on two sides of one. X4 has
//! that answer itself: the script goes on without the formation, and asks again. When a sector gets an owner, the
//! formations across its new border end; when it is handed over, all of those in it do, for the PCs know different ones.
//! That is with the last of its people, before its last turn: a ship that leaves a formation flies otherwise from then on,
//! and the turn tells how. They ended behind it before, on each PC others. MEASURED in m68q-host (0468), in the check in the
//! step of that turn: 56, 19, 11, 2 and 2 ships of five sectors were otherwise in their Agent alone, and the turn writes all
//! of an Agent but its formation, that one's members, and one factor X4 uses up in a step.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{component, formation, navigation_agent, pathing_manager};
use x4::{Address, Row, image, registry};

use super::trade::sites::{self, Site};
use super::travel::MET;
use super::{leave, local, owner_now, pieces};
use crate::determinism::navigation::path_parallel::fast_cheap::AGENT_FORMATION_PARENT;
use crate::perf::v3_register::wake;

/// X4's Formation::RemoveWingMan(manager, the wingman's Agent): the wingman leaves, both are told, and a leader without
/// wingmen has no formation. Its lock waits for the pass, as X4's own order does. Entry (9.00) and the SHA-256 of its first
/// 16 bytes, equal on both builds.
pub(super) const REMOVE: (u32, &core::ffi::CStr) =
    (0xea_d760, c"233899c00964bfc69f1de9ec5460b4aee89a5d2dabf2e5edbf13e4f260a01b40");
/// See `REMOVE`.
type RemoveFn = extern "C" fn(Address, Address) -> u8;
/// X4's order, the Agent it is for.
pub(super) type OrderFn = extern "C" fn(Address, Address);
/// X4's destructor of a formation's shape.
type DestroyFn = extern "C" fn(Opaque, u32) -> Opaque;

/// AddToFormationOfOrder: the leader's runtime ID.
const JOIN_LEADER: usize = 8;
/// CreateOrUpdateFormationOrder: the shape, the order's own until X4 has carried it out,
const MAKE_SHAPE: usize = 8;
/// and the wingman's runtime ID.
const MAKE_WINGMAN: usize = 0x10;
/// The slot of the shape's destructor.
const SHAPE_DESTROY: usize = 0x20;
/// An Agent: its last formation order was carried out,
const ORDER_DONE: usize = 0xf30;
/// or it failed; X4's next update tells its script so.
const ORDER_FAILED: usize = ORDER_DONE + 1;
/// The two banks of an Agent's formation state: whom it follows and where, or that it leads.
const BANKS: usize = 2;
/// Bytes of one.
const BANK: usize = 0x60;
/// The most ships of one formation.
const MEMBERS: usize = 4096;

/// Memberships ended at a border. The PCs may count different ones: they knew different ones.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Orders to join across a border that failed.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// The formations across the borders of the sectors that have an owner from the plan's first step on have ended.
static BEGUN: AtomicBool = AtomicBool::new(false);

/// Another session begins.
pub(super) fn forget() {
    BEGUN.store(false, Relaxed);
    ENDED.store(0, Relaxed);
    REFUSED.store(0, Relaxed);
}

/// The manager of all Agents; NULL: there is none.
pub(super) fn manager() -> Address {
    Address::new(image::load_value::<usize>(&pathing_manager::global::INSTANCE))
}

/// The Agent of the ship `runtime`; None: it has none, as every other object.
pub(super) fn agent_of(runtime: u64) -> Option<Address> {
    Some(manager())
        .filter(|manager| !manager.is_null() && runtime != 0)
        .map(|manager| wake::agent_of(manager, runtime))
        .filter(|agent| !agent.is_null())
}

/// The slot that decides for the sector the ship of `agent` is in; 0: every PC.
pub(super) fn side_of(agent: Address) -> u32 {
    let ship = agent.offset(navigation_agent::COMPONENT).read::<usize>().unwrap_or(0);
    owner_now(local::sector_key(ship))
}

/// The members of `formation`, the leader first; nothing: it is not one we know.
pub(super) fn members(formation: Address) -> &'static [Address] {
    let ends = formation.offset(formation::MEMBERS).read::<[usize; 2]>().unwrap_or([0; 2]);
    let count = ends[1].saturating_sub(ends[0]) / size_of::<usize>();
    if ends[0] == 0 || count > MEMBERS {
        return &[];
    }
    x4::c::slice(Address::new(ends[0]).as_c().cast::<Address>().cast_const(), count)
}

/// The wingman whose membership is to end next, of the formation `agent` flies in and the one it leads: the first for which
/// `ends(leader, wingman)`, from the last one on. A formation without a leader or wingmen has none.
pub(super) fn next(agent: Address, ends: &impl Fn(Address, Address) -> bool) -> Option<Address> {
    let read = |at: usize| agent.offset(at).read::<Address>().filter(|formation| !formation.is_null());
    let follows = read(navigation_agent::FORMATION).and_then(|own| members(own).first().copied());
    if follows.is_some_and(|leader| ends(leader, agent)) {
        return Some(agent);
    }
    let (leader, wingmen) = members(read(AGENT_FORMATION_PARENT)?).split_first()?;
    wingmen.iter().rev().copied().find(|&wingman| !wingman.is_null() && ends(*leader, wingman))
}

/// End those memberships of `agent` for which `ends(leader, wingman)`.
fn part(agent: Address, ends: &impl Fn(Address, Address) -> bool) {
    let remove = image::address(REMOVE.0).as_c_fn::<RemoveFn>().expect("sector_owner: RemoveWingMan");
    let manager = manager();
    let mut last = Address::NULL;
    for _ in 0..MEMBERS {
        let Some(wingman) = next(agent, ends).filter(|&wingman| wingman != last) else {
            return;
        };
        wake::formation_ends(agent);
        remove(manager, wingman);
        ENDED.fetch_add(1, Relaxed);
        last = wingman;
    }
}

/// `agent` is in no formation from now on.
fn clear(agent: Address) {
    part(agent, &|_, _| true);
    forget_banks(agent);
}

/// Nothing in `agent` says that it was in a formation in this step or the last, or asked for one.
pub(super) fn forget_banks(agent: Address) {
    for bank in 0..BANKS {
        let at = agent.offset(navigation_agent::FORMATION_BANKS + bank * BANK);
        at.store_plain::<[u64; BANK / 8]>([0; BANK / 8]);
    }
    agent.offset(ORDER_DONE).store_plain::<[u8; 2]>([0; 2]);
}

/// The ship `ship` crosses the border of a sector with an owner now, on every PC: it is in no formation.
pub(super) fn let_go(ship: Address) {
    let runtime = ship.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    if let Some(agent) = agent_of(runtime) {
        clear(agent);
    }
}

/// X4 is about to deliver to `ship`, which every PC works out, its crossing into the space `target`, on every PC in the same
/// step.
pub(super) fn enters(ship: Address, target: u64) {
    let to = registry::find(target).map_or(0, |space| local::sector_key(Address::of(space).value()));
    if owner_now(to) != 0 {
        let_go(ship);
    }
}

/// Every ship in sector `key`, as its Agent, to `each`. A sector whose objects can not be read has none; its people are
/// not found either then, and the session stops (`travel`).
pub(super) fn each_in(key: u64, each: impl Fn(Address)) {
    each_thing_in(key, |runtime| agent_of(runtime).into_iter().for_each(&each));
}

/// Every thing in sector `key`, by its runtime ID, to `each`.
pub(super) fn each_thing_in(key: u64, each: impl FnMut(u64)) {
    let count = leave::here(key).and_then(|sector| pieces::under(sector, &MET)).unwrap_or(0);
    MET[..count].iter().map(|own| own.get()).for_each(each);
}

/// Sector `key` has an owner from now on: no formation reaches across its border.
pub(super) fn closes(key: u64) {
    each_in(key, |agent| part(agent, &|leader, wingman| side_of(leader) != side_of(wingman)));
}

/// Sector `key` is about to be nobody's, or is from now on: no formation of the time it had an owner goes on.
pub(super) fn opens(key: u64) {
    each_in(key, clear);
}

/// Every PC after every step from the plan's first on: the sectors `named` have an owner since then.
pub(super) fn begin(named: impl Iterator<Item = (u64, u32)>) {
    if !BEGUN.swap(true, Relaxed) {
        named.filter(|&(_, slot)| slot != 0).for_each(|(key, _)| closes(key));
    }
}

/// Leader and wingman are on two sides of a border: the Agent `agent` and the ship `other`.
fn is_across(agent: Address, other: u64) -> bool {
    super::requested() && agent_of(other).is_some_and(|other| side_of(agent) != side_of(other)) && {
        REFUSED.fetch_add(1, Relaxed);
        true
    }
}

/// X4's AddToFormationOfOrder for the wingman `agent`. A leader on the other side hears nothing of it.
pub(super) extern "C" fn on_join(order: Address, agent: Address) {
    if is_across(agent, order.offset(JOIN_LEADER).read::<u64>().unwrap_or(0)) {
        agent.offset(ORDER_FAILED).store_plain::<u8>(1);
        return;
    }
    sites::original::<OrderFn>(Site::Join)(order, agent);
}

/// X4's CreateOrUpdateFormationOrder for the leader `agent`. A wingman on the other side hears nothing of it.
pub(super) extern "C" fn on_make(order: Address, agent: Address) {
    if is_across(agent, order.offset(MAKE_WINGMAN).read::<u64>().unwrap_or(0)) {
        agent.offset(ORDER_FAILED).store_plain::<u8>(1);
        let shape = order.offset(MAKE_SHAPE).read::<Address>().unwrap_or(Address::NULL);
        order.offset(MAKE_SHAPE).store_plain::<usize>(0);
        let destroy = shape.read::<Address>().and_then(|table| table.offset(SHAPE_DESTROY).read::<Address>());
        if let Some(destroy) = destroy.and_then(|entry| entry.as_c_fn::<DestroyFn>()) {
            destroy(Opaque::of_value(shape.value()), 1);
        }
        return;
    }
    sites::original::<OrderFn>(Site::Make)(order, agent);
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wg_ended", ENDED.load(Relaxed));
    row.u64("sown_wg_refused", REFUSED.load(Relaxed));
}
