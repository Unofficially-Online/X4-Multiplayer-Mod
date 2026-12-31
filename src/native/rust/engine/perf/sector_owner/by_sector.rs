//! What a step costs BY SECTOR, and how long it would be if each thread took whole sectors: the question before any such
//! thread is built.
//!
//! `X4MP_BY_SECTOR=1`, each PC's own (it changes nothing but the row; unset or 0: off). Counted on the frame thread: the
//! scripts of ships and stations, the events delivered, the Moves of sectors, and the steps of the physics scenes, which
//! X4 does behind the Moves, one for each sector a player is in (`by_scene` has what such a step goes to). Each is
//! counted to the sector of the ship, the object, the Move or the scene. What runs within another counted thing is the
//! outer one's: an event's time has that of the scripts it starts in it, a scene's that of the collisions it tells.
//! Mission scripts, and what lies in no sector, stand apart: no thread could take them with a sector. NOT counted: what
//! X4's or our helper threads do already, and the path pass.
//!
//! AND BY WHO WORKS THE SECTOR OUT (`by_everybodys`, `by_own`, `by_others`: sectors that had anything to do, over all steps, and
//! their microseconds): what no sharing saves is what everybody works out, and what is left of another PC's sectors here.
//!
//! At the end of each step the sectors are dealt to 2, 4 and 8 threads, the dearest first, each to the thread that has
//! the least so far. The longest thread is that step's time, without any price for the handing over: the row has the
//! sums, so one division tells the least a step could take. MEASURED: nothing yet.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Cell, Row, gate, net, os};

use super::plan::NAMED_MAX;
use super::{Decides, by_scene, decides, local};

/// The switch.
const SWITCH: &CStr = c"X4MP_BY_SECTOR";
/// The most sectors that are told apart: as many as there may be.
const MOST: usize = NAMED_MAX;
/// What is counted: see `Kind`.
const KINDS: usize = 5;
/// How many threads the sectors are dealt to.
const THREADS: [usize; 3] = [2, 4, 8];
/// How many of the dearest sectors the row names.
const NAMED: usize = 6;
/// Who opened what is counted now, when it is no script's scope: an event,
const EVENT: usize = 1;
/// a Move,
const MOVE: usize = 2;
/// or a physics scene.
const SCENE: usize = 3;

/// What a step's time goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Scripts of ships and stations.
    Scripts,
    /// Events delivered.
    Events,
    /// Moves of sectors.
    Moves,
    /// Steps of the physics scenes.
    Physics,
    /// Mission scripts: they have no sector.
    Missions,
}

/// It counts.
static ON: AtomicBool = AtomicBool::new(false);
/// The steps counted.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// The sectors met so far,
static KEYS: [AtomicU64; MOST] = [const { AtomicU64::new(0) }; MOST];
/// how many they are,
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// their nanoseconds in the step that runs,
static NOW: [AtomicU64; MOST] = [const { AtomicU64::new(0) }; MOST];
/// and in all steps, by `Kind`.
static ALL: [[AtomicU64; KINDS]; MOST] = [const { [const { AtomicU64::new(0) }; KINDS] }; MOST];
/// The bodies its physics scene had, over all steps.
static BODIES: [AtomicU64; MOST] = [const { AtomicU64::new(0) }; MOST];
/// By `Kind`: the nanoseconds of what has no sector (or came when `MOST` were met),
static NOWHERE: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// and how many there were, wherever.
static MET: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];
/// Summed over the steps: how many sectors had anything to do,
static BUSY: AtomicU64 = AtomicU64::new(0);
/// all their nanoseconds,
static WHOLE: AtomicU64 = AtomicU64::new(0);
/// those of the step's dearest sector,
static DEAREST: AtomicU64 = AtomicU64::new(0);
/// and of the longest thread, by `THREADS`.
static DEALT: [AtomicU64; THREADS.len()] = [const { AtomicU64::new(0) }; THREADS.len()];
/// By who works the sector out when the step is over (`whose`): how many had anything to do, over all steps,
static WHOSE: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// and their nanoseconds. What is everybody's is worked out on every PC.
static WHOSE_NS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// What is counted now: when it began (0: nothing is), its sector's place (`MOST`: none), its kind, and who opened it.
static OPEN: Cell<(u64, usize, Kind, usize)> = Cell::new((0, MOST, Kind::Scripts, 0));

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ON.store(text.get(..length) == Some(b"1"), Relaxed);
    OPEN.set((0, MOST, Kind::Scripts, 0));
    COUNT.store(0, Relaxed);
    let of_sectors = KEYS.iter().chain(&NOW).chain(&BODIES).chain(ALL.iter().flatten());
    of_sectors.for_each(|number| number.store(0, Relaxed));
    let by_kind = NOWHERE.iter().chain(&MET).chain(&DEALT);
    by_kind.chain(&WHOSE).chain(&WHOSE_NS).for_each(|number| number.store(0, Relaxed));
    [&STEPS, &BUSY, &WHOLE, &DEAREST].into_iter().for_each(|number| number.store(0, Relaxed));
    by_scene::forget();
}

