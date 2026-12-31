//! THE FLOOR OF A SHIP IS THE SAME ON EVERY PC BEFORE ITS CREW IS EVERYBODY'S AGAIN. X4 makes the plan people walk by in an interior
//! from what stands there in that step, its sliding doors too, and makes it anew when such a door has moved. While somebody aboard
//! goes on by one PC's word (`underway`) who stands at a door is each PC's own, and so is the door, and so is the plan. A ship that
//! came out of a sector with an owner has a plan of each PC's own for as long as it flies in everybody's (`plans_apart`), and
//! nobody had it made once more when the last of the crew was let go: from then on each PC had them walk by its own.
//! MEASURED (rooms63-cross, kit 0563, both logs): player 1's battleship jumped to player 2 in 8,778. The plan of its dock was read
//! in 8,780 on PC 1 and in 8,783 on PC 2, and was another one there (NAV_MESH_ROW, snap=), all other plans of that ship were alike.
//! The crew was let go in 8,895. One of them, who stood in a bay of that dock, was sent off in 9,080 on both PCs, took the first
//! step in 9,087 on PC 2 and in 9,088 on PC 1, X4's script saw it a step later there, and the worlds parted. INFERENCE: that this
//! is by the plan; nothing else of that person was unlike in the 180 steps before.
//!
//! So when all of the crew who go on so stand on every PC, they are laid where they were told, on all of them in that step, and
//! the doors of the ship come to rest (`poses::begins`, `doorways`). When they have, each PC asks X4 for all plans of that ship
//! anew, with X4's own request. Each PC says once more that these people stand, and says it when it has made them. The last word
//! lets them go, as before, and the ship is posed once more. Whoever is sent off meanwhile goes on by the same PC's word, as
//! anybody does in a ship with somebody under way. Then nobody aboard is let go before they stand too, and it begins anew: whoever
//! was let go sooner would walk as everybody's beside a door that is each PC's own. For the same reason all of them are let go in
//! one step, when the last word about the last of them is there: a PC tells of so many people a step and no more.
//! What it costs: the crew is everybody's some 40 to 60 steps later (FORECAST), and with many aboard who walk by turns much later
//! still (`_held`); X4's own thread makes a few plans once more.
//!
//! The same on every PC: `sown_gf_begun`, how often a ship's doors were brought to rest for this, `_ends`, how often a crew was
//! let go behind it: above 0 says that this stands, and `_sum`, a number of which and when; `_shared`, a number of
//! the plans asked for in ships whose plans are everybody's, 0: there was none; `_held`, the most steps from the first one held
//! aboard a ship to the last one's let-go: above 3,000 one is to look at why. Each PC's own: `_asked`, plans asked
//! for; `_longest`, the most steps they took here. Goal 0: `_late`, a PC said it without having them, after `PATIENCE` steps;
//! `_full`, more ships than there is room for: their crew is let go as before; or more interiors in one ship: those are not
//! asked for. `_most`, the most ships at one time.
//! EACH OF THESE PEOPLE MAY BE IN A SHIP OF THEIR OWN, so there is room for as many ships as people (row 420). MEASURED (shots-0583,
//! 5,930): a sector opened with 76 ships near a player that had a pilot each; 32 found room, and the pilots of the other 44 were
//! let go as before this file. It did not part that game. So many can not be asked for each ship anew where each of them is: that
//! is asked once a step (`ABOARD`), and what is so with a ship's crew is found in one pass over all of them (`Crew`).
//! In the log the plans that were read behind it have the same snap= in the last NAV_MESH_ROW of each interior of that ship.
//! Not covered: a station; a crew that is let go because somebody joins or a save is made; and a door that moves later: X4 makes the
//! pieces of the floor at it anew by itself, and in a ship that came out of a sector with an owner each PC has them in a step of its
//! own, some steps apart.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::attention::{NEARBY, here, runtime_of, whole_of};
use super::events::count;
use super::underway::Held;
use super::{
    Decides, agents, decides, leave, local, persons, pilot, plans, plans_apart, poses, props, travel,
    underway,
};

