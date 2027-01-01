//! HOW A FAR SHIP FLIES AFTER ANOTHER, leg by leg, for the log of a test (check=true). Nothing is done about it.
//! MEASURED (seen-0564-borders-steer): a test's ship in everybody's sector, sent after ships of the sector next door, flew 209.7 m/s
//! in a straight line on both PCs and had speed 0 at once, on PC 2 some 90 steps before PC 1; behind its next order both were
//! alike again. No pilot stood because X4 gave him no way (`no_way`), and `steered` follows near ships: that one was a far one.
//! READING: X4 flies a far ship in legs, straight from where it is to the next point of its way, and works it out in one step of
//! twelve. At the end of a leg it stands until the next one begins. So this log has when each leg of such a ship began, how long
//! it is and where it ends, and where the ship is that it flies after.
//!
//! MEASURED with those lines (seen-0566-borders-legs, share-audit): the leg begins alike, and in the middle of it the ship stands,
//! two of its updates later, on PC 2 alone; the speed of a far ship over the ground is in no bank, so no line said so. READING:
//! X4 makes that speed in each update of the limits of its autopilot, of the ship its formation flies by, and of what lies ahead.
//! So a third line, `p` and its key, has these numbers, and all three come when one of them is another, or when the ship is where
//! its last update had it (`Stood`).
//!
//! For each far ship in a sector that every PC works out, with a ship on its way: three lines whenever a leg begins, or when it
//! stops or goes on. `F` and its key: how often in a row it had no way, 256 more while it waits to be let into another zone; the
//! key of its zone; then the eight numbers of `legs`. `K` and its key: how many points its way has, and 256 for each that is not
//! flown yet; the key of the ship it flies after, the last one on the way; then what the next point is on, X4's marks of that point,
//! until when it holds, x and y of it, z and the last number X4 has there, x and y of the ship it flies after, z and the speed of
//! that one, and its zone. Of two in one number the first is the low half.
//! `p` and its key: whether it stands, and 16 for each ship of the formation it leads; one number of both banks (`legs::kept`);
//! then the numbers of `pace`.
//! The same on every PC: the lines `F` of a step. The ship flown after may be of a sector with an owner; then it lies elsewhere on
//! each PC, and so may the last lines of `K`.
//! `sown_lg_lines`, how many `F`, and `sown_lg_sum`, one number of them all: the same on every PC, or a ship flew otherwise.
//! `sown_lg_over`: such that had no room, here or in the log. `sown_lg_us`: the longest look.
//!
//! AND FOR SHIPS A TEST NAMES, wherever they fly to: `X4MP_LOOK_SHIPS=8738c,bdcc9`, their keys, `SHIPS` at most, the same on every
//! PC. Without a ship on their way the key and the numbers of the one flown after are 0. MEASURED (row 479): a freighter on its
//! way to dock (try6-long-0594, 8738c, 24,341) and a player's ship (try7-yard-0594, bdcc9, from 21,000 on), both far away and in
//! a sector every PC works out, ended their leg elsewhere on each PC, 3.6 km and 93 m apart, and no line said where to.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{
    agent as autopilot, component, flight_point, linear_flight_control_model as linear, navigation_agent,
    pathing_manager, pathing_state,
};
use x4::{Address, Cell, Row, image, lockstep, net, os};

use super::events::count;
use super::onward::Pilot;
use super::pieces::us_since;
use super::{asks, chased, leave, legs, no_way, steered, wings};
use crate::perf::pipe_path;
use crate::perf::v3_register::wake;

