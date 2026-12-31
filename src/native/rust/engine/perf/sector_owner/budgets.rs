//! What a player's station needs to buy the wares for all it makes, for the scripts that run on every PC. X4 works that out
//! for the first who asks, from what the station makes and has in store (`productionmoney`), and keeps it until it is
//! forgotten; in a sector one PC works out for all that is another number on each PC, until a turn of the sector evens it.
//! Two of X4's own mission scripts go by it (READING): one pays what a station has over to its player, each time the
//! station's money changes, and one looks for stations that have too little. The first sets a value from it in its conditions, and such a condition waits for the
//! sector's turn; by the rule `near` a place somebody plays in has none, and nobody was ever paid there.
//!
//! So these scripts get what was told last, on the owner's PC too, and need not wait for it. Every PC works it out itself
//! when the sector gets an owner, for then the world is the same everywhere. The owner tells it when the station's money has
//! changed, in front of that event, so that the script which hears of it finds the new number; and of all others some are
//! looked at after each step. A station nothing is known of, one founded since, is told once somebody has asked. Until then it
//! needs what it has, and that every PC knows: nothing is over to be paid out, and little is missing (`enough`). A company's
//! station is asked by the clock, too (`CompanyStationSurplus`), and pays what is over: this PC's own number would pay
//! another sum on each PC.
//!
//! How much money a station has is not told here: it changes by records alone (`trade`, `doings`). The least and the most it
//! is to have are what its player set in a menu, which every PC does in one step (`alike`).
//!
//! By the rule `near`, and with `X4MP_SECTOR_QUICK`, as `alike`. `sown_bg_asked`, `_told`, `_untold` and `_sum`, which is made
//! of all that was told and asked, are equal on every PC, or this does not do what it says. `sown_bg_otherwise`: questions
//! X4 would have answered otherwise on this PC. `sown_bg_untold`: the script got what the station has.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::{VALUES, count};
use super::struck::{Kept, Told};
use super::values::{self, Reader};
use super::{Decides, alike, decides, hurt, leave, local, news, purse, stock};
use crate::players::factions::faction_present;

/// The word news of this kind begins with; the others' are at `happened::CODE`, `persons` and `truths`.
pub(super) const CODE: u32 = 10;
/// X4's number for `productionmoney`.
const PRODUCTION: u32 = 0x41d;
/// X4's event of the money of something a player owns, `event_player_owned_money_updated`.
const MONEY_CHANGED: u32 = 0x4c2;
/// Stations of the players kept at most.
const STATIONS: usize = 1 << 10;
/// So many places of the table are looked at after a step: each one every five seconds.
const SWEPT: usize = 4;
/// Stations that wait to be told after one step, at most; the others are found by the look at all.
const DUE_MAX: usize = 32;

/// X4's answer as it lays out a value: its type and the number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Need(pub(super) [u64; 2]);

impl Told for Need {
    const NONE: Self = Self([0; 2]);
}

/// What was told last of the players' stations in sectors with an owner.
static KEPT: Kept<Need, STATIONS> = Kept::new();
/// The stations to be told, by their runtime IDs,
static DUE: [Cell<u64>; DUE_MAX] = [const { Cell::new(0) }; DUE_MAX];
/// and how many.
static DUE_COUNT: AtomicUsize = AtomicUsize::new(0);
/// The place of `KEPT` that is looked at next.
static SWEEP: AtomicUsize = AtomicUsize::new(0);

/// Questions of scripts all PCs run: the same on every PC,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// and so are those of them nothing was told for,
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// what was told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and one number made of all that in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Questions X4 would have answered otherwise here.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// What this PC told,
static SENT: AtomicU64 = AtomicU64::new(0);
/// and what had no room or no name: the look at all finds it again.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Stations told here that this PC does not have,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.clear();
    DUE_COUNT.store(0, Relaxed);
    SWEEP.store(0, Relaxed);
    [&ASKED, &UNTOLD, &TOLD, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Everybody gets the same answer to a question with X4's number `number`.
pub(super) fn covers(number: u32) -> bool {
    number == PRODUCTION
}

/// The runtime ID of the object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// The live object at `object` is a station of a player.
fn is_covered(object: Address) -> bool {
    stock::is_station(object) && faction_present::is_a_players(Opaque::of_value(object.value()))
}

/// What X4 itself answers here for the live `station`; None: no plain number. Nothing of it stays at the station: X4 would
/// bring its stock up to date for the question and keep the number, and this PC may be the only one that asks.
fn here(station: Address) -> Option<Need> {
    let answer = local::for_us(false, || hurt::answered(station, PRODUCTION));
    answer.filter(|own| !values::is_counted(own[0] as u32)).map(Need)
}

/// The need of a station nobody has told of yet: as much as it has (`money`), when X4 gives both as the same kind of number.
pub(super) fn enough(need: Need, money: Option<[u64; 2]>) -> Option<Need> {
    money.filter(|own| own[0] == need.0[0]).map(Need)
}

/// See `enough`: for the live `station`.
fn what_it_has(station: Address) -> Option<Need> {
    enough(here(station)?, local::for_us(false, || hurt::answered(station, purse::MONEY)))
}

/// Every PC: from now on the station `runtime` in the sector `sector` needs so much, for everybody.
fn keep(runtime: u64, sector: u64, need: Need) {
    if !KEPT.tell((runtime, sector, need), |gone| registry::find(gone).is_none()) {
        count(&FULL);
    }
}

/// `SUM` with one thing more.
fn add(key: u64, [kind, held]: [u64; 2]) {
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), key, held, kind, 0), Relaxed);
}