/// Ships at one time, at most: each of these people may be in one of their own.
pub(super) const SHIPS: usize = underway::PEOPLE;
/// All of them can wait to be posed at one time, each one twice.
const _: () = assert!(poses::ROOM >= 2 * SHIPS);
/// Steps a PC waits for its plans, at most. MEASURED (`plans`): one takes 0.1 to 0.5 seconds, the longest took 3.1.
const PATIENCE: u64 = 200;
/// Interiors of one ship, at most.
const FLOORS: usize = 128;

/// How far it is with a ship. The same on every PC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Stage {
    /// Somebody aboard goes on by one PC's word, and its floor is each PC's own.
    Walked,
    /// All of these stand, and its doors come to rest.
    Rests,
    /// Its plans were asked for in that step.
    Asked(u64),
}

/// What is to be done with it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Does {
    /// Nothing in this step.
    Waits,
    /// Its doors come to rest from now on,
    Begins,
    /// and its plans are asked for.
    Asks,
}

/// A ship with such a crew.
#[derive(Clone, Copy)]
struct Ship {
    /// Its runtime ID,
    runtime: u64,
    /// the step in which the first of its crew was held,
    since: u64,
    /// how far it is with it,
    stage: Stage,
    /// all of its crew stand on every PC for the second time, and are let go in this step,
    goes: bool,
    /// and whether this PC has made the plans: its own.
    is_made: bool,
}

impl Ship {
    /// The ship `runtime`, as it is when the first one is held, in the step `since`.
    const fn of(runtime: u64, since: u64) -> Self {
        Self { runtime, since, stage: Stage::Walked, goes: false, is_made: false }
    }
}

/// What is so with all of a ship's crew who go on by one PC's word. The same on every PC.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Crew {
    /// Each of them stands on every PC, or did when they were asked once more,
    pub(super) all_stand: bool,
    /// one of them has not been asked to say so once more,
    pub(super) some_new: bool,
    /// and all of them are let go in this step: each was asked once more, and stands on every PC since.
    pub(super) all_go: bool,
}

impl Crew {
    /// Of a ship with nobody.
    pub(super) const NOBODY: Self = Self { all_stand: true, some_new: false, all_go: true };

    /// With one more, who was asked `again` or not, and `stands` on every PC or not.
    pub(super) const fn with(self, again: bool, stands: bool) -> Self {
        Self {
            all_stand: self.all_stand && (again || stands),
            some_new: self.some_new || !again,
            all_go: self.all_go && again && stands,
        }
    }
}

/// Each of these people and the ship they are in, their runtime IDs, as it is from `go` on in this step,
static ABOARD: [Cell<[u64; 2]>; underway::PEOPLE] = [const { Cell::new([0; 2]) }; underway::PEOPLE];
/// and how many.
static MANY: AtomicUsize = AtomicUsize::new(0);
/// The ships, without a gap,
static THERE: [Cell<Ship>; SHIPS] = [const { Cell::new(Ship::of(0, 0)) }; SHIPS];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);
/// See the head for all of these.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// See `BEGUN`.
static ENDS: AtomicU64 = AtomicU64::new(0);
/// See `BEGUN`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `BEGUN`.
static SHARED: AtomicU64 = AtomicU64::new(0);
/// See `BEGUN`.
static HELD: AtomicU64 = AtomicU64::new(0);
/// See `BEGUN`.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// See `BEGUN`.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// See `BEGUN`.
static LATE: AtomicU64 = AtomicU64::new(0);
/// See `BEGUN`.
static FULL: AtomicU64 = AtomicU64::new(0);
/// See `BEGUN`.
static MOST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&USED, &MANY].into_iter().for_each(|own| own.store(0, Relaxed));
    let counters = [&BEGUN, &ENDS, &SUM, &SHARED, &HELD, &ASKED, &LONGEST, &LATE, &FULL, &MOST];
    counters.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What is to be done with a ship at `stage`. Of those of its crew who go on by one PC's word: `all_stand` on every PC, and
