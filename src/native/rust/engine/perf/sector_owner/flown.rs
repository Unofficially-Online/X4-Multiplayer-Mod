//! The ship a player flies, in a place that has an owner. By the rule `near` a player's place is worked out on their own PC
//! alone, and X4's missions, which every PC runs, ask all the time where that player is: of the conditions of X4's scripts
//! that name the player or their ship some 290 ask how far they are from something, 35 in which sector they are, and none
//! for hull or shields (counted in X4's 550 script files). A turn tells that once in hundreds of steps. So that player's PC
//! tells how the ship flies every other step, in a record of its own (`records::FLOWN`), and from the record's step on the
//! scripts of all PCs see it so, on the player's own PC too (`told`).
//!
//! It is what is, not what happened, and the newest one counts: so it never stands in the line of the other records. It has
//! the room they leave in a message, and goes before them once it has waited for long. While the ship stays as it is, it is
//! told once in a second. A turn that was read before such a record and is done behind it does not put the ship back
//! (`told::tell`).
//! What the ship hangs on is told with it. In empty space that is a zone X4 made on this PC, which nobody else has before
//! a record tells it (`open_zones`): until then the ship is told in the zone it was in last, and when it was in none there, in
//! the frame of its sector, and hangs on that.
//! The place is read as X4 keeps it for the player who flies: whether a ship is flown by hand it asks of its own player.
//!
//! Missions mostly ask of the player, not of the ship. Of a player at the helm `HELM` is answered for the ship: X4 would climb
//! from the seat to what the ship hangs on here, which is another zone on each PC. The seat is some metres from the middle
//! of the ship: the same metres on all PCs.
//!
//! It says after which step it was read, for whoever wants to know where the ship is by now: when all PCs put a player's own
//! ship anew in one step (`level`), it flies on from the newest of these, not from where it was when its piece was written
//! some fifty steps ago. One of before that step is of a ship that is no more, and is thrown away on every PC (`sown_fn_old`).
//! While a sector flies before it opens (`flies`), each player's PC tells of its own player's ship there, whoever owns it.
//!
//! A player who loses the ship is in a spacesuit then, which a script of every PC makes where the ship was last. That is where it
//! was told to be (`place`): each PC has the ship some metres from there (READING).
//!
//! `sown_fn_sum` is made of every such record: equal on all PCs. `sown_fn_nothing` counts those whose ship hung on something
//! that is not here: goal 0. `X4MP_SECTOR_FLOWN=1` is for a test by the rule `far`: each PC tells one ship of a sector of its
//! own in this way, and that alone.
//! Not covered: a player on foot, whom a mission sees where the moves of all PCs put them (`players/on_foot`), and what a mission
//! asks else of the player: which room or station they are in (142 conditions ask for `.hascontext`), the hold, the dock. Those
//! wait, or call for their object (kind 116). Where the ship is on the other PCs' maps is told by `players/slots/pilot_places`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::script_property_number::proposed as property;
use x4::data::{component, thread_state};
use x4::float::{atan2, to_u32_c};
use x4::math::sqrtf;
use x4::{Address, Cell, Row, gate, lockstep, net, registry, tls};

use super::events::count;
use super::hangs::ship_over;
use super::near::Rule;
use super::records::{self, Numbers};
use super::told::{self, Flight};
use super::{Decides, PLAN, bays, decides, flies, laid_out, leave, local, open_zones, pilot};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::determinism::navigation::path_transforms;
use crate::determinism::physics::hit_native::access_read;
use crate::players::missions::mission_owners;
use crate::players::slots::pilot_places::carry::{self, Flies};
use crate::players::slots::{pilot_fire, pilot_slots, ship_put};

/// The switch of the test.
const SWITCH: &CStr = c"X4MP_SECTOR_FLOWN";
/// So many steps lie between two such records.
const EVERY: u64 = 2;
/// Steps after which the same is told once more.
const AGAIN: u64 = 30;
/// Steps after which it goes before all other records of a message.
const LONG: u64 = 8;
/// Steps a turn does not put a ship back that was told so: more than a turn takes from its reading to its end, but for one of a
/// great sector on a slow line, and then the ship is where it was for scripts until the next such record, two steps later.
const FRESH: u64 = 64;
/// Steps the test stays with one ship.
const STAYS: u64 = 600;
/// What is asked of a player at the helm and answered for the ship.
const HELM: [u32; 5] =
    [property::CLUSTER, property::DISTANCE_TO, property::SECTOR, property::SPEED, property::VELOCITY];
