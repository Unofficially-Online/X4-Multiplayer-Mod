//! EVERY WORD OF EVERY THING OF A SECTOR, FOR A TEST. What an owner tells of a sector is a list written by hand, and so is what
//! two PCs compare before it opens. A number that is in neither was found one at a time, by the game it parted.
//! So a test game writes down what all things of a sector hold, on every PC in the same step, each PC into a file of its own
//! (session/own_snap/words_of.h), and rigs/share-rig/words.py lays them side by side. When:
//! - a sector opens: one step behind it, for only then every PC has given its things their bodies, and `LATER` steps behind
//!   that once more. What is otherwise at first is a gap in what is told; what is so only later grew out of one;
//! - a ship comes over a border into a sector that is everybody's, or was put there: one step behind that, with all in it;
//! - in the steps `AT` says: the sectors players are in that are everybody's, or what `OF` names. So the steps in front of
//!   a parting that comes again can be looked at, and A SECTOR THAT NEVER HAD AN OWNER: what is otherwise there is no gap, but
//!   picture, sound or a word X4 never wrote.
//! - `SPLIT` steps behind the first step the relay found otherwise on two PCs: those same sectors. The relay's news comes to each PC
//!   in a step of its own, so all of them wait for one that lies behind it. A split some steps old has spread: what is named
//!   then is a trace, and `AT`, with the steps before it, is for the game that is played once more.
//! `OF` names sectors and ships: then nothing else is written down as it opens or crosses, and there is room for more steps.
//! A ship by itself is read one block further than a sector: its way points and its model of flight lie behind the agent
//! that steers it, the fourth block from the ship.
//! With each of them go the players, slots 1 to 8, whose numbers belong to no sector.
//! Off but with `SWITCH`; nothing here changes anything in X4's world. Each file stops its step for a moment, so a game with
//! it says nothing about speed, and parts nothing: no step waits longer on one PC than the others wait for it.
//! Not covered: a thing that is made and gone between two of these steps, and what happens while a sector has an owner: there
//! the PCs differ by design.
//! Counters (`PERF_LATEST`): `sown_wd_files`, `sown_wd_bytes`, `sown_wd_none` (nothing was there, or no memory) and
//! `sown_wd_lost` (no room for a wish, or for one file more): the first is the same on every PC. What was asked for and
//! left out says so, too: `sown_wd_owned`, ships whose sector had an owner in that step, and `sown_wd_early`, steps of `AT`
//! before the first sector had one, in which nothing here runs.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::universe;
use x4::{Address, Cell, Row, gate, image, net};

use super::events::count;
use super::{PLAN, leave, local, owner_now, plan, turns};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::perf::pipe_path;
use crate::players::slots::pilot_slots;

/// The switch: so many blocks behind each other are read, a thing's own the first, 1 to 4 (3 reaches the joints of a gun). Not
/// set, or 0: none of this.
const SWITCH: &CStr = c"X4MP_SECTOR_WORDS";
/// So many steps behind the first look at a sector that opened there is another one (`LATER_STEPS`); 0: none.
const LATER: &CStr = c"X4MP_SECTOR_WORDS_LATER";
/// Steps in which sectors are written down without having opened, with commas between them.
const AT: &CStr = c"X4MP_SECTOR_WORDS_AT";
/// The keys, in hex and with commas between them, of the sectors and ships this is about, and nothing else; not set: all that
/// open or cross and, in the steps of `AT`, the sectors players are in that are everybody's.
const OF: &CStr = c"X4MP_SECTOR_WORDS_OF";
/// So many steps behind the first step that was otherwise on two PCs they are written down, too (`SPLIT_STEPS`); 0: never.
const SPLIT: &CStr = c"X4MP_SECTOR_WORDS_SPLIT";
/// See `SPLIT`: longer than the relay's news is under way.
const SPLIT_STEPS: u64 = 60;
/// See `LATER`.
const LATER_STEPS: u64 = 40;
/// Steps `AT` can name.
const STEPS_MAX: usize = 8;
/// Keys `OF` can name.
const KEYS_MAX: usize = 8;
/// Things that wait to be written down.
const WISHES: usize = 96;
/// Ships that go into one file.
const IN_ONE: usize = 8;
/// The files of sectors have the numbers 0 to 39, those of ships 40 to 99.
const SECTORS_MOST: u64 = 40;
/// See `SECTORS_MOST`.
const FILES_MOST: u64 = 100;
/// The bytes of all files of a game, of sectors and of ships, at most: no more is begun behind them.
const BYTES_MOST: [u64; 2] = [768 << 20, 256 << 20];