/// The switch is set: known once `sector_owner` has read its own.
pub(crate) fn is_on() -> bool {
    ON.load(Relaxed)
}

/// The place of the sector `key` among the first `count` of `keys`, or the next free one, which it gets; `MOST`: it has
/// none (`key` is 0), or all are taken.
pub(super) fn place(keys: &[AtomicU64], count: &AtomicUsize, key: u64) -> usize {
    if key == 0 {
        return MOST;
    }
    let known = count.load(Relaxed).min(keys.len());
    if let Some(found) = keys[..known].iter().position(|own| own.load(Relaxed) == key) {
        return found;
    }
    let Some(free) = keys.get(known) else { return MOST };
    free.store(key, Relaxed);
    count.store(known + 1, Relaxed);
    known
}

/// The place in `WHOSE` of a sector that is worked out like this: everybody's, this PC's, another one's.
pub(super) const fn whose(decides: Decides) -> usize {
    match decides {
        Decides::Everyone => 0,
        Decides::Here => 1,
        Decides::Elsewhere => 2,
    }
}

/// Deal `costs`, which fall, to `threads` threads: each to the one that has the least so far. The longest of them.
pub(super) fn dealt(costs: &[u64], threads: usize) -> u64 {
    let mut each = [0u64; 8];
    let each = &mut each[..threads.clamp(1, 8)];
    for &cost in costs {
        if let Some(least) = each.iter_mut().min() {
            *least += cost;
        }
    }
    each.iter().copied().max().unwrap_or(0)
}

/// A step begins, on the frame thread: the one before is over, and its sectors are dealt.
pub(crate) fn step_begin() {
    if !ON.load(Relaxed) {
        return;
    }
    OPEN.set((0, MOST, Kind::Scripts, 0)); // X4 may have thrown out of one
    let mut costs = [0u64; MOST];
    let mut busy = 0;
    for (own, key) in NOW[..COUNT.load(Relaxed)].iter().zip(&KEYS) {
        let cost = own.swap(0, Relaxed);
        if cost != 0 {
            let whose = whose(decides(key.load(Relaxed)));
            WHOSE[whose].fetch_add(1, Relaxed);
            WHOSE_NS[whose].fetch_add(cost, Relaxed);
            costs[busy] = cost;
            busy += 1;
        }
    }
    let costs = &mut costs[..busy];
    costs.sort_unstable_by(|one, other| other.cmp(one));
    STEPS.fetch_add(1, Relaxed);
    BUSY.fetch_add(busy as u64, Relaxed);
    WHOLE.fetch_add(costs.iter().sum(), Relaxed);
    DEAREST.fetch_add(costs.first().copied().unwrap_or(0), Relaxed);
    for (sum, threads) in DEALT.iter().zip(THREADS) {
        sum.fetch_add(dealt(costs, threads), Relaxed);
    }
}

/// `by` begins something of `kind` in the sector that `key` finds, unless it lies in something that is counted.
fn begins(kind: Kind, by: usize, key: impl FnOnce() -> u64) {
    if OPEN.get().0 == 0 {
        let place = place(&KEYS, &COUNT, key());
        OPEN.set((os::now_ns(), place, kind, by)); // behind the search for the sector, which is not the step's
    }
}

/// What `by` began is over.
fn ends(by: usize) {
    let (since, place, kind, opened) = OPEN.get();
    if since == 0 || opened != by {
        return;
    }
    let spent = os::now_ns().saturating_sub(since);
    OPEN.set((0, MOST, Kind::Scripts, 0));
    MET[kind as usize].fetch_add(1, Relaxed);
    if let (Some(now), Some(all)) = (NOW.get(place), ALL.get(place)) {
        now.fetch_add(spent, Relaxed);
        all[kind as usize].fetch_add(spent, Relaxed);
    } else {
        NOWHERE[kind as usize].fetch_add(spent, Relaxed);
    }
}

/// It counts, and this is the frame thread.
fn counts() -> bool {
    ON.load(Relaxed) && gate::on_frame_thread()
}

/// X4 delivers an event to the object at `source`; 0: the outermost delivery is over.
pub(super) fn event(source: usize) {
    if !counts() {
        return;
    }
    if source == 0 {
        ends(EVENT);
    } else {
        begins(Kind::Events, EVENT, || local::sector_key(source));
    }
}

