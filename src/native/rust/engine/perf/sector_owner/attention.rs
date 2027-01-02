//! How near a player is to a thing, as X4's scripts see it: in the same room, nearby, in view, somewhere in the sector. X4
//! works that out from the views that count on this PC, and by the rule `near` a PC counts those of its own places
//! alone. What player 2 stands in is nearby on PC 2 and far away on PC 1. The missions' scripts run on every PC and go by
//! it: when somebody comes near a station they make its rooms and the people in them, and take them away again; people
//! talk when somebody is in the room; data leaks are there while somebody can see them. MEASURED on 23 December with
//! sector loading alone: at step 305 one PC made 14 missions the other did not.
//! So such a script gets what the owner of the place told, on the owner's PC too. In a place that every PC works out it gets
//! what X4 has there, which is the same everywhere.
//!
//! The owner tells each change after the step it came in (`say`), ahead of the events of that step (`happened`): the script
//! that hears of a change asks for the thing's nearness next. While some of them wait for room the events wait too. When a
//! sector gets an owner the world is the same everywhere: from then the list has all its ships, stations and zones.
//! What is in a ship that goes to another sector keeps its level there (`enters`).
//! Of rooms and walkable modules it has only those with somebody near; people and all else that X4 gives the nearness of
//! what they are in get that from the list as well (`level_of`).
//! Rooms that are near when their sector gets an owner do not change then: the owner tells of them at once, in every station
//! and ship near its player (`rooms_in`), or nobody hears of them, nor of the people in them. MEASURED (docks15-walk):
//! player 2 came to a wharf in 900, when its sector was everybody's: the wharf went to 9 on both PCs, a pilot in it to 10; then
//! PC 2 got the sector. In 2,049 that pilot walks to the chair of his ship, just built, and his script asks each step whether
//! somebody is near him and the chair within 3 m: that came true on PC 2 alone, in 2,060. INFERENCE: without a body on PC 1 he
//! was at the end of his way at once there, in the ship, and that was less near than the bay he walked in on PC 2.
//! So somebody who is told of is as near as what they were told to be in (`persons::holder_of`), whatever this PC has them in.
//! ROOMS HANG ON WHAT IS NO ROOM, TOO (`HOLDERS`): a cell or a cabin a transporter leads to on a nav context, and in a station on a
//! hall, a connection or a pier. This look ended there. MEASURED (test-meets-0532, round 3): of the sixteen people aboard
//! player 1's ship one stood in a cell and was not told of. So the sector opened in 1,194 without a word about him (`clips`), and
//! he rested by another clip on each PC. In 2,509 a script sent him off, on both PCs; he was at the end of his way in 2,513 on PC 1
//! and in 2,678 on PC 2, and the scripts took six shared numbers in 2,513 on one PC and one on the other: without that test's
//! reading aid the worlds part there. `sown_at_behind` counts the rooms this PC told of that it came to by one of `HOLDERS`.
//! When a ship with a player aboard comes out of everybody's sector into one with an owner, all PCs begin with the rooms around
//! the player, and the owner tells of the others aboard that are near. MEASURED (the same round, 2,655): of the same sixteen
//! nine were told of behind that border. `sown_at_aboard` counts these rooms. Both are each PC's own; above 0 says that it stands.
//! `sown_at_people` counts these answers, the same on every PC; `sown_at_rooms` the rooms this PC told of at a beginning.
//! What they were told to be in is not here: then this PC alone goes by where it has them. `sown_at_roomless`, each PC's own,
//! counts these questions: goal 0 (asked for by share-audit, 27 Dec).
//!
//! X4 reads it from a stand-in; the thing itself keeps what this PC's picture and physics need.
//! What a script does then, it does on every PC. READING: X4 makes and removes a station's rooms by script without asking how
//! near anybody is, and what it removes by itself when the last player leaves is a death like any other (`leave`).
//! X4 looks at a thing's nearness every 0.75 to 1.25 s, planned from its last look, and only where it moves the thing: in a
//! place another PC works out that stands still (MEASURED in three games: 38 looks a step on one PC, 168 on the other, and the
//! same number on both as long as no sector had an owner). So behind an opening each PC looked at other times, for good, and a
//! player who came near something was near in another step on each: a ship's script goes on by another part of it then, a
//! station comes into the physics, X4 asks for its octrees. So where a place opens, and a ship is put in one that is
//! everybody's, X4 looks at all of it in the next step on every PC (`looks_anew`), and draws the next time alike from there.
//! That does not hang on the rule: by `far`, too, somebody stands in a sector that opens.
//! `sown_at_anew` counts those of them all PCs know, `sown_at_anew_most` the most in one step: the same everywhere. How long
//! the longest such step took and the longest one behind it, in which X4 looks: `sown_at_anew_us`, each PC's own.
//! Not covered: what X4's engine makes by itself when somebody comes near, some people and advertising signs; and asteroids,
//! satellites that were never near anybody and other small things: a script hears `IN_SECTOR` of them.
//! What has no nearness of its own and changes its zone, as a wreck behind a tug does, has a place in the list from then on
//! (`rezoned`).
//! `sown_at_sum` is made of every answer to a script all PCs run, `sown_at_told_sum` of every change that was told: equal on
//! all PCs. The first in no order, for a search asks the ships of a zone in another one on each PC (`searched`). Made in order
//! it was otherwise on one PC in three50-far and in three50-far-asks, each time with as many answers on all three (MEASURED).
//! That a sector's levels are the same everywhere when it gets an owner and when it is nobody's again is what `near`
//! promises (`near::views`), and it does not hold for each thing in it: until X4 has looked, in the step behind an opening,
//! scripts go on by what was told (`just_open`). `sown_at_begun_sum` and `sown_at_opens_sum` are made of what each PC has then:
//! unlike at a beginning, the scripts part there; at an opening `just_open` makes up for it.
//! WHAT HANGS IN NO WORLD IS IN NO PLACE OF EVERYBODY'S. A script takes the rooms out of a ship again, on every PC in one step, and
//! X4 may keep one on a PC where a player was near. It has no sector then, and what has no sector has no owner, so the word of its
//! nearness, told a step before, was taken for that of a thing in everybody's sector (`crossed`), and that PC alone raised its event
//! for the scripts. MEASURED, three50-far: the freighters bf593 in 6,483 and 4f73b in 6,595, four rooms each, and PC 2 alone had
//! worked out the ways through them. One room of each was gone on every PC, the other three stayed on PC 2 to the end of the game,
//! 1,700 steps later (what holds them there is not known): `sown_at_late` 6 there and 0 on the others, `sown_at_missing` 2 there
//! and 8, `sown_cv_raised` 6 more. Nobody listened (`sown_cv_heard` alike). Now such a word is left out there, too.
//! `sown_at_nowhere` counts these, each PC's own: above 0 this was needed and stands.
//! `X4MP_SECTOR_LEVELS=1`, the host's, for a test: also by the rule `far`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{class_id, component, object as x4_object};
use x4::{Address, Cell, Component, Row, gate, lockstep, net, registry};

