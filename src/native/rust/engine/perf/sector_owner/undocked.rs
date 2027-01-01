//! WHAT THE BODY OF A SHIP IS LIKE WHEN IT LEAVES ITS DOCK, for the log of a test (check=true) with `X4MP_SECTOR_UNDOCKS=1`; unset,
//! nothing is looked at. Nothing is done about it.
//! MEASURED (loop3-0562-newborn, kit 0562, three PCs): a frigate had come into its dock on PC 1 by itself and on PCs 2 and 3 by a
//! turn. Its sector opened in 6,319 and it was let go in 6,666 on all three. In 6,669 the ships around it had it at the same place,
//! on PC 1 moving otherwise than before, on the others still as in its dock. In 6,679 PC 1's was 1.3 m ahead and 3 m/s faster, and
//! the game parted. All that a row or a look has of it was alike before, and a ship in a dock is in none of the lines of `steered`:
//! it has no autopilot.
//! TWO THINGS CAN BE BEHIND IT. How its body stands: X4 gives a body its ship's speed, and tells the ship what pushes it, only while
//! that body is awake (READING, 0xba600). What a body is X4 goes by what moves the ship when it makes it: nothing does in a dock, so
//! it stands for good or not (0x51c5a0, 0xbe550), and on PC 1 the ship had flown in. As the ship gets its autopilot X4 changes the
//! body and wakes it (0xbf3b0), so that it slept alone does not explain it. Or in which step the new autopilot first does something:
//! X4 keeps a byte in a ship that says whether it was flown in full, and only where that is not what the ship's nearness asks for now
//! it wakes the ship (0x3d5660), and nobody tells that byte of a ship in a dock (share-docks).
//!
//! A SECOND ONE, SHIFTED IN SPACE AND NOT IN TIME (MEASURED, loop3-0563-newborn): 6fc1b came into its dock some 390 steps behind the
//! opening, by itself on all three PCs. 14 steps before it was let go, in 6,131, its place and its body were alike on all. In 6,173,
//! 6,237 and 6,301 it was 2.0 and 3.1 cm off on two axes on the PC whose own player was near, each time the same, with speed and
//! axes alike, while it sped up from 38 to 217 m/s. So something moved it once, in its first steps, and no line had them.
//!
//! So of every ship that lies in a dock when its sector opens, or in one of the looks each `AGAIN` steps from then on, `SHIPS` at
//! most, there is a line `U` and its key: while it lies there one whenever how it stands is another, and from the step it is let go
//! one in each of `STEPS` steps. After `LATEST` steps nobody looks for such ships, or waits for one to leave, any longer, but for
//! those beside a player (`BESIDE`): they are looked for every `SOONER` steps, for as long as the sector is everybody's. MEASURED
//! why (loop3k-places-0594, row 471): a miner let go some 6,500 steps behind the opening, one zone from player 3, was 0.06 s ahead
//! on that player's PC from its first steps on, as the frigate was, and had no line. A
//! sector that has an owner again has no lines: there each PC may have its own (MEASURED in that game: 17 ships unlike for that).
//! THE LINE: `U` and the key, `s`, then 0, it lies there, or 1 in the step it was let go in, 2 in the next, and so on;
//! then the class of what moves it, the low half, as in X4's file of 9.00, with 32 bits of a number of all its engines above; then
//! eight numbers, of two in one the first is the low half:
//! - how it stands (`Stands`): 1 it has a body, 2 X4 holds that where the dock is, 4 it sleeps, 8 it can be pushed, 16 there is a
//!   second one, 32 X4 flew it in full last; from the 16th bit on how near a player is; and how far its boost has come,
//! - x and y of where the body is, - z and how far its travel has come,
//! - x and y of the body's speed, - z of it and z of the ship's own, - x and y of the ship's own,
//! - the time its boost was worked out for last, - the same of its travel. Of several engines the highest.
//! AND HOW IT STEERS, while a near ship flies by its autopilot: a line `H`, a byte for each eight words of the autopilot, and a line
//! `Q`, one for each two of X4's steering model, as in `steered`, but of this ship alone. In front of these `H` has 16 bits each of
//! how the ship flies, what is around it, what it is to do and its model, the lowest first; and `Q` 32 bits each of when its events
//! are due and of what it has left for boost and travel. A line `Z` has every time X4 keeps for the ship (`undock_times`).
//! AND WHERE IT IS: a line `X` beside each `U` (`place_words`): its place on what it hangs on, a number of how it lies, its speed
//! there, a number of how it turns, and the key of what that is; then three numbers of its autopilot, all 0 without one (`Flown`):
//! - how long it has flown the ship, the clock of X4's motion solver, which a step that is not flown leaves as it was,
//! - what holds it back: 1 it waits for another space, 2 X4 looks for its place anew, from the 16th bit on its updates since it
//!   waits, and from the 32nd on those in which it found no way,
//! - the class of its flight model, and in the high half what the solver has left over of its own steps of 0.02 s.
//! Why (CALCULATED from loop3k-places-0594): 0.06 s are three such steps. This line says whether the solvers of two PCs count alike.
//! AND WHAT STEERS IT, once it has an autopilot: a line `z` and a line `v` (`undock_way`).
//! `sown_ul_told`: lines `U` written; `sown_ul_left`: ships that were let go, the same on every PC; `sown_ul_full`: there was no
//! place for one.
//! Not covered: a ship that came into its dock, or beside a player, and left it between two looks.
use core::iter;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{
    agent, destructible, engine, jolt_body, jolt_motion_properties, navigation_agent, pathing_state,
    physics_body_record, positional,
};
use x4::{Address, Cell, Row, image, lockstep, registry};