/// The random word's domain of `SUM`, "X4LFLOWN".
const DOMAIN: u64 = 0x5834_4c46_4c4f_574e;

/// Bits of each number of a turned ship.
const TURN_BITS: u32 = 20;
/// No such number is greater: half the root of two.
const TURN_MOST: f32 = core::f32::consts::FRAC_1_SQRT_2;
/// Bits of each number of how a ship turns,
const SPIN_BITS: u32 = 18;
/// and the most it is, radians in a second.
const SPIN_MOST: f32 = 16.0;
/// Behind them the bits of the step it was read after, which is one of the last 512.
const STEP_BITS: u32 = 9;
/// See `STEP_BITS`.
const STEP_MOST: u64 = (1 << STEP_BITS) - 1;

/// Three numbers.
type Three = [f32; 3];
/// (object, in and out: a pose and a motion, game time, seen from this one, 0, 1: with the frames' own motion): both, carried
/// into that one's frame.
type RelativeFn = extern "C" fn(Address, *mut Pose, *mut Motion, f64, Address, u8, u8);

/// A place, then the turned rows, as X4's vector loads want them.
#[repr(C, align(16))]
struct Pose([f32; 16]);
/// A speed, then how something turns.
#[repr(C, align(16))]
struct Motion([f32; 8]);

/// `X4MP_SECTOR_FLOWN` is on.
static IS_TEST: AtomicBool = AtomicBool::new(false);
/// The ship of the test, by its runtime ID, and since which step.
static CHOSEN: Cell<(u64, u64)> = Cell::new((0, 0));
/// What this PC told last, and in which step.
static LAST: Cell<(Numbers, u64)> = Cell::new(([0; records::NUMBERS], 0));
/// The ship each slot told last, its sector and the step it was done in: the same on every PC.
static NEWEST: [Cell<[u64; 3]>; PLAYERS_MAX + 1] = [const { Cell::new([0; 3]) }; PLAYERS_MAX + 1];
/// That record, and the step it was read after: the same on every PC.
static RECORD: [Cell<(Numbers, u64)>; PLAYERS_MAX + 1] =
    [const { Cell::new(([0; records::NUMBERS], 0)) }; PLAYERS_MAX + 1];
/// How much faster that ship flew from step to step (`gain`) between the last two of each slot's records, and between the two
/// before them: the same on every PC.
static GAINS: [Cell<[f32; 2]>; PLAYERS_MAX + 1] = [const { Cell::new([0.0; 2]) }; PLAYERS_MAX + 1];

/// Such records of this PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and those whose ship hung on something nobody else has.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Records done, of every slot,
static DONE: AtomicU64 = AtomicU64::new(0);
/// one number made of them: both the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those whose ship had left that sector, or was not here.
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// Those whose ship hung on something that is not here.
static NOTHING_THERE: AtomicU64 = AtomicU64::new(0);
/// Those that were read before the ship was put anew.
static OLD: AtomicU64 = AtomicU64::new(0);
/// Looks at a player at the helm that were answered for the ship.
static HELMS: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_TEST.store(length == 1 && text[0] == b'1', Relaxed);
    CHOSEN.set((0, 0));
    LAST.set(([0; records::NUMBERS], 0));
    NEWEST.iter().for_each(|own| own.set([0; 3]));
    RECORD.iter().for_each(|own| own.set(([0; records::NUMBERS], 0)));
    GAINS.iter().for_each(|own| own.set([0.0; 2]));
}

/// Two numbers as one.
fn two(low: f32, high: f32) -> u64 {
    u64::from(low.to_bits()) | u64::from(high.to_bits()) << 32
}

/// The first of them,
fn low(two: u64) -> f32 {
    f32::from_bits(two as u32)
}

/// and the other one.
fn high(two: u64) -> f32 {
    f32::from_bits((two >> 32) as u32)
}

/// `number`, from -`most` to `most`, in so many bits; 0 comes out as 0.
fn small(number: f32, most: f32, bits: u32) -> u64 {
    let steps = f64::from((1u32 << bits) - 2);
    let part = (f64::from(number / most) + 1.0) / 2.0;
    u64::from(to_u32_c(part.clamp(0.0, 1.0) * steps + 0.5))
}

/// The number that `small` made of it.
fn grown(number: u64, most: f32, bits: u32) -> f32 {
    let (all, steps) = ((1u64 << bits) - 1, (1u64 << bits) - 2);
    ((number & all) as f32 / steps as f32 * 2.0 - 1.0) * most
}