use super::events::{self, count};
use super::less::{self, Part};
use super::near::Rule;
use super::near_row::{self, Heard};
use super::struck::Times;
use super::trade::sites::{self, Site};
use super::travel::MET;
use super::values::Reader;
use super::{
    Decides, PLAN, agents, ahead, asks, built, clips, crossed, decides, greetings, handed_near, just_open,
    leave, local, news, opened, persons, pieces, records, rezoned, scans, searched, spots, told,
};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::perf::step_breakdown;

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_LEVELS";
/// The word news of this kind begins with (`news`).
pub(super) const CODE: u32 = 7;
/// X4's number for `attention`.
const ASKED: u32 = 0x41;
/// The number the log has for the level a thing begins with (`asks`).
const BEGINS: u32 = 0x400b;
/// X4's levels: the thing is not in the world,
const NOWHERE: i32 = 1;
/// in a player's sector,
pub(super) const IN_SECTOR: i32 = 5;
/// near a player. Above it: in the next room, in the same one.
pub(super) const NEARBY: i32 = 9;
/// X4's class numbers of what the list has at any level: ships and stations, spaces, lock boxes, data vaults, satellites;
const OUTER: [i32; 5] = [0x6f, SPACE, 0x3f, 0x21, 0x55];
/// a zone, a sector and what those are in;
pub(super) const SPACE: i32 = 0x76;
/// and of what it has with somebody near only: rooms, walkable modules.
const INNER: [i32; 2] = [ROOM, 0x78];
/// What rooms hang on that has no nearness of its own: a module of a station that is none of `INNER`, a nav context.
const HOLDERS: [i32; 2] = [0x73, NAV_CONTEXT];
/// What the rooms of a ship and those deep in a station hang on,
const NAV_CONTEXT: i32 = 0x47;
/// a room,
const ROOM: i32 = 0x54;
/// and one that lies open to space: a docking bay.
const BAY: i32 = 0x28;
/// Places of the list. A long game has about 19,000 such things when every sector has an owner, and one finds its place only
/// while most are free (`struck::Kept`): with 16,384 places there was none for 3,000 (MEASURED, near92-first, `sown_at_full`).
pub(super) const THINGS: usize = 1 << 16;
/// So many of them are compared with the things themselves after each step: once around in 256 steps.
const SWEPT: usize = 256;
/// Things that wait to be told at most. When a player comes into a sector of their own, thousands change in one step, and one that
/// finds no place is told by the round of `SWEPT`, up to 256 steps late: with 4,096 places it was 10 (MEASURED, shipped60, 4,220).
const WAITING: usize = 1 << 14;
/// Words of one thing in the news: its key, its level.
const WORDS: usize = 3;
/// Things in one piece of news: behind its length, `CODE` and their number.
const EACH: usize = (news::WORDS - 3) / WORDS;
/// Things told in one step at most.
const MOST: usize = 2 * EACH;
/// So many records stay free for all else.
const SPARE: usize = records::ROOM / 2;
/// Things around a thing at most.
const PARENTS: usize = 64;

/// How X4 comes to a thing's nearness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// From where it is itself (`OUTER`),
    Outer,
    /// the same, inside something (`INNER`),
    Inner,
    /// or it is that of what it is in.
    Inherits,
}

