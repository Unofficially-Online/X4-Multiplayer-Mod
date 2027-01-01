//! WHO STOOD FLIES THE MISSED STEPS. A sector that flies through its last turn (`flies::closes`) is some steps further
//! on its owner's PC, when it is handed over, than what the others were told of it. Nobody has to be told anything for
//! that: on every other PC X4 itself flies the ships on through the steps they missed, and they come to where the owner
//! has them. The owner's own ships are not touched, so nothing jumps on that screen.
//! HOW. All ships of the sector are read in ONE step, the first of the last turn (own_snap_turn_read), and the record
//! that hands it over says in which (`say`). From then on every PC but the owner's flies those ships on side by side:
//! one step for all of them, then the next one for all, by X4's own update of an autopilot, with the length, the time
//! and the number that step had here (`Pass`). Until they are level the sector stands there: no Move, and its ships
//! stay as they are in X4's pass (`onward::stays`), also from the turn to the hand-over.
//! WHEN THEY ARE LEVEL, in a step every PC works out from the record (`Behind::levels_at`), all begin to look whether the
//! sector is equal (`equal::levels`). What is otherwise is told and put, as without this (`again`).
//! HOW FAST. The owner counts the ships and says how many missed steps are flown in one step of the game: as many as make
//! `AT_ONCE` updates, but 3 to 4. So 30 steps are made up for in 10 to 15. MEASURED (test-meets-0519, world 3): with 2 as the
//! least a battle of 130 ships that was 49 steps behind took 49 more, 9.9 ms in its longest step, while a player waited.
//! WHO HEARS OF IT: nobody. A ship that arrives on the way arrived on its owner's PC long since, and that one told it. So
//! all of it is the owner's state written into this PC's world (`local::written`); and what X4 only posts for its next step
//! comes while the sector has its owner still, so it is dropped there for all scripts (`events::raised_by`).
//! WHICH SHIPS. Those X4 flies in every step, as around a player, and THE FAR ONES. X4 gives a far one its full update in one
//! step of twelve, by its own key, and in the others it carries over what there is and drops a way point whose time is over.
//! In those steps they had all that on the owner's PC, and here they get the same in the same order: `Pass` knows whose turn
//! it was. MEASURED without it, in test-meets-0512, the first looks of four meetings: 142 to 282 ships were otherwise, and only 4
//! to 32 of them are ships that were flown on (of 17 to 175); the others are far ones that had turns on the owner's PC alone.
//! They were put in rounds of some 75 steps each. Until they are flown on nothing of them changes here (`Paused::holds`), and
//! none is in a formation: those end with the last of the sector's people (`wings`), so each goes by its own key.
//! THAT WAS NOT ENOUGH. MEASURED in 0514 (test-meets, docks14-pilot1), where they were flown on: 907 ships were in seven
//! meetings, and 883 were otherwise at the first looks all the same, near ones as well, but nearly always in the same parts: the
//! autopilot's times (nav), what a bank has behind its speeds (navt), and a far ship's way (flight). By READING two of
//! these can not come out alike:
//! - WHAT A CHEAP VISIT DOES NOT CARRY. A full update writes some rows of a bank that the cheap visits leave where they are, and
//!   one number of them goes on from what the same bank had (`onward::BY_TURNS`). So a far ship's two banks say different things
//!   there, on its owner's PC. One that is held here had what is read in both, after every step it was flown. Now the two change
//!   places when it is held (`onward::stays`), as the banks do. A ship that sleeps (`v3_register`) is not even held: so that it
//!   does not matter in which of the two such a ship's rows are when it is flown on, the owner makes both the same before it
//!   reads the ships (`evens`): they say what the last full update said, and that is told.
//! - WHEN A SHIP WORKS OUT WHAT IT CAN DO. It is due one to two seconds after the last time, in the ship's own Move, which
//!   nobody makes up for; and at the hand-over it is due at once (`anew`), which only the owner's ships hear in time. So in the
//!   step all are level it is due for all ships once more, on every PC (`anew::again`), and so is what looks ahead.
//!   THAT WAS NOT ENOUGH, for an autopilot has it in three places: two that take turns, of which X4 writes the one whose turn it
//!   is, and one it flies by. So behind that one step the other place still said what the owner's ship had worked out on the way.
//!   MEASURED in 0517 (near17-meet, test-meets-0517), the first looks of seven meetings: 16 to 137 ships were otherwise, nearly
//!   all the sector had, and 53 to 81 of a hundred showed it in these parameters, by two bits that show three of four. READING: so
//!   it was all of them, and the numbers of the last full update, which are worked out by them, were otherwise for that, too. Now
//!   the owner puts the latest in all three before it reads the ships (`sown_cu_able`), and until all are level nobody works any
//!   out (`anew::waits`); a far one does it by an event of its own, and that is undone (`able`). `sown_cu_able_since` are far ships
//!   that did all the same, for X4 also does it when a ship comes into another space: the same on every PC, and few (goal).
//! THE THIRD, a far ship's way: NONE OF THEM EVER FLEW. The log of a test says of the first far ships how they were on their way
//! when they were told, behind each of their turns from there on, and when all are level (`legs`). MEASURED in near16-meet:
//! sixteen were alike when they were told, had four or five turns each on their owner's PC, and here stood where they were,
//! though 300 turns were made up for. Our own hold of what menus ask for kept every one of them back; now they are let through
//! (`alone::as_steps`), and `sown_cu_let` is as many as `sown_cu_far_turns`, or that is not so. The same hold kept from the
//! ships what their banks had to say of an arrival or another zone (`sown_cu_let_told` counts what is let through).
//! An octree such a ship looks for and this PC lacks is not asked for, as for a menu: an ask would take a place in the list every
//! PC shares. The ship flies those steps without one (`sown_cu_no_octree`, goal 0; no game has said yet how often).
//! NOT COVERED; the look finds these ships, and they are told:
//! - only the autopilot is flown, and the turrets on their way home are turned (`homeward`). Else a ship's own Move, with its
//!   guns, shields and engines, is not made up for: in a fight that is whoever shot, chose a target or was hit in those steps.
//! - where a PLAYER'S ship was in those steps is kept nowhere. It is where it is now, and who flew around it is
//!   otherwise.
//! - what a zone's or an order's change made of a ship's way in those steps; the rays X4 cast on the way.
//! - a ship that was made in the sector in those steps is on the owner's PC alone.
//! WHAT A FIRST GAME SHOULD FIND: in a peaceful place nobody is told but the players' own ships and who flew close by
//! them.
//! `sown_cu_sum` is made of where every ship is when all are level: the same on every PC, the owner's too, when X4's
//! update repeats a flight.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::{slice, slice_mut};
use x4::data::{component, navigation_agent, pathing_manager, sector};
use x4::{Address, Cell, Row, gate, guard, image, os};

