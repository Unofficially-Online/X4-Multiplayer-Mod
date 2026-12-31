//! WHAT STEERS A SHIP OTHERWISE ON ONE PC, for the log of a test (check=true). Nothing is done about it.
//! MEASURED (test-meets-0517, test-meets-0519) why: in a sector all PCs work out, a ship near a player was alike to the last bit in
//! one look of the step check and flew otherwise in the next, 64 steps later, with no put, crossing or order between; and
//! another one was put alike seven times and otherwise in each look behind it. All that a look or a row has of it was alike before.
//! So something no look compares steers it, or it is a word that nobody has named yet.
//! Every PC keeps for the last `STEPS` steps, of `SHIPS` near ships in sectors all of them work out, in the order of
//! their keys (`chosen`: with more there, the first half of them and the last), one byte of each of four numbers: how it flies (the bank that is read), what is around it (`anew`: the list of what
//! it gives way to, what its probe hit), what it is to do (the parameters of its autopilot and the points of both its paths), and
//! its flight model. And one byte for each eight words of the autopilot, and for each two of X4's steering model, of all these
//! ships together. A single ship that is otherwise in a single word has one byte in one of the first four, which says who and in
//! what step, and one in the last two, which says where.
//! That goes into the log when a step check or a look has found a ship otherwise (`wants`), and only then: the lines `` ` `` and the
//! step in hexadecimal, `EACH` steps in one, then which of the nine (`KINDS`), a number of the list of ships, and 64 bytes, the
//! lowest of the first number first. The last three are what pushes each ship (`thrust`).
//! The line `` ` `` without a step says who is in the list, and where, each time it changes.
//! Addresses count as one, runtime IDs as the keys of their objects, and the sign of a zero not at all. A far ship is not here,
//! nor one a player flies (`legs`, `stepped`).
//! WHAT IS EACH PC'S OWN IS LEFT OUT (`kind_of`). MEASURED (shipped70-watch, 0570, both logs), before it was: behind three openings
//! 193 of 329 ships had another number in what they do or how they fly, in a game that stayed in step. READING, why: a runtime ID
//! of these games is a small number, and it went in as it was (`said` takes what is below 2^25 for a count), though a thing made
//! under an owner has another one on each PC; a path without a point was told apart by whether it ever had room for one; the time
//! of a probe that is off, or is over, says nothing, for that probe looks when the ship is steered next (own_snap/sums.h).
//! What each of them gives way to goes with these lines (`gives_way`).
//! AND SO DO THE STEPS AROUND AN OPENING, where nothing was found otherwise, too (`shows`): there X4 makes these lists out of what
//! the radars were told (`radars::never`), and a game in which that parted nobody would say nothing of it.
//! `sown_vw_ships` is how many there were at the last list, `sown_vw_told` the steps that went into the log: the same on every PC.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{
    component, linear_flight_control_model as linear, navigation_agent, navigation_probe, pathing_state,
    steering_flight_control_model as steering,
};
use x4::{Address, Cell, Row, gate, image, lockstep, os};

use super::asks::{self, NAMED};
use super::onward::Pilot;
use super::pieces::us_since;
use super::{ahead, anew, gives_way, leave, local, stepped, thrust, wings};
use crate::perf::pipe_path;
use crate::perf::v3_register::wake;