/// `some_new`, one of them has not been asked to say so once more. `is_moving`: its doors have not come to rest yet.
pub(super) const fn next(stage: Stage, all_stand: bool, some_new: bool, is_moving: bool) -> Does {
    match stage {
        _ if all_stand && some_new => Does::Begins,
        // The last one was let go otherwise, as a script put them somewhere: its floor is each PC's own all the same.
        Stage::Walked if all_stand => Does::Begins,
        Stage::Rests if !is_moving => Does::Asks,
        _ => Does::Waits,
    }
}

/// The ship `own` was told to be in; None: they are in no ship. The same on every PC.
fn ship_of(own: &Held) -> Option<u64> {
    let whole = underway::place_of(own).and_then(whole_of)?;
    pilot::is_ship(whole).then(|| runtime_of(whole))
}

/// All ships there are now.
fn all() -> &'static [Cell<Ship>] {
    &THERE[..USED.load(Relaxed).min(SHIPS)]
}

/// The one `own` is in, if it is one of them.
fn found(own: &Held) -> Option<Ship> {
    let ship = ship_of(own)?;
    all().iter().map(Cell::get).find(|at| at.runtime == ship)
}

/// The ship the person `runtime` is in, as `go` found it in this step.
fn aboard(runtime: u64) -> Option<u64> {
    let all = &ABOARD[..MANY.load(Relaxed).min(underway::PEOPLE)];
    all.iter().map(Cell::get).find(|own| own[0] == runtime).map(|own| own[1])
}

/// Where that ship is among them.
fn place_among(runtime: u64) -> Option<usize> {
    let ship = aboard(runtime)?;
    all().iter().position(|own| own.get().runtime == ship)
}

/// Somebody in the ship `runtime` goes on by one PC's word.
fn note(runtime: u64) {
    if all().iter().any(|own| own.get().runtime == runtime) {
        return;
    }
    match THERE.get(USED.load(Relaxed)) {
        Some(place) => {
            place.set(Ship::of(runtime, gate::tick()));
            USED.fetch_add(1, Relaxed);
        }
        None => count(&FULL),
    }
}

/// The ship at `at` is none of them any longer.
fn leaves(at: usize) {
    let last = USED.load(Relaxed) - 1;
    THERE[at].set(THERE[last].get());
    USED.store(last, Relaxed);
}

/// Every PC after a step, before those who stand are let go.
pub(super) fn go() {
    MANY.store(0, Relaxed);
    if travel::is_closed() {
        return USED.store(0, Relaxed);
    }
    let those = underway::all().filter_map(|own| Some([own.runtime, ship_of(&own)?]));
    for (place, own) in ABOARD.iter().zip(those) {
        place.set(own);
        MANY.fetch_add(1, Relaxed);
        note(own[1]);
    }
    let mut at = 0;
    while let Some(own) = all().get(at).map(Cell::get) {
        let ship = registry::find(own.runtime).map(Address::of);
        let is_everybodys = |ship: &Address| decides(local::sector_key(ship.value())) == Decides::Everyone;
        if ship.filter(is_everybodys).is_none() {
            leaves(at); // it is gone, or its owner tells of the people aboard
        } else {
            at += 1;
        }
    }
    MOST.fetch_max(at as u64, Relaxed);
    let mut crews = [Crew::NOBODY; SHIPS];
    for own in underway::all() {
        if let Some(crew) = place_among(own.runtime).and_then(|at| crews.get_mut(at)) {
            *crew = crew.with(own.again, underway::stands_everywhere(&own, travel::is_there));
        }
    }
    for (place, crew) in all().iter().zip(crews) {
        place.set(step(place.get(), crew));
    }
}