use super::asks::{self, NAMED};
use super::events::count;
use super::onward::Pilot;
use super::plan::NAMED_MAX;
use super::{
    Decides, attention, berths, decides, leave, local, pieces, pilot, steered, thrust, told, travel, turns,
    undock_times, undock_way, way_out,
};
use crate::determinism::navigation::path_parallel::fast_cheap::AGENT_FLAG_F7A;
use crate::perf::pipe_path;
use crate::session::join::join_body::find_body;

/// 1: the lines are written.
const SWITCH: &core::ffi::CStr = c"X4MP_SECTOR_UNDOCKS";
/// The letter of the lines,
const LETTER: u8 = b'U';
/// and of those that say how the ship steers.
const STEERS: [u8; 2] = [b'H', b'Q'];
/// The letter of those that say where it is.
const PLACE: u8 = b'X';
/// Ships that lie in a dock, at most.
const SHIPS: usize = 256;
/// So many steps of a ship that was let go have a line,
const STEPS: u64 = 30;
/// and so long after it was found there it has to be let go, and so long after the opening ships are looked for:
const LATEST: u64 = 2_000;
/// once in so many steps.
const AGAIN: u64 = 100;
/// The same of ships beside a player, whenever the sector opened.
const SOONER: u64 = 20;
/// How near a player is to a ship that X4 gives a body and flies in full, at least.
const BESIDE: i32 = 7;
/// Ships in their docks that get a line in one step: they are many when a sector opens, and a step's row has room for 28.
const EACH: usize = 8;
/// How deep in a sector a ship lies in its dock: the dock, a pier, a part of the station, that, its zone.
const DEPTH: usize = 6;
/// In X4's motion solver: what it has left over of its own steps, and the time it has flown.
const SOLVER: [usize; 2] = [0x8, 0x40];
/// In X4's record of a body: it stays where its thing is, whatever pushes it.
const HELD: usize = 0x39;

/// In a ship: a byte that says whether X4 flew it in full when it last looked how near a player is.
const FULL_LAST: usize = 0xaf8;
/// Where a body's motion has its place among those that are awake,
const ACTIVE: usize = jolt_motion_properties::proposed::JOLT_MOTION_ACTIVE_INDEX;
/// and what stands there for one that sleeps.
const ASLEEP: u32 = u32::MAX;