/// The list: how near somebody is to the things of the sectors with an owner, for everybody.
static KEPT: Times<THINGS> = Times::new();
/// Where the next look through it begins.
static SWEEP: AtomicUsize = AtomicUsize::new(0);
/// By the rule `far`, too.
static ALL: AtomicBool = AtomicBool::new(false);
/// The runtime IDs of this PC's things that are to be told,
static DUE: [Cell<u64>; WAITING] = [const { Cell::new(0) }; WAITING];
/// and how many.
static DUE_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Answers to scripts all PCs run: the same on every PC,
static ASKS: AtomicU64 = AtomicU64::new(0);
/// and one number made of them, in no order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Changes that were told: the same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and one number made of them.
static TOLD_SUM: AtomicU64 = AtomicU64::new(0);
/// What this PC has in the sectors that get an owner, all added up: the same on every PC,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// and in those that are nobody's again.
static OPENED: AtomicU64 = AtomicU64::new(0);
/// Things that went along with a ship to another sector: the same on every PC.
static TAKEN_ALONG: AtomicU64 = AtomicU64::new(0);
/// Answers that are not what this PC has: without this the scripts would have gone by that.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Answers about a thing that has no place in the list: the same on every PC.
static GUESSED: AtomicU64 = AtomicU64::new(0);
/// Things that had no key to tell them by,
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// that are not here though they were told,
static MISSING: AtomicU64 = AtomicU64::new(0);
/// whose place was everybody's again when the news came,
static LATE: AtomicU64 = AtomicU64::new(0);
/// that hung in no world here any more (`is_in_world`),
static NOWHERE_NOW: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for: must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Steps after which some had to wait.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Answers about somebody by what they were told to be in: the same on every PC.
static PEOPLE: AtomicU64 = AtomicU64::new(0);
/// Rooms near a player that this PC told of when a sector of its own began, or a ship with a player aboard came into one:
static ROOMS: AtomicU64 = AtomicU64::new(0);
/// those of them that hang on one of `HOLDERS`, or on something that does,
static BEHIND: AtomicU64 = AtomicU64::new(0);
/// and those aboard such a ship.
static ABOARD: AtomicU64 = AtomicU64::new(0);
/// Things in the list that were found otherwise than told, by looking through it.
static SWEPT_OUT: AtomicU64 = AtomicU64::new(0);
/// Changes on another thread than X4's own, of a thing with a nearness of its own: the owner does not tell them, so there must be
/// none. MEASURED in 18 games (row 640): all 146 rows with a change were a picture's effect our helpers had just made while they
/// moved everybody's ships (`fm_o_create`); that is as near as what it hangs on, and nobody is told of it.
static OTHER_THREAD: AtomicU64 = AtomicU64::new(0);

/// Words of a thing up to its level, and it.
const STAND_IN: usize = component::ATTENTION.offset / size_of::<u64>() + 1;
/// Stand-ins, one after the other: X4 asks one thing at a time and keeps none.
static STAND_INS: [Cell<[u64; STAND_IN]>; 4] = [const { Cell::new([0; STAND_IN]) }; 4];
/// The next one's number.
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Things X4 looks at anew because their place opened: the same on every PC,
static ANEW: AtomicU64 = AtomicU64::new(0);
/// and the most in one step.
static ANEW_MOST: AtomicU64 = AtomicU64::new(0);
/// A step it was asked in, until it is known how long that one took and the next one, in which X4 looks; 0: there is none.
static ANEW_AT: AtomicU64 = AtomicU64::new(0);
/// The longest of either, in microseconds.
static ANEW_US: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// So many things down from a station or a ship at most (`near_rooms`): a hall, a nav context, a room, one in that, and two more.
const DEEP: u32 = 6;

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ALL.store(text.get(..length) == Some(b"1"), Relaxed);
    KEPT.clear();
    DUE_COUNT.store(0, Relaxed);
    for sum in
        [&ASKS, &SUM, &TOLD, &TOLD_SUM, &BEGUN, &OPENED, &TAKEN_ALONG, &ANEW, &ANEW_MOST, &ANEW_AT, &PEOPLE]
    {
        sum.store(0, Relaxed);
    }
}

/// Scripts get what was told.
pub(super) fn is_on() -> bool {
    super::requested() && (ALL.load(Relaxed) || PLAN.rule() == Some(Rule::Near))
}

/// The runtime ID of the live object at `object`.
pub(super) fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// Its level on this PC.
pub(super) fn here(object: Address) -> i32 {
    object.offset(component::ATTENTION.offset).load_plain::<i32>()
}

/// The live thing at `object` hangs in the world: X4's own mark, which goes with the last parent, for all that hangs in it too.
pub(super) fn is_in_world(object: Address) -> bool {
    object.offset(component::IN_UNIVERSE.offset).load_plain::<u8>() != 0
}

/// See `Kind`.
pub(super) fn kind_of(object: Address) -> Kind {
    let is = |classes: &[i32]| {
        classes.iter().any(|&class| object.component().and_then(|own| own.is_class(class)) == Some(true))
    };
    if is(&OUTER) {
        Kind::Outer
    } else if is(&INNER) {
        Kind::Inner
    } else {
        Kind::Inherits
    }
}

/// The live thing at `object` is a bay, a landing pad among them: a room for X4.
pub(super) fn is_pad(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(BAY)) == Some(true)
}

/// Somebody can be near to the live thing at `object`, for it is a room or a walkable module.
pub(super) fn is_room(object: Address) -> bool {
    kind_of(object) == Kind::Inner
}

/// For everybody somebody is near to the live thing at `object` in the sector `sector` with an owner.
pub(super) fn is_near(object: Address, sector: u64) -> bool {
    told_of(object, sector) >= NEARBY
}

/// For everybody somebody is near enough to the live thing at `object` in the sector `sector` with an owner to see it.
pub(super) fn is_seen(object: Address, sector: u64) -> bool {
    told_of(object, sector) > IN_SECTOR
}

/// How near somebody is, for everybody, to the live thing at `object` in the sector `sector` with an owner.
pub(super) fn told_of(object: Address, sector: u64) -> i32 {
    known_by_all(object, sector).0
}