/// Three rows at right angles as one number: a turn about an axis, without the greatest of its four numbers.
pub(super) fn turn_in([right, up, ahead]: [Three; 3]) -> u64 {
    let ([a, d, g], [b, e, h], [c, f, i]) = (right, up, ahead);
    // Four times each number's square, and four times its products with the others.
    let squares = [1.0 + a + e + i, 1.0 + a - e - i, 1.0 - a + e - i, 1.0 - a - e + i];
    let (xy, xz, yz) = (d + b, g + c, h + f);
    let (wx, wy, wz) = (f - h, g - c, b - d);
    let with = [
        [squares[0], wx, wy, wz],
        [wx, squares[1], xy, xz],
        [wy, xy, squares[2], yz],
        [wz, xz, yz, squares[3]],
    ];
    let most = (1..4).fold(0, |most, next| if squares[next] > squares[most] { next } else { most });
    let whole = sqrtf(squares[most].max(1.0)) * 2.0;
    let others = (0..4).filter(|&at| at != most).map(|at| with[most][at] / whole);
    others.fold(most as u64, |all, own| all << TURN_BITS | small(own, TURN_MOST, TURN_BITS))
}

/// The rows of `turn_in`'s number: the same on every PC, to the last bit.
pub(super) fn turn_of(number: u64) -> [Three; 3] {
    let most = (number >> (3 * TURN_BITS)) as usize & 3;
    let mut own = [0.0f32; 4];
    let mut left = 1.0;
    for (nth, at) in (0..4).filter(|&at| at != most).enumerate() {
        own[at] = grown(number >> (TURN_BITS * (2 - nth as u32)), TURN_MOST, TURN_BITS);
        left -= own[at] * own[at];
    }
    own[most] = sqrtf(left.max(0.0));
    let [w, x, y, z] = own;
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
        [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x)],
        [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// The record that says the ship with the first of these keys hangs on the second one's, in the sector with the third, and
/// flies as `flight` says after step `tick`. None: that is no way to fly.
pub(super) fn numbers_of([ship, parent, sector]: [u64; 3], flight: &Flight, tick: u64) -> Option<Numbers> {
    let pose = &flight.pose;
    let speed = &flight.speed;
    if !pose.iter().chain(speed).all(|own| own.is_finite()) {
        return None;
    }
    let row = |at: usize| [pose[at], pose[at + 1], pose[at + 2]];
    let spin = speed[4..7].iter().fold(0, |all, &own| all << SPIN_BITS | small(own, SPIN_MOST, SPIN_BITS));
    Some([
        ship,
        parent,
        sector,
        two(pose[0], pose[1]),
        two(pose[2], speed[0]),
        two(speed[1], speed[2]),
        turn_in([row(4), row(8), row(12)]),
        spin << STEP_BITS | tick & STEP_MOST,
    ])
}

/// The step after which the ship of a record was read, seen from the later step `now`.
pub(super) const fn read_after(numbers: &Numbers, now: u64) -> u64 {
    now.saturating_sub(now.wrapping_sub(numbers[records::NUMBERS - 1]) & STEP_MOST)
}

/// Both say the same of a ship, whenever they were read.
pub(super) fn is_same(own: &Numbers, other: &Numbers) -> bool {
    let without_step = |numbers: &Numbers| {
        let mut numbers = *numbers;
        numbers[records::NUMBERS - 1] |= STEP_MOST;
        numbers
    };
    without_step(own) == without_step(other)
}

/// How the ship of a record flies; what it hangs on is its reader's to say.
pub(super) fn flight_in(numbers: &Numbers) -> Flight {
    let &[_, _, _, first, second, third, turn, spin] = numbers;
    let mut flight = Flight { pose: Flight::MIDDLE, speed: [0.0; 8], parent: 0, duty: 0, dock: 0 };
    [flight.pose[0], flight.pose[1], flight.pose[2]] = [low(first), high(first), low(second)];
    for (at, row) in [4, 8, 12].into_iter().zip(turn_of(turn)) {
        flight.pose[at..at + 3].copy_from_slice(&row);
    }
    [flight.speed[0], flight.speed[1], flight.speed[2]] = [high(second), low(third), high(third)];
    for (nth, own) in flight.speed[4..7].iter_mut().enumerate() {
        *own = grown(spin >> (STEP_BITS + SPIN_BITS * (2 - nth as u32)), SPIN_MOST, SPIN_BITS);
    }
    flight
}

/// The runtime ID of the object at `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// How the ship at `ship` flies in the frame of `space`, a sector or a zone.
pub(super) fn flight_in_space(ship: Address, space: Address) -> Option<Flight> {
    let now = tls::block_load(thread_state::GAME_TIME)?;
    let (mut pose, mut motion) = (Pose(Flight::MIDDLE), Motion([0.0; 8]));
    let relative = component::function::GET_TRANSFORM_AND_VELOCITY_RELATIVE_TO.as_c_fn::<RelativeFn>();
    relative(ship, &raw mut pose, &raw mut motion, now, space, 0, 1);
    Some(Flight { pose: pose.0, speed: motion.0, parent: runtime_of(space), duty: 0, dock: 0 })
}

/// The zone in which this PC told the ship `key` last, when it is one of the sector `sector`, and every PC has it.
fn last_zone(key: u64, sector: u64) -> Option<(u64, Address)> {
    let ([ship, zone, place, ..], _) = LAST.get();
    let is_right = ship == key && place == sector && zone != sector && bays::is_zone(zone);
    // On a highway the numbers would be metres to nobody: `flight_in_space` has metres, X4 the way done.
    let own = leave::here(zone).filter(|&own| is_right && !laid_out::is_highway(own))?;
    leave::key_told(runtime_of(own)).map(|_| (zone, own))
}

/// How the ship at `ship` flies in this moment, for a record (`go` takes it in). None: nobody else would know the ship, or
/// it is in no sector.
pub(super) fn write(ship: Address, tick: u64) -> Option<Numbers> {
    let look = || {
        let key = leave::key_told(runtime_of(ship))?;
        let sector = local::sector_key(ship.value());
        let space = leave::here(sector)?;
        let flight = told::flight_of(ship)?;
        if let Some(parent) = leave::key_told(flight.parent) {
            return numbers_of([key, parent, sector], &flight, tick);
        }
        let is_coming = open_zones::wants(flight.parent);
        let last = last_zone(key, sector).filter(|_| is_coming);
        if let Some((zone, own)) = last {
            return numbers_of([key, zone, sector], &flight_in_space(ship, own)?, tick);
        }
        count(&NAMELESS);
        numbers_of([key, sector, sector], &flight_in_space(ship, space)?, tick)
    };
    match access_read::slot_of(ship) {
        slot @ 1.. if path_transforms::has_player_controller(ship) => {
            mission_owners::as_player(slot, look).unwrap_or_else(look)
        }
        _ => look(),
    }
}

/// The ship this PC tells of in step `tick`.
fn ship(tick: u64) -> Option<Address> {
    let own = view_points::local_slot_now();
    if PLAN.rule() == Some(Rule::Near) {
        return view_points::player_ship(own).map(Address::of);
    }
    let (chosen, since) = CHOSEN.get();
    let is_right = |own: &Address| decides(local::sector_key(own.value())) == Decides::Here;
    if let Some(chosen) = told::ship_of(chosen).filter(is_right).filter(|_| tick < since + STAYS) {
        return Some(chosen);
    }
    let sectors = (0..PLAN.count()).filter_map(|place| PLAN.named(place)).filter(|&(_, slot)| slot == own);
    let runtime = sectors.filter_map(|(key, _)| told::some_ship(key)).next().unwrap_or(0);
    CHOSEN.set((runtime, tick));
    told::ship_of(runtime)
}

/// Before this PC's message of step `tick`: what it has to say of the ship.
pub(super) fn due(tick: u64) -> Option<Numbers> {
    let is_on = super::is_shared() && (IS_TEST.load(Relaxed) || PLAN.rule() == Some(Rule::Near));
    if !is_on || !tick.is_multiple_of(EVERY) {
        return None;
    }
    let is_ours = |own: &Address| {
        let sector = local::sector_key(own.value());
        pilot::is_ship(*own) && (decides(sector) == Decides::Here || flies::is_so(sector))
    };
    let numbers = write(ship(tick).filter(is_ours)?, tick)?;
    let (last, when) = LAST.get();
    (!is_same(&numbers, &last) || tick >= when + AGAIN).then_some(numbers)
}

/// It has waited for long.
pub(super) fn waits_long(tick: u64) -> bool {
    tick > LAST.get().1 + LONG
}

/// The message of step `tick` says `numbers`.
pub(super) fn went(numbers: &Numbers, tick: u64) {
    LAST.set((*numbers, tick));
    count(&TOLD);
}

/// Every PC in the same step: the ship of a record of `slot` flies so for all scripts from outside.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let [key, parent, sector, ..] = *numbers;
    let is_there = |own: &Address| pilot::is_ship(*own) && local::sector_key(own.value()) == sector;
    let own = leave::here(key).filter(is_there).filter(|_| decides(sector) != Decides::Everyone);
    let all = numbers.iter().fold(u64::from(own.is_some()), |all, &own| lockstep::mix(all ^ own));
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, all, 0, 0), Relaxed);
    count(&DONE);
    let read = read_after(numbers, gate::tick());
    if ship_put::is_before(slot, read) {
        return count(&OLD);
    }
    // Before any look at what is here: `newest` has to say the same on every PC.
    if let Some((record, gains)) = RECORD.get(slot as usize).zip(GAINS.get(slot as usize)) {
        let last = record.get();
        record.set((*numbers, read));
        gains.set([gain(&last, &(*numbers, read)), gains.get()[0]]);
    }
    let Some(own) = own else {
        return count(&ELSEWHERE);
    };
    let parent = leave::runtime_of(parent);
    if registry::find(parent).is_none() {
        count(&NOTHING_THERE);
    }
    told::flies(own, sector, Flight { parent, ..flight_in(numbers) });
    if let Some(newest) = NEWEST.get(slot as usize) {
        newest.set([key, sector, gate::tick()]);
    }
}

