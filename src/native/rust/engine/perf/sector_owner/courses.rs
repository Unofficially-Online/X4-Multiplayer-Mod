//! WHERE A PLAYER'S AUTOPILOT BELIEVES IT IS GOING (row 521), for the log. A WITNESS: it reads, and changes nothing.
//! MEASURED (the public server, 0.29.9.3, 31 December, the log of the player's own PC): an autopilot that had been on through five
//! borders came through the gate of a sixth, into a sector of its own PC, and flew on for 840 steps to where nothing is. Switched
//! off and on by hand it turned to the next gate at once, past which its line went by 450 m, 210 km ahead. The same mission was
//! active all the time, the script's goal had not changed in those steps (`computers`), and the player's company knew that gate and
//! both sectors behind it. No row said where the ship's way led then, nor what the mission asked for.
//!
//! So while an autopilot is on, every PC looks after the step, every `EACH` steps and whenever the ship has come into another
//! sector, and writes the row `SECTOR_OWNER_COURSE` when something is otherwise. `why`, in bits: 1 it has begun, 2 the script has
//! another goal, 4 another sector, 8 the mission asks for another goal, 16 the way has ended or there is one again, 32 the autopilot
//! is off, 64 once more, `EACH` steps or a little more behind 1 or 4.
//! `goal`: the script's own; `next`: what it could find no known way to (X4 puts the last one the player knows in the place of the
//! goal then, and never takes the old one back: READING, move.autopilot); `asks`: the goal the autopilot's key would take now, that of
//! the mission this PC has as the player's active one. Each is key, runtime ID, sector and the place at it in metres, 0 for none.
//! `ways`, in bits: 1 a course shown to the player, 2 unknown space allowed, 4 the way was cut short at the last one known, 8 the
//! mission allows unknown space. `points`: way points the ship has, then the `first` and the `last`, as a goal is written.
//! HOW TO READ IT: `goal` unlike `asks` behind a border is an old goal. Both alike and `first` no gate or road on the way there: the
//! way is wrong. `points=0` while the autopilot is on: the ship flies straight on and its script has not heard it.
//! On a PC that does not work the sector out the script stands still, and the ship's way is the one it had as it came in.
//!
//! In `PERF_NEXT`, each PC's own: `sown_ap_rows`, and `sown_ap_astray`, how often an autopilot was on for `LONG` looks in a row
//! without any way point in a sector this PC works out: the goal is 0.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{flight_point, mission_entry, nav_point, navigation_agent, value};
use x4::{Address, Cell, Row, registry};

use super::attention::runtime_of;
use super::events::count;
use super::{Decides, computers, decides, leave, local, rests, scans, values, wings, wrote};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::missions::mission_owners;
use crate::players::slots::pilot_slots;

/// Steps from one look to the next.
const EACH: u64 = 16;
/// So many looks in a row without a way point are no change of the way.
const LONG: u32 = 4;
/// Rows in a session, at most.
const MOST: u64 = 600;
/// In a mission: what its step asks for, 0 for nothing; the list of its goals, {begin, end}; and whether the way there may lead
/// through space nobody knows. In a goal: the object first, and the place at it (READING, the autopilot's key, 0x72bdc0).
const KIND: usize = mission_entry::proposed::TARGETS;
const GOALS: usize = KIND + 0x68;
const UNKNOWN: usize = KIND + 0xc3;
const PLACE: usize = 0x20;
/// A point of a way, in bytes, and the place in it.
const POINT: usize = flight_point::proposed::SIZE as usize;
const POINT_PLACE: usize = flight_point::proposed::DATA as usize;

/// See `why` in the head.
pub(super) const BEGUN: u32 = 1;
pub(super) const GOAL: u32 = 2;
pub(super) const BORDER: u32 = 4;
pub(super) const ASKS: u32 = 8;
pub(super) const WAY: u32 = 16;
pub(super) const OVER: u32 = 32;
const AGAIN: u32 = 64;

/// What somebody flies to: its runtime ID, 0 for none, and the place at it, the bits of three numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Goal {
    pub(super) what: u64,
    pub(super) at: [u32; 3],
}