/// See `told_of`, and whether that is what the list has of it by itself (`level_of`). What came into another zone is in its old one
/// until its owner has told of it (`rezoned`).
fn known_by_all(object: Address, sector: u64) -> (i32, bool) {
    let old_zone = |own: Address| rezoned::old_zone(runtime_of(own), sector);
    level_of(chain_by(object, old_zone).map(|at| (of(runtime_of(at), sector), kind_of(at))))
}

/// The level the live thing at `object` in the sector `sector` has by what it is in here.
pub(super) fn by_its_place(object: Address, sector: u64) -> i32 {
    level_of(chain(object).skip(1).map(|at| (of(runtime_of(at), sector), kind_of(at)))).0
}

/// The level of a thing for everybody, and whether the list has one that is its own: `chain` is the thing and all it is in,
/// from the inside out, each with what the list has of it.
pub(super) fn level_of(chain: impl Iterator<Item = (Option<i32>, Kind)>) -> (i32, bool) {
    let mut most = i32::MAX;
    for (told, kind) in chain {
        if let Some(level) = told {
            return (level.min(most), most == i32::MAX);
        }
        most = most.min(match kind {
            Kind::Outer => IN_SECTOR,
            // Nobody is in it or in the next room, or it would have been told.
            Kind::Inner => NEARBY,
            Kind::Inherits => i32::MAX,
        });
    }
    (most.min(IN_SECTOR), false)
}

/// What the list has of the thing `runtime` in the sector `sector`.
pub(super) fn of(runtime: u64, sector: u64) -> Option<i32> {
    let level = KEPT.of(runtime, sector);
    (level >= 0.0).then_some(level as i32)
}

/// Every PC in the same step: the thing `runtime` in the sector `sector` with an owner has this level for everybody.
fn keep(runtime: u64, sector: u64, level: i32) {
    if !KEPT.tell((runtime, sector, level.into()), |runtime| registry::find(runtime).is_none()) {
        count(&FULL);
    }
    rezoned::is_told(runtime);
    persons::near(runtime, sector, level >= NEARBY);
    if level < NEARBY {
        spots::left(runtime);
    }
}

/// What the list has in the sector `sector`: the runtime ID of each thing, its level.
pub(super) fn told_in(sector: u64) -> impl Iterator<Item = (u64, i32)> {
    KEPT.of_sector(sector, less::is_in(Part::Marks)).map(|own| (own.0, own.2 as i32))
}

/// Every PC in the same step: X4 has looked at what is in the sector `sector` that opened, and the list has nothing of it any
/// longer.
pub(super) fn lets_go(sector: u64) {
    KEPT.forget(sector);
    rezoned::ends(sector);
}

/// The live thing at `object` is a zone, a sector or what those are in.
pub(super) fn is_space(object: Address) -> bool {
    object.component().and_then(|own| own.is_class(SPACE)) == Some(true)
}

/// One number made of the thing `runtime` and the level `level` this PC has of it.
pub(super) fn mark(runtime: u64, level: i32) -> u64 {
    lockstep::seed(0, gate::tick(), leave::key_by_all(runtime).unwrap_or(0), level as u64, 0, 0)
}

/// Every PC in the same step: the thing at `own` in the sector `sector` begins with what every PC has of it, or, when it came
/// out of a sector with an owner a step ago, with what was told of it there (`crossed`). A test's log gets
/// each with its level: `sown_at_begun_sum` says only that one of a hundred was another one (near99-meet, steps 1,641 to 1,700).
fn begin_with(own: Address, sector: u64) {
    let (runtime, level) = (runtime_of(own), known_of(own).unwrap_or_else(|| here(own)));
    BEGUN.fetch_add(mark(runtime, level), Relaxed);
    if asks::wanted() {
        asks::answered(0, own.value(), BEGINS, level as u64);
    }
    keep(runtime, sector, level);
}

/// What scripts know of the thing at `own` where X4 has yet to look: it crossed, or its sector opened.
fn known_of(own: Address) -> Option<i32> {
    crossed::known_of(own).or_else(|| just_open::known_of(own))
}

/// The live `object` and all it is in; null: nothing. The next one is asked for before the present one is handed out, so the
/// walk ends at the last one itself: behind it there is nothing to read. (With a look at the one handed out the end of X4 on
/// both PCs, MEASURED in share89-near at step 720: the first ship that came into a sector with an owner by the rule `near`.)
pub(super) fn chain(object: Address) -> impl Iterator<Item = Address> {
    chain_by(object, |_| None)
}

/// See `chain`; but where `instead` has something for one of them the walk goes on there.
pub(super) fn chain_by(
    object: Address,
    instead: impl Fn(Address) -> Option<Address>,
) -> impl Iterator<Item = Address> {
    let next = move |own: &Address| instead(*own).or_else(|| parent_of(*own));
    core::iter::successors(Some(object).filter(|own| !own.is_null()), next).take(PARENTS)
}

/// What the live thing at `own` is in.
pub(super) fn parent_of(own: Address) -> Option<Address> {
    Some(own.offset(component::PARENT.offset).load_plain::<Address>()).filter(|own| !own.is_null())
}

/// The live things at `one` and `other` are in the same ship or station, or one is that.
pub(super) fn are_together(one: Address, other: Address) -> bool {
    whole_of(one).is_some_and(|own| whole_of(other) == Some(own))
}

/// The ship or station the live thing at `own` is in, the outermost one, or that itself.
pub(super) fn whole_of(own: Address) -> Option<Address> {
    let is_space = |own: &Address| own.component().and_then(|at| at.is_class(SPACE)) == Some(true);
    chain(own).take_while(|at| !is_space(at)).last()
}