/// How a ship stands, a bit each: see the head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stands(pub(super) u32);

impl Stands {
    /// Nobody has looked yet.
    pub(super) const UNSEEN: Self = Self(u32::MAX);

    /// Of a ship whose first body has this `record`, and that `body`; null: it has none. `has_second`: it has two.
    pub(super) fn of(record: Address, body: Address, has_second: bool) -> Self {
        if record.is_null() {
            return Self(u32::from(has_second) << 4);
        }
        let flag = |at: usize| record.offset(at).load_plain::<u8>() != 0;
        let is_asleep = motion_of(body).is_none_or(|own| own.offset(ACTIVE).load_plain::<u32>() == ASLEEP);
        let all =
            [true, flag(HELD), is_asleep, flag(physics_body_record::proposed::DYNAMIC.offset), has_second];
        Self((0..).zip(all).fold(0, |sum, (at, is)| sum | u32::from(is) << at))
    }

    /// The same of a ship X4 flew in full last or not (`is_full`), to which a player is as near as `level` now.
    pub(super) const fn near(self, is_full: bool, level: i32) -> Self {
        Self(self.0 | (is_full as u32) << 5 | (level as u32) << 16)
    }
}

/// How the live `body` moves; None: it has none, or never moves.
fn motion_of(body: Address) -> Option<Address> {
    let own = || body.offset(jolt_body::proposed::MOTION_PROPERTIES).load_plain::<Address>();
    (!body.is_null()).then(own).filter(|own| !own.is_null())
}

/// A ship that lay in a dock when its sector opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ship {
    /// Its key; 0: this place is free.
    pub(super) key: u64,
    /// The step its sector opened in.
    pub(super) opened: u64,
    /// The step it was let go in; 0: it lies there.
    pub(super) left: u64,
    /// What moved it, and how it stood, in its last line.
    pub(super) last: (u32, Stands),
}

impl Ship {
    /// None.
    pub(super) const NONE: Self = Self { key: 0, opened: 0, left: 0, last: (0, Stands::UNSEEN) };

    /// Behind step `tick` it lies in a dock or not, and `now` moves it and it stands so. What is known of it from then on, and the
    /// first number of its line; None: it has none in this step.
    pub(super) fn behind(self, tick: u64, is_docked: bool, now: (u32, Stands)) -> (Self, Option<u64>) {
        if self.left == 0 && is_docked {
            return if tick > self.opened + LATEST {
                (Self::NONE, None)
            } else {
                (Self { last: now, ..self }, (now != self.last).then_some(0))
            };
        }
        let left = if self.left == 0 { tick } else { self.left };
        let steps = tick - left + 1;
        let next = if steps < STEPS { Self { left, last: now, ..self } } else { Self::NONE };
        (next, Some(steps))
    }
}

/// The switch is set.
static ON: AtomicBool = AtomicBool::new(false);
/// The sectors that opened, 0: none,
static OPENED: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// and the step each one's ships were looked for first; 0: they were not yet.
static SINCE: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// The ships.
static ALL: [Cell<Ship>; SHIPS] = [const { Cell::new(Ship::NONE) }; SHIPS];
/// See the head.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// See the head.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// See the head.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    ON.store(turns::number(SWITCH) == Some(1), Relaxed);
    ALL.iter().for_each(|own| own.set(Ship::NONE));
    OPENED.iter().chain(&SINCE).chain([&TOLD, &LEFT, &FULL]).for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: the sector with the key `sector` is everybody's again.
pub(super) fn opens(sector: u64) {
    if ON.load(Relaxed) {
        let find = |key: u64| OPENED.iter().position(|own| own.load(Relaxed) == key);
        let Some(at) = find(sector).or_else(|| find(0)) else { return count(&FULL) };
        SINCE[at].store(0, Relaxed);
        OPENED[at].store(sector, Relaxed);
    }
}

/// The ships in their docks that are looked for in a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Looks {
    /// None.
    Nobody,
    /// Every one.
    All,
    /// Those beside a player.
    Beside,
}

