//! What a flight keeps on each PC for itself: it is in no turn and in no sum of a sector, and it decides how a ship flies on.
//! - The spaces a ship has still to change into (Agent +0x680). X4 puts one there when a ship asks for a space while it
//!   waits for another, as one does that goes to and fro on the border of two zones; when it waits for nothing it asks for
//!   the first of them. So behind a hand-over one PC alone took a ship into another zone, and while it waited there it was
//!   not told that it had arrived (READING).
//! - The place, rotation and speed of an earlier change of space (controller +0x60). X4 answers with them as long as the ship
//!   hangs in another space than its pathing bank stands in, as it does for a step when it changes its zone: where it is and
//!   how fast. In that step X4 works its flight parameters out anew from that speed, such as the way it needs to brake; and
//!   by that way it says that the ship has arrived, so its pilot went on some steps sooner on one PC.
//! MEASURED in s82c-pairs, on both PCs at once (v3-scripts): a ship was equal in all that is told, and only what its
//! controller kept was not. It changed its zone behind the opening, in the same step on both, and came out of that with
//! 1,796 | 1,654 m to brake.
//! - How fast the ship can be, and how fast it gets there, as X4 worked it out last (ship +0x3ac, +0x3b4). The script of a
//!   ship that collects gas works out from the first how much it has got (READING). MEASURED at seven openings of two games:
//!   it was another one on each PC at 2 of 649 ships, up to eight times as much, while the parameters of the flight, which
//!   are told, were the same; outside of highways it is the number in the latest of these.
//! - Whether it flies round others (pathing bank +0x15c, and the byte behind it). X4 writes them at the end of a full update
//!   alone (0xe8f250), from the ship's first waypoint, into the bank whose turn it is. A ship far from all players has that
//!   update every 12th step, so always into the same of its two banks, and the cheap visits between do not carry them: the other
//!   bank keeps what the ship did when it was last flown in full, which in a sector with an owner is another time on each PC.
//!   X4 asks for it when a ship wakes, and looks for a free place only for one that flies round others (0x7d5270, READING).
//!   MEASURED in hl10-loop: at step 11,116 a player came near a sector that was everybody's again since 10,739, the same ships
//!   woke on both PCs, and one PC looked for one place more and moved a ship by it; two steps later the PCs were apart. The
//!   same difference had been there from step 8,300 on, without harm. That it was this byte is INFERENCE.
//! So in the step a sector is everybody's again every PC forgets those spaces, for every ship in it, and what the controller
//! keeps becomes what the bank says, which is told. X4 keeps the speed as the bank has it, by the ship's own rotation, so
//! there the space does not matter. The place and the rotation are of the space the ship hangs in: they are set only where
//! the bank stands in it, too. A crossing does the same for its ships (own_snap/speed_of.h). X4 asks again for a space a
//! ship still needs. How fast a ship can be is what its latest parameters say. Both banks say of flying round others what the
//! first waypoint says, or without one the autopilot, as X4 does it; both are told (`sown_kp_ways`; `sown_kp_ways_other` is each
//! PC's own and says that this was needed; `sown_kp_ways_sum` is the same everywhere).
//! How fast a ship is that a player flies by hand its bank does not say: `swift` puts that right first.
//! What all of them keep then is one number, `sown_kp_sum`, and it is the same on every PC or this does not do what it says.
//! A sector that flies (`flies`) has this done twice, at its hand-over and when it opens, and only the second time is in the
//! numbers: at the first its owner's ships are some steps further on. MEASURED in 0514 (test-meets, near14-meet, near14-jump,
//! docks14-pilot1): each row in which the number was added to otherwise held such a hand-over, but one that opened loud.
//! `sown_kp_in_flight` says how many ships that were.
//! Not covered: the place of a ship that hangs in another space than its bank stands in, or whose bank stands on another
//! thing (`sown_kp_elsewhere`), and the speed of one of these in a highway, which X4 has cut to the highway's
//! (`sown_kp_left`). Such a ship keeps the place it had on each PC. MEASURED in t84-third: two of them were enough to make the
//! number another one from step 3,020 to the end, and it said nothing about the thousands of others any more. So these have
//! a number of their own, `sown_kp_elsewhere_sum`, and in the log of a test (check=true) a line each: `^` and the ship's key;
//! 1 when it is in a highway, and 2 when its bank stands on another thing; the space it hangs in; the one its bank stands in.
//! HOW FAST A SHIP IS WITHOUT ITS BOOST (`PLAIN`: ship +0x3b0, +0x3b8) is in no turn, and X4 reads `+0x3b0` when a ship
//! starts its travel drive (charge duration in `StartTravelMode`, and initial travel ramp when travel begins: READING), while a
//! tug's tow changes it and far ships refresh it only once in 1 to 10 s (`zones::REFRESHES`). MEASURED (s4-0557-19-mods,
//! 5,480): `sown_kp_sum` went apart by one opening of 108 ships, the step check saw nothing of it for 6,800 steps, and nothing
//! said which ship it was and by what. `plain` now works both out anew on every PC from the engines, mods
//! and tow (`top_speeds::plain`), so `sown_kp_plain_sum` is the same on every PC; `sown_kp_plain` is each PC's own and counts
//! ships that kept another value here. In a highway, too: X4's own refresh does it there as well (READING). Which engines work
//! goes by the hull that was told of them, as for the scripts that ask (row 515). MEASURED (44 games that parted on the 0595
//! kits): in 3 the sum came apart at an opening thousands of steps before the parting, and each of these has another cause;
//! that a game parted by these two is not shown. `X4MP_PLAIN_SPEED=0`, the same on every PC, for the red game: each keeps its
//! own, and `sown_kp_plain` says how many that were. Such a test has a line for each of the other ships as well: 4, the two of `PLAIN`, the
//! first in the low half, and how fast it can be.