/// So many ships have a byte each.
pub(super) const SHIPS: usize = 64;
/// The numbers of a ship here, a byte of each in a line;
const OWN: usize = 4;
/// the lines of a step: those, two with a byte a part, and what `thrust` has of each ship.
const KINDS: usize = OWN + 2 + thrust::KINDS;
/// The steps that are kept.
const STEPS: usize = 256;
/// From one look for the ships that are near to the next, in steps.
const LIST_EVERY: u64 = 16;
/// So many kept steps go into the log in one step.
const EACH: u64 = 4;
/// So many steps before the first that is asked for are of interest, too: the step check sees such a ship in one of 64.
const BEFORE: u64 = 64;
/// Of the steps around an opening so many before it go into the log, and so many behind it: the radars look for the first time half
/// a second behind it, that is up to 35 steps.
const AROUND: [u64; 2] = [8, 40];
const _: () = assert!(AROUND[0] + AROUND[1] < STEPS as u64);
/// The letter of the lines.
pub(super) const LETTER: u8 = b'`';
/// Words of an Agent, without its padding.
const AGENT: usize = navigation_agent::proposed::PADDING / 8;
/// Words of the steering model.
const MODEL: usize = steering::proposed::SIZE as usize / 8;
/// Words of the Agent that have one byte,
const PER_BYTE: usize = 8;
/// and of the model.
const PER_MODEL_BYTE: usize = 2;
const _: () = assert!(AGENT.div_ceil(PER_BYTE) <= SHIPS && MODEL.div_ceil(PER_MODEL_BYTE) <= SHIPS);
/// What the Agent has twice, one for each of X4's two banks: where, and the bytes of one.
const TWICE: [(usize, usize); 3] = [
    (navigation_agent::STATE_BANKS, pathing_state::BANK_SIZE as usize),
    (navigation_agent::FORMATION_BANKS, 0x60),
    (navigation_agent::TRANSITIONS, 0x10),
];
/// Runtime IDs of an Agent, two in a row each: what its probe hit last, and in each bank the places the ship's own is told by.
const NAMES: [usize; 3] = [
    navigation_agent::DOCK_IDS,
    navigation_agent::STATE_BANKS + pathing_state::REFERENCES,
    navigation_agent::STATE_BANKS + pathing_state::BANK_SIZE as usize + pathing_state::REFERENCES,
];
/// X4's vectors of an Agent, three addresses each: the points of its two paths, which are read by themselves.
const PATHS: [usize; 2] = [navigation_agent::PATH_FIRST, navigation_agent::PATH_PENDING];
/// Bytes of a point of a path, and points one has at most.
const POINT: (usize, usize) = (navigation_agent::proposed::PATH_ENTRY_SIZE as usize, 256);

/// A step that is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Kept {
    /// Which; 0: none.
    tick: u64,
    /// The number of the list of ships it is of.
    list: u64,
    /// The lines.
    bytes: [[u64; NAMED]; KINDS],
}

impl Kept {
    /// None.
    const NONE: Self = Self { tick: 0, list: 0, bytes: [[0; NAMED]; KINDS] };
}

/// The last steps.
static KEPT: [Cell<Kept>; STEPS] = [const { Cell::new(Kept::NONE) }; STEPS];
/// The keys of the ships, in their order, 0 behind the last one,
static KEYS: Cell<[u64; SHIPS]> = Cell::new([0; SHIPS]);
/// and one number of them.
static LIST: Cell<u64> = Cell::new(0);
/// The steps that are to go into the log: the first that has not, and the last.
static WANTED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The last step that went there.
static WROTE: AtomicU64 = AtomicU64::new(0);

/// Near ships at the last list,
static THERE: AtomicU64 = AtomicU64::new(0);
/// steps in the log: both the same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and the longest step of this PC here, in microseconds.
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.iter().for_each(|own| own.set(Kept::NONE));
    KEYS.set([0; SHIPS]);
    LIST.set(0);
    [&WANTED[0], &WANTED[1], &WROTE, &THERE, &TOLD, &MAX_US]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Each PC's own but for the first two.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_vw_ships", THERE.load(Relaxed));
    row.u64("sown_vw_told", TOLD.load(Relaxed));
    row.u64("sown_vw_us", MAX_US.load(Relaxed));
}

/// A ship was otherwise in the steps from `from` to `to`: they go into the log, with some before them, as far as they are kept.
pub(super) fn wants(from: u64, to: u64) {
    more([from.saturating_sub(BEFORE), to]);
}

/// Every PC in the step `opened`, in which a sector opens: the steps `AROUND` it go into the log.
pub(super) fn shows(opened: u64) {
    more([opened.saturating_sub(AROUND[0]), opened + AROUND[1]]);
}

/// The steps from the first to the last of `steps` go into the log, with those that wait for it.
fn more(steps: [u64; 2]) {
    let waiting = [&WANTED[0], &WANTED[1]].map(|own| own.load(Relaxed));
    let [first, last] = joined(waiting, steps, WROTE.load(Relaxed));
    WANTED[0].store(first, Relaxed);
    WANTED[1].store(last, Relaxed);
}

/// Every PC in the same step: a sector is put for the second time or more, for the look behind a put found a ship otherwise. Only
/// the owner's PC knows which. The steps since that put.
pub(super) fn put_in_vain() {
    let tick = gate::tick();
    wants(tick.saturating_sub(BEFORE), tick);
}

/// The steps of `waiting` and of `more` in one, without those up to `wrote`. The first is behind the last: there are none.
pub(super) fn joined(waiting: [u64; 2], more: [u64; 2], wrote: u64) -> [u64; 2] {
    let is_waiting = waiting[0] <= waiting[1] && waiting[1] > wrote;
    let first = if is_waiting { waiting[0].min(more[0]) } else { more[0] };
    [first.max(wrote + 1), if is_waiting { waiting[1].max(more[1]) } else { more[1] }]
}

