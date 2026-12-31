//! Which dock a ship of an owned sector was promised (`.assigneddock`). X4 keeps that as a tie of the ship to the dock, from
//! the moment a station lets it in until it has left again, and scripts take a ship that has one for one that is landing:
//! its crew stays aboard, the police leaves it alone, nobody comes to its rescue. The ship's own script asks for the dock,
//! and in an owned sector that runs on the owner's PC alone: the others' ship had none, or still the one before.
//! MEASURED: words-0506-near, 29 of 3,792 ships answered otherwise on the two PCs; test-goon-0506a, step 28,665: the story's
//! script of an attack on a player's ship found a dock on one PC and none on the other, and there alone it went on to whether
//! the crew gives the ship up (47 looks and 25). The dice said no, else the crew had left it on that PC only.
//! So the dock is told with how the ship flies (`told::Flight`): it is known when the sector gets its owner and comes with the
//! owner's records from then on. At a border a ship gives its dock back on every PC (`books::leaves`), so it has none until its
//! new owner tells one. A script from outside gets the dock that was told, on the owner's PC too, and whatever it asks of that
//! dock then X4 answers from the dock itself. A dock that is gone here is none.
//! `sown_pr_sum` is made of every answer to a script all PCs run: equal on all PCs, or this does not do what it says.
//! `sown_pr_otherwise` counts those that were not what the ship is tied to here; it need not be equal, and above 0 it says
//! that this was needed. `sown_pr_untold` counts the ships nothing was told of: they are seen as they are.
//! A SHIP A PLAYER SITS IN, OR THAT IS A PLAYER'S, is not to wait for its sector's next record, up to half a minute: after each
//! step the owner looks at these few (`look`), and a dock that is another now goes out with that step's message, in a record
//! of its own (`records::PROMISED`). It is what is, not what happened, so it stands in no line behind a piece that takes
//! seconds; only a dock made under an owner does, for the others hear of that first by what waits before it. A turn that was
//! read before such a record and is done behind it does not bring the old dock back (`told::tell`).
//! `sown_pr_at_once` counts these records, `_max` is the most steps from the promise to the step every PC does it in, `_sum` is
//! made of them: all the same on every PC. `sown_pr_nowhere`: docks this PC does not have, goal 0. `sown_pr_watched`: the
//! players' ships in this PC's sectors.
//! EVERYBODY ELSE'S SHIPS are told soon, too (`nearby`), and do not wait for the sector's record, which comes with its turn.
//! How long all but the players' take is measured while the log asks for the scripts' looks (`sampled`):
//! `sown_pr_late` ships of this PC's sectors had another dock than the others knew, for `_steps` steps in all, `_max` at most,
//! and `_by` has how many for up to 20, 40, 80 .. 1,280 steps and more, the middle one among them.
//! Not covered: a condition of a mission, which waits for the owner's word as before (`truths`); a ship that becomes a
//! player's is among these few from the next record that speaks of it.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::delays::Delays;
use super::events::count;
use super::records::{self, Numbers};
use super::sampled::Sampled;
use super::{Decides, answers, asks, decides, jumps, leave, local, nearby, pilot, takers, told};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::factions::faction_present;

/// X4's number of `.assigneddock`.
pub(super) const DOCK: u32 = 0x36;
/// The list of a ship's ties for the dock it was promised (READING: 0x7ced40).
const TIES: usize = 0xe;
/// The random word's domain of `SUM`, "X4LPROMI".
const DOMAIN: u64 = 0x5834_4c50_524f_4d49;
/// Ships of the players in this PC's sectors that are looked at after each step, at most.
const MOST: usize = 1 << 10;
/// Steps after which it is seen anew whether such a ship is still a player's.
const CHECK: u64 = 32;
/// Steps a record that was said is waited for, before it is said again.
const WAITS: u64 = 64;
/// Places for the ships a record was about last, here and in `landed`: some 45 far ones come in `FRESH` steps (`nearby`), and one
/// of them at the place of a player's ship would let an older turn put that one back for a step.
pub(super) const NEWEST_MAX: usize = 1 << 13;
/// Steps a turn does not change the dock of a ship that was told so: more than a turn takes from its reading to its end.
const FRESH: u64 = 300;

/// Answers to scripts all PCs run,
static ALL: AtomicU64 = AtomicU64::new(0);
/// those of them that named a dock,
static SOME: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those about a ship nothing was told of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Answers that were not what the ship is tied to here.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);