use super::onward::{self, Flyer, Pilot};
use super::pieces::us_since;
use super::plan::NAMED_MAX;
use super::{
    PLAN, able, anew, bodies_along, equal, flies, homeward, kept, leave, legs, local, missiles, owner_now,
    paused, wings,
};
use crate::determinism::attention::view_points;
use crate::determinism::navigation::path_parallel::alone::{self, Pass};
use crate::perf::{pipe_path, v3_register};

/// So many updates in a step of the game: the lead's word, some 5 ms (FORECAST; `sown_cu_us`).
const AT_ONCE: u64 = 300;
/// The missed steps flown in one, at least: with one nobody would ever be level, with two it takes as long as it was;
const LEAST: u64 = 3;
/// and at most.
const MOST: u64 = 4;
/// The steps whose `Pass` is kept,
const KEPT: usize = 256;
/// and the most a sector can be behind: while it makes up for them others go by.
const LATEST: u64 = KEPT as u64 / 2 - 8;
/// Sectors that make up for missed steps at the same time, at most.
const SECTORS: usize = 8;
/// Ships of one sector, near and far, at most.
const SHIPS: usize = 2048;
/// Ships that came into a sector and are known by their step, at most.
const CAME: usize = 64;
/// In the last number of a hand-over's record, above what `flies` says: how many missed steps go in one, 0: none was
/// missed;
const PACE_AT: u32 = 33;
/// its bits;
const PACE_BITS: u64 = 0xf;
/// and the step after which the ships were read,
const TOLD_AT: u32 = 40;
/// of which there are so many bits.
const TOLD_BITS: u64 = 0xff_ffff;

