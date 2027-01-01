//! WHAT A ROCK HAS LEFT THAT A PLAYER MINES BY HAND. X4 gives a rock near a player who sits at a helm six to nine places
//! a miner shoots at (`strewn`), and each holds a share of its ore. One that is shot away lets its share fall and takes
//! it off the rock (0x36c7d0, READING). In a sector with an owner that is so on the owner's PC alone. The others have the
//! rock as it was, or have none there: a friend who flies in later makes it out of a field of their own PC, and it is
//! full. From the opening on both PCs have a player at one rock with more ore in it on one of them: its places hold other
//! shares, other pieces fall, and the ships that take them in have another cargo. No look sees that: of a rock it counts
//! that it is there.
//!
//! So the owner takes nothing off by itself. It tells what the rock has left (`records::ORE`), and in the record's step
//! every PC has it so, the owner too. EACH KEEPS THE LAST WORD OF A ROCK (`Left`), by its name, which is the same on
//! every PC, and a rock that is made later gets it at once (`made`). While a word about a rock is on its way the rock
//! has no new places at its owner (`holds_back`): with its last one gone and its ore still there X4 would give it some
//! for what was just shot away. Where every PC works a sector out all of them take the share off in the same step, and
//! note what is left without a record: a PC may have the rock back in its field by the next time, and make it as its
//! cell says. WHOEVER JOINS gets these words with all others (`joiners::word`). In no save: a rock nobody looks on is
//! full again in whoever loads one, as in X4, and in a resync all PCs load.
//!
//! In `PERF_LATEST`: `sown_rk_told`, words about rocks, and `sown_rk_sum`, made of them, are the same on every PC;
//! one that joined counts from there on.
//! `sown_rk_set`: rocks of this PC that had another amount, each PC's own; above 0 on one that is not the owner this was
//! needed. `sown_rk_lost`: words that could not be told, goal 0. `sown_rk_full`: rocks forgotten because `ROCKS` others
//! were told after them, goal 0: such a rock is as full as each PC's own field has it. Not covered: the hull of such a
//! rock, and a rock without a name (a field that turns none of its rocks).
//!
//! `X4MP_SECTOR_ORE=0` leaves all of this out, for the red game: the owner alone takes a share off, as X4 does.
//!
//! A TEST THAT MINES. MEASURED: of some 2,800 such places that ended in docks10-rocks, sr19-rocks and sr23-rocks none was
//! shot, so nobody had mined by hand in a test. With `X4MP_SHOOT_ROCKS=STEP` one of them ends each `SHOOTS_EVERY` steps
//! from that step on, in the first player's sector, as if it were shot: on the PC that works the sector out, or on all
//! where all do. `sown_rk_shot` counts them, each PC's own. And the log says how much is in a rock whenever X4 gives it
//! its places: the row `N` and the rock's key, once more where the ore stands, and the sector. MEASURED (rocks34-ore and its
//! red twin, 0534): behind the opening X4 gave none to a rock that was shot, so these rows proved nothing. So each
//! `LOOKS_EVERY` steps, while every PC works the first player's sector out, one row `N` and the sector's key has all of its
//! rocks: how many, one number made of what is in each, one of their names alone, and all their ore together.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, gate, image, lockstep, net};

use super::events::count;
use super::records::{self, Numbers};
use super::region_things::{self, WARES};
use super::{Decides, asks, broken_ore, decides, leave, local, plan, strewn, takers, travel};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// X4 takes the wares of the second list off the first one, and hands on the first.
type TakesFn = extern "C" fn(Address, Address) -> Address;
/// It.
const TAKES: Function = Function::new(0x8f_1610, 0, c"", c"wares.take_off");
/// Its call for a place that was shot away: the wares of the rock, and those of the place.
static CALL: facts::Site = facts::Site::new(0x36_c8c5, &[], None, TAKES.rva, SiteKind::Call, 0);
/// The random word's domain of `SUM`, "X4LSKORE".
const DOMAIN: u64 = 0x5834_4c53_4b4f_5245;

/// 0: nobody tells what a rock has left. On without it.
const TELLS: &core::ffi::CStr = c"X4MP_SECTOR_ORE";
/// See `TELLS`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
/// A test's: see above.
const SWITCH: &core::ffi::CStr = c"X4MP_SHOOT_ROCKS";
/// See `SWITCH`.
const SHOOTS_EVERY: u64 = 50;
/// How often the log says what is in all rocks.
const LOOKS_EVERY: u64 = 500;
/// Why a thing ends that was shot.
const SHOT: u32 = 0;
/// From which step on; `u64::MAX`: never.
static SHOOTS: AtomicU64 = AtomicU64::new(u64::MAX);
/// Rocks whose last word is kept, at most.
pub(super) const ROCKS: usize = 1 << 11;

/// The last words of `N` rocks: their names, and how much each has left.
pub(super) struct Left<const N: usize> {
    /// Them, in the order in which they were first told.
    rocks: [Cell<(u64, u32)>; N],
    /// So many were told.
    count: AtomicUsize,
}