/// What is to be written down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Wish {
    /// The key of the sector or the ship; 0: this place is free.
    pub(super) key: u64,
    /// The step.
    pub(super) due: u64,
    /// It is a ship.
    pub(super) is_ship: bool,
}

/// See `SWITCH`; 0: off.
static DEEP: AtomicU64 = AtomicU64::new(0);
/// See `LATER`.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// See `AT`; 0: none.
static STEPS: [AtomicU64; STEPS_MAX] = [const { AtomicU64::new(0) }; STEPS_MAX];
/// See `OF`; 0: none.
static NAMED: [AtomicU64; KEYS_MAX] = [const { AtomicU64::new(0) }; KEYS_MAX];
/// See `SPLIT`.
static BEHIND: AtomicU64 = AtomicU64::new(0);
/// The first step otherwise that this PC has heard of; 0: none.
static HEARD: AtomicU64 = AtomicU64::new(0);
/// See `WISHES`.
static WAIT: [Cell<Wish>; WISHES] = [const { Cell::new(Wish { key: 0, due: 0, is_ship: false }) }; WISHES];
/// Files of sectors, and of ships, in this session.
static FILES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Bytes of sectors, and of ships.
static BYTES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// See above.
static NONE: AtomicU64 = AtomicU64::new(0);
static LOST: AtomicU64 = AtomicU64::new(0);
static OWNED: AtomicU64 = AtomicU64::new(0);
static EARLY: AtomicU64 = AtomicU64::new(0);
/// The first step `go` ran behind; 0: it did not yet.
static BEGAN: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    DEEP.store(turns::number(SWITCH).unwrap_or(0).min(4), Relaxed);
    AGAIN.store(turns::number(LATER).unwrap_or(LATER_STEPS), Relaxed);
    BEHIND.store(turns::number(SPLIT).unwrap_or(SPLIT_STEPS), Relaxed);
    let mut text = [0u8; 128];
    let length = net::environment_variable(AT, &mut text) as usize;
    let steps = steps_of(text.get(..length).unwrap_or(&[]));
    STEPS.iter().zip(steps).for_each(|(own, step)| own.store(step, Relaxed));
    let length = net::environment_variable(OF, &mut text) as usize;
    let keys = keys_of(text.get(..length).unwrap_or(&[]));
    NAMED.iter().zip(keys).for_each(|(own, key)| own.store(key, Relaxed));
    WAIT.iter().for_each(|own| own.set(Wish::default()));
    let all = FILES.iter().chain(&BYTES).chain([&HEARD, &NONE, &LOST, &OWNED, &EARLY, &BEGAN]);
    all.for_each(|own| own.store(0, Relaxed));
}

/// The steps in `text`, numbers with commas between them; what is none is left out, 0 behind the last.
pub(super) fn steps_of(text: &[u8]) -> [u64; STEPS_MAX] {
    let mut steps = [0; STEPS_MAX];
    let numbers = text.split(|&byte| byte == b',').filter_map(plan::number).filter(|&step| step != 0);
    steps.iter_mut().zip(numbers).for_each(|(own, step)| *own = step);
    steps
}

/// The key that `text` says in hex.
fn key_of(text: &[u8]) -> Option<u64> {
    let text = core::str::from_utf8(text).ok()?;
    u64::from_str_radix(text.trim(), 16).ok().filter(|&key| key != 0)
}