/// A sector whose ships are behind on every PC but its owner's. The same on every PC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Behind {
    /// Its place in the plan,
    pub(super) place: usize,
    /// the step after which its ships were read,
    pub(super) told: u64,
    /// the step of its hand-over,
    pub(super) since: u64,
    /// and how many missed steps go in one.
    pub(super) pace: u64,
}

impl Behind {
    /// So many of the missed steps are flown after step `tick`.
    pub(super) fn flown_by(&self, tick: u64) -> u64 {
        (self.pace * tick.saturating_sub(self.since)).min(tick.saturating_sub(self.told))
    }

    /// The step after which all are level.
    pub(super) const fn levels_at(&self) -> u64 {
        self.since + self.since.saturating_sub(self.told).div_ceil(self.pace - 1)
    }
}

/// What a step's pass over all autopilots worked with, behind the step's number: the last ones, by that number.
static PASSES: [Cell<(u64, Pass)>; KEPT] =
    [const { Cell::new((u64::MAX, Pass { number: 0, turn: 0, every: 0, dt: 0.0, time: 0.0 })) }; KEPT];
/// The game's step number when the last pass was released,
static NUMBER: AtomicU64 = AtomicU64::new(0);
/// and whose turn it was in it (`alone::turns_now`).
static TURNS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The step after which this PC read the ships of its own sector last, by the sector's place in the plan; 0: not in flight.
static READ: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// The sectors that are behind.
static BEHIND: [Cell<Option<Behind>>; SECTORS] = [const { Cell::new(None) }; SECTORS];
/// The ships that came into a sector last, and after which step,
static CAME_IN: [Cell<(u64, u64)>; CAME] = [const { Cell::new((0, 0)) }; CAME];
/// and how many did.
static CAME_COUNT: AtomicU64 = AtomicU64::new(0);
/// A ship that is flown on.
#[derive(Clone, Copy)]
struct One {
    /// Its key, 0: it has none,
    key: u64,
    /// its autopilot,
    pilot: Option<Pilot>,
    /// and it is a far one.
    is_far: bool,
}

/// Room for a sector's ships, by their keys, and for how they fly.
static ALL: [Cell<One>; SHIPS] = [const { Cell::new(One { key: 0, pilot: None, is_far: false }) }; SHIPS];
/// See `ALL`.
static FLYERS: [Cell<Flyer>; SHIPS] = [const { Cell::new(Flyer::new([Address::NULL; 2], 0)) }; SHIPS];
/// Room for the runtime IDs of the far ones.
static FAR_ONES: [Cell<u64>; SHIPS] = [const { Cell::new(0) }; SHIPS];

/// Sectors that made up for missed steps and were level,
static LEVEL: AtomicU64 = AtomicU64::new(0);
/// their ships then, those X4 flies in every step and the far ones,
static LEVEL_SHIPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// one number of where those were, of each kind,
static SUM: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// the most steps one was behind at its hand-over,
static MOST_BEHIND: AtomicU64 = AtomicU64::new(0);
/// and those nothing was made up for, for they were too far behind or too many: all the same on every PC.
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);
/// Updates made for missed steps on this PC,
static UPDATES: AtomicU64 = AtomicU64::new(0);
/// the full ones of far ships among them,
static FAR_TURNS: AtomicU64 = AtomicU64::new(0);
/// ships that could not have one of theirs,
static SHORT: AtomicU64 = AtomicU64::new(0);
/// ships there was no room for,
static NO_ROOM: AtomicU64 = AtomicU64::new(0);
/// and the longest it took at once.
static US: AtomicU64 = AtomicU64::new(0);
/// Ships of this PC's own sector whose two banks said different things of their last full update, when they were read,
static EVENED: AtomicU64 = AtomicU64::new(0);
/// and ships that work out anew what they can do, for all are level: the same on every PC.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Ships of this PC's own sector that had it in one of its three places otherwise, when they were read,
static ABLE: AtomicU64 = AtomicU64::new(0);
/// and far ships that worked it out all the same between then and the step all were level: the same on every PC.
static ABLE_SINCE: AtomicU64 = AtomicU64::new(0);