/// A script asks for the property with X4's number `number`: how near somebody is.
pub(super) fn covers(number: u32) -> bool {
    number == ASKED
}

/// A script from outside asks how near somebody is to the live thing at `object`; `is_common`: every PC runs it. The one X4
/// answers from.
pub(super) fn seen(object: usize, is_common: bool) -> usize {
    if object == 0 || !is_on() {
        return object;
    }
    let own = Address::new(object);
    let (before, holder) = (here(own), persons::holder_of(own, is_common));
    let from = holder.unwrap_or(own);
    let sector = local::sector_key(from.value());
    let is_everybodys = decides(sector) == Decides::Everyone && !just_open::is_unseen(sector);
    if has_its_own(before, holder.is_some(), is_everybodys) {
        if is_common && sector == 0 {
            let heard = Heard { level: before, here: before, is_own: true, ..Heard::default() };
            near_row::hears(own, None, heard);
        }
        return object;
    }
    let (level, is_own) = if is_everybodys {
        (here(from), true) // it is the same on every PC there
    } else {
        known_by_all(from, sector)
    };
    if is_common {
        if !is_everybodys {
            rezoned::asked(from, sector, level);
        }
        PEOPLE.fetch_add(u64::from(holder.is_some()), Relaxed);
        count(&ASKS);
        GUESSED.fetch_add(u64::from(!is_own), Relaxed);
        SUM.fetch_add(mark(runtime_of(own), level), Relaxed);
        let (is_guessed, is_told) = (!is_own, holder.is_some());
        near_row::hears(own, holder, Heard { level, here: before, is_guessed, is_told, is_own: false });
    }
    if level == before {
        return object;
    }
    count(&OTHERWISE);
    let place = &STAND_INS[NEXT.fetch_add(1, Relaxed) % STAND_INS.len()];
    place.set(own.load_plain::<[u64; STAND_IN]>());
    let stand_in = core::ptr::from_ref(place).expose_provenance();
    Address::new(stand_in).offset(component::ATTENTION.offset).store_plain::<i32>(level);
    stand_in
}

/// A script gets what X4 has here, `before`: the thing is in no world, or in a place every PC works out. Never of somebody who
/// `is_told` of: where they are is each PC's own.
pub(super) const fn has_its_own(before: i32, is_told: bool, is_everybodys: bool) -> bool {
    !is_told && (before <= NOWHERE || is_everybodys)
}

/// X4's `match_attention` in a script's search: the filter, the object. Whether it fits.
pub(super) type FitsFn = extern "C" fn(Address, usize) -> u8;

/// X4 asks whether an object fits: it looks at the stand-in, too. A ship it comes to in a zone that is not the one it was told to
/// hang on is asked once too often, on this PC alone, and in no number (`searched`).
pub(super) extern "C" fn on_fits(filter: Address, object: usize) -> u8 {
    let counts = || object != 0 && told::is_common() && searched::is_everybodys(Address::new(object));
    let own = if told::is_outside() { seen(object, counts()) } else { object };
    sites::original::<FitsFn>(Site::Fits)(filter, own)
}

/// X4 has worked out the level of `object` on this PC, and is about to give it to it.
pub(crate) fn worked_out(object: Component, level: i32) {
    let is_logged = asks::wanted();
    if !is_on() && !is_logged {
        return;
    }
    let own = Address::of(object);
    let before = here(own);
    if before == level {
        return;
    }
    if is_logged && gate::on_frame_thread() && kind_of(own) == Kind::Outer {
        log(own, before, level);
    }
    if !is_on() {
        return;
    }
    let kind = kind_of(own);
    if !gate::on_frame_thread() {
        if kind != Kind::Inherits {
            count(&OTHER_THREAD);
        }
        return;
    }
    let is_wanted = match kind {
        Kind::Outer => true,
        Kind::Inner => before.max(level) >= NEARBY,
        Kind::Inherits => rezoned::is_listed(own),
    };
    if is_wanted && handed_near::decides(local::sector_key(own.value())) == Decides::Here {
        due(runtime_of(own));
    }
}

/// For the log of a test: the level of the thing at `own` changes. In a place every PC works out it does so in the same step
/// on each.
fn log(own: Address, before: i32, level: i32) {
    if decides(local::sector_key(own.value())) == Decides::Everyone {
        let key = leave::key_of(runtime_of(own)).unwrap_or(0);
        asks::listed(b'^', key, (before as u16) << 8 | level as u16);
    }
}

/// The owner: X4 has raised the event in `script`, that a player is nearer to a thing or farther from it. The thing's level
/// goes ahead of the event, for the script that hears of it asks for the level next; where X4 put the thing into the world
/// first, it lay in no sector yet when X4 worked the level out.
pub(super) fn raised(script: Address) {
    // X4 hands one event to one script after another: once is enough.
    let is_last = |runtime| {
        let before = DUE_COUNT.load(Relaxed).checked_sub(1).and_then(|at| DUE.get(at));
        before.is_some_and(|last| last.get() == runtime)
    };
    let runtime = events::thing(script).filter(|&runtime| !is_last(runtime));
    let own = runtime.and_then(registry::find).map(Address::of);
    if own.is_some_and(|own| kind_of(own) == Kind::Outer || rezoned::is_listed(own)) {
        due(runtime.unwrap_or(0));
    }
}

/// The owner: the thing `runtime` is to be told.
pub(super) fn due(runtime: u64) {
    let at = DUE_COUNT.load(Relaxed);
    let Some(place) = DUE.get(at) else {
        return count(&FULL);
    };
    place.set(runtime);
    DUE_COUNT.store(at + 1, Relaxed);
}