/// The keys in `text`, in hex with commas between them; what is none is left out, 0 behind the last.
pub(super) fn keys_of(text: &[u8]) -> [u64; KEYS_MAX] {
    let mut keys = [0; KEYS_MAX];
    let named = text.split(|&byte| byte == b',').filter_map(key_of);
    keys.iter_mut().zip(named).for_each(|(own, key)| *own = key);
    keys
}

/// How many of the `steps` lie before the step `first`.
pub(super) fn before(steps: impl Iterator<Item = u64>, first: u64) -> u64 {
    steps.filter(|step| (1..first).contains(step)).count() as u64
}

/// `key` is one of those `named`, or none are.
pub(super) fn is_meant(named: &[u64], key: u64) -> bool {
    named.iter().all(|&own| own == 0) || named.contains(&key)
}

/// See `NAMED`.
fn named() -> [u64; KEYS_MAX] {
    core::array::from_fn(|place| NAMED.get(place).map_or(0, |own| own.load(Relaxed)))
}

/// `OF` names the thing with this `key`, whatever else is written of it.
pub(super) fn is_named(key: u64) -> bool {
    key != 0 && named().contains(&key)
}

/// The switch is on.
fn is_on() -> bool {
    DEEP.load(Relaxed) != 0
}

/// `wish` waits among `all`; false: there is no room.
pub(super) fn wait(all: &[Cell<Wish>], wish: Wish) -> bool {
    let free = all.iter().find(|own| own.get().key == 0);
    free.inspect(|own| own.set(wish)).is_some()
}

/// One of the sectors, or of the ships, among `all` that is due in step `tick`: it waits no longer.
pub(super) fn next(all: &[Cell<Wish>], tick: u64, is_ship: bool) -> Option<u64> {
    let is_due = |own: &Wish| own.key != 0 && own.is_ship == is_ship && own.due <= tick;
    let own = all.iter().find(|own| is_due(&own.get()))?;
    let key = own.get().key;
    own.set(Wish::default());
    Some(key)
}

/// `key` is written down in step `due`.
fn wish(key: u64, due: u64, is_ship: bool) {
    LOST.fetch_add((!wait(&WAIT, Wish { key, due, is_ship })).into(), Relaxed);
}

/// Every PC in the same step: the sector `key` opens.
pub(super) fn opens(key: u64) {
    if !is_on() || !is_meant(&named(), key) {
        return;
    }
    let first = gate::tick() + 1;
    wish(key, first, false);
    let again = AGAIN.load(Relaxed);
    if again != 0 {
        wish(key, first + again, false);
    }
}

/// Every PC in the same step: the ship `key` has crossed a border, or was put.
pub(super) fn crossed(key: u64) {
    if is_on() && is_meant(&named(), key) {
        wish(key, gate::tick() + 1, true);
    }
}

/// The ship `key` is here, and in a sector nobody owns.
fn is_everybodys(key: u64) -> bool {
    leave::here(key).is_some_and(|ship| owner_now(local::sector_key(ship.value())) == 0)
}

/// The players: where each of them is in this PC's memory, 0: nobody sits there.
fn players() -> [u64; PLAYERS_MAX] {
    let world = image::load_global(&universe::global::INSTANCE);
    core::array::from_fn(|place| {
        let own = match place {
            0 if world.is_null() => Address::NULL,
            0 => pilot_slots::set_aside()
                .unwrap_or_else(|| world.offset(universe::PLAYER.offset).load_plain::<Address>()),
            _ => pilot_slots::slot_player(place as u32 + 1),
        };
        own.value() as u64
    })
}