/// What the owner knows of one of the players' ships.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Watched {
    /// Its runtime ID.
    pub(super) runtime: u64,
    /// The step after which its dock was another than everybody's; 0: it is that one.
    pub(super) since: u64,
    /// That dock's runtime ID; 0: none.
    pub(super) dock: u64,
    /// The step whose message said so; 0: none did yet.
    pub(super) said: u64,
}

impl Watched {
    /// No ship.
    pub(super) const NONE: Self = Self { runtime: 0, since: 0, dock: 0, said: 0 };

    /// Its dock is to be told.
    pub(super) fn waits(&self) -> bool {
        self.since != 0 && self.said == 0
    }

    /// After step `tick` its dock is `here`, and `told` for everybody.
    pub(super) fn after(self, tick: u64, here: u64, told: u64) -> Self {
        let is_on_its_way = self.said != 0 && told != self.dock && tick < self.said + WAITS;
        if is_on_its_way && here == self.dock {
            return self;
        }
        if !is_on_its_way && here == told {
            return Self { runtime: self.runtime, ..Self::NONE };
        }
        let since = if self.waits() { self.since } else { tick };
        Self { since, dock: here, said: 0, ..self }
    }

    /// After step `tick`: a record that was said long ago is not lost while the line has it still (`has_it`).
    pub(super) fn renewed(self, tick: u64, has_it: impl FnOnce() -> bool) -> Self {
        let is_old = self.said != 0 && tick >= self.said + WAITS / 2;
        if is_old && has_it() { Self { said: tick, ..self } } else { self }
    }
}

/// The players' ships in this PC's sectors,
static WATCHED: [Cell<Watched>; MOST] = [const { Cell::new(Watched::NONE) }; MOST];
/// how many,
static WATCHED_COUNT: AtomicUsize = AtomicUsize::new(0);
/// those there was no room for,
static WATCHED_FULL: AtomicU64 = AtomicU64::new(0);
/// and those whose dock is to be told.
static DUE: AtomicUsize = AtomicUsize::new(0);
/// The ships a record of their own was about last, by their keys: the key, the sector, the step. The same on every PC.
static NEWEST: [Cell<[u64; 3]>; NEWEST_MAX] = [const { Cell::new([0; 3]) }; NEWEST_MAX];
/// Every PC: from the promise to the step of its record; the key of the ship that waited longest.
static AT_ONCE: Delays<u64> = Delays::new(0);
/// One number made of these records,
static AT_ONCE_SUM: AtomicU64 = AtomicU64::new(0);
/// and those that named a dock this PC does not have.
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// A test: how long the docks of everybody else's ships are not known.
static LATE: Sampled = Sampled::new();

/// `ship` is a player's, or one sits in it.
pub(super) fn is_theirs(ship: Address) -> bool {
    pilot::is_ship(ship)
        && (faction_present::is_a_players(Opaque::of_value(ship.value())) || jumps::is_their_ship(ship))
}

/// Something was told of the ship `runtime` in the sector `sector`: from now on the owner looks at its dock after each step
/// if it is a player's.
pub(super) fn watch(runtime: u64, sector: u64) {
    if decides(sector) != Decides::Here {
        return;
    }
    let many = WATCHED_COUNT.load(Relaxed);
    let is_known = || WATCHED[..many].iter().any(|own| own.get().runtime == runtime);
    if !registry::find(runtime).map(Address::of).is_some_and(is_theirs) || is_known() {
        return;
    }
    let Some(place) = WATCHED.get(many) else {
        return count(&WATCHED_FULL);
    };
    place.set(Watched { runtime, ..Watched::NONE });
    WATCHED_COUNT.store(many + 1, Relaxed);
}

/// What is known of `own` after step `tick`; None: it is no player's any longer (`is_checked`), or in none of this PC's
/// sectors.
fn looked_at(own: Watched, tick: u64, is_checked: bool) -> Option<Watched> {
    let ship = registry::find(own.runtime).map(Address::of)?;
    let (sector, told) = told::dock_of(own.runtime)?;
    let is_ours = decides(sector) == Decides::Here && (!is_checked || is_theirs(ship));
    is_ours.then(|| nearby::in_wait(own, tick, records::PROMISED).after(tick, here(ship), told))
}

/// The record about `own`; None: the others have no name for it.
pub(super) fn numbers_of(own: &Watched) -> Option<Numbers> {
    let (sector, _) = told::dock_of(own.runtime)?;
    let dock = if own.dock == 0 { 0 } else { leave::key_told(own.dock)? };
    Some([leave::key_told(own.runtime)?, sector, dock, own.since, 0, 0, 0, 0])
}