/// X4 begins the script `context` of a ship or a station (0: a mission's) in the outermost scope `scope`.
pub(super) fn script_begins(scope: usize, context: usize) {
    if !counts() {
        return;
    }
    if context == 0 {
        begins(Kind::Missions, scope, || 0);
    } else {
        begins(Kind::Scripts, scope, || local::context_sector(context));
    }
}

/// The scope `scope` ends.
pub(super) fn script_ends(scope: usize) {
    if counts() {
        ends(scope);
    }
}

/// `run` is the Move of the sector at `sector`.
pub(crate) fn moved(sector: usize, run: impl FnOnce()) {
    let counts = counts();
    if counts {
        begins(Kind::Moves, MOVE, || local::sector_key(sector));
    }
    run();
    if counts {
        ends(MOVE);
    }
}

/// `run` is the step of the physics scene at `scene`.
pub(crate) fn stepped(scene: usize, run: impl FnOnce()) {
    if !counts() {
        return run();
    }
    begins(Kind::Physics, SCENE, || by_scene::sector(scene));
    by_scene::begins();
    run();
    let bodies = by_scene::ends(scene);
    let (_, place, _, by) = OPEN.get();
    if let (SCENE, Some(sum)) = (by, BODIES.get(place)) {
        sum.fetch_add(bodies, Relaxed);
    }
    ends(SCENE);
}

/// The places of the dearest sectors, the dearest first, by `cost`; those that cost nothing are left out.
pub(super) fn dearest(count: usize, cost: impl Fn(usize) -> u64) -> [Option<usize>; NAMED] {
    let mut named = [None; NAMED];
    for own in (0..count).filter(|&own| cost(own) != 0) {
        let mut own = Some(own);
        for place in &mut named {
            if place.map_or(0, &cost) < own.map_or(0, &cost) {
                core::mem::swap(place, &mut own);
            }
        }
    }
    named
}

/// This file's counters: each PC's own, sums over all steps counted (`by_steps`), in microseconds.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !ON.load(Relaxed) {
        return;
    }
    let us = |number: &AtomicU64| number.load(Relaxed) / 1_000;
    let count = COUNT.load(Relaxed);
    let of =
        |kind: Kind| ALL[..count].iter().map(|own| own[kind as usize].load(Relaxed)).sum::<u64>() / 1_000;
    let met = |kind: Kind| MET[kind as usize].load(Relaxed);
    let nowhere = |kind: Kind| us(&NOWHERE[kind as usize]);
    row.u64("by_steps", STEPS.load(Relaxed))
        .u64("by_sectors", count as u64)
        .u64("by_busy", BUSY.load(Relaxed));
    row.u64("by_script_us", of(Kind::Scripts)).u64("by_event_us", of(Kind::Events));
    row.u64("by_move_us", of(Kind::Moves)).u64("by_physics_us", of(Kind::Physics));
    row.u64("by_script", met(Kind::Scripts))
        .u64("by_event", met(Kind::Events))
        .u64("by_move", met(Kind::Moves));
    row.u64("by_physics", met(Kind::Physics)).u64("by_physics_out_us", nowhere(Kind::Physics));
    row.u64("by_mission", met(Kind::Missions)).u64("by_mission_us", nowhere(Kind::Missions));
    row.u64("by_script_out_us", nowhere(Kind::Scripts)).u64("by_event_out_us", nowhere(Kind::Events));
    let [everybodys, own, others] = [0, 1, 2].map(|at: usize| (WHOSE[at].load(Relaxed), us(&WHOSE_NS[at])));
    row.u64("by_everybodys", everybodys.0).u64("by_everybodys_us", everybodys.1);
    row.u64("by_own", own.0).u64("by_own_us", own.1);
    row.u64("by_others", others.0).u64("by_others_us", others.1);
    row.u64("by_whole_us", us(&WHOLE)).u64("by_dearest_us", us(&DEAREST));
    row.u64("by_two_us", us(&DEALT[0])).u64("by_four_us", us(&DEALT[1])).u64("by_eight_us", us(&DEALT[2]));
    let cost = |own: usize| ALL[own].iter().map(|number| number.load(Relaxed)).sum::<u64>();
    for (index, own) in dearest(count, cost).into_iter().flatten().enumerate() {
        // The sector's key, then its scripts, events, Moves and physics, and the bodies its scene had.
        row.key_indexed("by_top", index as u32).append_hex_u64(KEYS[own].load(Relaxed));
        for number in &ALL[own][..Kind::Missions as usize] {
            row.append_text("/").append_u64(us(number));
        }
        row.append_text("/").append_u64(BODIES[own].load(Relaxed));
    }
}