/// How far along the highway with the key `road` the first of the players' ships in `records` is that was told to hang on it
/// and read less than `FRESH` steps before step `tick`: from 0 to 1, as X4 takes it. None: nobody rides there.
pub(super) fn rider_in(records: impl Iterator<Item = (Numbers, u64)>, road: u64, tick: u64) -> Option<f32> {
    let mut riders =
        records.filter(|&([_, parent, ..], read)| road != 0 && parent == road && tick < read + FRESH);
    // On a highway X4 has the way done where else a place's third number stands.
    riders.next().map(|(numbers, _)| flight_in(&numbers).pose[2].clamp(0.0, 1.0))
}

/// That on the highway with the key `road` by what the players' PCs told last: the same on every PC.
pub(super) fn rider_on(road: u64) -> Option<f32> {
    rider_in(RECORD.iter().map(Cell::get), road, gate::tick())
}

/// How `ship`, which player `player` flies, flew after a step behind `since`, as their PC told last, seen from its sector, and
/// after which step. None: nothing newer was told of it there. The same on every PC.
pub(super) fn newest(player: u32, ship: Address, since: u64) -> Option<(Flies, u64)> {
    let (numbers, read) = RECORD.get(player as usize)?.get();
    let [key, parent, sector, ..] = numbers;
    let is_its = read > since
        && read <= gate::tick()
        && leave::here(key) == Some(ship)
        && local::sector_key(ship.value()) == sector;
    if !is_its {
        return None;
    }
    let Flight { pose, speed, .. } = flight_in(&numbers);
    let three = |own: &[f32], at: usize| [own[at], own[at + 1], own[at + 2]];
    let [at, right, up, ahead] = [0, 4, 8, 12].map(|at| three(&pose, at));
    let flies = [at, right, up, ahead, three(&speed, 0), three(&speed, 4)];
    Some((carry::from_sector(ship, leave::runtime_of(parent), flies)?, read))
}