/// All under `keys`, and the players, go into the next file of their kind.
fn write(keys: &[u64], tick: u64, is_ship: bool) {
    let kind = usize::from(is_ship);
    let (own, all) = (&FILES[kind], &BYTES[kind]);
    let (first, most) = if is_ship { (SECTORS_MOST, FILES_MOST) } else { (0, SECTORS_MOST) };
    let number = first + own.load(Relaxed);
    if number >= most || all.load(Relaxed) > BYTES_MOST[kind] {
        count(&LOST);
        return;
    }
    pipe_path::before_lock(); // a pass at work writes what is read here
    let deep = DEEP.load(Relaxed) + u64::from(is_ship); // see `OF`; four at most, own_snap_words_take sees to it
    let bytes = turns::write_words(keys, &players(), tick, number as u32, deep as u32);
    count(own);
    match u64::try_from(bytes) {
        Ok(bytes) if bytes != 0 => all.fetch_add(bytes, Relaxed),
        _ => NONE.fetch_add(1, Relaxed),
    };
}

/// What to do in step `tick` about a first step otherwise, `first`, that is to be looked at `behind` steps later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Split {
    /// Nothing, or not yet.
    Wait,
    /// Now.
    Now,
    /// The news came too late: the other PCs have written theirs.
    Late,
}

/// See `Split`; `heard`: the split this PC knew of before.
pub(super) fn split(first: u64, heard: u64, behind: u64, tick: u64) -> Split {
    if first == 0 || behind == 0 {
        return Split::Wait;
    }
    match (first + behind).cmp(&tick) {
        core::cmp::Ordering::Equal => Split::Now,
        core::cmp::Ordering::Less if first != heard => Split::Late,
        _ => Split::Wait,
    }
}

/// The sectors players are in that are everybody's are due in step `tick`.
fn wish_theirs(tick: u64) {
    let sectors = (0..PLAN.count()).filter_map(|place| PLAN.named(place)).map(|(key, _)| key);
    let theirs = sectors.filter(|&key| view_points::is_player_sector_key(key) && owner_now(key) == 0);
    theirs.for_each(|key| wish(key, tick, false));
}

/// Every PC after step `tick`: what is due is written down.
pub(super) fn go(tick: u64) {
    if !is_on() {
        return;
    }
    if BEGAN.load(Relaxed) == 0 {
        BEGAN.store(tick, Relaxed);
        EARLY.store(before(STEPS.iter().map(|own| own.load(Relaxed)), tick), Relaxed);
    }
    if tick != 0 && STEPS.iter().any(|own| own.load(Relaxed) == tick) {
        let named = named();
        if named.iter().all(|&key| key == 0) {
            wish_theirs(tick);
        }
        let all = named.iter().filter(|&&key| key != 0);
        all.for_each(|&key| wish(key, tick, PLAN.place_of(key).is_none()));
    }
    let behind = BEHIND.load(Relaxed);
    let first = if behind == 0 { 0 } else { turns::first_unlike() };
    match split(first, HEARD.swap(first, Relaxed), behind, tick) {
        Split::Wait => {}
        Split::Now => wish_theirs(tick),
        Split::Late => count(&LOST),
    }
    while let Some(key) = next(&WAIT, tick, false) {
        write(&[key], tick, false);
    }
    let mut ships = core::iter::from_fn(|| next(&WAIT, tick, true)).filter(|&key| {
        let is_so = is_everybodys(key);
        OWNED.fetch_add((!is_so).into(), Relaxed);
        is_so
    });
    loop {
        let mut keys = [0; IN_ONE];
        let there = keys.iter_mut().zip(ships.by_ref()).fold(0, |there, (own, key)| {
            *own = key;
            there + 1
        });
        if there == 0 {
            break;
        }
        write(&keys[..there], tick, true);
    }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_wd_files", FILES.iter().map(|own| own.load(Relaxed)).sum());
    row.u64("sown_wd_bytes", BYTES.iter().map(|own| own.load(Relaxed)).sum());
    row.u64("sown_wd_none", NONE.load(Relaxed)).u64("sown_wd_lost", LOST.load(Relaxed));
    row.u64("sown_wd_owned", OWNED.load(Relaxed)).u64("sown_wd_early", EARLY.load(Relaxed));
}
