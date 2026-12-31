//! WHAT A STATION HAS GRANTED A PLAYER STAYS THEIRS WHEN THEIR SECTOR BECOMES EVERYBODY'S. A sector that opens has the books
//! of its docks closed three times on its way (`books`): with its last people, when it is handed over and when it opens.
//! Whoever was promised a dock begins anew behind it and asks again. A player does not: they are on their way to the dock they
//! were given, and X4 says nothing when it is gone. A landing in its last seconds was ended, too, and with it the word that
//! the ship has docked, for which X4's own menu waits. READING, no game has shown it: a player who lands while a friend comes
//! loses the permission, or sits in the dock without the menu.
//! THE DOCK. The owner tells the dock of a player's ship in the step it is promised (`promised`), so every PC knows it. At
//! each of the three closings every PC gives the ship that dock anew, with X4's own call and behind X4's own taking back, so
//! the dock is in one state everywhere (`give`). Nobody hears either: for that player nothing has happened, and X4 says both
//! at once, in the call (`unheard`). From the first of them on the ship can land there on every PC, so what it does while the
//! sector flies (`flies`) comes to all in the same step. At the first the owner goes by its own world, for the word of a dock
//! asked for just now may be on its way; behind it all go by what was told.
//! WHAT IS UNDER WAY at a dock, a landing or a start, goes on (`goes_on`). At the first two closings only the PC that works
//! the sector out has one, and it goes on there alone. At the opening it is over by then or was begun by all, if the sector
//! has flown: one that only the owner has the opening waits for (`holds`), until it is over. One that is handed over and opens
//! in the same step has not flown: there a landing ends as before. X4's longest takes 19 seconds of the game, and most of them
//! are over by then. Nobody waits with it: whoever came is in the sector since it was handed over, and flies in it, but the
//! people there do nothing yet. The owner's patience (`equal`) begins anew meanwhile, or it opened without its proof.
//! WHOSE: a ship a player sits at the controls of, by the rule `near` (`borders::is_flown`). One its crew flies has a script,
//! which asks again.
//! `sown_gd_given`: docks given at an opening, `_busy`: landings and starts that went on over one, `_sum`: one number of both.
//! They are the same on every PC. `sown_gd_nowhere`, `_full` (at an opening the dock is not here, or somebody lies in it),
//! `_cut` (one ended all the same), `_gave_up` and `_newer` (another dock was promised or given back so late that no PC but
//! those that saw it knew): the goal is 0. Each PC's own: `_before`, docks given at the first two; `_kept`, what went on there;
//! `_held`, steps an opening waited, and `_held_max`, the most for one.
//! Not covered: a ship that waits in a station's list for its turn: that player asks again (`sown_gd_queued`, the owner's own
//! number). At an opening a station and a zone do not hear of a landing that is under way, as before: a mission that waits for
//! the player at that station looks at where the ship is in its next check, or hears of the next landing.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{component, thread_state};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, mem, registry, tls};

use super::berths::{self, function};
use super::events::count;
use super::plan::NAMED_MAX;
use super::{PLAN, books, borders, built, hangs, leave, local, pilot, promised, told};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// A dock is given to a ship: the dock, the ship. Not 0: it is.
type GiveFn = extern "C" fn(Address, Address) -> u64;

/// See `GiveFn`: what X4 does when a station lets a ship in (0x7d03e0). It takes the dock back from whoever had it first, and
/// from the ship the dock it had.
const GIVE: u32 = 0x53_d530;
/// It with the SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 1] =
    [(GIVE, c"df215d9ac1ac169c81c801a38fcc707a57116f008fc1edb3775f7023fdda0000")];

/// What the random word of a dock that is given anew is made of (`built::with_word`).
const WORD: u64 = built::BOOKS + 3;
/// The random word's domain of `SUM`, "X4LGRANT".
const DOMAIN: u64 = 0x5834_4c47_5241_4e54;
/// Seconds of the game an opening waits for a landing, at most: X4's longest takes 19. In steps that is 400 to 1,200, by how
/// many the session makes in a second.
const MOST: f64 = 20.0;
/// Objects one above the other, from a dock up to its sector, at most.
const LEVELS: usize = 12;

/// What becomes of a sector in a step in which the books of its docks are closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Its last people are told. It has its owner still: this PC (true), or another one.
    People(bool),
    /// It is handed over, and has that owner until it is found the same everywhere.
    HandedOver(bool),
    /// It is everybody's from now on.
    Opens,
}

/// What a landing or a start means in a step like that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Business {
    /// It goes on, on this PC alone.
    Own,
    /// It goes on, on every PC.
    Everybodys,
    /// It ends as everybody else's.
    Ends,
}

