//! A script can claim a ship, so that no other script takes it: a station's manager a free miner, a police pilot its own
//! ship, a mission what its search found. X4 keeps the claim in the ship, and a search for free ships leaves a claimed one
//! out. The scripts of an owned sector run on one PC alone, so a mission's search found a ship free on the other PCs that
//! was claimed on the owner's.
//! So the owner claims at once, because its script goes on with the ship, and tells it (`records`); in the step of the
//! record the other PCs do. Until then the scripts that another PC runs too see on the owner what they see there: the ship
//! as it was told last. When such a script claims a ship or lets it go meanwhile, that counts, and what was on its way is
//! void on every PC. To let a ship go is more than the mark: X4 takes it from its commander and gives it its job's orders
//! again. In the owner's sector its orders are told as everything a ship does there (`turns`); a ship that has a commander,
//! or lies elsewhere, or in a sector whose people are told for the last time (`commands::lies`), is let go by every PC in the
//! step of the record, the owner too.
//!
//! A SHIP SOMEBODY ASKED FOR IS THEIRS. A goal of a faction, or a station, has a yard build a ship. X4's yard lets it begin and
//! tells whoever asked in one go, and they claim it before anybody else sees it. In a sector with an owner the ship begins in
//! the step its build ends, on every PC (`job_ships`), and that word comes with the turn: MEASURED (near18-long, near19-save) 0.6
//! to 1.8 s later. So long it stood free, another goal of the faction found it and claimed it, and then the one that had asked
//! took it, too: 48 and 46 times a game (X4's own complaint: 'which is not commandeerable'), and at the end 23 and 26 ships
//! stood with two goals. In the save these games began with, and in two plain games, none did.
//! So from the step on in which such a ship begins nobody's search finds it free (`keep`), on every PC alike, until somebody
//! claims it by name, or `KEEPS` steps are over: who asked may be gone. For a save somebody joins with all are let go.
//! Not covered: `.iscommandeered`, which X4 reads from the ship itself. X4's missions ask it of ships they have claimed.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, guard, lockstep};

use super::commands::{Runs, lies};
use super::records::{self, Numbers};
use super::trade::{self, sites, sites::Site};
use super::{Decides, decides, events::count, lacks, leaders, leave, local, told};
use crate::determinism::attention::view_points;

/// X4 claims the ship for a script, or lets it go.
pub(super) type ActFn = extern "C" fn(Address);
/// X4's question whether a script may claim the ship: the answer is its lowest byte.
pub(super) type FreeFn = extern "C" fn(Address) -> usize;
/// A source's answer whether it is of a kind.
type KindFn = extern "C" fn(Address, u32) -> u8;
/// A source's destructor, and whether its memory goes too.
type DestroyFn = extern "C" fn(Address, u32) -> Address;

/// Where a ship keeps what it was made for (its job, a mission); a claim stands in front of that and leads to it.
pub(super) const SOURCE: usize = 0x3e0;
/// A source: what it stands in front of.
const NEXT: usize = 8;
/// A claim: the runtime ID of the commander the ship had then, 0: none. X4 does not take the ship from that one.
const LEADER: usize = 0x10;
/// The slot of a source's answer of what kind it is,
const KIND: usize = 0x18;
/// and of its destructor.
const DESTROY: usize = 0x20;
/// The kind of a claim.
const CLAIMED: u32 = 2;

/// Ships with something on its way at one time, at most: a station claims one or two in a round of its script.
pub(super) const OPEN: usize = 256;
/// What the scripts all PCs run did last: more than they do in the steps a record is on its way.
pub(super) const COMMON: usize = 256;
/// Ships kept for whoever asked for them at one time, at most: the last ones that began,
pub(super) const KEPT: usize = 64;
/// and so many steps: 10 s, some seven times what the word took.
pub(super) const KEEPS: u64 = 250;
/// The random word's domain of `SUM`, "X4LCLAIM".
const DOMAIN: u64 = 0x5834_4c43_4c41_494d;

/// How a ship stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Mark {
    /// A script may claim it.
    pub(super) is_free: bool,
    /// One has.
    pub(super) is_claimed: bool,
}

impl Mark {
    /// As a number.
    pub(super) fn bits(self) -> u64 {
        u64::from(self.is_free) | u64::from(self.is_claimed) << 1
    }

    /// From one.
    pub(super) fn of_bits(bits: u64) -> Self {
        Self { is_free: bits & 1 != 0, is_claimed: bits & 2 != 0 }
    }

    /// X4 does what a script asks: it claims (`claims`) a free ship, and lets a claimed one go.
    pub(super) fn lets(self, claims: bool) -> bool {
        if claims { self.is_free } else { self.is_claimed }
    }
}