/// The longest it took this PC to read all ships of its own sector in one step.
static READ_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    PASSES.iter().for_each(|own| own.set((u64::MAX, own.get().1)));
    READ.iter().for_each(|own| own.store(0, Relaxed));
    SHIPS_FIRST.store(0, Relaxed);
    legs::forget();
    alone::forget();
    BEHIND.iter().for_each(|own| own.set(None));
    CAME_IN.iter().for_each(|own| own.set((0, 0)));
    [
        &NUMBER,
        &READ_US,
        &CAME_COUNT,
        &LEVEL,
        &MOST_BEHIND,
        &LEFT_OUT,
        &UPDATES,
        &FAR_TURNS,
        &SHORT,
        &NO_ROOM,
        &US,
        &EVENED,
        &AGAIN,
        &ABLE,
        &ABLE_SINCE,
    ]
    .into_iter()
    .chain(&TURNS)
    .chain(&LEVEL_SHIPS)
    .chain(&SUM)
    .for_each(|own| own.store(0, Relaxed));
}

/// X4's autopilots, when the world is there.
fn manager() -> Option<Address> {
    Some(image::load_global(&pathing_manager::global::INSTANCE)).filter(|own| !own.is_null())
}

/// The frame thread, right before a pass is released.
pub(super) fn pass_begins() {
    NUMBER.store(gate::tick(), Relaxed);
    TURNS.iter().zip(alone::turns_now()).for_each(|(to, own)| to.store(own, Relaxed));
}

/// Between two steps, on every PC: keep what the last pass worked with.
pub(super) fn note() {
    let Some(manager) = manager() else {
        return;
    };
    let [turn, every] = [0, 1].map(|at| TURNS[at].load(Relaxed));
    let pass = Pass {
        number: NUMBER.load(Relaxed),
        turn,
        every,
        dt: manager.offset(pathing_manager::PASS_DT).load_plain::<f32>(),
        time: manager.offset(pathing_manager::PASS_TIME).load_plain::<f64>(),
    };
    let tick = gate::tick();
    PASSES[tick as usize % KEPT].set((tick, pass));
    homeward::note();
    legs::after(tick);
}

/// What the pass of step `tick` worked with; None: that is too long ago.
pub(super) fn pass_of(tick: u64) -> Option<Pass> {
    let (of, pass) = PASSES[tick as usize % KEPT].get();
    (of == tick).then_some(pass)
}

/// The sector whose ships stand first in the list that is read now, for it was one in flight when the list was whole.
static SHIPS_FIRST: AtomicU64 = AtomicU64::new(0);

/// The owner: the list of the objects of its sector `key` is whole. True: it flies through its last turn, and its ships are to
/// stand first.
pub(super) fn is_listed(key: u64) -> bool {
    let is_one = flies::closes(key);
    SHIPS_FIRST.store(if is_one { key } else { 0 }, Relaxed);
    is_one
}

/// The owner reads the first objects of the turn of its sector at `place` now, after step `tick`: when that is one in
/// flight all its ships are among them. Whether it is. Not one that came to fly behind `is_listed`, as when a player has
/// just come in: its ships are read in several steps, so nobody flies them on, and the look finds them.
pub(super) fn is_read(place: usize, tick: u64) -> bool {
    let is_first = |key: u64| key != 0 && SHIPS_FIRST.load(Relaxed) == key;
    let own = PLAN.named(place).map(|(key, _)| key).filter(|&key| is_first(key) && flies::closes(key));
    READ[place].store(if own.is_some() { tick } else { 0 }, Relaxed);
    if let Some((key, manager)) = own.zip(manager()) {
        evens(manager, key, tick);
    }
    able::notes();
    own.is_some()
}

