//! WHAT TURNS FOR EVER STANDS ALIKE EVERYWHERE, whenever a PC has built it. A radar dish has one state that follows itself, and
//! X4 lets it begin somewhere in it, so that not all dishes stand alike: so far before the moment it is made, by a number
//! drawn from its ID (0x11691e0). Such a part is made anew when somebody comes near, and by the rule `near` that is another
//! moment on each PC: the dish of one factory stood turned otherwise on two PCs for as long as both had it, and its shape,
//! which ships fly around and hit, had it so, too. MEASURED (test-meets, kits 0524, 0525 and 0530): behind an opening 12 to 21 of
//! 64 groups of bodies in the sector were unlike, and 11 of the bodies found were such dishes, each with another angle. In
//! 0525 and 0530 one ship there flew otherwise 1,362 and 655 steps behind the opening; that it was by a dish is INFERENCE.
//!
//! Now the moment such a state begins at is one of a row that is the same on every PC for the whole game: the state's length apart,
//! and moved by a part of it that comes from the ID, as X4 has it. X4 takes the last one before now. So where the dish stands
//! hangs on the game's time and on which dish it is, and not on when it was made. X4 makes these parts while a save loads, too, so
//! this stands before the load (`arm`, with presentation/render/anim_clock, whose rule lets each round begin where the last one
//! ended). Who joins later has them alike, too. The part's file is loaded by then (anim_load), so the length is the same.
//!
//! WHAT X4 BEGINS AT ITS BEGINNING, and repeats, stood otherwise, too, and by far more: such a state began when the part was made.
//! MEASURED (r49b-0546f, step 1,189): behind an opening 18 modules of two trade stations stood otherwise on the two PCs, all that
//! their inner ring carries round, 667 seconds a turn; in tbr-stand-0540-a's sector the groups of bodies that were unlike are
//! those same ones, but for two or three. Such states begin in the same row now, all at its first moment and not each by its ID:
//! as X4 has them that all came with one load.
//!
//! WHAT AN EVENT BEGINS, and then repeats itself: a factory's parts are made at rest, and X4 says `activate` to them when it
//! works (READING). So they turn from that moment on, which is long ago on a PC that had the station and now on one that builds it.
//! MEASURED (r49b-0546f, 1,134 and 1,158, r49-0545f, r55-0545f): behind an opening five factories of hull parts were the only
//! ones of 502 things there whose solid parts stood otherwise. The moment itself is told by nobody. So behind an opening, in the
//! step in which every PC poses all bodies there anew (`poses`), what repeats itself and is not in the row is put there, on
//! every PC (`behind`); not again, for it is in the row from then on. BUT NOT WHERE A PLAYER LOOKS: there it would turn on from
//! another place, once. So that player's PC tells where it stands, and the others take it (`turned`).
//! ON SHIPS, TOO. MEASURED (gate57b-crowd, kit 0557b): two parts of a large mining ship, 53737, that turn stood otherwise on the
//! two PCs in all five posings from 3,767 to 3,883, and all else of its body alike.
//! A FACTORY THAT STILL STARTS UP on one PC, for that PC has just built it, plays another state first, and what repeats comes
//! behind it, from another moment on. MEASURED (board57b-ways, board53-ways, board46-red): the five factories of hull parts of
//! one station stood otherwise in every posing of the first 320 steps, and alike in the next one, 390 steps behind the opening.
//! That it was this state is INFERENCE; no log had it. So there such a module of production goes on to what follows at once, by
//! X4's own call, which is the one that goes on when a state is over (`runs_on`). That nothing but its picture hangs on that
//! state is INFERENCE. And where X4 has what repeats in the list already, behind something else, that is over, too (`last_alone`).
//!
//! The numbers are such that a sum of rounds is exact: a 256th of the length, a length of 24 bits, and 53 bits in all are
//! enough for lengths from a second on and games of a thousand hours. A part whose ID is from this PC's own list (it was made
//! while its sector had an owner) begins at the row's first moment on every PC, for its ID is another one on each.
//!
//! `sown_lp_set`: states that X4 begins somewhere and that were made to begin so, above 0 says that this stands; `_own`: those with
//! an ID of this PC's own; `_plain`: the same of states that X4 begins at their beginning; `_left`: of these the ones that last no
//! time, or have more than one stage: they still begin when they are made. `_state`: 1 it stands, 2 the place was not X4's. All are
//! each PC's own, and so are `_behind`: states put into the row behind an opening; `_ran_on`: factories that had to go on for
//! that, `_alone`: states with something else before them in the list, both unlike where this was needed; and `_going`: those that
//! were on the way to another state at a posing, and stay so.
//! `sown_lp_states` is one number of the states of all things posed in a sector that is everybody's, by their names, and not of
//! when they began: unlike says that something is in another state on one PC, and in a test's log the line `R` has each thing with
//! 12 bits of its states and how many of them are on the way.
//! Not covered: a part that is in another state on one PC, and one that is to go on to another state when its round ends.
//!
//! `X4MP_TURNING=0` TAKES AWAY what this says of ships, of a factory that starts up, of what stands behind something else, and
//! of who looks (`turned`): then what repeats itself on a thing that is no ship goes into the row, and nothing else, as in the
//! kits up to 0561. `sown_lp_whole`: 1 it is on. It is on by itself since two games showed that nothing jumps on a player's own
//! ship (MEASURED: crowd157-0567 and crowd157-0568, `sown_gy_own` 0 on both PCs, the second with `sown_gy_beside` 0 as well).
//! With it ONLY WHAT IS SOLID, or carries something that is, goes into the row or is told (`part_turns::Movers`): where the
//! lights of a ship are in their round is nothing to the game, and they were all that jumped for a player in crowd174-0564
//! (MEASURED: 9 parts, by up to half a round). `sown_lp_pictures`: parts that were left for that, and `sown_lp_bodiless`: how
//! often a thing had no body here when that was asked, so that all its parts counted: each PC's own.
//! WHAT STANDS IS NO JUMP. X4 has a gear that is down and a closed door in a state of one picture that follows itself, too, and one
//! step more is three quarters of its round. MEASURED (crowd157-0567, 3,888): the one part that jumped beside a player who was
//! there first, by 250 thousandths, was on a small fighter in a bay, whose solid parts have only states of one picture (X4's
//! file of it). Such a one is put into the row as before and not counted: `sown_lp_stills`, in `PERF_SINCE`, each PC's own.
use core::cell::OnceCell;
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::named_animation_state::proposed as of_state;
use x4::data::{animation_stage, animation_timeline, positional, sequence_control_unit, thread_state};
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, gate, image, lockstep, net, tls};