/// Every PC: from now on somebody decides for the sector `sector`, or nobody; `begin` says what is in it.
pub(super) fn begins(sector: u64) {
    KEPT.forget(sector);
}

/// Every PC: the live `object` is in the sector `sector` that begins, and the same everywhere.
pub(super) fn begin(sector: u64, object: Address) {
    if alike::is_on()
        && is_covered(object)
        && let Some(need) = here(object)
    {
        keep(runtime_of(object), sector, need);
    }
}

/// A script that every PC runs (`is_common`), or that of a ship outside, asks what the thing at `object` needs. X4's value it
/// gets for that; None: what this PC has is right, or one of those outside asks and nobody has told yet.
pub(super) fn answer(object: usize, is_common: bool) -> Option<[u64; 2]> {
    let own = Address::new(object);
    if own.is_null() || !alike::is_on() {
        return None;
    }
    let sector = local::sector_key(object);
    if decides(sector) == Decides::Everyone || !is_covered(own) {
        return None;
    }
    let runtime = runtime_of(own);
    let told = KEPT.told(runtime, sector);
    if is_common {
        count(&ASKED);
        add(leave::key_by_all(runtime).unwrap_or(0), told.unwrap_or(Need::NONE).0);
    }
    let Some(told) = told else {
        UNTOLD.fetch_add(is_common.into(), Relaxed);
        due(runtime);
        return if is_common { what_it_has(own).map(|own| own.0) } else { None };
    };
    if here(own) != Some(told) {
        count(&OTHERWISE);
    }
    Some(told.0)
}

/// The station `runtime` is told next, if this PC decides for it and it is another number than was told.
fn due(runtime: u64) {
    let many = DUE_COUNT.load(Relaxed);
    if runtime == 0 || DUE[..many].iter().any(|own| own.get() == runtime) {
        return;
    }
    if let Some(place) = DUE.get(many) {
        place.set(runtime);
        DUE_COUNT.store(many + 1, Relaxed);
    }
}

/// The owner, while an event of the kind `keyword` is raised in its sector that names these things (0: none).
pub(super) fn happens(keyword: u32, things: [u64; VALUES]) {
    if keyword == MONEY_CHANGED && alike::is_on() {
        things.into_iter().for_each(due);
    }
}

/// Every PC after a step, before the events of it are told: the owner tells what is another number now.
pub(super) fn say() {
    if !alike::is_on() {
        return;
    }
    let first = SWEEP.fetch_add(SWEPT, Relaxed);
    let places = (0..SWEPT).map(|at| first.wrapping_add(at) % STATIONS);
    KEPT.some(places).filter(|own| decides(own.1) == Decides::Here).for_each(|own| due(own.0));
    let many = DUE_COUNT.swap(0, Relaxed);
    DUE[..many].iter().for_each(|own| say_one(own.get()));
}

/// See `say`: the thing `runtime`.
fn say_one(runtime: u64) {
    let Some(station) = registry::find(runtime).map(Address::of).filter(|&own| is_covered(own)) else {
        return;
    };
    let sector = local::sector_key(station.value());
    if decides(sector) != Decides::Here {
        return;
    }
    let Some(need) = here(station) else { return };
    if KEPT.told(runtime, sector) == Some(need) {
        return;
    }
    let is_sent = leave::key_told(runtime).is_some_and(|key| {
        news::send_first(core::iter::empty(), |out| {
            out.word(CODE);
            out.long(key);
            need.0.into_iter().for_each(|word| out.long(word));
        })
    });
    count(if is_sent { &SENT } else { &UNSENT });
}

/// Every PC in the same step: so much it needs, for everybody.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (key, need) = (from.long()?, [from.long()?, from.long()?]);
    add(key, need);
    let Some(own) = leave::here(key) else {
        count(&MISSING);
        return Some(&TOLD);
    };
    let sector = local::sector_key(own.value());
    if decides(sector) != Decides::Everyone {
        keep(runtime_of(own), sector, Need(need));
    }
    Some(&TOLD)
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    if !alike::is_on() {
        return;
    }
    for (name, value) in [
        ("sown_bg_asked", &ASKED),
        ("sown_bg_untold", &UNTOLD),
        ("sown_bg_told", &TOLD),
        ("sown_bg_otherwise", &OTHERWISE),
        ("sown_bg_sent", &SENT),
        ("sown_bg_unsent", &UNSENT),
        ("sown_bg_missing", &MISSING),
        ("sown_bg_full", &FULL),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex64("sown_bg_sum", SUM.load(Relaxed));
}