/// A ship this PC's own scripts have claimed or let go, and the records of that are to come.
#[derive(Clone, Copy, Default)]
struct Open {
    /// Its portable key.
    ship: u64,
    /// How it stands for everybody.
    told: Mark,
    /// The step of the first of them.
    since: u64,
    /// How many are to come.
    left: u32,
}

/// All of these.
pub(super) struct Opens<const N: usize> {
    /// The first `count` are in use.
    all: [Cell<Open>; N],
    /// How many.
    count: AtomicUsize,
}

impl<const N: usize> Opens<N> {
    /// None.
    pub(super) const fn new() -> Self {
        const NOTHING: Open =
            Open { ship: 0, told: Mark { is_free: false, is_claimed: false }, since: 0, left: 0 };
        Self { all: [const { Cell::new(NOTHING) }; N], count: AtomicUsize::new(0) }
    }

    /// Nothing is on its way.
    pub(super) fn is_empty(&self) -> bool {
        self.count.load(Relaxed) == 0
    }

    /// The place of `ship`.
    fn place(&self, ship: u64) -> Option<usize> {
        self.all[..self.count.load(Relaxed)].iter().position(|own| own.get().ship == ship)
    }

    /// How `ship` stands for everybody; None: as it does here.
    pub(super) fn of(&self, ship: u64) -> Option<Mark> {
        self.place(ship).map(|at| self.all[at].get().told)
    }

    /// In step `tick` a script of this PC has changed `ship`, which stood so `before`. False: no room.
    pub(super) fn add(&self, ship: u64, before: Mark, tick: u64) -> bool {
        if let Some(at) = self.place(ship) {
            let own = self.all[at].get();
            self.all[at].set(Open { left: own.left + 1, ..own });
            return true;
        }
        let count = self.count.load(Relaxed);
        let Some(free) = self.all.get(count) else {
            return false;
        };
        free.set(Open { ship, told: before, since: tick, left: 1 });
        self.count.store(count + 1, Relaxed);
        true
    }

    /// The record of what was done to `ship` in step `tick` is here: from now on it stands `after` for everybody.
    pub(super) fn done(&self, ship: u64, after: Mark, tick: u64) {
        let Some(at) = self.place(ship).filter(|&at| tick >= self.all[at].get().since) else {
            return; // one that was void when the next one began
        };
        let own = self.all[at].get();
        if own.left <= 1 {
            self.remove(ship);
        } else {
            self.all[at].set(Open { told: after, left: own.left - 1, ..own });
        }
    }

    /// Nothing of `ship` is on its way any longer.
    pub(super) fn remove(&self, ship: u64) {
        if let Some(at) = self.place(ship) {
            let last = self.count.load(Relaxed) - 1;
            self.all[at].set(self.all[last].get());
            self.count.store(last, Relaxed);
        }
    }

    /// None.
    fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// What the scripts every PC runs did to ships, the last `N` of it: the same on every PC.
pub(super) struct Commons<const N: usize> {
    /// The ship, the step, and whether it was claimed.
    all: [Cell<(u64, u64, bool)>; N],
    /// How many there were.
    count: AtomicUsize,
}

impl<const N: usize> Commons<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0, false)) }; N], count: AtomicUsize::new(0) }
    }

    /// In step `tick` one claimed `ship`, or let it go.
    pub(super) fn add(&self, ship: u64, tick: u64, claimed: bool) {
        let count = self.count.fetch_add(1, Relaxed);
        self.all[count % N].set((ship, tick, claimed));
    }

    /// Whether one has claimed `ship`, or let it go, since the step `tick`: then what a PC's own script did to it in that
    /// step is void. None: nobody has touched it.
    pub(super) fn since(&self, ship: u64, tick: u64) -> Option<bool> {
        let count = self.count.load(Relaxed);
        let last = (count.saturating_sub(N)..count).rev().map(|at| self.all[at % N].get());
        last.take_while(|own| own.1 >= tick).find(|own| own.0 == ship).map(|own| own.2)
    }

    /// None.
    pub(super) fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// Ships that are kept for whoever asked for them, the last `N` that began: the same on every PC.
pub(super) struct Kept<const N: usize> {
    /// The ship, 0: none any longer, and the step it began in.
    all: [Cell<(u64, u64)>; N],
    /// How many there were.
    count: AtomicUsize,
    /// The step the last of them began in.
    last: AtomicU64,
}

impl<const N: usize> Kept<N> {
    /// None.
    pub(super) const fn new() -> Self {
        let count = AtomicUsize::new(0);
        Self { all: [const { Cell::new((0, 0)) }; N], count, last: AtomicU64::new(0) }
    }