impl<const N: usize> Left<N> {
    /// Nothing is told.
    pub(super) const fn new() -> Self {
        Self { rocks: [const { Cell::new((0, 0)) }; N], count: AtomicUsize::new(0) }
    }

    /// Where the rock with the name `name` stands.
    fn find(&self, name: u64) -> Option<&Cell<(u64, u32)>> {
        self.rocks[..self.count.load(Relaxed).min(N)].iter().find(|own| own.get().0 == name)
    }

    /// How much the rock with the name `name` has left. None: nothing was told of it.
    pub(super) fn of(&self, name: u64) -> Option<u32> {
        self.find(name).map(|own| own.get().1)
    }

    /// The rock with the name `name` has `much` left. True: there was no room, and the one that was told first is forgotten.
    pub(super) fn notes(&self, name: u64, much: u32) -> bool {
        if let Some(own) = self.find(name) {
            own.set((name, much));
            return false;
        }
        let at = self.count.fetch_add(1, Relaxed);
        self.rocks[at % N].set((name, much));
        at >= N
    }

    /// So many words there are for whoever joins: two for a rock.
    pub(super) fn words(&self) -> usize {
        2 * self.count.load(Relaxed).min(N)
    }

    /// One of them: the rocks in the order in which they were told first, so that the same one is forgotten next.
    pub(super) fn word(&self, at: usize) -> Option<u64> {
        let first = self.count.load(Relaxed).saturating_sub(N);
        let (name, much) = self.rocks[(first + at / 2) % N].get();
        (at < self.words()).then_some(if at.is_multiple_of(2) { name } else { much.into() })
    }

    /// Nothing is told any longer.
    fn forget(&self) {
        self.count.store(0, Relaxed);
    }
}

/// The last word of each rock: the same on every PC.
pub(super) static LEFT: Left<ROCKS> = Left::new();
/// Words about rocks,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and one number made of them: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Rocks that had another amount here: each PC's own.
static SET: AtomicU64 = AtomicU64::new(0);
/// Words that could not be told. Must stay 0.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Rocks forgotten for want of room: the same on every PC. Must stay 0.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Places the test has shot.
static SHOTS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &SUM, &SET, &LOST, &FULL, &SHOTS].into_iter().for_each(|own| own.store(0, Relaxed));
    LEFT.forget();
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    let from = text.get(..length).and_then(plan::number).filter(|&from| from != 0);
    SHOOTS.store(from.unwrap_or(u64::MAX), Relaxed);
    let length = net::environment_variable(TELLS, &mut text) as usize;
    IS_OFF.store(text.get(..length) == Some(b"0"), Relaxed);
}

/// The live `own`'s key.
fn key_of(own: Address) -> Option<u64> {
    leave::key_by_all(own.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// What the rock with the key `key` has left by this PC's last word about it that is not done yet: the rock itself still has
/// more (`holds_back`).
pub(super) fn told(key: u64) -> Option<u32> {
    let mut left = None;
    records::each_told(records::ORE, |own| {
        if own[0] == key {
            left = Some(own[1] as u32);
        }
    });
    left
}

/// A rock in a sector that is `whose` gets no places now, though X4 would give it some: its last one is shot away, and a
/// word about it `waits`. Only where this PC alone works it out: the others do not know that a word waits. Behind an
/// opening all give a rock its places in the same step, out of the same ore, and the word takes it off everywhere at once.
pub(super) fn holds_back(whose: Decides, waits: impl FnOnce() -> bool) -> bool {
    whose == Decides::Here && waits()
}

/// A place on a rock is shot away: what it held is to go off the rock's list `of`.
extern "C" fn takes(of: Address, share: Address) -> Address {
    let x4s = || TAKES.as_c_fn::<TakesFn>()(of, share);
    if !super::requested() || !gate::on_frame_thread() || IS_OFF.load(Relaxed) {
        return x4s();
    }
    let rock = Address::new(of.value() - WARES);
    let Some(key) = key_of(rock) else { return x4s() };
    let sector = local::sector_key(rock.value());
    match decides(sector) {
        Decides::Everyone => {
            x4s();
            notes(key, takers::most_of(of).1);
        }
        Decides::Here => {
            let (ware, has) = takers::most_of(of);
            // One that is on its way counts: the rock has not less yet.
            let left = told(key).unwrap_or(has).saturating_sub(takers::amount_in(share, ware));
            if !records::tell(records::ORE, &[key, left.into(), sector, 0, 0, 0, 0, 0]) {
                count(&LOST);
                x4s();
            }
        }
        // It is told what the rock has left.
        Decides::Elsewhere => (),
    }
    of
}

/// Every PC in the same step: the rock with the key `key` has `much` left.
fn notes(key: u64, much: u32) {
    FULL.fetch_add(LEFT.notes(key, much).into(), Relaxed);
    count(&TOLD);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, much.into(), 0, 0), Relaxed);
}