/// Ships with a line in one step at most.
const MOST: u64 = 48;
/// Ships there is room for in a session.
const ROOM: usize = 4096;
/// A far ship was worked out in this step or the last one: so many seconds ago at most.
const NEW: f64 = 0.075;
/// The random word's domain of `SUM`, "X4LPRSUE".
const DOMAIN: u64 = 0x5834_4c50_5253_5545;
/// The lines' letters.
const LEG: u8 = b'F';
const WAY: u8 = b'K';
/// In an Agent: it waits to be let into another zone (u8).
const WAITS: usize = 0xf7a;
/// In a point of a way: what it is on, until when it holds, and the last number (its marks: `steered::MARKS`).
const ON: usize = 0x10;
const UNTIL: usize = 0x80;
const LAST: usize = 0x8c;
/// In a bank: the speed ahead,
const AHEAD: usize = 0x48;
/// and the number of the ship's flight model.
const MODEL: usize = 0xc8;
/// The line of what its speed is made of.
const PACE: u8 = b'p';
/// In an Agent, what X4's far flight makes the speed of (READING, 0xeb27c0): how it gains and loses speed and its third limit,
const GAINS: usize = 0x340;
/// how fast it may fly,
const LIMIT: usize = 0x364;
/// from where on it brakes, its marks behind that, and how fast a formation may.
const BRAKES: usize = 0x4c8;

/// TESTS ONLY: the keys of ships that have their lines wherever they fly to.
const SWITCH: &CStr = c"X4MP_LOOK_SHIPS";
/// So many of them at most.
const SHIPS: usize = 4;
/// See `SWITCH`; 0: none.
static KEYS: [AtomicU64; SHIPS] = [const { AtomicU64::new(0) }; SHIPS];

/// The first keys in `text`, with commas between them; 0: none, or no key.
pub(super) fn keys_in(text: &[u8]) -> [u64; SHIPS] {
    let key =
        |part: &[u8]| core::str::from_utf8(part).ok().and_then(|part| u64::from_str_radix(part, 16).ok());
    let mut keys = [0; SHIPS];
    for (own, part) in keys.iter_mut().zip(text.split(|&letter| letter == b',')) {
        *own = key(part).unwrap_or(0);
    }
    keys
}

/// The ship of `agent` is one of those a test names.
fn is_named(agent: Address) -> bool {
    if KEYS[0].load(Relaxed) == 0 {
        return false;
    }
    let own = key(agent.offset(navigation_agent::COMPONENT).load_plain::<Address>());
    own != 0 && KEYS.iter().any(|key| key.load(Relaxed) == own)
}

/// What each ship's last line was of, by its key.
pub(super) struct Lines<const N: usize>([Cell<(u64, u64)>; N]);

impl<const N: usize> Lines<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0)) }; N])
    }

    /// `mark` is not that of the last line of the ship with `key`, and is from now on. None: there is no room for one more ship.
    pub(super) fn is_new(&self, key: u64, mark: u64) -> Option<bool> {
        let first = lockstep::mix(key) as usize % N;
        let mut places = (0..N).map(|i| &self.0[(first + i) % N]);
        let own = places.find(|own| [0, key].contains(&own.get().0))?;
        let is_new = own.get() != (key, mark);
        own.set((key, mark));
        Some(is_new)
    }

    /// Another session begins.
    fn forget(&self) {
        self.0.iter().for_each(|own| own.set((0, 0)));
    }
}

/// Where each ship was at its last full update, and whether it had been there at the one before: by its key the time of that
/// update, the place, and the answer.
pub(super) struct Stood<const N: usize>([Cell<[u64; 4]>; N]);

impl<const N: usize> Stood<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new([0; 4]) }; N])
    }

    /// The ship with `key` is at `place` behind its full update of `time`; whether that one left it where it was. The same update
    /// asked for twice has one answer. A ship seen for the first time, or without room here, does not stand.
    pub(super) fn is_standing(&self, key: u64, time: u64, place: u64) -> bool {
        let first = lockstep::mix(key) as usize % N;
        let mut places = (0..N).map(|i| &self.0[(first + i) % N]);
        let Some(own) = places.find(|own| [0, key].contains(&own.get()[0])) else { return false };
        let [known, before, was, stood] = own.get();
        if known == key && before == time {
            return stood != 0;
        }
        let stands = known == key && was == place;
        own.set([key, time, place, stands.into()]);
        stands
    }

    /// Another session begins.
    fn forget(&self) {
        self.0.iter().for_each(|own| own.set([0; 4]));
    }
}