use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::agent::proposed as own_agent;
use x4::data::{
    component, engine_parameters, navigation_agent, navigation_controller, pathing_manager, pathing_state,
    positional,
};
use x4::{Address, Row, image, lockstep};

use super::{asks, built, craft, flown_by, laid_out, leave, missiles, swift, told, top_speeds, turns, wings};
use crate::determinism::navigation::path_parallel::fast_cheap::AGENT_FIELD_6A0;

/// How many spaces a ship has still to change into,
const SPACES: usize = AGENT_FIELD_6A0;
/// and which of X4's ring is the first; 0 in an empty one.
const FIRST: usize = SPACES - 8;
/// The three numbers of a place, a row of a rotation, a speed or a turning; X4 has room for a fourth it does not use.
type Three = [u32; 3];
/// Bytes from one to the next.
const ROW: usize = 0x10;
/// A place and the rows of a rotation,
const PLACE: core::ops::Range<usize> = 0..4;
/// and the speed and the turning behind them, in a bank and in the controller alike.
const SPEED: core::ops::Range<usize> = 4..6;

/// Where an Agent has the parameters of its flight: the two that take turns, and the one it flies by;
const PARAMETERS: [usize; 3] = [0, pathing_state::BANK_SIZE as usize, navigation_agent::LIMITS];
/// when each was worked out, a double;
const MADE_AT: usize = 0x178;
/// and whether it travels, the byte X4 holds against the engine's in each Move.
const TRAVELS: usize = 0x192;
/// How fast a ship can be and how fast it gets there: where the ship keeps it, and where it is in the parameters.
const TOPS: [(usize, usize); 2] = [(0x3ac, 0x24), (0x3b4, 0)];
/// The same without its boost and without travelling, which the ship keeps beside them and nobody tells.
const PLAIN: [usize; 2] = [0x3b0, 0x3b8];

/// In a bank: whether the ship flies round others, and the byte X4 writes with it;
const WAYS: usize = 0x15c;
/// where a waypoint has the two,
const POINT_WAYS: usize = 0x75;
/// and an autopilot for the time it has none.
const OWN_WAYS: usize = 0xf74;
/// Off: how fast a ship is without boost stays as each PC has it.
const PLAIN_SWITCH: &CStr = c"X4MP_PLAIN_SPEED";
/// See `PLAIN_SWITCH`.
static KEEPS_PLAIN: AtomicBool = AtomicBool::new(false);