/// Do a record: every PC in the same step, the owner too.
pub(super) fn go(_: u32, _: u8, numbers: &Numbers) {
    let &[key, much, _, what, end, look, falls, _] = numbers;
    if what == broken_ore::PIECE {
        return broken_ore::has(key, much as u32, [end, look, falls]);
    }
    notes(key, much as u32);
    if let Some(rock) = leave::here(key) {
        has(rock, much as u32);
    }
}

/// The live `rock` has `much` left.
fn has(rock: Address, much: u32) {
    if takers::set_most(rock.offset(WARES), much) {
        count(&SET);
    }
}

/// This PC has just made `rock`, which has the name `name`, out of its own field.
pub(super) fn made(rock: Address, name: u64) {
    if let Some(much) = LEFT.of(name) {
        has(rock, much);
    }
}

/// On the PC that joins, when it has all words: the rocks it has made before they came have what they say.
pub(super) fn all_here() {
    let words = (0..LEFT.words()).step_by(2).filter_map(|at| LEFT.word(at).zip(LEFT.word(at + 1)));
    for (rock, much) in words.filter_map(|(name, much)| leave::here(name).zip(u32::try_from(much).ok())) {
        has(rock, much);
    }
}

/// X4 has just given the live `rock` with the key `key` its places: the log says how much is in it.
pub(super) fn marked(rock: Address, key: u64) {
    if asks::wanted() {
        let much = takers::most_of(rock.offset(WARES)).1;
        asks::of_ship(b'N', key, 0, much.into(), local::sector_key(rock.value()));
    }
}

/// The log says how much is in each rock of `sector`.
fn looks(sector: u64) {
    let mut all = Rocks::default();
    travel::each_in(sector, |own| {
        if let Some(key) = Some(own).filter(|&own| region_things::is_rock(own)).and_then(key_of) {
            all.adds(key, takers::most_of(own.offset(WARES)).1);
        }
    });
    asks::of_words(b'N', sector, all.count, all.sum, [all.names, all.ore, 0, 0, 0, 0, 0, 0], 2);
}

/// Rocks, whichever comes first.
#[derive(Default, Debug, PartialEq, Eq)]
pub(super) struct Rocks {
    /// How many,
    count: u32,
    /// one number made of what each has left,
    sum: u64,
    /// one of their names,
    names: u64,
    /// and what all have.
    ore: u64,
}

impl Rocks {
    /// One more: its key, and `much` is left in it.
    pub(super) fn adds(&mut self, key: u64, much: u32) {
        self.count += 1;
        self.sum = self.sum.wrapping_add(lockstep::seed(DOMAIN, 0, key, much.into(), 0, 0));
        self.names = self.names.wrapping_add(lockstep::seed(DOMAIN, 0, key, 0, 0, 0));
        self.ore += u64::from(much);
    }
}

/// Behind step `tick`, on the frame thread: see `SWITCH`.
pub(super) fn go_test(tick: u64) {
    if tick < SHOOTS.load(Relaxed) || !tick.is_multiple_of(SHOOTS_EVERY) {
        return;
    }
    let mut seats = [(0, 0); PLAYERS_MAX];
    let Some(&(_, sector)) = view_points::player_sectors(&mut seats).first() else { return };
    if tick.is_multiple_of(LOOKS_EVERY) && asks::wanted() && decides(sector) == Decides::Everyone {
        looks(sector);
    }
    if decides(sector) == Decides::Elsewhere {
        return;
    }
    let first = travel::first_in(sector, strewn::is_shot_at, |own| key_of(own).unwrap_or(u64::MAX));
    if let Some(place) = first {
        count(&SHOTS);
        leave::ends(place, SHOT);
    }
}

/// The place of `CALL`,
static SITE: [Site; 1] = [const { Site::new() }; 1];
/// and the way from there to `takes`.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The place is ours.
const OURS: u32 = 1;
/// It could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// The place is ours.
fn install() -> bool {
    if !image::mapped(TAKES.rva) {
        return false;
    }
    SITE[0].aim_call(&CALL, c"sector_owner_rock_ore", None);
    let code = Code::of(takes as TakesFn);
    let way = || Stub::near(&CALL, code, |code: Code| SITE[0].reaches(code));
    let Some(stub) = STUB.get().or_else(way) else {
        return false;
    };
    STUB.set(Some(stub));
    SITE[0].aim_call(&CALL, c"sector_owner_rock_ore", Some(stub.code()));
    Set::all_or_none(&SITE).install()
}

/// At the start of a step, on the frame thread: the place is ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || Set::all_or_none(&SITE).restore()
}

/// A rock that is mined under its owner has less on that PC alone.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_rk_told", TOLD.load(Relaxed));
    row.hex_u64("sown_rk_sum", SUM.load(Relaxed));
    row.u64("sown_rk_set", SET.load(Relaxed));
    row.u64("sown_rk_lost", LOST.load(Relaxed));
    row.u64("sown_rk_full", FULL.load(Relaxed));
    row.u64("sown_rk_shot", SHOTS.load(Relaxed));
}
