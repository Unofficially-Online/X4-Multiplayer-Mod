//! WHO LETS THE SHIPS OF A COORDINATION POINT GO (row 489; `points` says what a point is). X4 counts who has come to a point, and the
//! last one there releases all: on every PC by itself. But who has come in a sector with an owner only that PC knows at once, the
//! others hear of it with the next list of the ship's orders. So (READING) the last one released the ships on some PCs and not on
//! others, and a ship that every PC works out went on alone there.
//!
//! While this is on X4 does not release a player's point by itself: not when somebody comes (`on_full`), nor when a click sets it to
//! (`on_switch`), nor when a ship is added (`on_join`) or taken off (`on_leave`). The PC on which the last one comes sees
//! that all are there, or the first, and tells it. In the step of that record every PC has X4 release the point, as a click on
//! "release" does. In a sector that is everybody's the lowest slot tells. When two ships come at the same time on two PCs, each
//! sees the other one still on its way: so the lowest slot looks once more every `points::EVERY` steps, when the lists are there.
//! What a player releases by a click is done on every PC as ever. So are the points of X4's own script of a fleet's attack, which
//! are in nobody's list: not covered.
//! A copy whose owner works it out is not told by an event: X4 would post one at a ship nobody works out here. Its owner's X4 does.
//!
//! When a ship's orders are made anew, at a border or as another PC's list of them comes, the old ones leave their points before the new
//! ones are there: whoever waits would stand alone for that moment, and be released. So then nobody is, by X4 or by a word, with the
//! switch or without (`points::had`).
//!
//! An order that is made anew at a border while the word is on its way has to come once more. By then the others are gone, for the
//! order of a released ship ends: it is the last one, and goes on, too.
//!
//! What it costs: the ships go on as late as a player's own click is done, `sown_pt_steps`, the longest time from the word to its
//! step. So it has a switch, `native_gate_sector_points`, the same for every PC. Without it players can use no points while sectors have
//! owners: their clicks are refused on every PC (`is_closed`), and the fault comes only from points a save of another game has.
//! `native_gate_sector_points='x4'` is for test games alone, to show the fault: the clicks work, and X4 releases by itself.
//! `sown_pt_on`: 1 it is on, 2 as in such a test. `sown_pt_held`: how often X4 was about to ask whether a point is full, each PC's own, `sown_pt_said`: words
//! this PC told. `sown_pt_let_go`, releases by such a word, and `sown_pt_let_sum`, who was released among the ships every PC works
//! out, are the same everywhere. The goal is 0 for `sown_pt_stuck`, points that stayed full for more than `LONG` steps on this PC,
//! counted without the switch, too.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate, image, lockstep, mem};

use super::commands::{Runs, tells};
use super::events::count;
use super::points::{self, BY_ITSELF, HOW_FAR, IS_THERE, Point, REACHED, how_far};
use super::records::{self, Numbers};
use super::trade::sites::{Site, original};
use super::wanted::x4s;
use super::{Decides, PLAN, requested};
use crate::determinism::attention::view_points;

/// (the map, the point as in an order, what its node has from `BY_ITSELF` on): somebody has come, and X4 releases all when all have,
/// or the first is enough.
pub(super) type FullFn = extern "C" fn(Address, Address, Address);
/// (the map, the point as in an order, whether the last one to come releases all, whether the first does, 1: only set that): X4 sets
/// the two switches, and releases all at once when enough are there.
pub(super) type SwitchFn = extern "C" fn(Address, Address, u8, u8, u8);
/// (the map, the point as in an order, the order, 1: only add it): X4 ties an order to a point, and releases all when that one was
/// there already and now enough are.
pub(super) type JoinFn = extern "C" fn(Address, Address, Address, u8);
/// (the map, the point as in an order, the order): X4 takes an order off its point, and releases all when those left are all there.
pub(super) type LeaveFn = extern "C" fn(Address, Address, Address);
/// (two it does not read, what a node has from `BY_ITSELF` on): X4 releases all that are there.
type GoFn = extern "C" fn(usize, usize, Address);
/// See `GoFn`.
const GO: u32 = 0x108_50d0;
/// It with the SHA-256 of its first 16 bytes, the same on 9.00 and 634655.
const CALLED: [(u32, &CStr); 1] = [(GO, c"58d8f4dd293bf2ec37bbd5d93bb818ebf556e87b7be85a6f28f0781fbcb8a9a7")];

/// In place of a node's two switches: both off, and behind them that X4 keeps the node when it has no orders.
const OFF_BUT_KEPT: u32 = 1 << 16;
/// How far an order is that X4 has released.
const IS_RELEASED: u32 = 4;
/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// A word about a point that is not done after so many steps is told again.
const AGAIN: u64 = 128;
/// See `sown_pt_stuck`.
const LONG: u64 = 100;
/// In `FULL_SINCE`: counted.
const COUNTED: u64 = u64::MAX;
/// Each company's points have a thousand numbers of their own (`uirep_point_number`), of which X4's map offers ten. So many companies
/// and points of one there is room for.
const BAND: u32 = 1000;
const NUMBERS: [usize; 2] = [16, 16];
/// The random word's domain of the sum, "X4LETSGO".
const DOMAIN: u64 = 0x5834_4c45_5453_474f;