/// Ships looked at in sectors that were handed over.
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// Those that had a space to change into, on this PC,
static HAD_SPACES: AtomicU64 = AtomicU64::new(0);
/// those that kept another speed than their bank's, on this PC,
static SET: AtomicU64 = AtomicU64::new(0);
/// those whose bank stood in another space than they hung in, or on another thing: their place is as it was,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// and those of them in a highway, whose speed is, too.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Those that kept another top speed than their latest parameters have, on this PC.
static TOPPED: AtomicU64 = AtomicU64::new(0);
/// Those that kept another speed without boost or travel (`PLAIN`) than X4 works out for them, on this PC.
static PLAINED: AtomicU64 = AtomicU64::new(0);
/// Ships looked at in sectors that fly on until they are found equal: no sum has what these kept.
static IN_FLIGHT: AtomicU64 = AtomicU64::new(0);
/// What all others keep from then on, by their keys: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// How fast these are without their boost (`PLAIN`), by their keys: the same number on every PC.
static PLAIN_SUM: AtomicU64 = AtomicU64::new(0);
/// The same of those elsewhere, which need not be.
static ELSEWHERE_SUM: AtomicU64 = AtomicU64::new(0);
/// Ships whose banks say what their waypoint says, at an opening and at a crossing: the same number on every PC;
static WAYS_SET: AtomicU64 = AtomicU64::new(0);
/// those of them where a bank said otherwise, on this PC;
static WAYS_OTHER: AtomicU64 = AtomicU64::new(0);
/// and what they say, by their keys: the same number on every PC.
static WAYS_SUM: AtomicU64 = AtomicU64::new(0);

/// All of these.
fn numbers() -> [&'static AtomicU64; 14] {
    [
        &SHIPS,
        &HAD_SPACES,
        &SET,
        &ELSEWHERE,
        &LEFT,
        &TOPPED,
        &PLAINED,
        &SUM,
        &PLAIN_SUM,
        &ELSEWHERE_SUM,
        &WAYS_SET,
        &WAYS_OTHER,
        &WAYS_SUM,
        &IN_FLIGHT,
    ]
}

/// Another session begins.
pub(super) fn forget() {
    numbers().iter().for_each(|own| own.store(0, Relaxed));
    KEEPS_PLAIN.store(turns::number(PLAIN_SWITCH) == Some(0), Relaxed);
}

/// What `run` does is in none of the numbers.
fn uncounted(run: impl FnOnce()) {
    let before = numbers().map(|own| own.load(Relaxed));
    run();
    numbers().iter().zip(before).for_each(|(own, was)| own.store(was, Relaxed));
}

/// Sector `key` is everybody's from this step on, or its owner's still until it is found equal: every PC in the same step.
/// `flies`: it is not equal yet, and what its ships keep is in no number.
pub(super) fn opens(key: u64, flies: bool) {
    let sums = [&SUM, &PLAIN_SUM, &ELSEWHERE_SUM, &WAYS_SUM, &swift::SUM];
    let before = sums.map(|own| own.load(Relaxed));
    let ships = SHIPS.load(Relaxed);
    wings::each_in(key, |agent| {
        // One PC alone has those.
        let is_own = |own: Address| craft::ends_here(own) || missiles::is_one(own);
        if read(agent.offset(navigation_agent::COMPONENT)).is_some_and(is_own) {
            uncounted(|| anew(agent));
        } else {
            anew(agent);
        }
    });
    if flies {
        sums.iter().zip(before).for_each(|(own, was)| own.store(was, Relaxed));
        IN_FLIGHT.fetch_add(SHIPS.load(Relaxed) - ships, Relaxed);
    }
}

/// The same for the ship of `agent` alone.
pub(super) fn anew(agent: Address) {
    if !image::mapped(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva) {
        return;
    }
    let index =
        image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva).read::<u32>().unwrap_or(0);
    let bank = navigation_agent::STATE_BANKS + (index & 1) as usize * pathing_state::BANK_SIZE as usize;
    settles(agent, agent.offset(bank));
}

/// The address at `at`; None: none.
fn read(at: Address) -> Option<Address> {
    at.read::<Address>().filter(|own| !own.is_null())
}

