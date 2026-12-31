//! A PILOT WHOSE TARGET GIVES HIM NO WAY STANDS STILL IN THAT STEP, for the log of a test (check=true). Nothing is done about it.
//! READING (0xe8c380, 0xe8f250): X4's pathing looks at the next point of a ship's way. When what that is on is gone, lies in another
//! cluster than the ship or hangs in a highway, there is no way in this update: the ship stays where it is, with speed 0, and its
//! Agent counts one. At the tenth in a row its pilot is told that the target is no good, and the way is thrown away.
//! A ship of a sector with an owner hangs elsewhere on each PC between two turns. A pilot that every PC works out and that is sent
//! after it could stand still on one of them for that.
//! WHY IT IS COUNTED. MEASURED (seen-0562-borders): a test's ship in everybody's sector, sent after ships of the sector next door,
//! was alike in 1,159, and in 1,223 it flew on PC 1 and stood with speed 0 on PC 2, 208 m behind, for some 45 steps. No pilot of
//! that kind was told that his target was no good in the whole game, on either PC. So this is one of the things that may have
//! stopped it, and nothing in the log said yes or no.
//!
//! Each PC looks behind every step who stood so, of the ships in sectors that every PC works out. `sown_xw_stood` counts them, each
//! once a step, and `sown_xw_sum` is made of the step, who and how often in a row: the same on every PC, or one PC's pilot stood
//! where the other's flew on. `sown_xw_owned`, each PC's own, are those of them who were after a ship of a sector with an owner.
//! `sown_xw_last` names the last: `step:ship:target:why`, why being how often in a row, and 100 more when the target hangs in a
//! highway here, 200 when it is gone. `sown_xw_us`, the longest look.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{agent, component, navigation_agent};
use x4::{Address, Row, lockstep, os, registry};

use super::events::count;
use super::lasts::Lasts;
use super::pieces::us_since;
use super::{asks, chased, laid_out, leave, local, owner_now, wings};
use crate::perf::pipe_path;
use crate::perf::v3_register::wake;

/// How often in a row, in an Agent (u32).
const TIMES: usize = agent::proposed::ROUTE_WORD;
/// The random word's domain of `SUM`, "X4LNOWAY".
const DOMAIN: u64 = 0x5834_4c4e_4f57_4159;
/// More things than anything hangs on, one on the other.
const DEEP: usize = 16;

/// `sown_xw_stood`,
static STOOD: AtomicU64 = AtomicU64::new(0);
/// `sown_xw_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_xw_owned`,
static OWNED: AtomicU64 = AtomicU64::new(0);
/// `sown_xw_us`
static LOOK_US: AtomicU64 = AtomicU64::new(0);
/// and `sown_xw_last`.
static LAST: Lasts<4, 8> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    [&STOOD, &SUM, &OWNED, &LOOK_US].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_xw_stood", STOOD.load(Relaxed));
    row.hex_u64("sown_xw_sum", SUM.load(Relaxed));
    row.u64("sown_xw_owned", OWNED.load(Relaxed));
    row.u64("sown_xw_us", LOOK_US.load(Relaxed));
    LAST.field(row, "sown_xw_last");
}

/// Every PC after step `tick`, on the frame thread. Only in a test, for all Agents are gone through.
pub(super) fn go(tick: u64) {
    let manager = if asks::wanted() { wings::manager() } else { Address::NULL };
    if manager.is_null() {
        return;
    }
    let from = os::performance_counter();
    pipe_path::before_lock(); // a pass at work writes what is read here
    wake::each_agent(manager, |agent| {
        let times = if agent.is_null() { 0 } else { times(agent) };
        if times != 0 && wings::side_of(agent) == 0 {
            stood(tick, agent, times);
        }
    });
    LOOK_US.fetch_max(us_since(from), Relaxed);
}

/// How often in a row X4 gave `agent` no way, up to now.
pub(super) fn times(agent: Address) -> u32 {
    agent.offset(TIMES).load_plain::<u32>()
}

/// The ship of `agent` stood in step `tick`, for the `times`th time in a row.
fn stood(tick: u64, agent: Address, times: u32) {
    let ship = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    if ship.is_null() {
        return;
    }
    let own = key(ship.offset(component::RUNTIME_ID.offset).load_plain());
    let target = chased::targets(agent.offset(chased::LISTS[0])).next().unwrap_or(0);
    let there = registry::find(target).map(Address::of);
    if there.is_some_and(|target| owner_now(local::sector_key(target.value())) != 0) {
        count(&OWNED);
    }
    count(&STOOD);
    SUM.fetch_add(lockstep::seed(DOMAIN, tick, own, times.into(), 0, 0), Relaxed);
    let is_in = there.is_some_and(|target| above(target).any(laid_out::is_highway));
    LAST.add([tick, own, key(target), why(times, there.is_some(), is_in)]);
}

/// The portable key of the runtime ID `runtime`; 0: none.
fn key(runtime: u64) -> u64 {
    if runtime == 0 { 0 } else { leave::key_of(runtime).unwrap_or(0) }
}

/// What `object` hangs on, the nearest first.
fn above(object: Address) -> impl Iterator<Item = Address> {
    let next = |own: &Address| {
        Some(own.offset(component::PARENT.offset).load_plain::<Address>()).filter(|up| !up.is_null())
    };
    core::iter::successors(next(&object), next).take(DEEP)
}

/// The last number of `sown_xw_last`, in hexadecimal there: see above.
pub(super) const fn why(times: u32, is_there: bool, is_in_highway: bool) -> u64 {
    let more = match (is_there, is_in_highway) {
        (false, _) => 0x200,
        (true, true) => 0x100,
        (true, false) => 0,
    };
    times as u64 + more
}