/// Every PC after step `tick`.
pub(super) fn go(tick: u64) {
    if !asks::wanted() {
        return;
    }
    let from = os::performance_counter();
    if tick.is_multiple_of(LIST_EVERY) {
        list();
    }
    if KEYS.get()[0] != 0 {
        pipe_path::before_lock(); // a pass at work writes what is read here
        KEPT[tick as usize % STEPS].set(read(tick));
        gives_way::go(tick);
    }
    tell(tick);
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// `key` goes to its place among `keys`, which are in their order, 0 behind the last. The highest falls out when all are taken.
pub(super) fn put<const N: usize>(keys: &mut [u64; N], key: u64) {
    let at = keys.partition_point(|&own| own != 0 && own < key);
    if keys.get(at).is_some_and(|&own| own != key) {
        keys[at..].rotate_right(1);
        keys[at] = key;
    }
}

/// The key of the ship of `agent`, if it is a near one with nobody at the helm in a sector that all PCs work out.
pub(super) fn near(agent: Address) -> Option<u64> {
    let load = |at: Address| Some(at.load_plain::<Address>()).filter(|own| !own.is_null());
    let model = load(agent.offset(navigation_agent::FLIGHT_MODEL))?;
    if load(model)? == image::address(linear::global::VTABLE.rva) {
        return None; // most of them: asked first
    }
    let ship = load(agent.offset(navigation_agent::COMPONENT))?;
    Pilot::of(ship).filter(|pilot| pilot.agent == agent)?;
    stepped::is_everybodys(local::sector_key(ship.value())).then_some(())?;
    leave::key_of(ship.offset(component::RUNTIME_ID.offset).load_plain())
}

/// Which of the near ships `keys`, 0 behind the last, have a byte each: with more than there is room for, half of them from the
/// front and half from the back. Ships made in the game have the highest keys, and a test's own ships are such. MEASURED
/// (seen-0562-borders-why, 0562): of thirty of these none was among the first 64, and one of them was the ship in question.
pub(super) fn chosen(keys: &[u64; gives_way::FOLLOWED]) -> [u64; SHIPS] {
    let there = keys.iter().take_while(|&&key| key != 0).count();
    let behind = there.saturating_sub(SHIPS);
    core::array::from_fn(|at| keys[if at < SHIPS / 2 { at } else { at + behind }])
}

/// Which ships are near now.
fn list() {
    let manager = wings::manager();
    if manager.is_null() {
        return;
    }
    let (mut keys, mut there) = ([0; gives_way::FOLLOWED], 0);
    wake::each_agent(manager, |agent| {
        if let Some(key) = Some(agent).filter(|agent| !agent.is_null()).and_then(near) {
            put(&mut keys, key);
            there += 1;
        }
    });
    THERE.store(there, Relaxed);
    gives_way::follows(&keys);
    let keys = chosen(&keys);
    if keys == KEYS.get() {
        return;
    }
    KEYS.set(keys);
    LIST.set(keys.into_iter().fold(1, |sum, key| lockstep::mix(sum ^ key)));
    for (at, key) in (0..).zip(keys.into_iter().take_while(|&key| key != 0)) {
        asks::listed(LETTER, key, at);
    }
}

/// How the ships are behind step `tick`.
fn read(tick: u64) -> Kept {
    let mut parts = [[0u64; SHIPS]; 2];
    let mut ships = [[0u64; SHIPS]; OWN];
    let mut pushes = [[0u64; SHIPS]; thrust::KINDS];
    for (at, key) in KEYS.get().into_iter().take_while(|&key| key != 0).enumerate() {
        let Some(ship) = leave::here(key) else { continue };
        for (own, number) in pushes.iter_mut().zip(thrust::numbers(tick, at, key, ship)) {
            own[at] = number;
        }
        let Some(pilot) = Pilot::of(ship) else { continue };
        for (own, number) in ships.iter_mut().zip(numbers(&pilot, &mut parts)) {
            own[at] = number;
        }
    }
    let [flies, sees, does, model] = ships.map(|own| bytes(&own));
    let [agent, steers] = parts.map(|own| bytes(&own));
    let [engines, waits, stores] = pushes.map(|own| bytes(&own));
    let bytes = [flies, sees, does, model, agent, steers, engines, waits, stores];
    Kept { tick, list: LIST.get(), bytes }
}

/// The lowest byte of each of `numbers`, the first is the lowest of the first eight.
pub(super) fn bytes(numbers: &[u64; SHIPS]) -> [u64; NAMED] {
    let one = |of: usize| u64::from_le_bytes(core::array::from_fn(|own| numbers[8 * of + own] as u8));
    core::array::from_fn(one)
}

/// What a word of an Agent is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Word {
    /// The same on every PC, as `said` has it.
    Said,
    /// A runtime ID: the key of its object.
    Name,
    /// The time its probe is due.
    Due,
    /// Each PC's own.
    Own,
}