/// The ship of `agent` and the controller that steers it by `agent`; None: it has none, or another one.
pub(super) fn steered_by(agent: Address) -> Option<(Address, Address)> {
    let ship = read(agent.offset(navigation_agent::COMPONENT))?;
    let own = read(ship.offset(positional::MOVEMENT_CONTROLLER))?;
    let is_its = own.offset(navigation_controller::AGENT).read::<Address>() == Some(agent);
    is_its.then_some((ship, own))
}

/// What `agent` keeps beside its bank `bank` is the same on every PC.
fn settles(agent: Address, bank: Address) {
    SHIPS.fetch_add(1, Relaxed);
    HAD_SPACES.fetch_add(u64::from(goes_nowhere_else(agent)), Relaxed);
    ways_again(agent);
    flown_by::settles(agent);
    let Some((ship, own)) = steered_by(agent) else {
        return;
    };
    let Some(space) = read(ship.offset(component::PARENT.offset)) else {
        return;
    };
    let id = |at: Address| at.read::<u64>().unwrap_or(0);
    let runtime = id(ship.offset(component::RUNTIME_ID.offset));
    let key_of = |runtime: u64| leave::key_told(runtime).unwrap_or(0);
    let key = key_of(runtime);
    // Before the controller takes over what its bank says.
    swift::anew([ship, agent, own], key, runtime);
    let kept = own.offset(navigation_controller::CACHED_POSE);
    let stands = [0, 8].map(|at| id(bank.offset(pathing_state::REFERENCES + at)));
    let is_there = stands == [id(space.offset(component::RUNTIME_ID.offset)), 0];
    if is_there {
        keeps(kept, bank, PLACE);
    } else {
        ELSEWHERE.fetch_add(1, Relaxed);
    }
    let is_highway = laid_out::is_highway(space);
    if !is_there && is_highway {
        LEFT.fetch_add(1, Relaxed);
    } else {
        SET.fetch_add(u64::from(keeps(kept, bank, SPEED)), Relaxed);
    }
    // In a highway the parameters are the highway's; X4 works them out anew when the ship leaves it.
    if !is_highway {
        TOPPED.fetch_add(u64::from(tops(ship, agent)), Relaxed);
    }
    if told::is_or_was_ship(ship) && image::mapped(engine_parameters::proposed::function::PREPARE.rva) {
        let own = PLAIN.map(|at| ship.offset(at).load_plain::<u32>());
        PLAINED.fetch_add(u64::from(plain(ship, top_speeds::plain(ship))), Relaxed);
        if KEEPS_PLAIN.load(Relaxed) {
            plain(ship, own);
        }
    }
    let [plain, gain] = PLAIN.map(|at| u64::from(ship.offset(at).load_plain::<u32>()));
    let top = if is_highway { 0 } else { u64::from(ship.offset(TOPS[0].0).load_plain::<u32>()) };
    if is_there {
        SUM.fetch_add(built::more(sum_of(key, kept), top, 0, 0), Relaxed);
        PLAIN_SUM.fetch_add(built::more(key, plain, gain, is_highway.into()), Relaxed);
    } else {
        ELSEWHERE_SUM.fetch_add(built::more(sum_of(key, kept), plain, gain, top), Relaxed);
    }
    if asks::wanted() {
        let kind = u32::from(is_highway) | u32::from(stands[1] != 0) << 1 | u32::from(is_there) << 2;
        let hangs_in = || key_of(id(space.offset(component::RUNTIME_ID.offset)));
        let told = if is_there { [gain << u32::BITS | plain, top] } else { [hangs_in(), key_of(stands[0])] };
        asks::of_ship(b'^', key, kind, told[0], told[1]);
    }
}

/// When the parameters `own` were worked out.
fn made_at(own: Address) -> f64 {
    own.offset(MADE_AT).load_plain::<f64>()
}

/// The parameters of `agent` that were worked out last.
fn latest(agent: Address) -> Address {
    let later = |a: Address, b: Address| if made_at(a) > made_at(b) { a } else { b };
    PARAMETERS.map(|at| agent.offset(at)).into_iter().reduce(later).unwrap_or(agent)
}