use super::events::count;
use super::poses::NAMELESS;
use super::turned::{self, Known, Place};
use super::{asks, doorways, laid_out, leave, part_turns, pilot, ship_states};

/// X4 makes what goes from state to state: its room, the sequence it plays, three things more, and what it is to begin with.
type MakesFn = extern "C" fn(Address, Address, Address, Address, Address, i32) -> Address;

/// X4 goes on to the state behind the one that is over: the unit, 1 as X4 has it there, nothing. Not 0: it did.
type GoesOnFn = extern "C" fn(Address, u8, usize) -> u64;
/// The place of `GoesOnFn` in the table of a unit.
const GOES_ON: usize = 6 * 8;

/// Where `MakesFn` stands (9.00),
const MAKES: u32 = 0x116_91e0;
/// and its one call.
static CALL: Fact = Fact::new(0x115_e3b7, &[], None, MAKES, SiteKind::Call, 0);
/// A byte of a state: X4 begins somewhere in it (`random` in its library of sequences).
const RANDOM: usize = of_state::AGAIN + 1;
/// What `animation_timeline::STAGE_STORAGE` says when the stages are in the sequence itself.
const INSIDE: usize = 4;
/// Parts of a state's length at which it may begin.
const PARTS: u32 = 256;

/// Sequences of one thing at most: X4 numbers them with 16 bits.
const MOST: usize = 1 << 16;
/// Stages one list may have,
const STAGES: usize = 64;
/// and states a factory goes through until it works, at most.
const STATES: usize = 4;
/// So long ago a state ended that is to be over, in seconds: no rounding makes it one that still runs.
const OVER: f64 = 1.0 / 1024.0;
/// X4's class number of what produces wares, by its table of names (0x22c6790),
const PRODUCTION: i32 = 0x4f;
/// and of a part of a station.
const MODULE: i32 = 0x73;
/// In the name of a part (`name_of`), so that it is never 0.
const NAMED: u64 = 1 << 63;
/// The letter of the line for a test's log, and how many lines all things are parted into.
const LETTER: u8 = b'R';
/// See `LETTER`.
const GROUPS: u64 = 64;

/// See the head; read before the save loads.
const SWITCH: &CStr = c"X4MP_TURNING";
static IS_WHOLE: AtomicBool = AtomicBool::new(false);