/// An autopilot at work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Course {
    /// See the head.
    pub(super) goal: Goal,
    pub(super) next: u64,
    pub(super) asks: Goal,
    pub(super) ways: u32,
    /// The sector the player is in, by its key,
    pub(super) sector: u64,
    /// and how many way points their ship has.
    pub(super) points: u32,
}

/// What is known of one player.
#[derive(Clone, Copy)]
struct Seen {
    /// None: no autopilot is on.
    course: Option<Course>,
    /// The step in which it began or the last border was crossed, 0: told once more by now.
    since: u64,
    /// Looks in a row without a way point.
    without: u32,
}

impl Seen {
    /// Nothing.
    const NONE: Self = Self { course: None, since: 0, without: 0 };
}

static SEEN: [Cell<Seen>; PLAYERS_MAX] = [const { Cell::new(Seen::NONE) }; PLAYERS_MAX];
/// See `sown_ap_rows` and `sown_ap_astray`.
static ROWS: AtomicU64 = AtomicU64::new(0);
static ASTRAY: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    SEEN.iter().for_each(|own| own.set(Seen::NONE));
    [&ROWS, &ASTRAY].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// What is otherwise from `was` to `now`, in the bits of the head; 0: nothing.
pub(super) fn why(was: Option<Course>, now: Option<Course>) -> u32 {
    let (was, now) = match (was, now) {
        (None, None) => return 0,
        (None, Some(_)) => return BEGUN,
        (Some(_), None) => return OVER,
        (Some(was), Some(now)) => (was, now),
    };
    let news = [
        ((was.goal, was.next, was.ways) != (now.goal, now.next, now.ways), GOAL),
        (was.sector != now.sector, BORDER),
        (was.asks != now.asks, ASKS),
        ((was.points == 0) != (now.points == 0), WAY),
    ];
    news.into_iter().filter(|&(is_so, _)| is_so).fold(0, |all, (_, bit)| all | bit)
}

/// So many looks in a row without a way point, behind `before` of them and one that found `points`.
pub(super) fn without(before: u32, points: u32) -> u32 {
    if points == 0 { before.saturating_add(1) } else { 0 }
}

/// The first three numbers of a place.
fn place(at: Address) -> [u32; 3] {
    at.read::<[u32; 3]>().unwrap_or_default()
}

/// The goal, what is next, and the ways of X4's script for the autopilot that `player`'s computer runs; None: it runs none.
fn of_script(player: Address) -> Option<(Goal, u64, u32)> {
    let (state, _) = computers::first(computers::computer_of(player)?)?;
    if !rests::is(state, computers::SCRIPTS[0]) {
        return None;
    }
    let thing = |name| {
        let held = rests::variable(state, name);
        held.filter(|&(kind, _)| kind == value::TYPE_COMPONENT).map_or(0, |(_, runtime)| runtime)
    };
    let at = rests::variable(state, b"$targetpos")
        .filter(|&(kind, own)| kind == value::proposed::SCRIPT_VALUE_TAG_POSITION && own != 0)
        .map_or([0; 3], |(_, own)| {
            let [x, y, z, _] = values::place_in(Address::new(own as usize));
            [x, y, z]
        });
    let is_so = |name| rests::variable(state, name).is_some_and(|(_, what)| what as u32 != 0);
    let marks = [is_so(b"$isguidance"), is_so(b"$useunknown"), is_so(b"$incompletepath")];
    let ways = marks.into_iter().rev().fold(0, |all, mark| all << 1 | u32::from(mark));
    Some((Goal { what: thing(b"$target"), at }, thing(b"$nexttarget"), ways))
}

/// What the key would take for the player in `slot`, and whether through unknown space (see `KIND`).
fn of_mission(slot: u32) -> (Goal, bool) {
    let none = (Goal::default(), false);
    let Some(mission) = mission_owners::shown_entry(slot) else { return none };
    let asks = mission.offset(KIND).read::<u32>().unwrap_or(0) != 0;
    let [begin, end] = mission.offset(GOALS).read::<[usize; 2]>().unwrap_or_default();
    if !asks || begin == end {
        return none;
    }
    let object = Address::new(begin).read::<Address>().filter(|own| !own.is_null());
    let Some(what) = object.map(runtime_of) else { return none };
    let may = mission.offset(UNKNOWN).read::<u8>().unwrap_or(0) != 0;
    (Goal { what, at: place(Address::new(begin + PLACE)) }, may)
}