/// The owner: some things in the list are compared with what they are here. A level X4 gave without working it out, or
/// that changed with a ship's crossing, is found so.
fn sweep() {
    let first = SWEEP.fetch_add(SWEPT, Relaxed);
    for (runtime, sector, level) in KEPT.some((first..first + SWEPT).map(|at| at % THINGS)) {
        if decides(sector) != Decides::Here {
            continue;
        }
        let own = registry::find(runtime).map(Address::of);
        if own.is_some_and(|own| here(own) != level as i32 && local::sector_key(own.value()) == sector) {
            count(&SWEPT_OUT);
            due(runtime);
        }
    }
}

/// The owner, after a step: the changes of it go now. False: some have to wait, and so has what happened in the step.
pub(super) fn say() -> bool {
    if !is_on() {
        return true;
    }
    sweep();
    let all = DUE_COUNT.load(Relaxed);
    if all == 0 {
        return true;
    }
    if records::free() < SPARE {
        count(&WAITS);
        return false;
    }
    let rest = all.saturating_sub(MOST);
    let mut own = [0u64; MOST];
    let own = &mut own[..all - rest];
    for (to, from) in own.iter_mut().zip(&DUE[rest..all]) {
        *to = from.get();
    }
    DUE_COUNT.store(rest, Relaxed);
    own.sort_unstable();
    let mut named = [(0u64, 0i32); MOST];
    let mut many = 0;
    for run in own.chunk_by(|one, next| one == next) {
        let Some(object) = registry::find(run[0]).map(Address::of) else { continue };
        if decides(local::sector_key(object.value())) != Decides::Here {
            continue;
        }
        match leave::key_told(run[0]) {
            Some(key) => {
                named[many] = (key, here(object));
                many += 1;
            }
            None => count(&NAMELESS),
        }
    }
    for some in named[..many].chunks(EACH) {
        if !send(some) {
            some.iter().for_each(|&(key, _)| due(leave::runtime_of(key)));
        }
    }
    let is_out = DUE_COUNT.load(Relaxed) == 0;
    WAITS.fetch_add(u64::from(!is_out), Relaxed);
    is_out
}

/// Tell the levels of `some` things.
fn send(some: &[(u64, i32)]) -> bool {
    news::send(|out| {
        out.word(CODE);
        out.word(some.len() as u32);
        for &(key, level) in some {
            out.long(key);
            out.word(level as u32);
        }
    })
}

/// Every PC in the same step: these levels hold for everybody.
pub(super) fn go(mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    for _ in 0..from.word()? {
        let (key, level) = (from.long()?, from.word()?);
        TOLD_SUM
            .store(lockstep::seed(TOLD_SUM.load(Relaxed), gate::tick(), key, level.into(), 0, 0), Relaxed);
        let Some(own) = leave::here(key) else {
            count(&MISSING);
            continue;
        };
        let sector = local::sector_key(own.value());
        if decides(sector) == Decides::Everyone {
            if !is_in_world(own) {
                count(&NOWHERE_NOW);
                continue;
            }
            count(&LATE);
            if just_open::is_unseen(sector) {
                // Scripts know this until X4 has looked. Not by `keep`: who is near was let go of with the opening.
                let is_gone = |runtime| registry::find(runtime).is_none();
                KEPT.tell((runtime_of(own), sector, level.into()), is_gone);
            } else {
                crossed::told_late(own, level as i32);
            }
            continue;
        }
        keep(runtime_of(own), sector, level as i32);
    }
    Some(&TOLD)
}

/// Every PC: from now on somebody decides for the sector `sector`, or nobody; it is the same everywhere now.
pub(super) fn begins(sector: u64) {
    just_open::closes(sector);
    KEPT.forget(sector);
    rezoned::ends(sector);
    persons::ends(sector);
    spots::ends(sector, false);
    if !is_on() || decides(sector) == Decides::Everyone {
        return;
    }
    let Some(own) = leave::here(sector) else { return };
    let zones = built::children(own).filter(|&zone| kind_of(zone) == Kind::Outer);
    for space in core::iter::once(own).chain(zones) {
        begin_with(space, sector);
    }
    for player in players().filter(|own| local::sector_key(own.value()) == sector) {
        rooms_around(player).for_each(|room| persons::come(room, sector));
    }
    if decides(sector) == Decides::Here {
        around_player(sector);
    }
}

/// Every PC: the live `object` is in the sector `sector` that begins.
pub(super) fn begin(sector: u64, object: Address) {
    if is_on() && kind_of(object) == Kind::Outer {
        begin_with(object, sector);
        if here(object) > IN_SECTOR {
            spots::begin(sector, object);
        }
        people_come(object, sector);
        if here(object) >= NEARBY && decides(sector) == Decides::Here {
            rooms_in(object, sector);
        }
    }
}

/// Every PC in the same step: the sector `sector`, which was that of `slot`, is nobody's again, and scripts get what this PC has
/// there as soon as X4 has looked (`just_open`).
pub(super) fn opens(sector: u64, slot: u32) {
    opened::opens(sector, gate::tick());
    if is_on() {
        for (runtime, _, _) in KEPT.some(0..THINGS).filter(|own| own.1 == sector) {
            let level = registry::find(runtime).map_or(NOWHERE, |own| here(Address::of(own)));
            OPENED.fetch_add(mark(runtime, level), Relaxed);
        }
    }
    if !is_on() || !just_open::opens(sector) {
        lets_go(sector);
    }
    clips::opens(sector);
    persons::opens(sector, slot);
    agents::evens(sector, false);
    greetings::opens(leave::runtime_of(sector));
    spots::ends(sector, true);
}