/// Not tried in this session.
const X4S: u32 = 0;
/// The call is ours.
const OURS: u32 = 1;
/// It was not X4's: X4 does what it does.
const REFUSED: u32 = 2;
/// Which of them.
static STATE: AtomicU32 = AtomicU32::new(X4S);
/// Our patch of the call.
static SITE: Site = Site::new();
/// Its jump to `makes`, kept across sessions.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);

/// See `sown_lp_set`,
static SET: AtomicU64 = AtomicU64::new(0);
/// `sown_lp_own`
static OWN: AtomicU64 = AtomicU64::new(0);
/// `sown_lp_plain`
static PLAIN: AtomicU64 = AtomicU64::new(0);
/// `sown_lp_left`
static LEFT: AtomicU64 = AtomicU64::new(0);
/// `sown_lp_behind`
static BEHIND: AtomicU64 = AtomicU64::new(0);
/// `sown_lp_ran_on`
static RAN_ON: AtomicU64 = AtomicU64::new(0);
/// `sown_lp_alone`
static ALONE: AtomicU64 = AtomicU64::new(0);
/// `sown_lp_going`
static GOING: AtomicU64 = AtomicU64::new(0);
/// `sown_lp_pictures`
static PICTURES: AtomicU64 = AtomicU64::new(0);
/// How often a thing had no body here that would say which parts are solid.
static BODILESS: AtomicU64 = AtomicU64::new(0);
/// How often a state of one picture was put elsewhere in its round,
static STILLS: AtomicU64 = AtomicU64::new(0);
/// and `sown_lp_states`.
static ALL_STATES: AtomicU64 = AtomicU64::new(0);

/// The last moment not behind `now` at which a state of `length` seconds begins, when it does so every `length` seconds and `part`
/// of its `PARTS` behind the game's begin. None: it lasts no time.
pub(super) fn begins(length: f32, part: u32, now: f64) -> Option<f64> {
    let length = f64::from(length);
    if !now.is_finite() || !length.is_finite() || length.partial_cmp(&0.0)?.is_le() {
        return None;
    }
    let first = length * f64::from(part % PARTS) / f64::from(PARTS);
    let rounds = ((now - first) / length) as i64; // towards 0, and a hair beside it: put right below
    let at = |rounds: i64| rounds as f64 * length + first;
    let last = [rounds.saturating_add(1), rounds, rounds.saturating_sub(1)].into_iter().map(at);
    last.into_iter().find(|&own| own <= now)
}

/// Where in its state the part with the ID `runtime` begins, of `PARTS`: the first bits of the number X4 draws from it.
pub(super) const fn part_of(runtime: u64) -> u32 {
    let drawn = runtime.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
    (drawn >> 30) as u32 >> 24
}

/// What X4 has just made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Made {
    /// It has something else to begin with, or nothing to play.
    Other,
    /// Its state repeats itself, X4 began at its beginning, and nothing says how long it lasts.
    Left,
    /// Its state repeats itself, X4 began at its beginning, and it lasts so long.
    Plain(f32),
    /// X4 began somewhere in its state, which lasts so long.
    Somewhere(f32),
}

/// One picture, and a little more, in seconds.
const STILL: f32 = 0.04;

/// See `Made`: `unit` goes from state to state, and plays `sequence`.
pub(super) fn made(unit: Address, sequence: Address) -> Option<Made> {
    let known = |at: Address| at.read::<Address>().filter(|own| !own.is_null());
    let state = known(unit.offset(sequence_control_unit::STATE))?;
    let is_somewhere = state.offset(RANDOM).read::<u8>()? != 0;
    if !is_somewhere && known(unit.offset(sequence_control_unit::NEXT)) != Some(state) {
        return Some(Made::Other);
    }
    let unknown = if is_somewhere { Made::Other } else { Made::Left };
    if sequence.offset(animation_timeline::proposed::STAGE_COUNT).read::<usize>()? != 1 {
        return Some(unknown);
    }
    let stages = sequence.offset(animation_timeline::proposed::STAGES);
    let is_inside = sequence.offset(animation_timeline::STAGE_STORAGE).read::<usize>()? == INSIDE;
    let stage = known(if is_inside { stages } else { known(stages)? })?;
    if stage.read::<u64>()? != state.read::<u64>()? {
        return Some(unknown);
    }
    let length = stage.offset(animation_stage::proposed::LENGTH).read::<f32>()?;
    Some(if is_somewhere { Made::Somewhere(length) } else { Made::Plain(length) })
}