/// Metres a second the ship of `new` flew faster from step to step than in the record `last`; below 0: it braked. 0: that is
/// another ship, hangs on something else or was read long before, and nothing is known of how it came to its speed.
pub(super) fn gain(last: &(Numbers, u64), new: &(Numbers, u64)) -> f32 {
    let steps = new.1.saturating_sub(last.1);
    if last.0[..3] != new.0[..3] || !(1..=LONG).contains(&steps) {
        return 0.0;
    }
    let [was, is] = [last, new].map(|(numbers, _)| {
        let [x, y, z, ..] = flight_in(numbers).speed;
        sqrtf(x * x + y * y + z * z)
    });
    (is - was) / steps as f32
}

/// The smaller of two gains, 0 when one was up and one down: a jolt, as of a hit, or where a ship has just begun or ended to
/// brake, is not how it flies on.
pub(super) fn lasting([last, before]: [f32; 2]) -> f32 {
    if last * before <= 0.0 {
        0.0
    } else if last.abs() < before.abs() {
        last
    } else {
        before
    }
}

/// How much faster the ship of `newest` flies from step to step: the same on every PC.
pub(super) fn gain_of(player: u32) -> f32 {
    GAINS.get(player as usize).map_or(0.0, |own| lasting(own.get()))
}

/// Where `ship`, which player `player` flies, is in its sector, and how it is turned (`angles_of`), as their PC told it last.
/// None: nothing was told of it lately. The same on every PC.
pub(super) fn place(player: u32, ship: Address) -> Option<[f32; 6]> {
    let ([[x, y, z], right, up, ahead, ..], _) = newest(player, ship, gate::tick().saturating_sub(FRESH))?;
    let [yaw, pitch, roll] = angles_of([right, up, ahead]);
    Some([x, y, z, yaw, pitch, roll])
}