/// See `Business`. `was_own`: at the closing before only this PC had it. `has_flown`: the sector was handed over before this
/// step and has flown since, so what began in it began on every PC.
pub(super) const fn business(step: Step, was_own: bool, has_flown: bool) -> Business {
    match step {
        Step::People(true) | Step::HandedOver(true) => Business::Own,
        Step::Opens if has_flown && !was_own => Business::Everybodys,
        Step::People(false) | Step::HandedOver(false) | Step::Opens => Business::Ends,
    }
}

/// Things that go on in such a step, by their runtime IDs.
pub(super) struct GoesOn {
    /// They,
    all: [u64; PLAYERS_MAX * (LEVELS + 1)],
    /// and how many.
    used: usize,
    /// The ships players fly there, each with the dock it was promised on this PC before the step, 0: none;
    docks: [[u64; 2]; PLAYERS_MAX],
    /// and how many.
    ships: usize,
}

impl GoesOn {
    /// Nothing does.
    pub(super) const NOTHING: Self =
        Self { all: [0; PLAYERS_MAX * (LEVELS + 1)], used: 0, docks: [[0; 2]; PLAYERS_MAX], ships: 0 };

    /// The ship `ship` was promised `dock`.
    pub(super) fn had(&mut self, ship: u64, dock: u64) {
        if let Some(to) = self.docks.get_mut(self.ships) {
            *to = [ship, dock];
            self.ships += 1;
        }
    }

    /// See `had`. 0: none.
    pub(super) fn dock_of(&self, ship: u64) -> u64 {
        self.docks[..self.ships].iter().find(|own| own[0] == ship).map_or(0, |own| own[1])
    }

    /// `dock` was promised to one of these ships.
    pub(super) fn is_theirs(&self, dock: u64) -> bool {
        dock != 0 && self.docks[..self.ships].iter().any(|own| own[1] == dock)
    }

    /// `runtime` goes on, too.
    pub(super) fn add(&mut self, runtime: u64) {
        if let Some(to) = self.all.get_mut(self.used) {
            *to = runtime;
            self.used += 1;
        }
    }

    /// `runtime` is among them.
    pub(super) fn has(&self, runtime: u64) -> bool {
        self.all[..self.used].contains(&runtime)
    }
}

/// How long an opening waits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hold {
    /// The first step in which it did, 0: it does not,
    pub(super) from: u64,
    /// and the last one it was asked in.
    pub(super) last: u64,
    /// The time of the game in both.
    pub(super) times: [f64; 2],
}

impl Hold {
    /// It does not wait.
    pub(super) const NONE: Self = Self { from: 0, last: 0, times: [0.0; 2] };

    /// It is asked in step `tick`, at the time `now` of the game, and something `is_there` to wait for.
    pub(super) fn asked(self, tick: u64, now: f64, is_there: bool) -> Self {
        let (from, since) = if self.from == 0 { (tick, now) } else { (self.from, self.times[0]) };
        if is_there { Self { from, last: tick, times: [since, now] } } else { Self::NONE }
    }

    /// It waits, and not for too long.
    pub(super) fn waits(self) -> bool {
        self.from != 0 && self.times[1] < self.times[0] + MOST
    }

    /// It waited in the step before `tick`, or does in this one.
    pub(super) fn is_now(self, tick: u64) -> bool {
        self.waits() && self.last + 1 >= tick
    }
}

/// The players' ships whose landing or start only this PC has: their runtime IDs, 0: a free place.
static OWN: [Cell<u64>; PLAYERS_MAX] = [const { Cell::new(0) }; PLAYERS_MAX];
/// The openings that wait, by the sectors' places in the plan. The owner's.
static HOLDS: [Cell<Hold>; NAMED_MAX] = [const { Cell::new(Hold::NONE) }; NAMED_MAX];

/// Docks given at an opening,
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// landings and starts that went on over one,
static BUSY: AtomicU64 = AtomicU64::new(0);
/// and one number of both. The same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// At an opening: the promised dock is not here,
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// or can take nobody.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Landings and starts that ended with an opening all the same,
static CUT: AtomicU64 = AtomicU64::new(0);
/// openings that waited for too long,
static GAVE_UP: AtomicU64 = AtomicU64::new(0);
/// and docks promised or given back so late that not everybody knew.
static NEWER: AtomicU64 = AtomicU64::new(0);
/// Each PC's own: docks given while the sector had its owner still,
static BEFORE: AtomicU64 = AtomicU64::new(0);
/// what went on then,
static KEPT: AtomicU64 = AtomicU64::new(0);
/// steps openings waited,
static HELD: AtomicU64 = AtomicU64::new(0);
/// the most for one,
static HELD_MAX: AtomicU64 = AtomicU64::new(0);
/// and ships of players that waited for their turn at a station, which has forgotten them.
static QUEUED: AtomicU64 = AtomicU64::new(0);