/// X4 has made `unit` for `sequence` at the game time `now`: see above.
/// `only_here`: is the thing of this runtime id this PC's own (`leave::only_here`).
pub(super) fn settle(
    unit: Address,
    sequence: Address,
    now: f64,
    only_here: impl Fn(u64) -> bool,
) -> Option<()> {
    let length = match made(unit, sequence)? {
        Made::Somewhere(length) => length,
        Made::Plain(length) => {
            let at = begins(length, 0, now);
            count(if at.is_some() { &PLAIN } else { &LEFT });
            sequence.offset(animation_timeline::START).store_plain(at?); // nobody has asked for it yet
            return Some(());
        }
        Made::Left => {
            count(&LEFT);
            return None;
        }
        Made::Other => return None,
    };
    let runtime = sequence.offset(animation_timeline::proposed::OWNER_ID).read::<u64>()?;
    let is_own = only_here(runtime);
    let at = begins(length, if is_own { 0 } else { part_of(runtime) }, now)?;
    sequence.offset(animation_timeline::START).store_plain(at); // nobody has asked for it yet
    count(&SET);
    if is_own {
        count(&OWN);
    }
    Some(())
}

/// All that the head says is on: ships, too, and who looks at a part says where it stands.
pub(super) fn is_whole() -> bool {
    IS_WHOLE.load(Relaxed)
}

/// What `into_row` did and saw on one thing.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) struct Seen {
    /// Not in the row yet, and put there.
    pub(super) put: u64,
    /// Those of them that stand elsewhere now: what X4 only moved on by whole rounds does not, and nobody sees that.
    pub(super) jumps: u64,
    /// Had to go on to the next state for that,
    pub(super) ran_on: u64,
    /// or had something else before it in the list.
    pub(super) alone: u64,
    /// Is on the way to another state, and stays so.
    pub(super) going: u64,
    /// The farthest that one of those put was moved, in thousandths of a round: 500 is half of it.
    pub(super) most: u64,
    /// One number of all states by their names.
    pub(super) states: u64,
}

/// What repeats itself on the thing `own`, which all PCs know by `key`, stands as the PC of the player who looks at it says, or
/// goes into the row, where it is not there yet: see the head. `is_open`: it is in a place that is everybody's. Every PC between
/// two steps.
pub(super) fn behind(own: Address, key: u64, is_open: bool) {
    if known_at(own.offset(positional::ANIMATIONS)).is_none() || !is_whole() && pilot::is_ship(own) {
        return;
    }
    let known = if is_whole() { turned::known(own, key, is_open) } else { Known::NOTHING };
    let Some(seen) = as_known(own, key, &known) else { return };
    if known.is_led {
        away(own, |name, start| turned::asks(&known, name, start));
    }
    if !is_open || key == NAMELESS || seen.states == 0 {
        return;
    }
    ALL_STATES.store(lockstep::seed(ALL_STATES.load(Relaxed), gate::tick(), key, seen.states, 0, 0), Relaxed);
    if asks::wanted() {
        let word = (seen.states & 0xfff) << 4 | seen.going.min(15);
        asks::of_things(LETTER, GROUPS + lockstep::mix(key) % GROUPS, |write| write(key, word));
        ship_states::name(own, key);
    }
}

/// Every PC in the step in which it hears of the thing `own` with this `key`: the same, at once.
pub(super) fn as_told(own: Address, key: u64) {
    as_known(own, key, &turned::known(own, key, false));
}

/// See `behind`; None: X4 has its parts as it does alone.
fn as_known(own: Address, key: u64, known: &Known) -> Option<Seen> {
    let now = game_time()?;
    let solid = Solid::of(own);
    let goes_on = (is_whole() && known.goes_on() && laid_out::is(own, PRODUCTION) && solid.is_any())
        .then_some(|unit: Address| {
            let own = unit.load_plain::<Address>().offset(GOES_ON).load_plain::<Address>();
            own.as_c_fn::<GoesOnFn>().is_some_and(|own| own(unit, 1, 0) != 0)
        });
    let place = |name| match known.of(name) {
        Place::Row if !solid.has(name) => {
            count(&PICTURES);
            Place::Stays
        }
        place => place,
    };
    let seen = into_row(own, table(), now, leave::only_here, is_whole(), goes_on, place);
    for (all, more) in
        [(&BEHIND, seen.put), (&RAN_ON, seen.ran_on), (&ALONE, seen.alone), (&GOING, seen.going)]
    {
        all.fetch_add(more, Relaxed);
    }
    let many = [seen.put, seen.jumps].map(|parts| parts + seen.ran_on);
    turned::moved(own, key, many, seen.most, known);
    Some(seen)
}