/// This session's.
static STOOD: Stood<ROOM> = Stood::new();
/// This session's.
static LINES: Lines<ROOM> = Lines::new();
/// See `sown_lg_lines`,
static ALL: AtomicU64 = AtomicU64::new(0);
/// `sown_lg_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_lg_over`
static OVER: AtomicU64 = AtomicU64::new(0);
/// and `sown_lg_us`.
static LOOK_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LINES.forget();
    STOOD.forget();
    let mut text = [0u8; 80];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    for (own, key) in KEYS.iter().zip(keys_in(text.get(..length).unwrap_or_default())) {
        own.store(key, Relaxed);
    }
    [&ALL, &SUM, &OVER, &LOOK_US].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_lg_lines", ALL.load(Relaxed));
    row.hex_u64("sown_lg_sum", SUM.load(Relaxed));
    row.u64("sown_lg_over", OVER.load(Relaxed));
    row.u64("sown_lg_us", LOOK_US.load(Relaxed));
}

/// Every PC after step `tick`, on the frame thread. Only in a test, for all Agents are gone through.
pub(super) fn go(tick: u64) {
    let manager = if asks::wanted() { wings::manager() } else { Address::NULL };
    if manager.is_null() {
        return;
    }
    let from = os::performance_counter();
    pipe_path::before_lock(); // a pass at work writes what is read here
    let now = manager.offset(pathing_manager::PASS_TIME).load_plain::<f64>();
    let far = image::address(linear::global::VTABLE.rva);
    let mut told = 0;
    wake::each_agent(manager, |agent| {
        if agent.is_null() {
            return;
        }
        let model = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
        // Most are not of this step: asked first.
        let is_far = !model.is_null() && model.load_plain::<Address>() == far;
        if is_far
            && now - model.offset(linear::proposed::LAST_STEP).load_plain::<f64>() < NEW
            && wings::side_of(agent) == 0
            && let Some(goal) = chased::goal_of(agent).or_else(|| is_named(agent).then_some(Address::NULL))
        {
            told += u64::from(told < MOST && tell(tick, agent, model, goal));
        }
    });
    LOOK_US.fetch_max(us_since(from), Relaxed);
}

/// The lines of the ship of `agent`, which flies after `goal`, NULL: after none, if a leg began or it stopped or went on; whether
/// they were told.
fn tell(tick: u64, agent: Address, model: Address, goal: Address) -> bool {
    let ship = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    let Some((pilot, _)) = Some(ship).filter(|ship| !ship.is_null()).and_then(Pilot::any) else {
        return false;
    };
    let words = legs::words(pilot.bank(), model);
    let [place, z_ahead, time, ..] = words;
    let stands = STOOD.is_standing(key(ship), time, lockstep::mix(place) ^ (z_ahead & 0xffff_ffff));
    let pace = pace(agent);
    let mark = lockstep::mix(mark(&words) ^ made_of(&pace, stands));
    let Some(is_new) = LINES.is_new(key(ship), mark) else {
        count(&OVER);
        return false;
    };
    if !is_new {
        return false;
    }
    let waits = u32::from(agent.offset(WAITS).load_plain::<u8>() != 0) << 8;
    let own = no_way::times(agent) + waits;
    asks::of_words(LEG, key(ship), own, key(over(ship)), words, asks::NAMED);
    let [way, more] = chased::LISTS.map(|list| chased::targets(agent.offset(list)).count() as u32);
    asks::of_words(WAY, key(ship), way + (more << 8), key(goal), ends(agent, goal), asks::NAMED);
    let led = wings::members(agent.offset(autopilot::proposed::LED_GROUP).load_plain()).len() as u32;
    let both = legs::kept(agent, pilot.bank());
    asks::of_words(PACE, key(ship), u32::from(stands) + (led << 4), both, pace, asks::NAMED);
    count(&ALL);
    let one = words.into_iter().fold(key(ship), |sum, word| lockstep::mix(sum ^ word));
    SUM.fetch_add(lockstep::seed(DOMAIN, tick, one, 0, 0, 0), Relaxed);
    true
}