    /// `ship` begins in step `tick`.
    pub(super) fn add(&self, ship: u64, tick: u64) {
        self.all[self.count.fetch_add(1, Relaxed) % N].set((ship, tick));
        self.last.store(tick, Relaxed);
    }

    /// Whether any may be kept in step `tick`: without looking for one.
    pub(super) fn any(&self, tick: u64) -> bool {
        self.count.load(Relaxed) != 0 && tick.saturating_sub(self.last.load(Relaxed)) <= KEEPS
    }

    /// Where `ship` stands, if it is kept in step `tick`.
    fn place(&self, ship: u64, tick: u64) -> Option<&Cell<(u64, u64)>> {
        let is = |own: &&Cell<(u64, u64)>| {
            let (kept, since) = own.get();
            kept == ship && ship != 0 && tick.saturating_sub(since) <= KEEPS
        };
        self.all[..self.count.load(Relaxed).min(N)].iter().find(is)
    }

    /// Whether `ship` is kept in step `tick`.
    pub(super) fn has(&self, ship: u64, tick: u64) -> bool {
        self.any(tick) && self.place(ship, tick).is_some()
    }

    /// Somebody claims `ship` in step `tick`: it is kept no longer. False: it was not.
    pub(super) fn take(&self, ship: u64, tick: u64) -> bool {
        let own = self.place(ship, tick);
        if let Some(own) = own {
            own.set((0, 0));
        }
        own.is_some()
    }

    /// None.
    pub(super) fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// Every PC's.
static ASKED_FOR: Kept<KEPT> = Kept::new();
/// Where the ship lies X4 claims now: it asks `on_free` itself before.
static CLAIMING: AtomicUsize = AtomicUsize::new(0);
/// Ships kept, the same on every PC;
static KEEPING: AtomicU64 = AtomicU64::new(0);
/// of these, those somebody has claimed since, the same on every PC.
static FETCHED: AtomicU64 = AtomicU64::new(0);
/// Questions whether such a ship is free, answered with no: each PC's own.
static KEPT_FROM: AtomicU64 = AtomicU64::new(0);

/// This PC's.
static ON_ITS_WAY: Opens<OPEN> = Opens::new();
/// Every PC's.
static DONE_BY_ALL: Commons<COMMON> = Commons::new();
/// What X4 does to a ship now is a record's.
static RECORD: AtomicBool = AtomicBool::new(false);

/// Claims and ships let go this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC;
static DONE: AtomicU64 = AtomicU64::new(0);
/// of these, those that were void,
static VOID: AtomicU64 = AtomicU64::new(0);
/// and those whose ship is not here: every PC hears of it (`lacks`).
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Ships another PC does not have, though they were claimed or let go here. More than 0: out of step.
static APART: AtomicU64 = AtomicU64::new(0);
/// Only this PC has the ship: nothing is told of it.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Questions answered with what was told last.
static ANSWERS: AtomicU64 = AtomicU64::new(0);
/// No room to remember how a ship stood: a script all PCs run sees it as it is here. More than 0: out of step.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Made of all that happened to ships on every PC, in order: the same number everywhere.
static SUM: AtomicU64 = AtomicU64::new(0);

/// The ships whose records this PC has done.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();

/// How often something was done to a ship on this PC and not on another. More than 0: out of step.
pub(super) fn lost() -> u64 {
    APART.load(Relaxed) + FULL.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    DID.clear();
    APART.store(0, Relaxed);
    FULL.store(0, Relaxed);
    ON_ITS_WAY.clear();
    DONE_BY_ALL.clear();
    ASKED_FOR.clear();
    RECORD.store(false, Relaxed);
    SUM.store(0, Relaxed);
}

/// Every PC, in the same step: the ship `key`, which somebody asked a job for, begins.
pub(super) fn keep(key: u64) {
    ASKED_FOR.add(key, gate::tick());
    count(&KEEPING);
}

/// Every PC, in the same step: whoever joins knows of none.
pub(super) fn keeps_none() {
    ASKED_FOR.clear();
}

/// Every PC, in the same step: somebody claims the ship `key`, or lets it go.
fn fetches(key: u64, claims: bool) {
    let was_kept = claims && ASKED_FOR.take(key, gate::tick());
    FETCHED.fetch_add(u64::from(was_kept), Relaxed);
}

/// The ship at `ship` is kept for whoever asked for it, and it is not that one who claims it now.
fn is_kept(ship: Address) -> bool {
    let tick = gate::tick();
    ASKED_FOR.any(tick)
        && gate::on_frame_thread()
        && CLAIMING.load(Relaxed) != ship.value()
        && ship
            .offset(component::RUNTIME_ID.offset)
            .read::<u64>()
            .and_then(leave::key_of)
            .is_some_and(|key| ASKED_FOR.has(key, tick))
}

/// The function in `slot` of the source at `source`.
fn slot_of(source: Address, slot: usize) -> Option<Address> {
    source.read::<Address>()?.offset(slot).read::<Address>()
}

/// The claim that stands in front in the ship at `ship`.
pub(super) fn claim_of(ship: Address) -> Option<Address> {
    let source = ship.offset(SOURCE).read::<Address>().filter(|source| !source.is_null())?;
    let is_kind = slot_of(source, KIND)?.as_c_fn::<KindFn>()?;
    (is_kind(source, CLAIMED) != 0).then_some(source)
}

/// Take the claim off the ship at `ship`, and leave all else as it is.
pub(super) fn unmark(ship: Address) {
    let Some(claim) = claim_of(ship) else {
        return;
    };
    let Some(destroy) = slot_of(claim, DESTROY).and_then(Address::as_c_fn::<DestroyFn>) else {
        return;
    };
    let next = claim.offset(NEXT).load_plain::<usize>();
    claim.offset(NEXT).store_plain::<usize>(0); // else it goes with the claim
    ship.offset(SOURCE).store_plain::<usize>(next);
    destroy(claim, 1);
}

/// How the ship at `ship` stands on this PC.
fn mark_of(ship: Address) -> Mark {
    let is_free = sites::original::<FreeFn>(Site::Free)(ship) & 0xff != 0;
    Mark { is_free, is_claimed: claim_of(ship).is_some() }
}

/// X4's own work on the ship at `ship`.
fn x4s(ship: Address, claims: bool) {
    CLAIMING.store(if claims { ship.value() } else { 0 }, Relaxed);
    sites::original::<ActFn>(if claims { Site::Commandeer } else { Site::LetGo })(ship);
    CLAIMING.store(0, Relaxed);
}

/// Note for `SUM` what happened to `ship` on every PC.
fn note(ship: u64, claims: bool) {
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), ship, u64::from(claims), 0, 0);
    SUM.store(sum, Relaxed);
}