/// X4 looks in the next step how near somebody is to `own`; it is `now`. False: X4 never looks at such a thing by itself.
pub(super) fn look_next(own: Component, now: f64) -> bool {
    let is_one = own.is_class(class_id::proposed::OBJECT as i32) == Some(true);
    if is_one {
        Address::of(own).offset(x4_object::ATTENTION_DUE).store_plain::<f64>(now);
    }
    is_one
}

/// Every PC in the same step: X4 looks in the next one how near somebody is to each of the `objects`, whatever it had planned.
pub(super) fn looks_anew(objects: &[Cell<u64>]) {
    let Some(now) = ahead::now().filter(|_| super::requested()) else { return };
    let mut known = 0;
    for runtime in objects.iter().map(Cell::get) {
        if registry::find(runtime).is_some_and(|own| look_next(own, now)) {
            known += u64::from(leave::key_of(runtime).is_some());
        }
    }
    ANEW.fetch_add(known, Relaxed);
    ANEW_MOST.fetch_max(known, Relaxed);
    if ANEW_AT.load(Relaxed) == 0 {
        ANEW_AT.store(gate::tick(), Relaxed);
    }
}

/// Every step `tick`: how long the step took in which X4 was to look anew, and the one behind it.
pub(super) fn looked(tick: u64) {
    let at = ANEW_AT.load(Relaxed);
    if at == 0 || tick < at + 3 {
        return;
    }
    for (step, longest) in (at..).zip(&ANEW_US) {
        longest.fetch_max(step_breakdown::length_of(step).unwrap_or(0), Relaxed);
    }
    ANEW_AT.store(0, Relaxed);
}

/// The live thing at `object` may have a plan of its floor: a room, a walkable module, or a module or nav context rooms hang on.
/// MEASURED (gate57b-crowd): the look at people took rooms alone, and saw no agent of who stood on a deck of a plain module.
pub(super) fn may_have_floor(object: Address) -> bool {
    leads_to_rooms(|class| object.component().and_then(|own| own.is_class(class)) == Some(true)).is_some()
}

/// Whether rooms may be in a thing X4 has in the classes `is` says yes to: Some(it is a room or a walkable module itself); None: no,
/// and what flies or stands by itself begins by itself. A big station has thousands of children, and nearly all are none of these:
/// so `OUTER` is asked last.
pub(super) fn leads_to_rooms(is: impl Fn(i32) -> bool) -> Option<bool> {
    let is_room = INNER.into_iter().any(&is);
    let is_way = is_room || HOLDERS.into_iter().any(&is);
    (is_way && !OUTER.into_iter().any(is)).then_some(is_room)
}

/// A thing X4 has in the classes `is` says yes to is a room, or what rooms hang on, inside a ship or a station: nothing that flies
/// can touch it. A bay is a room for X4, but the parts of its doors belong to the body of the ship.
pub(super) fn is_inside(is: impl Fn(i32) -> bool) -> bool {
    (is(ROOM) || is(NAV_CONTEXT)) && !is(BAY)
}

/// The rooms and walkable modules somebody is near to in the station, ship or room at `own`, `deep` things down at most, each with
/// whether one of `HOLDERS` is on the way there, as `is_behind` says of `own`. What lies in its docks is not looked into.
pub(super) fn near_rooms(own: Address, deep: u32, is_behind: bool, found: &mut impl FnMut(Address, bool)) {
    rooms_of(own, deep, is_behind, &mut |room, is_behind| {
        if here(room) >= NEARBY {
            found(room, is_behind);
        }
    });
}

/// See `near_rooms`: all of them, whether somebody is near or not, each ahead of those in it.
pub(super) fn rooms_of(own: Address, deep: u32, is_behind: bool, found: &mut impl FnMut(Address, bool)) {
    if deep == 0 {
        return;
    }
    for child in built::children(own) {
        let is = |class: i32| child.component().and_then(|own| own.is_class(class)) == Some(true);
        let Some(is_room) = leads_to_rooms(is) else { continue };
        if is_room {
            found(child, is_behind);
        }
        rooms_of(child, deep - 1, is_behind || !is_room, found);
    }
}

/// The owner of the sector `sector`: `near_rooms` of the station or ship at `own` are told, but for those the list has as they are
/// here. How many. What lies in its docks begins by itself.
fn rooms_in(own: Address, sector: u64) -> u64 {
    let mut many = 0;
    near_rooms(own, DEEP, false, &mut |room, is_behind| {
        if of(runtime_of(room), sector) != Some(here(room)) {
            many += 1;
            BEHIND.fetch_add(is_behind.into(), Relaxed);
            due(runtime_of(room));
        }
    });
    ROOMS.fetch_add(many, Relaxed);
    many
}

/// The rooms somebody is near to around the player at `player`: the one that player is in and those beside it.
fn rooms_around(player: Address) -> impl Iterator<Item = Address> {
    let is_near_room = |own: &Address| kind_of(*own) == Kind::Inner && here(*own) >= NEARBY;
    let around = chain(player).skip(1).take_while(|&own| kind_of(own) != Kind::Outer);
    around.flat_map(move |own| {
        core::iter::once(own).filter(is_near_room).chain(built::children(own).filter(is_near_room))
    })
}

/// Every player there is now.
fn players() -> impl Iterator<Item = Address> {
    (1..=PLAYERS_MAX as u32).map(scans::player_in).filter(|own| !own.is_null())
}