/// What makes a line another one, of the numbers of `legs`: when the leg began, how long it is, where it began, and whether the
/// ship flies.
pub(super) fn mark(words: &[u64; asks::NAMED]) -> u64 {
    let [_, z_ahead, _, _, turns_length, began, from, _] = *words;
    let flies = u64::from(z_ahead >> 32 << 33 != 0); // without its sign
    [turns_length >> 32, began, from, flies].into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own))
}

/// What else makes a line another one: the numbers of `pace` a ship keeps as long as nothing happens to it, and whether it
/// `stands`.
pub(super) fn made_of(pace: &[u64; asks::NAMED], stands: bool) -> u64 {
    pace.iter().fold(u64::from(stands), |sum, own| lockstep::mix(sum ^ own))
}

/// See the head, `p`: how it gains and loses speed; its third limit and how fast it may fly; from where on it brakes and its
/// marks; how fast a formation may; the ship its formation flies by; the model's number in both banks.
pub(super) fn pace(agent: Address) -> [u64; asks::NAMED] {
    let of = |at: usize| u64::from(agent.offset(at).load_plain::<u32>());
    let leader = wings::members(agent.offset(navigation_agent::FORMATION).load_plain()).first();
    let leader = leader.map(|own| own.offset(navigation_agent::COMPONENT).load_plain::<Address>());
    let banks = agent.offset(navigation_agent::STATE_BANKS);
    let model = |bank: usize| {
        u64::from(banks.offset(bank * pathing_state::BANK_SIZE as usize + MODEL).load_plain::<u32>())
    };
    [
        two(of(GAINS), of(GAINS + 4)),
        two(of(GAINS + 8), of(LIMIT)),
        two(of(BRAKES), of(BRAKES + 8)),
        of(BRAKES + 16),
        leader.map_or(0, key),
        two(u64::from(model(0) != 0), u64::from(model(1) != 0)),
        0,
        0,
    ]
}

/// See the head: the numbers of `K`.
fn ends(agent: Address, goal: Address) -> [u64; asks::NAMED] {
    let point = agent.offset(navigation_agent::PATH_FIRST).load_plain::<Address>();
    let is_none = chased::targets(agent.offset(navigation_agent::PATH_FIRST)).next().is_none();
    let of = |at: usize| if is_none { 0 } else { point.offset(at).load_plain::<u64>() };
    let place = flight_point::proposed::DATA as usize;
    let bank = Some(goal).filter(|goal| !goal.is_null()).and_then(Pilot::any).map(|(pilot, _)| pilot.bank());
    let there = |at: usize| bank.map_or(0, |bank| bank.offset(at).load_plain::<u64>());
    [
        leave::key_of(of(ON)).unwrap_or(0),
        steered::marks(of(steered::MARKS)),
        of(UNTIL),
        of(place),
        two(of(place + 8), of(LAST - 4) >> 32),
        there(0),
        two(there(8), there(AHEAD)),
        if goal.is_null() { 0 } else { key(over(goal)) },
    ]
}

/// The low halves of both, the first one's below.
pub(super) const fn two(low: u64, high: u64) -> u64 {
    low & 0xffff_ffff | high << 32
}

/// What the live `object` hangs on; null: nothing.
fn over(object: Address) -> Address {
    object.offset(component::PARENT.offset).load_plain::<Address>()
}

/// The portable key of `object`; 0: it is null, or has none.
fn key(object: Address) -> u64 {
    if object.is_null() {
        return 0;
    }
    leave::key_of(object.offset(component::RUNTIME_ID.offset).load_plain()).unwrap_or(0)
}