/// Three numbers of what the ship of `agent` can do, as it was worked out last: its speeds and turns, the rest of it, and what
/// stands behind. What X4 never sets there is in none (`join_param_padding`, session/join/join_world/flight_2.h).
pub(super) fn pieces(agent: Address) -> [u64; 3] {
    let from = latest(agent);
    let is_set = |at: &usize| ![0x5c, 0xe8, 0xf0, 0xf4, 0xf8, 0xfc, 0x13c].contains(at);
    let number = |sum: u64, at: usize| {
        lockstep::mix(sum ^ u64::from(from.offset(at).load_plain::<u32>()) ^ (at as u64) << 32)
    };
    let one = |part: core::ops::Range<usize>| part.step_by(size_of::<u32>()).filter(is_set).fold(0, number);
    [
        one(0..0x60),
        one(0x60..0x140) ^ one(0x160..0x170),
        one(0x180..own_agent::FLIGHT_PARAMETER_COPY_SIZE as usize),
    ]
}

/// The time at which what the ship of `agent` can do was worked out last.
pub(super) fn able_since(agent: Address) -> f64 {
    made_at(latest(agent))
}

/// `agent` has the latest of its parameters in all three places, as X4 copies them (0xe84970); whether one had others.
pub(super) fn is_able_alike(agent: Address) -> bool {
    let from = latest(agent);
    PARAMETERS.map(|at| copies(from, agent.offset(at))).contains(&true)
}

/// The parameters at `to` are those at `from`, as far as X4 copies them; whether one was another.
fn copies(from: Address, to: Address) -> bool {
    let mut other = false;
    for word in (0..own_agent::FLIGHT_PARAMETER_COPY_SIZE as usize).step_by(size_of::<u32>()) {
        let own = from.offset(word).load_plain::<u32>();
        other |= to.offset(word).load_plain::<u32>() != own;
        to.offset(word).store_plain::<u32>(own);
    }
    other
}

/// X4 has just worked out what the ship of `agent` can do, into the one of the two that take turns that it `wrote`: that says
/// again what the later of the other two places says. Whether it said something else; not when those have never had any.
pub(super) fn unmade(agent: Address, wrote: usize) -> bool {
    let [to, other, flown_by] =
        [PARAMETERS[wrote], PARAMETERS[1 - wrote], PARAMETERS[2]].map(|at| agent.offset(at));
    let from = if made_at(other) > made_at(flown_by) { other } else { flown_by };
    made_at(from) > 0.0 && copies(from, to)
}

/// Of the two that take turns the one X4 `writes` next says what the other says, where that is newer, as X4 carries it over
/// for a ship whose body moves (0xea9740). Whether it had another mark for travelling; None: it is not older.
pub(super) fn carries_over(agent: Address, writes: usize) -> Option<bool> {
    let [to, from] = [PARAMETERS[writes], PARAMETERS[1 - writes]].map(|at| agent.offset(at));
    if made_at(from) <= made_at(to) {
        return None;
    }
    let [had, has] = [to, from].map(|own| own.offset(TRAVELS).load_plain::<u8>());
    copies(from, to);
    Some(had != has)
}

/// `ship` can be as fast as the latest parameters of its `agent` say; whether it kept another speed.
pub(super) fn tops(ship: Address, agent: Address) -> bool {
    let latest = latest(agent);
    let mut other = false;
    for (at, from) in TOPS {
        let told = latest.offset(from).load_plain::<u32>();
        other |= ship.offset(at).load_plain::<u32>() != told;
        ship.offset(at).store_plain::<u32>(told);
    }
    other
}

/// `ship` can be as fast without its boost and without travelling as `told` says; whether it kept another speed.
pub(super) fn plain(ship: Address, told: [u32; 2]) -> bool {
    let mut other = false;
    for (at, own) in PLAIN.into_iter().zip(told) {
        other |= ship.offset(at).load_plain::<u32>() != own;
        ship.offset(at).store_plain::<u32>(own);
    }
    other
}

/// `agent` has no space to change into behind the one it asked for; whether it had.
pub(super) fn goes_nowhere_else(agent: Address) -> bool {
    let had = agent.offset(SPACES).load_plain::<u64>() != 0;
    if had {
        // As X4 leaves it when it has taken the last one; its room stays its own.
        agent.offset(SPACES).store_plain::<u64>(0);
        agent.offset(FIRST).store_plain::<u64>(0);
    }
    had
}

