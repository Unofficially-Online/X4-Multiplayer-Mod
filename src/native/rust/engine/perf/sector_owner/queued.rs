//! Which yard gets a new ship to build. X4's mission script `job_helper` chooses it on every PC, by what the yards pay and
//! by dice; a yard's own script takes ships there that wait for it, on its owner's PC. Were the choice of the mission script
//! another on each PC, one ship would stand in two yards, and each owner would tell that it begins there (MEASURED, s58-fly,
//! step 1,448). So one PC tells either (`choices`), and what every PC orders is counted here, with the yard, the ship, the
//! number of its task and the step: the same on every PC. Nothing is changed.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::build_task;
use x4::{Address, Cell, Row, gate};

use super::built;
use super::commands::Runs;
use super::events::count;
use super::gives::key_at;
use super::wanted::{who, x4s};

/// X4 makes the task of a ship that waits to be built, and puts it into the yard's queue: where, the ship, the yard (each
/// where a reference to it stands), then what else it needs. The task.
pub(super) type QueueFn = extern "C" fn(
    Address,
    Address,
    Address,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> Address;

/// See `QueueFn`. X4 calls it at one place, where `trade::sites` stands.
pub(super) const QUEUE: u32 = 0x3a_92c0;

/// So many are named in the row, the last ones.
const NAMED: usize = 8;

/// Orders of scripts that every PC runs: the same on every PC.
static BY_ALL: AtomicU64 = AtomicU64::new(0);
/// Those, with the step, the yard, the ship and the task's number: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Orders of a script one PC runs that X4 did there alone. More than 0 is a fault of ours: `choices` tells them.
static HERE: AtomicU64 = AtomicU64::new(0);
/// The last of `BY_ALL`: the step, the yard, the ship, the task's number.
static LAST: [Cell<[u64; 4]>; NAMED] = [const { Cell::new([0; 4]) }; NAMED];

/// Another session begins.
pub(super) fn forget() {
    BY_ALL.store(0, Relaxed);
    SUM.store(0, Relaxed);
}

/// A script orders a ship at a yard.
#[allow(clippy::too_many_arguments, reason = "X4's")]
pub(super) extern "C" fn on_queue(
    to: Address,
    ship: Address,
    yard: Address,
    whose: usize,
    fifth: usize,
    sixth: usize,
    seventh: usize,
    eighth: usize,
    ninth: usize,
    tenth: usize,
    price: usize,
) -> Address {
    let [of_yard, of_ship] = [yard, ship].map(key_in);
    let task =
        x4s::<QueueFn>(QUEUE)(to, ship, yard, whose, fifth, sixth, seventh, eighth, ninth, tenth, price);
    if super::requested() {
        match who() {
            Runs::Everyone => {
                note([gate::tick(), of_yard, of_ship, task.offset(build_task::ID).load_plain::<u64>()]);
            }
            Runs::Here | Runs::Elsewhere => count(&HERE),
        }
    }
    task
}

/// The key of the object that is referred to at `at`; 0: there is none.
fn key_in(at: Address) -> u64 {
    let own = at.load_plain::<Address>();
    if own.is_null() { 0 } else { key_at(own).unwrap_or(0) }
}

/// Every PC orders a ship: the step, the yard, the ship, the number of the task.
pub(super) fn note(order: [u64; 4]) {
    let [tick, yard, ship, task] = order;
    let before = BY_ALL.fetch_add(1, Relaxed);
    SUM.store(built::more(built::more(SUM.load(Relaxed), yard, ship, tick), task, 0, 0), Relaxed);
    LAST[before as usize % NAMED].set(order);
}

/// The part of the `PERF_REST` row; the last orders as `step:yard:ship:task`, the earliest first.
pub(super) fn fields(row: &mut Row<'_>) {
    let all = BY_ALL.load(Relaxed);
    row.u64("sown_qu_by_all", all);
    row.u64("sown_qu_here", HERE.load(Relaxed));
    row.hex_u64("sown_qu_sum", SUM.load(Relaxed));
    row.key("sown_qu_last");
    for (i, at) in (all.saturating_sub(NAMED as u64)..all).enumerate() {
        let [tick, others @ ..] = LAST[at as usize % NAMED].get();
        if i > 0 {
            row.append_char(b'+');
        }
        row.append_u64(tick);
        for own in others {
            row.append_char(b':').append_hex_u64(own);
        }
    }
}