/// The others may hear of the dock of `own` only by what waits in the line: so its record goes there, too.
pub(super) fn in_line(own: Watched, tick: u64) -> Watched {
    let is_new = own.waits() && own.dock != 0 && leave::key_of(own.dock).is_none();
    let numbers = if is_new && records::free() > 0 { numbers_of(&own) } else { None };
    let is_told = numbers.is_some_and(|numbers| records::tell(records::PROMISED, &numbers));
    if is_told { Watched { said: tick, ..own } } else { own }
}

/// The owner, after step `tick` and before the message for its next input: which of the players' ships have another dock now.
pub(super) fn look(tick: u64) {
    if !super::is_shared() || !told::is_on() {
        return DUE.store(0, Relaxed);
    }
    for ship in (1..=PLAYERS_MAX as u32).filter_map(view_points::player_ship).map(Address::of) {
        watch(runtime_of(ship), local::sector_key(ship.value()));
    }
    let (mut at, mut due) = (0, 0);
    while at < WATCHED_COUNT.load(Relaxed) {
        let is_checked = (tick + at as u64).is_multiple_of(CHECK);
        if let Some(own) = looked_at(WATCHED[at].get(), tick, is_checked) {
            let own = in_line(own, tick);
            WATCHED[at].set(own);
            due += usize::from(own.waits());
            at += 1;
        } else {
            let last = WATCHED_COUNT.load(Relaxed) - 1;
            WATCHED[at].set(WATCHED[last].get());
            WATCHED_COUNT.store(last, Relaxed);
        }
    }
    DUE.store(due, Relaxed);
    if asks::wanted() {
        LATE.look(tick, differs);
    }
}

/// The runtime IDs of the players' ships in this PC's sectors.
pub(super) fn watched() -> impl Iterator<Item = u64> {
    WATCHED[..WATCHED_COUNT.load(Relaxed)].iter().map(|own| own.get().runtime)
}

/// The next record a message is to say, and its ship's place for `went`.
pub(super) fn due() -> Option<(usize, Numbers)> {
    if DUE.load(Relaxed) == 0 {
        return None;
    }
    let all = WATCHED[..WATCHED_COUNT.load(Relaxed)].iter().map(Cell::get).enumerate();
    all.filter(|(_, own)| own.waits()).find_map(|(at, own)| Some((at, numbers_of(&own)?)))
}

/// The message of step `tick` says that of the ship with the place `at`.
pub(super) fn went(at: usize, tick: u64) {
    WATCHED[at].set(Watched { said: tick, ..WATCHED[at].get() });
    DUE.fetch_sub(1, Relaxed);
}

/// The place of the ship with the key `key` in `NEWEST`.
fn newest(key: u64) -> &'static Cell<[u64; 3]> {
    &NEWEST[lockstep::mix(key) as usize % NEWEST.len()]
}

/// Every PC in the same step: the ship was promised that dock, or gave its own back.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let &[key, sector, dock, since, ..] = numbers;
    let to = leave::runtime_of(dock);
    NOWHERE.fetch_add(u64::from(dock != 0 && to == 0), Relaxed);
    let ship = leave::here(key);
    let is_told = ship.is_some_and(|ship| told::promises(ship, sector, to));
    newest(key).set([key, sector, gate::tick()]);
    let named = lockstep::mix(dock) ^ u64::from(is_told);
    let sum = AT_ONCE_SUM.load(Relaxed) ^ DOMAIN;
    AT_ONCE_SUM.store(lockstep::seed(sum, gate::tick(), key, named, 0, 0), Relaxed);
    let by = if ship.is_none_or(is_theirs) { &AT_ONCE } else { nearby::delays(records::PROMISED, sector) };
    by.end(since as u32, || key);
}

/// See `is_newer`: the last record was about the ship, the sector and in the step `last` has.
pub(super) fn is_fresh(last: [u64; 3], key: u64, sector: u64, tick: u64) -> bool {
    let [ship, there, when] = last;
    key != 0 && [ship, there] == [key, sector] && tick < when + FRESH
}

/// The dock of the ship with the key `key`, in the sector `sector`, is the one such a record said, and not the one of a turn
/// that is done now: the same on every PC.
pub(super) fn is_newer(key: u64, sector: u64) -> bool {
    is_fresh(newest(key).get(), key, sector, gate::tick())
}