/// Which ships of a sector are looked for in step `tick`; the first time was in `since`, 0: there was none.
pub(super) const fn looks(tick: u64, since: u64) -> Looks {
    let steps = tick.saturating_sub(since);
    if since == 0 || (steps <= LATEST && steps.is_multiple_of(AGAIN)) {
        Looks::All
    } else if steps.is_multiple_of(SOONER) {
        Looks::Beside
    } else {
        Looks::Nobody
    }
}

/// Every PC behind step `tick`: see the head.
pub(super) fn go(tick: u64) {
    if !ON.load(Relaxed) || !asks::wanted() {
        return;
    }
    for (own, since) in OPENED.iter().zip(&SINCE) {
        let sector = own.load(Relaxed);
        let first = since.load(Relaxed);
        let is_everybodys = sector != 0 && decides(sector) == Decides::Everyone;
        if sector == 0 || !is_everybodys && first == 0 {
            continue; // it is in the next step
        }
        if !is_everybodys {
            own.store(0, Relaxed);
            continue;
        }
        if first == 0 {
            since.store(tick, Relaxed);
        }
        list(sector, tick, looks(tick, first));
    }
    let mut docked = 0;
    for own in ALL.iter().filter(|own| own.get().key != 0) {
        let before = own.get();
        let is_everybodys = |ship: &Address| decides(local::sector_key(ship.value())) == Decides::Everyone;
        let Some(ship) = leave::here(before.key).filter(is_everybodys) else {
            own.set(Ship::NONE);
            continue;
        };
        let is_docked = lies_in_a_dock(ship);
        let bodies = bodies_of(ship);
        let (next, steps) = before.behind(tick, is_docked, (class_of(ship), bodies.1));
        if steps == Some(0) {
            if docked == EACH {
                continue; // in one of the next steps
            }
            docked += 1;
        }
        LEFT.fetch_add((steps == Some(1)).into(), Relaxed);
        own.set(next);
        if let Some(steps) = steps {
            tell(before.key, steps, ship, bodies);
        }
    }
}

/// The ships that lie in a dock of the sector `sector` in step `tick`, those of `which`, have a line from now on, in the order of
/// their keys. One that has it already keeps what is known of it.
fn list(sector: u64, tick: u64, which: Looks) {
    if which == Looks::Nobody {
        return;
    }
    let is_meant = |ship: Address| which == Looks::All || attention::here(ship) >= BESIDE;
    let Some(place) = leave::here(sector) else { return };
    let Some(many) = pieces::under(place, &travel::MET) else {
        return count(&FULL);
    };
    let mut keys = [0; SHIPS];
    for runtime in travel::MET[..many].iter().map(Cell::get) {
        let ship = registry::find(runtime).map(Address::of);
        if ship.is_some_and(|own| pilot::is_ship(own) && is_meant(own) && lies_in_a_dock(own))
            && let Some(key) = leave::key_by_all(runtime)
        {
            steered::put(&mut keys, key);
        }
    }
    for key in keys.into_iter().take_while(|&key| key != 0) {
        if ALL.iter().any(|own| own.get().key == key) {
            continue;
        }
        match ALL.iter().find(|own| own.get().key == 0) {
            Some(own) => own.set(Ship { key, opened: tick, ..Ship::NONE }),
            None => count(&FULL),
        }
    }
}

/// The live `ship` lies in a dock.
fn lies_in_a_dock(ship: Address) -> bool {
    iter::successors(attention::parent_of(ship), |&own| attention::parent_of(own))
        .take(DEPTH)
        .take_while(|&own| !attention::is_space(own))
        .any(berths::is_dock)
}

/// The class of what moves the live `ship`, as in X4's file of 9.00; 0: nothing.
fn class_of(ship: Address) -> u32 {
    let own = ship.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    if own.is_null() { 0 } else { image::rva900_of(own.load_plain::<Address>()) as u32 }
}