/// The ships of the sector `key` at `place` are told and not level: by its owner, who flies it through its last turn, or on every PC
/// behind its hand-over.
pub(super) fn is_told(place: usize, key: u64) -> bool {
    is_behind(place) || READ[place].load(Relaxed) != 0 && flies::closes(key)
}

/// The owner, before it reads the ships of its sector `key` after step `tick`: both banks of each say what its last full
/// update said, and what it can do is the same in all three places and stays so (see the head).
fn evens(manager: Address, key: u64, tick: u64) {
    pipe_path::before_lock(); // a pass at work reads what goes here
    let [count, _] = list(manager, key);
    for One { key, pilot, is_far } in ALL[..count].iter().map(Cell::get) {
        if let Some(pilot) = pilot {
            let other = pilot.evens(turn_ago(is_far, key, tick, pass_of));
            EVENED.fetch_add(other.into(), Relaxed);
            ABLE.fetch_add(kept::is_able_alike(pilot.agent).into(), Relaxed);
            anew::waits(pilot.agent);
        }
    }
    legs::begin(tick, true, far_legs(count));
}

/// So many steps before step `tick` the ship with `key` had its last full update, by what `pass` says of a step (`pass_of`); 0
/// also when nobody knows.
pub(super) fn turn_ago(is_far: bool, key: u64, tick: u64, pass: impl Fn(u64) -> Option<Pass>) -> u64 {
    let had = |ago: u64| pass(tick.wrapping_sub(ago)).is_some_and(|pass| is_full(is_far, key, pass));
    (0..LATEST).find(|&ago| had(ago)).unwrap_or(0)
}

/// Of the first `count` ships of `ALL` the far ones, as `legs` wants them.
fn far_legs(count: usize) -> impl Iterator<Item = (u64, Address, Address)> {
    let far = ALL[..count].iter().map(Cell::get).filter(|own| own.is_far && own.key != 0);
    far.filter_map(|own| own.pilot.map(|pilot| (own.key, pilot.agent, pilot.bank())))
}

/// That took since `from`.
pub(super) fn was_read(from: i64) {
    READ_US.fetch_max(us_since(from), Relaxed);
}

/// The ship `key` came into another sector now, on every PC: it has missed nothing.
pub(super) fn came(key: u64) {
    let count = CAME_COUNT.fetch_add(1, Relaxed) as usize;
    CAME_IN[count % CAME].set((key, gate::tick()));
}

/// The owner, after step `tick`: what the record that hands over its sector `key` at `place` has to say besides
/// `flies::say`. 0: it stood during its last turn, and nobody missed anything.
pub(super) fn say(place: usize, key: u64, tick: u64) -> u64 {
    let told = READ[place].load(Relaxed);
    if told == 0 || !flies::closes(key) {
        return 0;
    }
    // The far ones take next to nothing: one of twelve steps is worked out.
    let [_, near] = manager().map_or([0; 2], |manager| list(manager, key));
    said(told, pace(near as u64), tick)
}

/// How many missed steps are flown in one step of the game when there are so many `ships`.
pub(super) const fn pace(ships: u64) -> u64 {
    let own = AT_ONCE / if ships > 1 { ships } else { 1 };
    if own < LEAST {
        LEAST
    } else if own > MOST {
        MOST
    } else {
        own
    }
}

/// See `say`: they were read after step `told`, `pace` steps go in one, and it is written after step `tick`.
pub(super) const fn said(told: u64, pace: u64, tick: u64) -> u64 {
    if told > tick { 0 } else { pace << PACE_AT | (told & TOLD_BITS) << TOLD_AT }
}

