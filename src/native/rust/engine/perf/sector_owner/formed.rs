//! Does every ship fly in the same formation on every PC? X4 makes a wingman's place out of who leads it, which
//! wingman it is, how many they are, and the formation's shape: its kind, how far apart they fly, how many in a line. No
//! record tells any of that and no turn: it comes of the orders scripts give, which every PC gives where nobody owns the sector, and `wings` ends
//! what reaches across a border. If two escorts joined their leader the other way round on one PC, each would fly to the
//! other's place, and only their flight would say so, long after.
//! So in the log of a test (check=true), once in `EVERY` steps, every PC makes one number of all formations of the ships in
//! sectors nobody owns, and one of the ships whose last order for a formation was carried out or failed and that have not
//! heard of it. A ship that has crossed and flies in a formation has a line of its own, `}` and its key, beside each of its
//! later readings (`after`): the steps since then, which wingman it is, and its number. Only looked at, nothing is set.
//! Not in the number: the middle of a round formation, and a shape that moves with the time but for its kind.
//! `sown_wf_ships` and `sown_wf_asked`, of the last look, and the two sums, look by look, are equal on all PCs; one that joined
//! late has other sums with no fault. `sown_wf_full` must be 0. Rows in `PERF_UNLIKE`.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, formation, navigation_agent};
use x4::{Address, Row, lockstep, os};

use super::events::count;
use super::pieces::us_since;
use super::{asks, leave, wings};
use crate::determinism::navigation::path_parallel::fast_cheap::AGENT_FORMATION_PARENT;
use crate::perf::pipe_far::memo;
use crate::perf::v3_register::wake;

/// Steps from one look to the next: one takes about a millisecond (INFERENCE: some 3,600 autopilots).
const EVERY: u64 = 10;
/// Which wingman a ship is in the formation it follows; the leader is 0.
const PLACE: usize = 0xf28;
/// Its last order for a formation was carried out, and behind it: it failed. X4's next update of the ship tells it so.
const HEARS: usize = 0xf30;
/// The random word's domain of the two sums, "X4FORMED".
const DOMAIN: u64 = 0x5834_464f_524d_4544;
/// The letter of a ship's own line.
const LETTER: u8 = b'}';

/// Ships in a formation at the last look,
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// and one number made of all of these, look by look.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Ships that had still to hear of an order,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and their number.
static ASKED_SUM: AtomicU64 = AtomicU64::new(0);
/// Looks that did not find all autopilots: must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// The longest look on this PC, in microseconds.
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// How a ship flies in a formation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Formed {
    /// The Agent of its leader, its own if it leads.
    pub(super) leader: Address,
    /// Which wingman it is; the leader is 0,
    pub(super) place: u64,
    /// of so many.
    pub(super) count: u64,
    /// The number of the shape.
    pub(super) shape: u64,
}

/// Another session begins.
pub(super) fn forget() {
    for own in [&SHIPS, &SUM, &ASKED, &ASKED_SUM, &FULL, &MAX_US] {
        own.store(0, Relaxed);
    }
}

/// How the ship of `agent` flies in the formation it follows, or else in the one it leads; None: in none.
pub(super) fn of(agent: Address) -> Option<Formed> {
    let read = |at: usize| Some(agent.offset(at).load_plain::<Address>()).filter(|own| !own.is_null());
    let follows = read(navigation_agent::FORMATION);
    let own = follows.or_else(|| read(AGENT_FORMATION_PARENT))?;
    let [first, end] = own.offset(formation::MEMBERS).load_plain::<[usize; 2]>();
    let count = end.saturating_sub(first) / size_of::<usize>();
    let leader = if first == 0 || count == 0 { Address::NULL } else { Address::new(first).load_plain() };
    let place = if follows.is_some() { agent.offset(PLACE).load_plain::<u64>() } else { 0 };
    Some(Formed { leader, place, count: count as u64, shape: memo::number_of(own) })
}

/// One number of `own`; `leader` is the leader's key.
pub(super) fn number(own: &Formed, leader: u64) -> u64 {
    lockstep::seed(DOMAIN, own.place, leader, own.count, own.shape, 0)
}

/// The key of the ship of `agent`; 0: it has none.
fn key_of(agent: Address) -> u64 {
    let ship = Some(agent).filter(|agent| !agent.is_null());
    let ship = ship.map(|agent| agent.offset(navigation_agent::COMPONENT).load_plain::<Address>());
    let ship = ship.filter(|ship| !ship.is_null());
    ship.and_then(|ship| leave::key_of(ship.offset(component::RUNTIME_ID.offset).load_plain())).unwrap_or(0)
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    if !tick.is_multiple_of(EVERY) || !asks::wanted() {
        return;
    }
    let manager = wings::manager();
    if manager.is_null() {
        return;
    }
    let from = os::performance_counter();
    let [mut ships, mut sum, mut asked, mut asked_sum] = [0u64; 4];
    let is_whole = wake::each_agent(manager, |agent| {
        if agent.is_null() {
            return;
        }
        let hears = agent.offset(HEARS).load_plain::<u16>();
        let formed = of(agent);
        if hears == 0 && formed.is_none() || wings::side_of(agent) != 0 {
            return;
        }
        let key = key_of(agent);
        if let Some(own) = formed {
            ships += 1;
            // In whatever order the ships come: each has one number, and they are added up.
            sum = sum.wrapping_add(lockstep::mix(key ^ number(&own, key_of(own.leader))));
        }
        if hears != 0 {
            asked += 1;
            asked_sum = asked_sum.wrapping_add(lockstep::seed(DOMAIN, 0, key, hears.into(), 0, 0));
        }
    });
    if !is_whole {
        count(&FULL);
    }
    SHIPS.store(ships, Relaxed);
    ASKED.store(asked, Relaxed);
    SUM.store(lockstep::seed(SUM.load(Relaxed), tick, sum, ships, 0, 0), Relaxed);
    ASKED_SUM.store(lockstep::seed(ASKED_SUM.load(Relaxed), tick, asked_sum, asked, 0, 0), Relaxed);
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// Every PC in the same step: the ship with the runtime ID `runtime` and the key `key`, which crossed `steps` ago, is read again.
pub(super) fn read(runtime: u64, key: u64, steps: u32) {
    if let Some(own) = wings::agent_of(runtime).and_then(of) {
        asks::of_ship(LETTER, key, steps, own.place, number(&own, key_of(own.leader)));
    }
}

/// Add this file's counters to their row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wf_ships", SHIPS.load(Relaxed));
    row.hex64("sown_wf_sum", SUM.load(Relaxed));
    row.u64("sown_wf_asked", ASKED.load(Relaxed));
    row.hex64("sown_wf_asked_sum", ASKED_SUM.load(Relaxed));
    row.u64("sown_wf_full", FULL.load(Relaxed));
    row.u64("sown_wf_us", MAX_US.load(Relaxed));
}