/// The way points of `ship`: how many, the first and the last.
fn of_way(ship: Address) -> (u32, [Goal; 2]) {
    let list = wings::agent_of(runtime_of(ship)).map(|agent| agent.offset(navigation_agent::PATH_FIRST));
    let [begin, end] = list.and_then(|own| own.read::<[usize; 2]>()).unwrap_or_default();
    let many = if begin == 0 { 0 } else { end.saturating_sub(begin) / POINT };
    let point = |at: usize| {
        let own = Address::new(begin + at * POINT);
        let what = own.offset(nav_point::REFERENCE).read::<u64>().unwrap_or(0);
        Goal { what, at: place(own.offset(POINT_PLACE)) }
    };
    (many as u32, if many == 0 { [Goal::default(); 2] } else { [0, many - 1].map(point) })
}

/// Every PC after the step `tick`.
pub(super) fn go(tick: u64) {
    for (own, slot) in SEEN.iter().zip(1u32..) {
        let was = own.get();
        let is_on = pilot_slots::pilot_words(slot).map_or(was.course.is_some(), |(ship, _)| ship != 0);
        if !is_on && was.course.is_none() {
            continue;
        }
        let player = scans::player_in(slot);
        let ship = view_points::player_ship(slot).map(Address::of).filter(|_| is_on && !player.is_null());
        let sector = if player.is_null() { 0 } else { local::sector_key(player.value()) };
        let is_same = ship.is_some() && was.course.is_some_and(|own| own.sector == sector);
        if is_same && !tick.is_multiple_of(EACH) {
            continue;
        }
        let mut ends = [Goal::default(); 2];
        let course = ship.map(|ship| {
            let (goal, next, ways) = of_script(player).unwrap_or_default();
            let (asks, may) = of_mission(slot);
            let (points, both) = of_way(ship);
            ends = both;
            Course { goal, next, asks, ways: ways | u32::from(may) << 3, sector, points }
        });
        let without = course.map_or(0, |own| without(was.without, own.points));
        if without == LONG && decides(sector) != Decides::Elsewhere {
            count(&ASTRAY);
        }
        let mut news = why(was.course, course);
        let mut since = was.since;
        if news & (BEGUN | BORDER) != 0 {
            since = tick;
        } else if since != 0 && tick >= since + EACH {
            since = 0;
            news |= AGAIN;
        }
        own.set(Seen { course, since, without });
        if news != 0 && ROWS.load(Relaxed) < MOST {
            count(&ROWS);
            tell(tick, slot, news, course.or(was.course).unwrap_or_default(), ends);
        }
    }
}

/// The row of the player in `slot`; `ends`: the first and the last way point.
fn tell(tick: u64, slot: u32, why: u32, own: Course, [first, last]: [Goal; 2]) {
    wrote::write(|row| {
        row.append_text("SECTOR_OWNER_COURSE").u64("tick", tick).uint("slot", slot).uint("why", why);
        row.hex_u64("sector", own.sector).uint("ways", own.ways);
        goal(row, "goal", own.goal);
        goal(row, "next", Goal { what: own.next, ..Goal::default() });
        goal(row, "asks", own.asks);
        row.uint("points", own.points);
        goal(row, "first", first);
        goal(row, "last", last);
        true
    });
}

/// `own` in the row `row` under `name`.
fn goal(row: &mut Row<'_>, name: &str, own: Goal) {
    let thing = Some(own.what).filter(|&what| what != 0).and_then(registry::find).map(Address::of);
    let sector = thing.map_or(0, |thing| local::sector_key(thing.value()));
    row.key(name).append_hex_u64(leave::key_told(own.what).unwrap_or(0));
    row.append_text(":").append_hex_u64(own.what).append_text(":").append_hex_u64(sector);
    for part in own.at {
        row.append_text(":").append_fixed(f64::from(f32::from_bits(part)), 0);
    }
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ap_rows", ROWS.load(Relaxed)).u64("sown_ap_astray", ASTRAY.load(Relaxed));
}