/// X4's function is the known one. Nothing is written into X4.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// Another session begins.
pub(super) fn forget() {
    OWN.iter().for_each(|own| own.set(0));
    HOLDS.iter().for_each(|own| own.set(Hold::NONE));
    let counters = [&GIVEN, &BUSY, &SUM, &NOWHERE, &FULL, &CUT, &GAVE_UP, &BEFORE, &KEPT, &HELD, &HELD_MAX];
    counters.into_iter().chain([&NEWER, &QUEUED]).for_each(|own| own.store(0, Relaxed));
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The ship the player in `slot` is in.
fn ship_of(slot: u32) -> Option<Address> {
    view_points::player_ship(slot).map(Address::of).filter(|&own| pilot::is_ship(own))
}

/// The ships in the sector `key` with a player at the controls, each once, and the first slot aboard. The same on every PC.
fn flown_in(key: u64) -> impl Iterator<Item = (u32, Address)> {
    let ships = (1..=PLAYERS_MAX as u32).filter_map(|slot| Some((slot, ship_of(slot)?)));
    let ships = ships.filter(|&(slot, ship)| (1..slot).all(|other| ship_of(other) != Some(ship)));
    ships.filter(move |&(_, ship)| local::sector_key(ship.value()) == key && borders::is_flown(ship))
}

/// Only this PC has the landing or the start of the ship `runtime` that is under way (`is_own`), or not.
fn set_own(runtime: u64, is_own: bool) {
    let (from, to) = if is_own { (0, runtime) } else { (runtime, 0) };
    if is_own != has_own(runtime)
        && let Some(place) = OWN.iter().find(|own| own.get() == from)
    {
        place.set(to);
    }
}

/// See `set_own`.
fn has_own(runtime: u64) -> bool {
    OWN.iter().any(|own| own.get() == runtime)
}

/// The live `dock` and all it is part of, up to the sector `key`.
fn up_from(dock: Address, key: u64) -> impl Iterator<Item = Address> {
    let sector = leave::here(key).unwrap_or(Address::NULL);
    let next = |own: &Address| Some(hangs::parent_of(*own)).filter(|own| !own.is_null());
    core::iter::successors(Some(dock), next).take_while(move |&own| own != sector).take(LEVELS)
}

/// The dock at which a landing or a start of the live `ship` is under way here; None: neither is.
fn under_way(ship: Address) -> Option<Address> {
    let dock = hangs::parent_of(ship);
    (!dock.is_null() && berths::is_dock(dock) && books::is_under_way(dock, ship)).then_some(dock)
}

/// One more of `what` about the ship with the key `ship` goes into `SUM`.
fn note(what: &AtomicU64, ship: Address, dock: Address) {
    count(what);
    let key = |own: Address| leave::key_by_all(runtime_of(own)).unwrap_or(0);
    let sum = SUM.load(Relaxed) ^ DOMAIN;
    SUM.store(lockstep::seed(sum, gate::tick(), key(ship), key(dock), what.load(Relaxed), 0), Relaxed);
}

/// Every PC does `run` for itself: no script hears what X4 says in it, the owner of the sector does not tell it, and what X4
/// makes has numbers of this PC's own. X4 says at once that a dock was given or taken back, so nothing is left to be taken
/// away behind the call; and the player's bridge would say 'docking granted' once more (md/notifications.xml). One word still
/// goes to the missions' scripts, on every PC in one step: the owner tells that a dock was taken back (`events::nearness`).
pub(super) fn unheard(run: impl FnOnce()) {
    let (is_written, is_carried, is_as_is) = (local::is_written(), local::in_sector(), leave::is_as_is());
    local::written(true);
    leave::as_is(true);
    guard::finally(run, || {
        leave::as_is(is_as_is);
        local::written(is_written);
        local::carry(is_carried);
    });
}

/// Every PC, before the books of the docks in the sector `key` are closed: what goes on there all the same, and which docks its
/// players' ships had. `has_flown`: see `business`.
pub(super) fn goes_on(key: u64, step: Step, has_flown: bool) -> GoesOn {
    let mut all = GoesOn::NOTHING;
    let goes_by_told = step == Step::HandedOver(true) || step == Step::Opens && has_flown;
    for (_, ship) in flown_in(key) {
        let runtime = runtime_of(ship);
        let was_own = has_own(runtime);
        set_own(runtime, false);
        if step == Step::People(true) && books::waits(ship) {
            count(&QUEUED);
        }
        let here = promised::here(ship);
        all.had(runtime, here);
        if goes_by_told && told::dock(ship, key).is_some_and(|told| told != here) {
            count(&NEWER);
        }
        let Some(dock) = under_way(ship) else { continue };
        match business(step, was_own, has_flown) {
            Business::Own => {
                set_own(runtime, true);
                count(&KEPT);
                all.add(runtime);
                up_from(dock, key).for_each(|own| all.add(runtime_of(own)));
            }
            Business::Everybodys => {
                note(&BUSY, ship, dock);
                all.add(runtime);
                all.add(runtime_of(dock));
            }
            Business::Ends => {
                CUT.fetch_add((was_own || step == Step::Opens).into(), Relaxed);
            }
        }
    }
    all
}

/// The live `dock` can be given to a ship in the sector `key`: nobody lies in it.
fn takes(dock: Address, key: u64) -> bool {
    let is_there = berths::is_dock(dock) && local::sector_key(dock.value()) == key;
    is_there && berths::of(berths::LIES, dock).is_null()
}

/// Every PC, when the books of the docks in the sector `key` were closed: each ship a player flies has the dock again that was
/// told of it, or at the first closing its owner's PC the one it `had` there.
pub(super) fn give(key: u64, step: Step, had: &GoesOn) {
    let opens = step == Step::Opens;
    for (slot, ship) in flown_in(key) {
        let dock = match step {
            Step::People(true) => had.dock_of(runtime_of(ship)),
            _ => told::dock(ship, key).unwrap_or(0),
        };
        if dock == 0 {
            continue;
        }
        let dock = registry::find(dock).map(Address::of);
        let Some(dock) = dock.filter(|&dock| takes(dock, key)) else {
            // It lies in it, or nobody can now.
            let is_in = dock == Some(hangs::parent_of(ship));
            if opens && !is_in {
                count(if dock.is_none() { &NOWHERE } else { &FULL });
            }
            continue;
        };
        // It was theirs before, and is theirs now.
        unheard(|| {
            built::with_word(key ^ u64::from(slot), WORD, || function::<GiveFn>(GIVE)(dock, ship));
        });
        if opens { note(&GIVEN, ship, dock) } else { count(&BEFORE) }
    }
}

/// Only this PC has a landing or a start of the live `ship`, and it is not over.
fn is_own(ship: Address) -> bool {
    let runtime = runtime_of(ship);
    let is_one = has_own(runtime) && under_way(ship).is_some();
    set_own(runtime, is_one);
    is_one
}

/// Not everybody knows yet which dock the live `ship` in the sector `key` was promised: the word is on its way.
fn is_untold(ship: Address, key: u64) -> bool {
    told::dock(ship, key).is_some_and(|told| told != promised::here(ship))
}

/// The owner, before the sector at `place` opens: it waits for a landing or a start that this PC alone has, or for the word
/// which dock a player was promised.
pub(super) fn holds(place: usize) -> bool {
    let Some((key, _)) = PLAN.named(place) else {
        return false;
    };
    let (own, tick) = (&HOLDS[place], gate::tick());
    let before = own.get();
    // `is_own` puts away what is over, so all are asked.
    let is_there = |all: bool, (_, ship)| is_own(ship) | is_untold(ship, key) | all;
    let time = tls::block_load(thread_state::GAME_TIME).unwrap_or(0.0);
    let now = before.asked(tick, time, flown_in(key).fold(false, is_there));
    own.set(now);
    if now.waits() && now.last != before.last {
        count(&HELD);
        HELD_MAX.fetch_max(tick + 1 - now.from, Relaxed);
    }
    GAVE_UP.fetch_add((before.waits() && now.from != 0 && !now.waits()).into(), Relaxed);
    now.waits()
}

/// The owner, after step `tick`: the opening of the sector at `place` waits (`holds`).
pub(super) fn is_held(place: usize, tick: u64) -> bool {
    HOLDS[place].get().is_now(tick)
}

/// Every PC, in the step the sector at `place` opens.
pub(super) fn opens(place: usize) {
    HOLDS[place].set(Hold::NONE);
}

/// The part of the `PERF_NEWER` row. The first three are the same on every PC, and the goal of the next five is 0.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_gd_given", GIVEN.load(Relaxed));
    row.u64("sown_gd_busy", BUSY.load(Relaxed));
    row.hex_u64("sown_gd_sum", SUM.load(Relaxed));
    row.u64("sown_gd_nowhere", NOWHERE.load(Relaxed));
    row.u64("sown_gd_full", FULL.load(Relaxed));
    row.u64("sown_gd_cut", CUT.load(Relaxed));
    row.u64("sown_gd_gave_up", GAVE_UP.load(Relaxed));
    row.u64("sown_gd_newer", NEWER.load(Relaxed));
    row.u64("sown_gd_before", BEFORE.load(Relaxed));
    row.u64("sown_gd_kept", KEPT.load(Relaxed));
    row.u64("sown_gd_held", HELD.load(Relaxed));
    row.u64("sown_gd_held_max", HELD_MAX.load(Relaxed));
    row.u64("sown_gd_queued", QUEUED.load(Relaxed));
}