/// Which parts of a live thing are solid, or carry something that is, looked up when somebody asks. With `SWITCH` at 0 all count.
struct Solid(Address, OnceCell<part_turns::Movers>);

impl Solid {
    /// Those of `own`.
    const fn of(own: Address) -> Self {
        Self(own, OnceCell::new())
    }

    /// See above.
    fn movers(&self) -> &part_turns::Movers {
        self.1.get_or_init(|| {
            part_turns::Movers::of(self.0).unwrap_or_else(|| {
                count(&BODILESS);
                part_turns::Movers::ALL
            })
        })
    }

    /// The part with this `name` is one.
    fn has(&self, name: u64) -> bool {
        !is_whole() || self.movers().has(number_in(name))
    }

    /// There is one.
    fn is_any(&self) -> bool {
        !is_whole() || self.movers().is_any()
    }
}

/// The game's time, where the row stands; None: it does not.
fn game_time() -> Option<f64> {
    if STATE.load(Relaxed) == OURS { tls::block_load::<f64>(thread_state::GAME_TIME) } else { None }
}

/// X4's table of what goes from state to state.
fn table() -> Address {
    image::address(sequence_control_unit::global::VTABLE.rva)
}

/// What goes from state to state on the live thing `own`, for the log of a test: how many are on the way to another state, a
/// number of which states they are in, and one of when each began. None: X4 has made nothing of that kind there.
pub(super) fn shown(own: Address) -> Option<[u64; 3]> {
    let mut all: Option<[u64; 3]> = None;
    for (at, unit, sequence) in units(own, table()) {
        let [state, next] = states_of(unit);
        let count = sequence.offset(animation_timeline::proposed::STAGE_COUNT).read::<u64>().unwrap_or(0);
        let start = sequence.offset(animation_timeline::START).read::<u64>().unwrap_or(0);
        let one =
            |words: [u64; 3]| words.into_iter().fold(at as u64 + 1, |sum, own| lockstep::mix(sum ^ own));
        let [going, states, begun] = all.unwrap_or_default();
        all = Some([
            going + u64::from(next != 0 && next != state),
            states.wrapping_add(one([state, next, count])),
            begun.wrapping_add(one([start, 0, 0])),
        ]);
    }
    all
}

/// The live thing `own` can have such parts: it is a ship, or a part of a station.
pub(super) fn can_turn(own: Address) -> bool {
    pilot::is_ship(own) || laid_out::is(own, MODULE)
}

/// What stands on the live thing `own`, by a state of one picture at most that repeats itself, begins in the row: X4 begins its
/// next motion when a round of that is over. Nobody sees where such a state is.
pub(super) fn stills(own: Address) {
    if let Some(now) = game_time() {
        for (_, unit, sequence) in units(own, table()) {
            if made(unit, sequence).is_some_and(is_still) {
                put(unit, sequence, now, leave::only_here, || Place::Row);
            }
        }
    }
}

/// See `stills`.
pub(super) fn is_still(made: Made) -> bool {
    matches!(made, Made::Plain(length) | Made::Somewhere(length) if length <= STILL)
}

/// `each` part of the live thing `own` that repeats itself, is not in the row and is solid, or carries something that is: its name,
/// and the moment it began.
pub(super) fn away(own: Address, mut each: impl FnMut(u64, f64)) {
    if game_time().is_some() {
        let solid = Solid::of(own);
        away_in(own, table(), leave::only_here, |name, start| {
            if solid.has(name) {
                each(name, start);
            }
        });
    }
}

/// There is one.
pub(super) fn is_away(own: Address) -> bool {
    let mut is_one = false;
    away(own, |_, _| is_one = true);
    is_one
}

/// See `away`.
pub(super) fn away_in(
    own: Address,
    table: Address,
    only_here: impl Fn(u64) -> bool,
    mut each: impl FnMut(u64, f64),
) {
    for (at, unit, sequence) in units(own, table) {
        if let Some((name, start)) = known_at(unit.offset(sequence_control_unit::STATE))
            .and_then(|state| state.read::<u64>())
            .map(|state| name_of(at, state))
            .zip(not_in_row(unit, sequence, &only_here))
        {
            each(name, start);
        }
    }
}