/// What the word at `at` of an Agent is.
pub(super) fn kind_of(at: usize) -> Word {
    let is_in = |from: usize, bytes: usize| (from..from + bytes).contains(&at);
    if NAMES.into_iter().any(|from| is_in(from, 16)) {
        return Word::Name;
    }
    if is_in(navigation_agent::TRANSITIONS, 0x20) {
        // The space it is on its way into, and behind it how many more there are (`onward::SPACES`).
        return if (at - navigation_agent::TRANSITIONS).is_multiple_of(16) { Word::Name } else { Word::Own };
    }
    match at {
        navigation_agent::proposed::PROBE_DUE => Word::Due,
        _ if PATHS.into_iter().any(|from| is_in(from, 24)) => Word::Own,
        _ => Word::Said,
    }
}

/// The time `due` of a probe as every PC has it: 0 when it is off (`is_on`), or when that time is over at `now`.
pub(super) fn due_told(due: f64, is_on: bool, now: Option<f64>) -> u64 {
    if is_on && now.is_none_or(|now| due > now) { due.to_bits() } else { 0 }
}

/// The word that belongs at `at` of `agent`, whose bank `which` is read, as every PC has it.
fn word_of(agent: Address, at: usize, which: usize) -> u64 {
    let word = agent.offset(turned(at, which)).load_plain::<u64>();
    match kind_of(at) {
        Word::Said => said(word, leave::key_of),
        Word::Name => name_of(word),
        Word::Due => {
            let probe = agent.offset(navigation_agent::proposed::PROBE);
            let is_on = probe.offset(navigation_probe::ENABLED).load_plain::<u8>() != 0;
            due_told(f64::from_bits(word), is_on, ahead::now())
        }
        Word::Own => 0,
    }
}

/// The runtime ID `word` as every PC has it: the key of its object, also of one that was made under an owner; 1: it has none.
fn name_of(word: u64) -> u64 {
    if word == 0 { 0 } else { leave::key_told(word).unwrap_or(1) }
}

/// How many steps `each` takes for all words of an Agent.
pub(super) const TURNS: usize = AGENT.div_ceil(SHIPS);

/// Every word of the autopilot of `pilot` by itself, `SHIPS` of them a turn: those of `turn` are added to `all`.
pub(super) fn each(pilot: &Pilot, turn: usize, all: &mut [u64; SHIPS]) {
    let which = usize::from(pilot.bank() != pilot.agent.offset(navigation_agent::STATE_BANKS));
    for (n, sum) in (SHIPS * turn..AGENT).zip(all) {
        add(sum, word_of(pilot.agent, 8 * n, which));
    }
}

/// The four numbers of a ship; the parts of its autopilot and its model are added to `parts`.
pub(super) fn numbers(pilot: &Pilot, parts: &mut [[u64; SHIPS]; 2]) -> [u64; OWN] {
    let agent = pilot.agent;
    let which = usize::from(pilot.bank() != agent.offset(navigation_agent::STATE_BANKS));
    let [mut flies, mut does] = [1; 2];
    let read_bank = TWICE[0].0..TWICE[0].0 + TWICE[0].1;
    for n in 0..AGENT {
        let own = word_of(agent, 8 * n, which);
        add(&mut parts[0][n / PER_BYTE], own);
        if read_bank.contains(&(8 * n)) {
            add(&mut flies, own);
        } else if 8 * n < navigation_agent::PATH_FIRST {
            add(&mut does, own);
        }
    }
    PATHS.into_iter().for_each(|at| add(&mut does, points(agent.offset(at))));
    let sees = anew::sees(agent).into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own));
    let model = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
    let kind = model.load_plain::<Address>();
    let mut steers = image::rva900_of(kind) as u64;
    if kind == image::address(steering::global::VTABLE.rva) {
        for n in 0..MODEL {
            let own = said(model.offset(8 * n).load_plain::<u64>(), leave::key_of);
            add(&mut parts[1][n / PER_MODEL_BYTE], own);
            add(&mut steers, own);
        }
        add(&mut steers, points(model.offset(steering::PATH)));
    }
    [flies, sees, does, steers]
}