/// The dock the ship `runtime` of this PC's sectors was promised, and the one it has for everybody, 0: none. None: there is no
/// such ship.
pub(super) fn has(runtime: u64) -> Option<[u64; 2]> {
    let (sector, told) = told::dock_of(runtime)?;
    if decides(sector) != Decides::Here {
        return None;
    }
    let ship = registry::find(runtime).map(Address::of).filter(|&ship| pilot::is_ship(ship))?;
    Some([here(ship), told])
}

/// Everybody else's: see `has`; the two are not the same.
fn differs(runtime: u64) -> Option<bool> {
    let [here, told] = has(runtime)?;
    let ship = registry::find(runtime).map(Address::of)?;
    (!is_theirs(ship)).then_some(here != told)
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The runtime ID of the dock the live `ship` was promised on this PC; 0: none, or one the other PCs have no name for yet: a
/// record can not say that one, and the ship would be told again in each of them.
pub(super) fn here(ship: Address) -> u64 {
    takers::tied_to(ship, TIES).map(runtime_of).filter(|&dock| leave::key_told(dock).is_some()).unwrap_or(0)
}

/// The live `ship` was promised a dock on this PC, one without a name for the others, too.
pub(super) fn is_tied(ship: Address) -> bool {
    takers::tied_to(ship, TIES).is_some()
}

/// A script at work asks for the dock the object at `object` was promised. The one X4 answers from.
pub(super) fn seen(object: usize) -> usize {
    let ship = Address::new(object);
    if object == 0 || !told::is_outside() || !pilot::is_ship(ship) {
        return object;
    }
    let sector = local::sector_key(object);
    if decides(sector) == Decides::Everyone {
        return object;
    }
    let (told, is_noted) = (told::dock(ship, sector), told::is_common() && !answers::asking());
    let dock = told.filter(|&own| own != 0).and_then(registry::find).map(Address::of);
    if is_noted {
        let key = |runtime| leave::key_by_all(runtime).unwrap_or(0);
        let named = dock.map_or(0, |own| key(runtime_of(own)));
        let sum = SUM.load(Relaxed) ^ DOMAIN;
        SUM.store(lockstep::seed(sum, gate::tick(), key(runtime_of(ship)), named, 0, 0), Relaxed);
        count(&ALL);
        SOME.fetch_add(u64::from(named != 0), Relaxed);
        UNTOLD.fetch_add(u64::from(told.is_none()), Relaxed);
    }
    if told.is_none() || takers::tied_to(ship, TIES) == dock {
        return object;
    }
    count(&OTHERWISE);
    told::tied(ship, takers::lay(TIES, dock.into_iter().map(Address::value)))
}

/// Another session begins.
pub(super) fn forget() {
    let counters = [&ALL, &SOME, &SUM, &UNTOLD, &OTHERWISE, &AT_ONCE_SUM, &NOWHERE, &WATCHED_FULL];
    counters.into_iter().for_each(|own| own.store(0, Relaxed));
    [&WATCHED_COUNT, &DUE].into_iter().for_each(|own| own.store(0, Relaxed));
    NEWEST.iter().for_each(|own| own.set([0; 3]));
    LATE.forget();
}

/// The part of the `PERF_NEWER` row. The same on every PC up to `sown_pr_nowhere`, but for `sown_pr_otherwise`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_pr_all", ALL.load(Relaxed));
    row.u64("sown_pr_some", SOME.load(Relaxed));
    row.hex_u64("sown_pr_sum", SUM.load(Relaxed));
    row.u64("sown_pr_untold", UNTOLD.load(Relaxed));
    row.u64("sown_pr_otherwise", OTHERWISE.load(Relaxed));
    let ([many, _, _, most], _) = AT_ONCE.all();
    row.u64("sown_pr_at_once", many);
    row.u64("sown_pr_at_once_max", most);
    row.hex_u64("sown_pr_at_once_sum", AT_ONCE_SUM.load(Relaxed));
    row.u64("sown_pr_nowhere", NOWHERE.load(Relaxed));
    row.u64("sown_pr_watched", WATCHED_COUNT.load(Relaxed) as u64);
    row.u64("sown_pr_watched_full", WATCHED_FULL.load(Relaxed));
    LATE.fields(row, ["sown_pr_late", "sown_pr_late_steps", "sown_pr_late_max", "sown_pr_late_by"]);
}