/// A script claims the ship at `ship`.
pub(super) extern "C" fn on_commandeer(ship: Address) {
    act(ship, true);
}

/// A script lets the ship at `ship` go.
pub(super) extern "C" fn on_let_go(ship: Address) {
    act(ship, false);
}

/// Both.
fn act(ship: Address, claims: bool) {
    let is_ours = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_ours || RECORD.load(Relaxed) {
        return x4s(ship, claims);
    }
    if trade::muted() {
        return; // the owner's script does it, and tells
    }
    let key = leave::key_of(ship.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0));
    if trade::script().is_some() {
        by_owner(ship, key, claims);
    } else {
        by_all(ship, key, claims);
    }
}

/// A script that runs on this PC alone claims the ship at `ship`, or lets it go.
fn by_owner(ship: Address, key: Option<u64>, claims: bool) {
    let before = mark_of(ship);
    if !before.lets(claims) {
        return x4s(ship, claims); // which does nothing, and says so
    }
    // To let a ship go changes its orders, and may take its commander: where every PC has that, all do it in one step.
    let is_everyones = || {
        lies(Runs::Here, local::sector_key(ship.value())) != Decides::Here || leaders::leader_id(ship) != 0
    };
    let is_late = !claims && key.is_some() && is_everyones();
    if !is_late {
        x4s(ship, claims);
    }
    let Some(key) = key else {
        return count(&STRANGERS);
    };
    if !is_late && !ON_ITS_WAY.add(key, before, gate::tick()) {
        count(&FULL);
    }
    let after = if is_late { before } else { mark_of(ship) };
    if records::tell(records::CLAIM, &numbers(key, claims, is_late, after, gate::tick())) {
        count(&TOLD);
    }
}

/// A record: a script claimed `ship` in step `tick`, or let it go; X4 does all of it in the record's step (`is_late`), and
/// it stood `after` when the script was done.
pub(super) fn numbers(ship: u64, claims: bool, is_late: bool, after: Mark, tick: u64) -> Numbers {
    [ship, u64::from(claims), u64::from(is_late), after.bits(), tick, 0, 0, 0]
}