/// The name of the part with the number `at` in its thing, which is in the state `state`: the same on every PC.
pub(super) const fn name_of(at: usize, state: u64) -> u64 {
    NAMED | (at as u64) << 32 | state & 0xffff_ffff
}

/// What moves the part with the number `at` on the live thing `own` is in a state that follows itself for ever.
pub(super) fn repeats(own: Address, at: usize) -> bool {
    let unit = doorways::mover(own, at, table()).map(|[_, unit]| unit);
    unit.is_some_and(|unit| follows_itself(unit) == Some(true))
}

/// The state of `unit` follows itself; None: it is in none.
fn follows_itself(unit: Address) -> Option<bool> {
    let state = known_at(unit.offset(sequence_control_unit::STATE))?;
    let is_somewhere = state.offset(RANDOM).read::<u8>()? != 0;
    Some(is_somewhere || known_at(unit.offset(sequence_control_unit::NEXT)) == Some(state))
}

/// The number of the part with this `name` in its thing.
pub(super) const fn number_in(name: u64) -> usize {
    ((name & !NAMED) >> 32) as usize
}

/// When what `unit` repeats in `sequence` began; None: it is in the row, or does not repeat itself.
fn not_in_row(unit: Address, sequence: Address, only_here: impl Fn(u64) -> bool) -> Option<f64> {
    let state = known_at(unit.offset(sequence_control_unit::STATE))?;
    let is_somewhere = state.offset(RANDOM).read::<u8>()? != 0;
    if !is_somewhere && known_at(unit.offset(sequence_control_unit::NEXT)) != Some(state) {
        return None;
    }
    let (first, count) = stages(sequence)?;
    let last = known_at(first.offset((count - 1) * 8)).filter(|last| last.read::<u64>() == state.read())?;
    let start = sequence.offset(animation_timeline::START).read::<f64>()? + lasts(first, count - 1)?;
    let runtime = sequence.offset(animation_timeline::proposed::OWNER_ID).read::<u64>()?;
    let part = if is_somewhere && !only_here(runtime) { part_of(runtime) } else { 0 };
    let row = begins(last.offset(animation_stage::proposed::LENGTH).read::<f32>()?, part, start)?;
    (row.to_bits() != start.to_bits()).then_some(start)
}

/// The pointer at `at`; None: null, or nothing can be read there.
fn known_at(at: Address) -> Option<Address> {
    at.read::<Address>().filter(|own| !own.is_null())
}

/// What goes from state to state on the thing `own`, by the units with this `table`: each one's number, its unit and its sequence.
pub(super) fn units(own: Address, table: Address) -> impl Iterator<Item = (usize, Address, Address)> {
    let all = known_at(own.offset(positional::ANIMATIONS)).and_then(|all| all.read::<[u64; 2]>());
    let [first, end] = all.unwrap_or_default();
    let size = u64::from(animation_timeline::proposed::SIZE);
    let sequences = (first..end).step_by(size as usize).take(MOST).map(|at| Address::new(at as usize));
    sequences.enumerate().filter_map(move |(at, sequence)| {
        let unit = known_at(sequence.offset(animation_timeline::proposed::CONTROL_UNIT))?;
        (unit.read::<Address>() == Some(table)).then_some((at, unit, sequence))
    })
}

/// The names of the state `unit` is in and of the one behind it; 0: none.
fn states_of(unit: Address) -> [u64; 2] {
    [sequence_control_unit::STATE, sequence_control_unit::NEXT]
        .map(|own| known_at(unit.offset(own)).and_then(|own| own.read::<u64>()).unwrap_or(0))
}

/// The same for all that goes from state to state on the live thing `own`, each with its number.
pub(super) fn states(own: Address) -> impl Iterator<Item = (usize, [u64; 2])> {
    units(own, table()).map(|(at, unit, _)| (at, states_of(unit)))
}

/// See `behind`; `table` is that of the units that go from state to state, now is the game time `now`. `goes_on`: what is on the
/// way goes on to the state behind it, when it says so. `place`: where the part with this name is to stand. `is_whole`: what
/// repeats behind something else in its list is alone there from now on.
pub(super) fn into_row(
    own: Address,
    table: Address,
    now: f64,
    only_here: impl Fn(u64) -> bool,
    is_whole: bool,
    goes_on: Option<impl Fn(Address) -> bool>,
    place: impl Fn(u64) -> Place,
) -> Seen {
    let mut seen = Seen::default();
    for (at, unit, sequence) in units(own, table) {
        if let Some(goes_on) = &goes_on {
            let ran = (0..STATES).take_while(|_| runs_on(unit, sequence, now, goes_on)).count();
            seen.ran_on += u64::from(ran > 0);
        }
        seen.alone += u64::from(is_whole && last_alone(unit, sequence).is_some());
        let [state, next] = states_of(unit);
        if let Some(moved) = put(unit, sequence, now, &only_here, || place(name_of(at, state))) {
            seen.put += 1;
            seen.jumps += u64::from(moved != 0);
            seen.most = seen.most.max(moved);
        }
        seen.going += u64::from(next != 0 && next != state);
        let one = [at as u64, state, next].into_iter().fold(1, |sum, own| lockstep::mix(sum ^ own));
        seen.states = seen.states.wrapping_add(one);
    }
    seen
}