/// One more word for `sum`.
fn add(sum: &mut u64, word: u64) {
    *sum = lockstep::mix(*sum ^ word);
}

/// Where the Agent has what belongs at `at` when bank `which` is read and that one comes first.
pub(super) fn turned(at: usize, which: usize) -> usize {
    let own = TWICE.into_iter().find(|&(from, one)| (from..from + 2 * one).contains(&at));
    match own.filter(|_| which == 1) {
        Some((from, one)) if at < from + one => at + one,
        Some((_, one)) => at - one,
        None => at,
    }
}

/// `word` as every PC has it: an address is 1, a runtime ID the key of its object, and a zero has no sign.
pub(super) fn said(word: u64, key_of: impl Fn(u64) -> Option<u64>) -> u64 {
    let half = |own: u32| u64::from(if own == 1 << 31 { 0 } else { own });
    let word = half(word as u32) | half((word >> 32) as u32) << 32;
    if word >> 48 != 0 || word >> 25 == 0 {
        return word; // two numbers, or a small one
    }
    key_of(word).unwrap_or(if word >> 32 == 0 { word } else { 1 })
}

/// The word of a way's point at which its marks are, without the byte X4 leaves as it was (`flight_point`'s `DATA`: another one on
/// each PC). MEASURED (join70-friend, 0570): 1,883 lines `K` were unlike by it alone, and no ship flew otherwise. That 9,726 lines
/// of first steps were unlike for the same reason is READING: they have the points in a sum.
pub(super) const fn marks(word: u64) -> u64 {
    word & (u64::MAX >> 8)
}
/// Where in a point they are.
pub(super) const MARKS: usize = 0x78;

/// One number of the points in X4's vector at `at`; 0: there is none, whether it has room for some or not.
fn points(at: Address) -> u64 {
    let [from, to] = at.load_plain::<[usize; 2]>();
    let bytes = to.wrapping_sub(from);
    if from == 0 || bytes == 0 || !bytes.is_multiple_of(POINT.0) || bytes > POINT.0 * POINT.1 {
        return 0;
    }
    let word = |n: usize| {
        let own = Address::new(from + 8 * n).load_plain::<u64>();
        if 8 * n % POINT.0 == MARKS {
            said(marks(own), leave::key_of)
        } else {
            in_point(own, leave::key_told)
        }
    };
    (0..bytes / 8).map(word).fold(1, |sum, own| lockstep::mix(sum ^ own))
}

/// The `word` of a point as every PC has it. A number from 2^16 to 2^25 is a runtime ID there: of an object without a key it is 1.
pub(super) fn in_point(word: u64, key_of: impl Fn(u64) -> Option<u64>) -> u64 {
    if (1 << 16..1 << 25).contains(&word) { key_of(word).unwrap_or(1) } else { said(word, key_of) }
}

/// Some of the steps that are to go into the log do, behind step `tick`.
fn tell(tick: u64) {
    let [first, last] = [&WANTED[0], &WANTED[1]].map(|own| own.load(Relaxed));
    let Some(steps) = due([first, last], tick) else { return };
    for step in steps[0]..=steps[1] {
        let kept = KEPT[step as usize % STEPS].get();
        if kept.tick != step {
            continue; // there was no near ship then
        }
        TOLD.fetch_add(1, Relaxed);
        for (kind, bytes) in (0..).zip(kept.bytes) {
            asks::of_words(LETTER, step, kind, kept.list, bytes, NAMED);
        }
        gives_way::tell(step);
    }
    WANTED[0].store(steps[1] + 1, Relaxed);
    WROTE.store(steps[1], Relaxed);
}

/// The first and the last step that go into the log behind step `tick`, of those from `first` to `last`. None: there are none.
pub(super) fn due([first, last]: [u64; 2], tick: u64) -> Option<[u64; 2]> {
    let first = first.max((tick + 1).saturating_sub(STEPS as u64)).max(1);
    let last = last.min(tick).min(first + EACH - 1);
    (first <= last).then_some([first, last])
}

/// What C asks (diagnostics/lua/motion_digest_lua.h).
mod to_c {
    x4::c_api_function! { [] x4sown steered_wants(from: u64, to: u64) = super::wants(from, to) }
}