/// A script that runs on every PC claims the ship at `ship`, or lets it go. On the owner's the ship may stand otherwise than
/// on the others: then it is put as it was told first.
fn by_all(ship: Address, key: Option<u64>, claims: bool) {
    let told = key.and_then(|key| ON_ITS_WAY.of(key));
    if !told.unwrap_or_else(|| mark_of(ship)).lets(claims) {
        if told.is_none() {
            x4s(ship, claims); // which does nothing, and says so
        }
        return;
    }
    if let Some(key) = key {
        ON_ITS_WAY.remove(key);
        DONE_BY_ALL.add(key, gate::tick(), claims);
        note(key, claims);
        fetches(key, claims);
    }
    if told.is_some() && claims {
        unmark(ship);
    }
    if told.is_none() || claims || claim_of(ship).is_some() {
        x4s(ship, claims);
    }
}

/// X4 asks whether a script may claim the ship at `ship`.
pub(super) extern "C" fn on_free(ship: Address) -> usize {
    if is_kept(ship) {
        count(&KEPT_FROM);
        return 0;
    }
    let told = Some(ship)
        .filter(|_| !ON_ITS_WAY.is_empty() && told::is_outside())
        .and_then(|ship| ship.offset(component::RUNTIME_ID.offset).read::<u64>())
        .and_then(leave::key_of)
        .and_then(|key| ON_ITS_WAY.of(key));
    match told {
        Some(told) => {
            count(&ANSWERS);
            usize::from(told.is_free)
        }
        None => sites::original::<FreeFn>(Site::Free)(ship),
    }
}

/// Every PC: do the record of what a script of slot `slot` did to a ship.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let [key, claims, is_late, after, tick, ..] = *numbers;
    let (claims, is_late, is_own) = (claims != 0, is_late != 0, slot == view_points::local_slot_now());
    if lacks::is_lacking(numbers) {
        if DID.has(lacks::what(slot, numbers), tick) {
            count(&APART);
        }
        return;
    }
    count(&DONE);
    note(key, claims);
    fetches(key, claims);
    if is_own && !is_late {
        ON_ITS_WAY.done(key, Mark::of_bits(after), tick);
    }
    let void = DONE_BY_ALL.since(key, tick);
    if void.is_some() {
        count(&VOID);
    }
    let Some(ship) = leave::here(key) else {
        lacks::tell(records::CLAIM, (slot, numbers), is_own);
        return count(&MISSING);
    };
    DID.add_to(lacks::what(slot, numbers), tick, ship);
    RECORD.store(true, Relaxed);
    guard::finally(
        || match void {
            Some(claimed) => put(ship, claimed),
            None if is_late => let_go(ship),
            None if is_own => set_leader(ship), // the rest was done in its script
            None => put(ship, claims),
        },
        || RECORD.store(false, Relaxed),
    );
}

/// The ship at `ship` has a claim from now on (`claimed`), or none. The owner's script did it before, with numbers of its
/// own PC.
fn put(ship: Address, claimed: bool) {
    match (claimed, claim_of(ship)) {
        (true, None) => local::by_some(|| x4s(ship, true)),
        (false, Some(_)) => unmark(ship),
        _ => {}
    }
}

/// The claim of the ship at `ship` names the commander it has now: in the step of the record that is the same one on
/// every PC, and in the script's it need not be.
fn set_leader(ship: Address) {
    if let Some(claim) = claim_of(ship) {
        claim.offset(LEADER).store_plain::<u64>(leaders::leader_id(ship));
    }
}

/// Every PC lets the ship at `ship` go; where another PC decides for it now, that one tells what follows, except that it
/// has no commander any longer.
fn let_go(ship: Address) {
    let who = decides(local::sector_key(ship.value()));
    if who == Decides::Elsewhere {
        let was = claim_of(ship).map(|claim| claim.offset(LEADER).load_plain::<u64>());
        if was.is_some_and(|was| was == 0 || was != leaders::leader_id(ship)) {
            leaders::leave(ship);
        }
        return unmark(ship);
    }
    if claim_of(ship).is_none() {
        return;
    }
    match who {
        Decides::Here => local::by_some(|| x4s(ship, false)), // its new orders' numbers are this PC's own then
        _ => x4s(ship, false),
    }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_cm_kept", KEEPING.load(Relaxed));
    row.u64("sown_cm_fetched", FETCHED.load(Relaxed));
    row.u64("sown_cm_kept_from", KEPT_FROM.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_cm_told", &TOLD),
        ("sown_cm_done", &DONE),
        ("sown_cm_void", &VOID),
        ("sown_cm_missing", &MISSING),
        ("sown_cm_apart", &APART),
        ("sown_cm_strangers", &STRANGERS),
        ("sown_cm_answers", &ANSWERS),
        ("sown_cm_full", &FULL),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_cm_sum", SUM.load(Relaxed));
}