/// The stages in the list of `sequence`: where the first stands, and how many. None: there are none, or more than can be.
fn stages(sequence: Address) -> Option<(Address, usize)> {
    let count = sequence.offset(animation_timeline::proposed::STAGE_COUNT).read::<usize>()?;
    let own = sequence.offset(animation_timeline::proposed::STAGES);
    let is_inside = sequence.offset(animation_timeline::STAGE_STORAGE).read::<usize>()? == INSIDE;
    let first = if is_inside { own } else { own.read::<Address>()? };
    (count != 0 && count <= STAGES && !first.is_null()).then_some((first, count))
}

/// How long the first `count` stages from `first` on last, in seconds.
fn lasts(first: Address, count: usize) -> Option<f64> {
    (0..count).try_fold(0.0, |sum, at| {
        let stage = first.offset(at * 8).read::<Address>().filter(|own| !own.is_null())?;
        let length = stage.offset(animation_stage::proposed::LENGTH).read::<f32>()?;
        (length.is_finite() && length >= 0.0).then_some(sum + f64::from(length))
    })
}

/// The start of `sequence` is `start` from now on.
fn starts(sequence: Address, start: f64) {
    sequence.offset(animation_timeline::START).store_plain(start);
    sequence.offset(animation_timeline::proposed::CACHED_STAGE_INDEX).store_plain(0u64); // with a new start
    sequence.offset(animation_timeline::CACHED_TIME).store_plain(-1.0f64); // X4 does the same two
}

/// `unit` plays a state in `sequence` that another one follows: all it plays is over `now`, and it `goes_on`. False: it is no such
/// one, or it did not.
fn runs_on(unit: Address, sequence: Address, now: f64, goes_on: impl Fn(Address) -> bool) -> bool {
    let known = |at: Address| at.read::<Address>().filter(|own| !own.is_null());
    let state = known(unit.offset(sequence_control_unit::STATE));
    let next = known(unit.offset(sequence_control_unit::NEXT));
    if next.is_none() || state.is_none() || next == state {
        return false;
    }
    let Some(lasts) = stages(sequence).and_then(|(first, count)| lasts(first, count)) else { return false };
    let is_over =
        sequence.offset(animation_timeline::START).read::<f64>().is_some_and(|own| own + lasts <= now);
    if !is_over {
        starts(sequence, now - lasts - OVER);
    }
    goes_on(unit)
}

/// The state that `unit` repeats is the last in the list of `sequence`, behind something else: it is alone there from now on, and
/// begins when it did. None: it is so already, or it is no such state.
fn last_alone(unit: Address, sequence: Address) -> Option<()> {
    let known = |at: Address| at.read::<Address>().filter(|own| !own.is_null());
    let state = known(unit.offset(sequence_control_unit::STATE))?;
    let (first, count) = stages(sequence).filter(|own| own.1 > 1)?;
    let last = known(first.offset((count - 1) * 8))?;
    let repeats = known(unit.offset(sequence_control_unit::NEXT)) == Some(state);
    if !repeats || last.read::<u64>()? != state.read::<u64>()? {
        return None;
    }
    let start = sequence.offset(animation_timeline::START).read::<f64>()? + lasts(first, count - 1)?;
    first.store_plain(last);
    sequence.offset(animation_timeline::proposed::STAGE_COUNT).store_plain(1usize);
    starts(sequence, start);
    Some(())
}