/// See the head.
static IS_ON: AtomicBool = AtomicBool::new(false);
/// See the head: a test game in which X4 releases.
static IS_X4S: AtomicBool = AtomicBool::new(false);
static HELD: AtomicU64 = AtomicU64::new(0);
static SAID: AtomicU64 = AtomicU64::new(0);
static LET_GO: AtomicU64 = AtomicU64::new(0);
static LET_SUM: AtomicU64 = AtomicU64::new(0);
static STEPS_MAX: AtomicU64 = AtomicU64::new(0);
static STUCK: AtomicU64 = AtomicU64::new(0);
/// The step behind the one in which this PC told that a point is full; 0: it has not, or that is done.
static TOLD: [AtomicU64; NUMBERS[0] * NUMBERS[1]] = [const { AtomicU64::new(0) }; NUMBERS[0] * NUMBERS[1]];
/// The step in which a point was first seen full; 0: it is not.
static FULL_SINCE: [AtomicU64; NUMBERS[0] * NUMBERS[1]] =
    [const { AtomicU64::new(0) }; NUMBERS[0] * NUMBERS[1]];

/// X4's function is the one we know.
pub(super) fn prepared() -> bool {
    CALLED.iter().all(|&(rva, digest)| {
        image::mapped(rva) && mem::hash_ok_at(image::address(rva).as_c().cast_const(), 16, digest)
    })
}

/// Another session begins.
pub(super) fn forget() {
    IS_ON.store(false, Relaxed);
    IS_X4S.store(false, Relaxed);
    let own = [&HELD, &SAID, &LET_GO, &LET_SUM, &STEPS_MAX, &STUCK];
    own.into_iter().chain(&TOLD).chain(&FULL_SINCE).for_each(|own| own.store(0, Relaxed));
}

/// The session has it on, or is a test in which X4 releases by itself (`is_x4s`).
fn is_wanted(is_x4s: bool) {
    IS_X4S.store(is_x4s, Relaxed);
    IS_ON.store(true, Relaxed);
}

/// Players can use no points: sectors have owners, and nothing releases a point for everybody.
fn is_closed() -> bool {
    requested() && PLAN.is_far() && !IS_ON.load(Relaxed)
}

/// The place of the point `number` in `TOLD` and `FULL_SINCE`.
pub(super) fn place(number: u32) -> usize {
    let [companies, points] = NUMBERS;
    (number / BAND) as usize % companies * points + (number % BAND) as usize % points
}

/// For session/own_snap/own_snap.h and presentation/ui/replay/ui_replay/queue.h.
mod to_c {
    x4::c_api_function! { [] x4sown points_on(is_x4s: u32) = super::is_wanted(is_x4s != 0) }
    x4::c_api_function! { [] x4sown points_closed() -> i32 = i32::from(super::is_closed()) }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    let on = u64::from(IS_ON.load(Relaxed)) + u64::from(IS_X4S.load(Relaxed));
    row.u64("sown_pt_on", on).u64("sown_pt_held", HELD.load(Relaxed));
    row.u64("sown_pt_said", SAID.load(Relaxed)).u64("sown_pt_let_go", LET_GO.load(Relaxed));
    row.hex_u64("sown_pt_let_sum", LET_SUM.load(Relaxed)).u64("sown_pt_steps", STEPS_MAX.load(Relaxed));
    row.u64("sown_pt_stuck", STUCK.load(Relaxed));
}

/// X4 does not release the points of players by itself.
fn holds() -> bool {
    let is_ours = IS_ON.load(Relaxed) && !IS_X4S.load(Relaxed);
    is_ours && requested() && gate::on_frame_thread() && gate::boot_phase() == 3
}

/// This PC is the one of the lowest slot.
fn is_lowest() -> bool {
    let first = records::first_there();
    first != 0 && first == view_points::local_slot_now()
}

/// Enough have come to `point`, as X4 has it.
pub(super) fn is_full(point: &Point) -> bool {
    let [all, first] = point.by_itself;
    point.reached > 0 && (first || all && point.reached as usize == point.count())
}

/// Somebody has come to a point, and X4 is about to ask whether it is full.
pub(super) extern "C" fn on_full(map: Address, its: Address, has: Address) {
    let point = Point::behind(has);
    if !holds() || !point.of.is_null() {
        return original::<FullFn>(Site::PointFull)(map, its, has);
    }
    count(&HELD);
    let is_ours = match tells() {
        Runs::Here => true,
        Runs::Everyone => is_lowest(),
        Runs::Elsewhere => false,
    };
    if is_ours && is_full(&point) {
        tell(point.number);
    }
}