/// The first body of the live `ship`, null: it has none, and how it stands.
fn bodies_of(ship: Address) -> (Address, Stands) {
    let [first, second] = ship.offset(destructible::PHYSICS_RECORDS).load_plain::<[Address; 2]>();
    let body = find_body(ship, 0).map_or(Address::NULL, |own| own.body);
    let is_full = ship.offset(FULL_LAST).load_plain::<u8>() != 0;
    (body, Stands::of(first, body, !second.is_null()).near(is_full, attention::here(ship)))
}

/// The line of the live `ship` with the key `key`, `steps` steps since it was let go.
fn tell(key: u64, steps: u64, ship: Address, (body, stands): (Address, Stands)) {
    pipe_path::before_lock(); // a pass at work writes what is read here
    let three = |at: Address| at.load_plain::<[u32; 3]>();
    let place = if body.is_null() { [0; 3] } else { three(body.offset(jolt_body::proposed::POSITION)) };
    let speed = motion_of(body)
        .map_or([0; 3], |own| three(own.offset(jolt_motion_properties::proposed::JOLT_MOTION_VELOCITY)));
    let own = Pilot::any(ship)
        .map_or([0; 3], |(pilot, _)| three(pilot.bank().offset(pathing_state::proposed::LINEAR_VELOCITY)));
    let engines = thrust::engines_of(ship);
    let ramps = highest(thrust::live(engines).map(|own| {
        let half = |at: usize| u64::from(own.offset(at).load_plain::<u32>());
        let word = |at: usize| own.offset(at).load_plain::<u64>();
        [
            half(engine::BOOST_RAMP_FACTOR),
            half(engine::TRAVEL_FACTOR),
            word(engine::BOOST_RAMP_TIME),
            word(engine::TRAVEL_RAMP_TIME),
        ]
    }));
    let all = thrust::in_any_order(thrust::live(engines).map(thrust::of_engine));
    let sum = u64::from(class_of(ship)) | all << 32;
    asks::of_words(LETTER, key, steps as u32, sum, words(stands, place, speed, own, ramps), NAMED);
    count(&TOLD);
    if let Some(flight) = told::flight_of(ship) {
        let parent = leave::key_by_all(flight.parent).unwrap_or(0);
        let mut words = place_words(&flight.pose, &flight.speed, parent);
        if let Some((pilot, _)) = Pilot::any(ship) {
            words[PLACES..].copy_from_slice(&Flown::of(pilot.agent).words());
        }
        asks::of_words(PLACE, key, steps as u32, short_of(&words), words, NAMED);
    }
    undock_way::tell(key, steps, ship);
    undock_times::tell(key, ship, engines);
    if let Some(pilot) = Pilot::of(ship) {
        let mut parts = [[0; steered::SHIPS]; 2];
        let all = short(steered::numbers(&pilot, &mut parts));
        let [due, left] = thrust::of_ship(ship);
        let sums = [all, due & 0xffff_ffff | left << 32];
        for ((letter, sum), part) in STEERS.into_iter().zip(sums).zip(&parts) {
            asks::of_words(letter, key, steps as u32, sum, steered::bytes(part), NAMED);
        }
    }
}

/// The words of a line `X` that say where the ship is.
const PLACES: usize = 5;

/// How far a ship's autopilot has come: see the head.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Flown {
    /// The seconds its solver has flown it, and has left over; 0 without a solver.
    pub(super) time: f64,
    pub(super) over: f32,
    /// It waits for another space; its place is to be looked for anew.
    pub(super) waits: [bool; 2],
    /// Its updates since it waits, and those in which it found no way.
    pub(super) counts: [u32; 2],
    /// The class of its flight model, as in X4's file of 9.00; 0: none.
    pub(super) model: u32,
}