/// Yaw, pitch and roll in radians of something turned so, as X4 answers a menu that asks where an object is (0x1a2600). By our
/// own arithmetic, which gives the same on every processor.
pub(super) fn angles_of([right, up, ahead]: [Three; 3]) -> Three {
    let angle = |y: f32, x: f32| atan2(y.into(), x.into()) as f32;
    let level = sqrtf(ahead[0] * ahead[0] + ahead[2] * ahead[2]);
    [angle(ahead[0], ahead[2]), angle(ahead[1], level), angle(-right[1], up[1])]
}

/// One of `newest` says the ship `key` of the sector `sector` was told so shortly before step `tick`.
pub(super) fn is_fresh(newest: impl Iterator<Item = [u64; 3]>, key: u64, sector: u64, tick: u64) -> bool {
    let mut own = newest.filter(|&[ship, place, _]| key != 0 && [ship, place] == [key, sector]);
    own.any(|[_, _, when]| tick < when + FRESH)
}

/// The ship with the key `key`, in the sector `sector`, flies as such a record said, and not as a turn says that is done now:
/// the same on every PC.
pub(super) fn is_newer(key: u64, sector: u64) -> bool {
    is_fresh(NEWEST.iter().map(Cell::get), key, sector, gate::tick())
}

/// The player `person` sits at the controls of `ship`. X4 has player 1 at the ship's pilot post; the others stand there in
/// their own turn alone. Who sits at a turret or a console flies nothing.
fn is_at_helm(person: Address, ship: Address) -> bool {
    let own = Some((person, ship));
    pilot::of(ship) == Some(person)
        || (2..=PLAYERS_MAX as u32)
            .any(|slot| pilot_slots::at_controls(slot) == own && pilot_fire::at_helm(slot, ship))
}

/// A script asks for the property of the object at `object` whose number `number` gives. The object to ask instead: the ship
/// of a player at the helm, when that is told.
pub(super) fn asked(object: usize, number: impl FnOnce() -> u32) -> usize {
    if DONE.load(Relaxed) == 0 || !told::is_outside() || !HELM.contains(&number()) {
        return object;
    }
    let person = Address::new(object);
    let is_player = || person.component()?.is_class(component::proposed::CLASS_PLAYER as i32);
    if is_player() != Some(true) {
        return object;
    }
    let Some(ship) = ship_over(person).filter(|&ship| is_at_helm(person, ship)) else {
        return object;
    };
    let key = leave::key_of(runtime_of(ship)).unwrap_or(0);
    if !is_newer(key, local::sector_key(ship.value())) {
        return object;
    }
    count(&HELMS);
    ship.value()
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_fn_told", TOLD.load(Relaxed));
    row.u64("sown_fn_nameless", NAMELESS.load(Relaxed));
    row.u64("sown_fn_done", DONE.load(Relaxed));
    row.u64("sown_fn_sum", SUM.load(Relaxed));
    row.u64("sown_fn_elsewhere", ELSEWHERE.load(Relaxed));
    row.u64("sown_fn_nothing", NOTHING_THERE.load(Relaxed));
    row.u64("sown_fn_old", OLD.load(Relaxed));
    row.u64("sown_fn_helms", HELMS.load(Relaxed));
}

/// What the log and the spacesuit of a player ask (players/input/pilot_inputs_kept_lua.h): six numbers.
mod to_c {
    use x4::c::slice_mut;

    x4::c_api_function! {
        [] x4sown told_place(player: u32, runtime: u64, out: *mut f32) -> i32 = {
            let place = super::super::told_place(player, runtime);
            place.iter().for_each(|place| slice_mut(out, place.len()).copy_from_slice(place));
            i32::from(place.is_some())
        }
    }
}