/// The point `its` says, as an order does, when a player gave it and X4 must not release it by itself.
fn held(its: Address) -> Option<u32> {
    let [of, number] = its.load_plain::<[u64; 2]>();
    (of == 0 && number as u32 != 0 && (points::are_anew() || holds())).then_some(number as u32)
}

/// X4 has changed something about the point `number`, and we held its release: a word may be due.
fn look_at(number: u32) {
    if !points::are_anew() {
        points::with_number(number).iter().for_each(look);
    }
}

/// X4 sets a point's two switches, by a player's click or a script.
pub(super) extern "C" fn on_switch(map: Address, its: Address, all: u8, first: u8, only: u8) {
    let held = held(its);
    original::<SwitchFn>(Site::PointSwitch)(map, its, all, first, if held.is_some() { 1 } else { only });
    held.into_iter().for_each(look_at);
}

/// X4 ties `order` to a point.
pub(super) extern "C" fn on_join(map: Address, its: Address, order: Address, only: u8) {
    let held = held(its);
    original::<JoinFn>(Site::PointJoins)(map, its, order, if held.is_some() { 1 } else { only });
    held.into_iter().for_each(look_at);
}

/// X4 takes `order` off its point. It has no word for doing that alone: so the two switches are off meanwhile.
pub(super) extern "C" fn on_leave(map: Address, its: Address, order: Address) {
    let leaves = || original::<LeaveFn>(Site::PointLeaves)(map, its, order);
    let point = held(its).and_then(points::with_number);
    let Some(point) = point.filter(|point| point.by_itself != [false; 2]) else {
        return leaves();
    };
    let switches = point.node.offset(BY_ITSELF[0]);
    let before = switches.load_plain::<u32>();
    switches.store_plain::<u32>(OFF_BUT_KEPT);
    leaves();
    switches.store_plain::<u32>(before);
    look_at(point.number);
}

/// Every PC, `points::EVERY` steps after the last look and behind a change a click makes: `point` is there.
pub(super) fn look(point: &Point) {
    if !point.of.is_null() {
        return;
    }
    let since = &FULL_SINCE[place(point.number)];
    let (next, is_stuck) = stays_full(since.load(Relaxed), is_full(point), gate::tick());
    since.store(next, Relaxed);
    STUCK.fetch_add(is_stuck.into(), Relaxed);
    if is_full(point) && is_lowest() && holds() {
        tell(point.number);
    }
}

/// A point was full `since` that step, and `is_full` in step `tick`, or not: since when it is now, and whether that is too long, which
/// is said once.
pub(super) fn stays_full(since: u64, is_full: bool, tick: u64) -> (u64, bool) {
    match since {
        _ if !is_full => (0, false),
        0 => (tick.max(1), false),
        COUNTED => (COUNTED, false),
        _ if tick > since + LONG => (COUNTED, true),
        _ => (since, false),
    }
}

/// Tell that the point `number` is full, when that word is not on its way already.
fn tell(number: u32) {
    let tick = gate::tick();
    let told = &TOLD[place(number)];
    let before = told.load(Relaxed);
    if before != 0 && tick < before + AGAIN || records::free() <= SPARE {
        return; // `look` comes back to it
    }
    if records::tell_first(records::RELEASE, &[number.into(), 0, 0, 0, 0, 0, 0, tick]) {
        told.store(tick + 1, Relaxed);
        count(&SAID);
    }
}

/// The copies in `point` that have come there, those `is_theirs` says yes to, go on without X4's event. Their owner's X4 tells them.
pub(super) fn lets_copies_go(point: &Point, is_theirs: impl Fn(Address) -> bool) {
    let mut left = point.reached;
    for order in point.orders().filter(|&order| how_far(order) == IS_THERE && is_theirs(order)) {
        order.offset(HOW_FAR).store_plain::<u32>(IS_RELEASED);
        left = left.saturating_sub(1);
    }
    point.node.offset(REACHED).store_plain::<u32>(left);
}

/// Every PC: the point is full, and its ships go on.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let [number, .., told] = *numbers;
    if slot == view_points::local_slot_now() {
        TOLD[place(number as u32)].store(0, Relaxed);
    }
    FULL_SINCE[place(number as u32)].store(0, Relaxed);
    count(&LET_GO);
    STEPS_MAX.fetch_max(gate::tick().saturating_sub(told), Relaxed);
    let Some(point) = points::with_number(number as u32) else {
        return; // its orders are over, or it has none here
    };
    let sum = points::number_of(&point, points::everybodys);
    if sum != 0 {
        LET_SUM.store(lockstep::seed(DOMAIN, LET_SUM.load(Relaxed), gate::tick(), number, sum, 0), Relaxed);
    }
    lets_copies_go(&point, |order| points::decided(order) == Some(Decides::Elsewhere));
    x4s::<GoFn>(GO)(0, 0, point.node.offset(BY_ITSELF[0]));
}