/// See `go`: the live ship `own`, what is so with its `crew`, and how far it is with it now.
fn step(own: Ship, crew: Crew) -> Ship {
    let tick = gate::tick();
    let own = Ship { goes: crew.all_go, ..own };
    HELD.fetch_max(tick - own.since, Relaxed);
    match next(own.stage, crew.all_stand, crew.some_new, poses::waits(own.runtime)) {
        Does::Begins => {
            let those = underway::all().filter(|at| aboard(at.runtime) == Some(own.runtime));
            those.for_each(|at| persons::says_it_again(&at));
            poses::begins(own.runtime);
            count(&BEGUN);
            Ship { stage: Stage::Rests, is_made: false, ..own }
        }
        Does::Asks => {
            asks(own.runtime);
            Ship { stage: Stage::Asked(tick), is_made: false, ..own }
        }
        Does::Waits => match own.stage {
            Stage::Asked(since) if !own.is_made => {
                let is_late = tick > since + PATIENCE;
                let is_made = is_late || !plans::is_any_left(|at| is_in(at, own.runtime));
                LATE.fetch_add(is_late.into(), Relaxed);
                LONGEST.fetch_max(tick - since, Relaxed);
                Ship { is_made, ..own }
            }
            _ => own,
        },
    }
}

/// The thing with the runtime ID `own` is in the ship `ship`, or is it.
fn is_in(own: u64, ship: u64) -> bool {
    registry::find(own).map(Address::of).and_then(whole_of).map(runtime_of) == Some(ship)
}

/// This PC asks X4 for every plan of the ship `ship` anew where somebody is near: X4 reads the ship for it between two of the next
/// steps. In the order of the names all have for them, as X4 makes one behind the other.
fn asks(ship: u64) {
    let mut all = [(0, 0); FLOORS];
    let mut many = 0;
    for own in agents::floors().filter(|&own| is_in(own, ship)) {
        let key = leave::key_by_all(own).unwrap_or(0);
        match all.get_mut(many) {
            Some(place) => (*place, many) = ((key, own), many + 1),
            None => count(&FULL),
        }
    }
    let all = &mut all[..many];
    all.sort_unstable();
    let is_shared = !plans_apart::is_noted(ship);
    for &(key, own) in all.iter() {
        let floor = registry::find(own).map(Address::of).filter(|&own| here(own) >= NEARBY);
        if !floor.is_some_and(props::lays_anew) {
            continue;
        }
        count(&ASKED);
        if is_shared {
            let before = SHARED.load(Relaxed);
            SHARED.store(lockstep::mix(before ^ lockstep::mix(key) ^ gate::tick()), Relaxed);
        }
    }
}

/// `own`, who stands on every PC, is not let go yet: the floor they stand on is still each PC's own, or somebody else aboard still
/// goes on by one PC's word. The same on every PC. Behind `go`, in the same step.
pub(super) fn is_due(own: &Held) -> bool {
    place_among(own.runtime).is_some_and(|at| !THERE[at].get().goes)
}

/// This PC may say of `own` that they stand: the first time whenever they do, and once more when it has the floor.
pub(super) fn is_ready(own: &Held) -> bool {
    !own.again || found(own).is_none_or(|ship| ship.is_made)
}

/// Every PC in the same step, when all who stand were let go: a ship whose crew is everybody's now is posed once more.
pub(super) fn ends() {
    let mut has_crew = [false; SHIPS];
    for at in underway::all().filter_map(|own| place_among(own.runtime)) {
        has_crew[at] = true;
    }
    // From the last one on: the one that takes the place of one that leaves was looked at before.
    for at in (0..all().len()).rev() {
        let own = THERE[at].get();
        if has_crew[at] || !matches!(own.stage, Stage::Asked(_)) {
            continue;
        }
        poses::begins(own.runtime);
        count(&ENDS);
        let key = leave::key_by_all(own.runtime).unwrap_or(0);
        SUM.fetch_add(lockstep::mix(lockstep::mix(key) ^ gate::tick()), Relaxed);
        leaves(at);
    }
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_gf_begun", BEGUN.load(Relaxed)).u64("sown_gf_ends", ENDS.load(Relaxed));
    row.hex_u64("sown_gf_sum", SUM.load(Relaxed)).hex_u64("sown_gf_shared", SHARED.load(Relaxed));
    row.u64("sown_gf_held", HELD.load(Relaxed)).u64("sown_gf_asked", ASKED.load(Relaxed));
    row.u64("sown_gf_longest", LONGEST.load(Relaxed)).u64("sown_gf_late", LATE.load(Relaxed));
    row.u64("sown_gf_full", FULL.load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_gf_most", MOST.load(Relaxed));
}