/// The ship of `agent` flies round others as its way says, whichever bank X4 reads: every PC in the same step.
fn ways_again(agent: Address) {
    let Some((ways, other)) = ways(agent) else {
        return;
    };
    let ship = read(agent.offset(navigation_agent::COMPONENT));
    let runtime = ship.and_then(|own| own.offset(component::RUNTIME_ID.offset).read::<u64>()).unwrap_or(0);
    let key = Some(runtime).filter(|&own| own != 0).and_then(leave::key_told).unwrap_or(0);
    WAYS_SET.fetch_add(1, Relaxed);
    WAYS_OTHER.fetch_add(u64::from(other), Relaxed);
    WAYS_SUM.fetch_add(built::more(key, u64::from(ways[0]), u64::from(ways[1]), 0), Relaxed);
}

/// The ship of `agent` has crossed, or was put once more, and its state is in: every PC in the same step.
fn crossed(agent: Address) {
    ways_again(agent);
    flown_by::crossed(agent);
}

/// Both banks of `agent` say what its first waypoint says, or without one it itself: what that is, and whether a bank said
/// otherwise. None: the waypoint can not be read, and the banks are as they were.
pub(super) fn ways(agent: Address) -> Option<([u8; 2], bool)> {
    let [first, end] =
        [0, 8].map(|at| agent.offset(navigation_agent::PATH_FIRST + at).load_plain::<Address>());
    let from = if first == end { agent.offset(OWN_WAYS) } else { first.offset(POINT_WAYS) };
    let told = from.read::<[u8; 2]>()?;
    let mut other = false;
    for bank in 0..2 {
        let at =
            agent.offset(navigation_agent::STATE_BANKS + bank * pathing_state::BANK_SIZE as usize + WAYS);
        other |= at.load_plain::<[u8; 2]>() != told;
        at.store_plain(told);
    }
    Some((told, other))
}

/// The rows `rows` at `kept` are those of `bank`; whether one was another.
pub(super) fn keeps(kept: Address, bank: Address, rows: core::ops::Range<usize>) -> bool {
    let mut other = false;
    for at in rows.map(|row| row * ROW) {
        let told = bank.offset(at).load_plain::<Three>();
        other |= kept.offset(at).load_plain::<Three>() != told;
        kept.offset(at).store_plain::<Three>(told);
    }
    other
}

/// One number for what the ship `key` keeps at `kept`. Added up, so the order of the ships does not matter.
pub(super) fn sum_of(key: u64, kept: Address) -> u64 {
    (PLACE.start..SPEED.end).fold(key, |sum, row| {
        let [x, y, z] = kept.offset(row * ROW).load_plain::<Three>().map(u64::from);
        built::more(sum, x, y, z)
    })
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_kp_ships", SHIPS.load(Relaxed));
    row.u64("sown_kp_spaces", HAD_SPACES.load(Relaxed));
    row.u64("sown_kp_set", SET.load(Relaxed));
    row.u64("sown_kp_elsewhere", ELSEWHERE.load(Relaxed));
    row.u64("sown_kp_left", LEFT.load(Relaxed));
    row.u64("sown_kp_tops", TOPPED.load(Relaxed));
    row.hex_u64("sown_kp_sum", SUM.load(Relaxed));
    row.hex_u64("sown_kp_elsewhere_sum", ELSEWHERE_SUM.load(Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn near_fields(row: &mut Row<'_>) {
    row.u64("sown_kp_ways", WAYS_SET.load(Relaxed));
    row.u64("sown_kp_ways_other", WAYS_OTHER.load(Relaxed));
    row.hex_u64("sown_kp_ways_sum", WAYS_SUM.load(Relaxed));
    row.hex_u64("sown_kp_plain_sum", PLAIN_SUM.load(Relaxed));
    row.u64("sown_kp_in_flight", IN_FLIGHT.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_kp_plain", PLAINED.load(Relaxed));
}

/// A ship has crossed, or was put once more, and its way is in (session/own_snap/speed_of.h).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown ways_again(agent: usize) = super::crossed(Address::new(agent)) }
}