/// What `said` made, heard in step `tick`: the step after which they were read, and how many go in one. None: nobody
/// missed anything.
pub(super) const fn heard(number: u64, tick: u64) -> Option<(u64, u64)> {
    let (pace, told) = (number >> PACE_AT & PACE_BITS, number >> TOLD_AT);
    let behind = tick.wrapping_sub(told) & TOLD_BITS;
    if pace < LEAST || behind == 0 || behind > tick { None } else { Some((tick - behind, pace)) }
}

/// Every PC, in the step the sector at `place` is handed over, before anybody looks at it; `number`: see `say`.
pub(super) fn begins(place: usize, number: u64) {
    let since = gate::tick();
    let Some((told, pace)) = heard(number, since) else {
        return;
    };
    MOST_BEHIND.fetch_max(since - told, Relaxed);
    let free = BEHIND.iter().find(|own| own.get().is_none()).filter(|_| since - told <= LATEST);
    match free {
        Some(own) => {
            own.set(Some(Behind { place, told, since, pace }));
            still_able(place);
        }
        None => {
            LEFT_OUT.fetch_add(1, Relaxed);
        }
    }
}

/// The hand-over has just said that the ships of the sector at `place` work out in the next step what they can do (`radars`,
/// `anew`): not before all are level.
fn still_able(place: usize) {
    let Some(((key, _), manager)) = PLAN.named(place).zip(manager()) else { return };
    pipe_path::before_lock(); // as in `evens`
    let [count, _] = list(manager, key);
    ALL[..count].iter().filter_map(|own| own.get().pilot).for_each(|pilot| anew::waits(pilot.agent));
}

/// Every PC, in the step the sector at `place` opens, whatever its ships are.
pub(super) fn ends(place: usize) {
    BEHIND.iter().filter(|own| own.get().is_some_and(|own| own.place == place)).for_each(|own| own.set(None));
    homeward::ends(place);
}

/// The ships of the sector at `place` are behind on every PC but its owner's. The same on every PC.
pub(super) fn is_behind(place: usize) -> bool {
    BEHIND.iter().any(|own| own.get().is_some_and(|own| own.place == place))
}

/// The ships of the sector `key` are behind on this PC: it stands.
pub(crate) fn stands(key: u64) -> bool {
    let is_so = |own: Behind| PLAN.named(own.place).is_some_and(|(named, _)| named == key);
    BEHIND.iter().any(|own| own.get().is_some_and(is_so)) && owner_now(key) != view_points::local_slot_now()
}

/// Every PC after step `tick`, before it looks at sectors: fly the next missed steps, and look at those that are level.
pub(super) fn go(tick: u64) {
    let from = os::performance_counter();
    let mut has_some = false;
    for own in &BEHIND {
        let Some(behind) = own.get() else { continue };
        let Some((key, _)) = PLAN.named(behind.place).filter(|_| equal::is_standing(behind.place)) else {
            own.set(None); // its owner left
            homeward::ends(behind.place);
            continue;
        };
        if tick <= behind.since {
            continue;
        }
        has_some = true;
        let Some(manager) = manager() else { continue };
        let is_owner = owner_now(key) == view_points::local_slot_now();
        let are_level = tick >= behind.levels_at();
        let [count, _] = if is_owner && !are_level { [0; 2] } else { list(manager, key) };
        if !is_owner {
            let steps = [tick - 1, tick].map(|at| behind.told + behind.flown_by(at));
            if steps[0] == behind.told {
                legs::begin(behind.told, false, far_legs(count));
            }
            fly(manager, count, steps);
            homeward::turns(behind.place, steps);
            if let Some(sector) = leave::here(key) {
                bodies_along::behind_steps(sector);
            }
        }
        if are_level {
            own.set(None);
            is_level(count, tick, is_owner);
            homeward::are_level(behind.place, tick);
            let told = pass_of(behind.told).map_or(f64::MAX, |pass| pass.time);
            let far = ALL[..count].iter().map(Cell::get).filter(|own| own.is_far);
            let since =
                far.filter_map(|own| own.pilot).filter(|own| kept::able_since(own.agent) > told).count();
            ABLE_SINCE.fetch_add(since as u64, Relaxed);
            equal::levels(behind.place);
        }
    }
    able::notes();
    if has_some {
        US.fetch_max(us_since(from), Relaxed);
    }
}