/// The state that `unit` repeats in `sequence` begins where `place` says: how far that moved it, in thousandths of a round, and 0
/// for one of a single picture. None: it does so already, or it is no such state.
fn put(
    unit: Address,
    sequence: Address,
    now: f64,
    only_here: impl Fn(u64) -> bool,
    place: impl FnOnce() -> Place,
) -> Option<u64> {
    let runtime = sequence.offset(animation_timeline::proposed::OWNER_ID).read::<u64>()?;
    let (length, part) = match made(unit, sequence)? {
        Made::Somewhere(length) if !only_here(runtime) => (length, part_of(runtime)),
        Made::Somewhere(length) | Made::Plain(length) => (length, 0),
        Made::Left | Made::Other => return None,
    };
    let before = sequence.offset(animation_timeline::START).read::<f64>()?;
    let is_there = |own: f64| own.to_bits() == before.to_bits();
    let start = match place() {
        Place::Stays => return None,
        Place::From(own) => own,
        Place::Row if begins(length, part, before).is_some_and(is_there) => return None,
        Place::Row => begins(length, part, now)?,
    };
    if is_there(start) {
        return None;
    }
    starts(sequence, start);
    let far = moved(before, start, length);
    if far != 0 && length <= STILL {
        count(&STILLS);
        return Some(0);
    }
    Some(far)
}

/// How far a part whose round lasts `length` seconds stands from where it stood when it begins at `now` and not `before`: the
/// short way, in thousandths of a round.
pub(super) fn moved(before: f64, now: f64, length: f32) -> u64 {
    let rounds = (now - before) / f64::from(length);
    let part = rounds - rounds as i64 as f64; // towards 0
    let part = if part < 0.0 { -part } else { part };
    (part.min(1.0 - part) * 1000.0) as u64
}

/// In place of X4's own call, on whatever thread makes the part.
extern "C" fn makes(
    unit: Address,
    sequence: Address,
    third: Address,
    states: Address,
    first: Address,
    begins_with: i32,
) -> Address {
    let Some(x4s) = image::address(MAKES).as_c_fn::<MakesFn>() else { return Address::NULL }; // never
    let own = x4s(unit, sequence, third, states, first, begins_with);
    if let Some(now) = tls::block_load::<f64>(thread_state::GAME_TIME).filter(|_| !own.is_null()) {
        let _ = settle(own, sequence, now, leave::only_here);
    }
    own
}

/// The call goes to `makes`. False: it was not X4's.
fn take_over() -> bool {
    if !image::mapped(CALL.rva) || !image::mapped(MAKES) {
        return false;
    }
    SITE.aim_call(&CALL, c"sector_owner_loops", None);
    let near = || Stub::near(&CALL, Code::of::<MakesFn>(makes), |code| SITE.reaches(code));
    let Some(stub) = STUB.get().or_else(near) else { return false };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, c"sector_owner_loops", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// `SWITCH` says so: everything but a 0, and nothing as well.
pub(super) fn is_asked(text: Option<&[u8]>) -> bool {
    !matches!(text, Some(b"0"))
}

/// Before the save loads, on the UI thread: X4's call is ours when some sector is to have an owner.
fn arm() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_WHOLE.store(is_asked(text.get(..length)), Relaxed);
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if take_over() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's call back, at the gate's stop. False: somebody else's stands there.
pub(crate) fn restore() -> bool {
    STATE.store(X4S, Relaxed);
    let all = [&SET, &OWN, &PLAIN, &LEFT, &BEHIND, &RAN_ON, &ALONE, &GOING, &ALL_STATES, &PICTURES];
    all.into_iter().chain([&BODILESS, &STILLS]).for_each(|own| own.store(0, Relaxed));
    !SITE.installed() || SITE.restore()
}

/// What C calls (presentation/render/anim_clock/c_kept_install.h).
mod to_c {
    x4::c_api_function! { [] x4sown loops_arm() = super::arm() }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_lp_set", SET.load(Relaxed));
    row.u64("sown_lp_own", OWN.load(Relaxed));
    row.u64("sown_lp_plain", PLAIN.load(Relaxed));
    row.u64("sown_lp_left", LEFT.load(Relaxed));
    row.u64("sown_lp_behind", BEHIND.load(Relaxed));
    row.u64("sown_lp_ran_on", RAN_ON.load(Relaxed)).u64("sown_lp_alone", ALONE.load(Relaxed));
    row.u64("sown_lp_going", GOING.load(Relaxed)).hex_u64("sown_lp_states", ALL_STATES.load(Relaxed));
    row.u64("sown_lp_state", STATE.load(Relaxed).into());
    row.u64("sown_lp_whole", is_whole().into());
}

/// Its part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_lp_pictures", PICTURES.load(Relaxed)).u64("sown_lp_bodiless", BODILESS.load(Relaxed));
}

/// Its part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_lp_stills", STILLS.load(Relaxed));
}