/// Every PC in the same step: the ship or station at `own` comes under the owner of the sector `sector`, and so does who is near
/// a player in it (`persons::come`). X4's look at who is near is everybody's until now.
fn people_come(own: Address, sector: u64) {
    if here(own) < NEARBY {
        return;
    }
    persons::come(own, sector);
    near_rooms(own, DEEP, false, &mut |room, _| persons::come(room, sector));
}

/// The owner: the rooms around this PC's player, who is in the sector `sector`, are told.
fn around_player(sector: u64) {
    let slot = view_points::local_slot_now();
    let player = if slot == 0 { Address::NULL } else { scans::player_in(slot) };
    if !player.is_null() && local::sector_key(player.value()) == sector {
        rooms_around(player).for_each(|room| due(runtime_of(room)));
    }
}

/// Every PC in the same step: the ship at `ship` goes from the sector `before` into the sector `sector`, and all that is
/// in it goes along: the ships in its docks, and its rooms, in which people talk to a player who is aboard.
pub(super) fn enters(ship: Address, before: u64, sector: u64) {
    if !is_on() {
        return;
    }
    let is_kept = decides(sector) != Decides::Everyone;
    if decides(before) != Decides::Everyone {
        persons::enters(ship, before, sector, is_kept);
        if !is_kept {
            crossed::crosses(ship, told_of(ship, before));
            greetings::opens(runtime_of(ship));
        }
        let is_in = |own: &(u64, u64, f64)| {
            registry::find(own.0).is_some_and(|at| chain(Address::of(at)).any(|at| at == ship))
        };
        let number = |by_marks: bool| {
            let all = KEPT.of_sector(before, by_marks);
            all.fold(0, |sum, own| lockstep::mix(sum ^ own.0).wrapping_add(own.2.to_bits()))
        };
        less::compare(Part::Marks, || number(true), || number(false));
        for (runtime, _, level) in KEPT.of_sector(before, less::is_in(Part::Marks)).filter(is_in) {
            count(&TAKEN_ALONG);
            if is_kept {
                keep(runtime, sector, level as i32);
            } else {
                crossed::takes(runtime, level as i32);
                KEPT.left(runtime);
                persons::near(runtime, 0, false);
            }
        }
        let own = runtime_of(ship);
        if is_kept && of(own, sector).is_none() {
            keep(own, sector, IN_SECTOR);
        }
    } else if is_kept {
        // It is the same everywhere until now, for all PCs worked it out.
        crossed::goes_on(ship);
        persons::lets_go(ship, sector);
        begin_with(ship, sector);
        people_come(ship, sector);
        let docked = pieces::under(ship, &MET).unwrap_or(0);
        let ships = MET[..docked].iter().filter_map(|own| registry::find(own.get())).map(Address::of);
        ships.filter(|&own| own != ship && kind_of(own) == Kind::Outer).for_each(|own| {
            begin_with(own, sector);
            people_come(own, sector);
        });
        for player in players().filter(|&own| chain(own).any(|at| at == ship)) {
            rooms_around(player).for_each(|room| {
                begin_with(room, sector);
                persons::come(room, sector);
            });
            if decides(sector) == Decides::Here {
                // The ship the player is in, and the one that has it in its dock.
                let is_aboard =
                    |own: &Address| kind_of(*own) == Kind::Outer && chain(*own).any(|at| at == ship);
                let many: u64 = chain(player).filter(is_aboard).map(|own| rooms_in(own, sector)).sum();
                ABOARD.fetch_add(many, Relaxed);
            }
        }
    }
}

/// The part of the `PERF_NEAR` row. The first six are the same on every PC, `sown_at_guessed` and `sown_at_along`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_at_asked", ASKS.load(Relaxed));
    row.hex64("sown_at_sum", SUM.load(Relaxed));
    row.u64("sown_at_told", TOLD.load(Relaxed));
    row.hex64("sown_at_told_sum", TOLD_SUM.load(Relaxed));
    row.hex64("sown_at_begun_sum", BEGUN.load(Relaxed));
    row.hex64("sown_at_opens_sum", OPENED.load(Relaxed));
    for (name, value) in [
        ("sown_at_guessed", &GUESSED),
        ("sown_at_along", &TAKEN_ALONG),
        ("sown_at_otherwise", &OTHERWISE),
        ("sown_at_nameless", &NAMELESS),
        ("sown_at_missing", &MISSING),
        ("sown_at_late", &LATE),
        ("sown_at_full", &FULL),
        ("sown_at_waits", &WAITS),
        ("sown_at_swept", &SWEPT_OUT),
        ("sown_at_thread", &OTHER_THREAD),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

/// The part of the row of what players do (`player_fields`).
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_at_people", PEOPLE.load(Relaxed));
    row.u64("sown_at_rooms", ROOMS.load(Relaxed));
    row.u64("sown_at_roomless", persons::ROOMLESS.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_at_behind", BEHIND.load(Relaxed));
    row.u64("sown_at_aboard", ABOARD.load(Relaxed));
    row.u64("sown_at_nowhere", NOWHERE_NOW.load(Relaxed));
}

/// The part of the `PERF_NEWER` row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    less::more_fields(row);
    row.u64("sown_at_anew", ANEW.load(Relaxed));
    row.u64("sown_at_anew_most", ANEW_MOST.load(Relaxed));
    row.u64("sown_at_anew_us", ANEW_US[0].load(Relaxed));
    row.append_text(":").append_u64(ANEW_US[1].load(Relaxed));
}