/// The ships of the sector `key` into `ALL`, in the order of their keys, without those a player flies; how many, and how many
/// of them X4 flies in every step.
fn list(manager: Address, key: u64) -> [usize; 2] {
    let Some(at) = leave::here(key).filter(|_| image::mapped(sector::global::VTABLE.rva)) else {
        return [0; 2];
    };
    let sectors = image::address(sector::global::VTABLE.rva).value();
    let (count, left) = (Cell::new(0), Cell::new(0));
    let take = |agent: Address, are_far: bool| {
        let ship = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
        if paused::sector_of(ship, sectors) != at.value() {
            return;
        }
        let own = Pilot::any(ship).filter(|&(pilot, is_far)| pilot.agent == agent && is_far == are_far);
        let Some((pilot, is_far)) = own else {
            return;
        };
        let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        match ALL.get(count.get()) {
            Some(to) => {
                to.set(One { key: leave::key_by_all(runtime).unwrap_or(0), pilot: Some(pilot), is_far });
                count.set(count.get() + 1);
            }
            None => left.set(left.get() + 1),
        }
    };
    alone::near_ones(manager, |agent| take(agent, false));
    let near = count.get();
    // X4's lists of the far ones hold those of the whole world.
    wings::each_in(key, |agent| take(agent, true));
    NO_ROOM.fetch_max(left.get(), Relaxed);
    // As a pass goes through a formation: by the keys, those without one last.
    slice_mut(ALL.as_ptr().cast::<One>().cast_mut(), count.get())
        .sort_unstable_by_key(|own| own.key.wrapping_sub(1));
    [count.get(), near]
}

/// A ship with `key` had its full update in `pass`: a far one in one step of twelve, any other in each.
pub(super) fn is_full(is_far: bool, key: u64, pass: Pass) -> bool {
    !is_far || pass.is_turn_of(key)
}