impl Flown {
    /// Of the live `agent`.
    fn of(agent: Address) -> Self {
        let is_set = |at: usize| agent.offset(at).load_plain::<u8>() != 0;
        let count = |at: usize| agent.offset(at).load_plain::<u32>();
        let [solver, model] = [agent::proposed::SOLVER, navigation_agent::FLIGHT_MODEL]
            .map(|at| agent.offset(at).load_plain::<Address>());
        let [over, time] =
            if solver.is_null() { [0.0; 2] } else { SOLVER.map(|at| solver.offset(at).load_plain::<f64>()) };
        Self {
            time,
            over: over as f32,
            waits: [is_set(AGENT_FLAG_F7A), is_set(way_out::TO_ANEW)],
            counts: [agent::proposed::TRANSITION_UPDATES, agent::proposed::ROUTE_WORD].map(count),
            model: if model.is_null() { 0 } else { image::rva900_of(model.load_plain::<Address>()) as u32 },
        }
    }

    /// Its three words.
    pub(super) fn words(self) -> [u64; NAMED - PLACES] {
        let [waits, anew] = self.waits.map(u64::from);
        let [updates, astray] = self.counts.map(|own| u64::from(own.min(0xffff)));
        [
            self.time.to_bits(),
            waits | anew << 1 | updates << 16 | astray << 32,
            u64::from(self.model) | u64::from(self.over.to_bits()) << 32,
        ]
    }
}

/// The numbers of a line `X`, two in one but for the last, the first is the low half: x and y of the place in `pose`; z, and 32
/// bits of a number of all else in it; x and y of `speed`; z, and 32 bits of a number of all else in that; and `parent`. As X4 has
/// them, to the last bit.
pub(super) fn place_words(pose: &[f32; 16], speed: &[f32; 8], parent: u64) -> [u64; NAMED] {
    let two = |low: u32, high: u32| u64::from(low) | u64::from(high) << 32;
    let rest = |all: &[f32]| short_of_threes(&all[4..]);
    let bits = |own: f32| own.to_bits();
    let mut words = [0; NAMED];
    words[..PLACES].copy_from_slice(&[
        two(bits(pose[0]), bits(pose[1])),
        two(bits(pose[2]), rest(pose)),
        two(bits(speed[0]), bits(speed[1])),
        two(bits(speed[2]), rest(speed)),
        parent,
    ]);
    words
}

/// One number of `all`, in their order, but for each fourth, which X4 leaves as it was; a zero has no sign.
pub(super) fn short_of_threes(all: &[f32]) -> u32 {
    let threes = all.chunks(4).flat_map(|own| own.iter().take(3));
    threes.fold(0, |sum, own| lockstep::mix(sum ^ u64::from((own + 0.0).to_bits()))) as u32
}

/// One number of `all`, in their order.
pub(super) fn short_of(all: &[u64]) -> u64 {
    all.iter().fold(0, |sum, own| lockstep::mix(sum ^ own))
}

/// 16 bits of each of `numbers`, the first is the lowest.
pub(super) fn short(numbers: [u64; 4]) -> u64 {
    numbers.into_iter().rev().fold(0, |all, own| all << 16 | own & 0xffff)
}

/// The highest of each of the four numbers of `all`. None is below 0, so their bits are in the same order.
pub(super) fn highest(all: impl Iterator<Item = [u64; 4]>) -> [u64; 4] {
    all.fold([0; 4], |most, own| core::array::from_fn(|at| most[at].max(own[at])))
}

/// The eight numbers of a line: see the head. `ramps`: how far boost and travel have come, and the times these are of.
pub(super) fn words(
    Stands(stands): Stands,
    place: [u32; 3],
    speed: [u32; 3],
    own: [u32; 3],
    [boost, travel, boost_time, travel_time]: [u64; 4],
) -> [u64; NAMED] {
    let two = |low: u32, high: u32| u64::from(low) | u64::from(high) << 32;
    [
        two(stands, boost as u32),
        two(place[0], place[1]),
        two(place[2], travel as u32),
        two(speed[0], speed[1]),
        two(speed[2], own[2]),
        two(own[0], own[1]),
        boost_time,
        travel_time,
    ]
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_ul_told", TOLD.load(Relaxed)).u64("sown_ul_left", LEFT.load(Relaxed));
    row.u64("sown_ul_full", FULL.load(Relaxed));
}