/// Fly the first `count` ships of `ALL` from where they were after step `from` to where they were after step `to`.
fn fly(manager: Address, count: usize, [from, to]: [u64; 2]) {
    let mut wanted = 0;
    for (own, flyer) in ALL[..count].iter().zip(&FLYERS) {
        let One { key, pilot, .. } = own.get();
        let Some(pilot) = pilot else { continue };
        let came = CAME_IN.iter().map(Cell::get).filter(|&(own, _)| own == key && key != 0);
        let steps = steps_of([from, to], came.map(|(_, step)| step).max());
        wanted += steps;
        flyer.set(Flyer::new([pilot.agent, pilot.bank()], steps).through());
    }
    let update = |at: usize, left: u64| {
        let One { key, is_far, .. } = ALL[at].get();
        let Flyer { agent, bank, .. } = FLYERS[at].get();
        pass_of(to - left).is_some_and(|pass| {
            let is_full = is_full(is_far, key, pass);
            FAR_TURNS.fetch_add((is_far && is_full).into(), Relaxed);
            let has_flown = alone::update(manager, agent, pass, is_full).is_some();
            if is_far && is_full {
                legs::turned(to - left, key, agent, bank);
            }
            has_flown
        })
    };
    let tells = |at: usize| {
        if let Some(pilot) = ALL[at].get().pilot {
            pilot.tells();
        }
    };
    local::written(true);
    let run = || alone::as_steps(|| onward::flown_together(&FLYERS[..count], update, tells));
    guard::finally(run, || local::written(false));
    // A far one may sleep in the pass, and what it is was written by hand now.
    let mut far = 0;
    for own in ALL[..count].iter().map(Cell::get).filter(|own| own.is_far) {
        let Some(pilot) = own.pilot else { continue };
        let ship = pilot.agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
        FAR_ONES[far].set(ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
        far += 1;
    }
    v3_register::told(Some(slice(FAR_ONES.as_ptr().cast::<u64>(), far)));
    let done = FLYERS[..count].iter().map(|own| own.get().done).sum::<u64>();
    UPDATES.fetch_add(done, Relaxed);
    SHORT.fetch_add(wanted - done, Relaxed);
}

/// How many of the steps behind step `from`, up to step `to`, a ship has missed that came in after step `came`, if it
/// did.
pub(super) fn steps_of([from, to]: [u64; 2], came: Option<u64>) -> u64 {
    to.saturating_sub(came.unwrap_or(0).max(from))
}

/// What `agent` steers is a missile.
fn is_missile(agent: Address) -> bool {
    missiles::is_one(agent.offset(navigation_agent::COMPONENT).load_plain::<Address>())
}

/// The first `count` ships of `ALL` are level after step `tick`: note where they are, on the owner's PC too. From the next step
/// on every PC does the same with them.
fn is_level(count: usize, tick: u64, is_owner: bool) {
    LEVEL.fetch_add(1, Relaxed);
    legs::end(tick, is_owner, far_legs(count));
    // One PC alone has missiles: they work it out as all do, and are in no number.
    let agents = || ALL[..count].iter().filter_map(|own| own.get().pilot.map(|pilot| pilot.agent));
    AGAIN.fetch_add(anew::again(agents().filter(|&own| !is_missile(own))), Relaxed);
    anew::again(agents().filter(|&own| is_missile(own)));
    for One { key, pilot, is_far } in ALL[..count].iter().map(Cell::get) {
        if let Some(pilot) = pilot.filter(|pilot| !is_missile(pilot.agent)) {
            let (mark, sum) = (kept::sum_of(key, pilot.bank()), &SUM[usize::from(is_far)]);
            LEVEL_SHIPS[usize::from(is_far)].fetch_add(1, Relaxed);
            sum.store(onward::sum(sum.load(Relaxed), tick, mark), Relaxed);
        }
    }
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_cu_level", LEVEL.load(Relaxed));
    row.u64("sown_cu_ships", LEVEL_SHIPS[0].load(Relaxed));
    row.hex64("sown_cu_sum", SUM[0].load(Relaxed));
    row.u64("sown_cu_behind", MOST_BEHIND.load(Relaxed));
    row.u64("sown_cu_left_out", LEFT_OUT.load(Relaxed));
    row.u64("sown_cu_updates", UPDATES.load(Relaxed));
    row.u64("sown_cu_short", SHORT.load(Relaxed));
    row.u64("sown_cu_no_room", NO_ROOM.load(Relaxed));
    row.u64("sown_cu_us", US.load(Relaxed));
    row.u64("sown_cu_read_us", READ_US.load(Relaxed));
}

/// The part of the `PERF_HANDS` row: the far ships that were flown on, one number of where they were then, their turns that
/// were made up for on this PC, and how often one stayed as it was in this PC's pass till then; and what ships can do.
pub(super) fn far_fields(row: &mut Row<'_>) {
    row.u64("sown_cu_far", LEVEL_SHIPS[1].load(Relaxed));
    row.hex64("sown_cu_far_sum", SUM[1].load(Relaxed));
    row.u64("sown_cu_far_turns", FAR_TURNS.load(Relaxed));
    row.u64("sown_cu_far_held", paused::held_far());
    row.u64("sown_cu_evened", EVENED.load(Relaxed));
    row.u64("sown_cu_again", AGAIN.load(Relaxed));
    row.u64("sown_cu_able", ABLE.load(Relaxed));
    row.u64("sown_cu_able_since", ABLE_SINCE.load(Relaxed));
    let [steps, refreshes, octrees] = alone::were_let();
    row.u64("sown_cu_let", steps);
    row.u64("sown_cu_let_told", refreshes);
    row.u64("sown_cu_no_octree", octrees);
}
