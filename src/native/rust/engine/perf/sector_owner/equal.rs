//! Handed over means found equal. In the step a sector is handed over every PC does the same with it (`travel`), and all that
//! follows comes from what each PC has then. A ship that is otherwise on one PC in that step flies otherwise from it on, and
//! 40 steps later it is four ships (MEASURED, m80-late: one in the step of the hand-over at 1,603, four at 1,643).
//! So the sector does not open in that step. It keeps its owner, and stands still on every PC as it did for its last turn: no
//! PC moves it, nobody in it begins a script, who wants to jump into it waits. Meanwhile every PC reads its ships, the same
//! ones in the same step, and makes numbers of them: of a ship and all that hangs on it, in every part the log's row about
//! a sector has (session/own_snap/sums.h), which is more than any turn tells. First one number for some ships together, for
//! mostly all are equal and each reading costs half a millisecond before the first object; then, where such a number is
//! otherwise, one for each ship.
//! Every PC, the owner too, tells one number for all it has made of the groups, and each PC sees them come in, in the same
//! step. When the last one is in and all are the same the sector opens in that step, without another word of its owner:
//! MEASURED (m83-late, s82c-busy) it stood 44 and 46 steps, of which that word took some fourteen. Whoever has another number
//! than the owner tells him his list, and he compares.
//! Ships that are otherwise he has put as if they crossed once more (`again`), and all look anew. When they are too many, or
//! still otherwise then, he asks what the others have, and the sector has one turn more. ONE THAT WAS NOT PUT BEFORE IS PUT, in a
//! later round too: the put of others can change it. MEASURED (hl20-loop): three ships were put in 7,484, and behind that the
//! leader of their wing was otherwise in what is ordered and done there alone; it had the turn more, which took 172 steps and does
//! not tell that, and the sector opened with it. So one that is otherwise in that alone is put again, too. `sown_eq_second` counts
//! such rounds. Only when every PC has the same he
//! opens it, for all in one step: what the step of the hand-over did is done once more, and the people begin.
//! What is otherwise after `ROUNDS` such rounds is counted, and the sector opens all the same: a game that goes on out of step
//! is caught by the step's check, one that stands still for ever is not.
//! Of all else in the sector, stations, zones and what drifts, only that it is there: a number for some keys together, and the
//! keys themselves where such a number is otherwise. With these numbers go some cells that name what one PC alone has by
//! themselves, up to 250 things (`singled`): then no closer look goes through things, and where nothing else is otherwise the
//! whole turn comes at once (`knows_all`). Once the sector had that turn and nothing helps any longer the closer look goes through
//! the things as before: the record that brings one may be on its way still (`are_named`). When one PC alone has something the sector has its whole turn more, which
//! tells what is missing and what is gone. MEASURED (s82-pairs): one zone more on the owner's PC was only counted here, and
//! within 40 steps of the opening one ship of the sector flew otherwise. How those things are the proof before looks at
//! (`proofs`). What a ship laid out or let fall, and is alone behind that turn still, ends by a record, and there is one turn
//! and one look more (`lone`): three rounds are just enough for it. So does a zone.
//! ONE THAT FLIES MEANWHILE (`flies`, for a place a player is in) is looked at in the same way: all readings are in the same step
//! on every PC, and what is put is so on the owner's PC too, so it flies on the same everywhere. It never opens at once, and
//! what is otherwise is put, up to `MOST_FLYING` ships in a round: its whole turn more would find the owner some steps further
//! again, so it has one only for what one PC has alone. It may take longer (`PATIENCE_FLYING`, and that anew from each round
//! that has put ships). With each look the shots in the air are over (`shots`), and behind a ship that was put the missiles,
//! too (`missiles`), or one of a ship that was otherwise would hit on one PC.
//! AND ONE LOOK IS A ROUND THERE (`tells_each`): somebody waits to come in, and nobody in it is given an order. In flight some
//! ship is nearly always otherwise, so a first look by groups and a second one by ships were two ways to and fro: MEASURED
//! (docks09-land2, eight rounds) 77 to 97 steps from a put to the next list of who is otherwise. So each ship has a number of
//! its own at once, only all else goes by groups, and every PC tells its list as soon as it has read, not when the marks have
//! shown that it is needed. What is otherwise is put on that. The marks go as ever and open the sector. `sown_eq_each` counts
//! such looks, the same on every PC, and `sown_eq_straight` the rounds that put without a closer look, the owner's own.
//! SO HAS EACH SHIP IN A LOOK BEHIND A PUT, not only those that were put. In kits 0519 to 0524 the others went by groups there, for
//! they were the same in the look before; but one that flies by a ship that was put can be otherwise in the next look, and its
//! group had a closer look then, two ways to and fro more. MEASURED (nine games of 0520 to 0523): 27 such looks, seven closer ones; in
//! near23-stay two, of some 25 steps each. By groups the reading was one to six steps shorter (`FLYING_READINGS`), and took as long.
//! THE GUNS OF ITS STATIONS HAVE A NUMBER THERE, TOO, among the ships (`forts`): they shoot on while the sector flies. And so
//! has the sector itself, for what drifts in it: the physics pushes that on each PC alone (`adrift`). And once more, for the hull and
//! shields of all in it that is no ship (`wounds`).
//! A ship with a player in it is looked at like any other. It is told by its player's own PC, which has the sector or is asked
//! for it (`again`), and set on every PC, that one too: from then on what the player steers flies it the same everywhere.
//! WHO COMES IN BEHIND THE LIST OF A LOOK IS READ IN ITS LAST READING. Whoever waits for a sector comes in with the step behind its
//! hand-over (`flies::lets_in`), and the list of the first look is made in that step. So the ship of the player it was all for was in
//! no list, and where all else was the same the sector opened and nobody had looked at it. MEASURED (test-meets-0518, world 1): player
//! 2 came in 2,049, his controller was otherwise in seven of eight groups in the same step, `sown_eq_aboard` stayed at 9, the sector
//! opened in 2,091, and from there on his ship pointed 2e-10 otherwise on the two PCs for 1,510 steps, to the end. The solver of a
//! player's ship was the first thing apart at such openings in test-meets-0514, test-scenes-0514, test-pad-0514 and
//! docks12-pilot1, too. Why it is otherwise in some games and not in most is not known. `sown_eq_came` counts those that are read so,
//! the same on every PC. For who came behind the last reading as well all look anew when the last mark comes, `FOR_PLAYERS`
//! times at most: a sector that a player flies out of and into for ever opens all the same. MEASURED (s3-0553h-12-ring3): a
//! sector was open by 3,044 with two players in it whom no look had read, and a ship in there flew otherwise on one PC in 3,165.
//! Who is unread is asked of the numbers the mark was made of (`is_unread`): marks that are the same come of the same numbers,
//! so every PC finds the same. `sown_eq_behind` counts such looks, and `sown_eq_unseen` who was unread in a sector that opened
//! all the same: both the same on every PC.
//! IT OPENS BY NO OLD LOOK (`is_aged`). A PC holds its mark back while its octrees are others, and the owner while a player lands there
//! or a ship that left is untold. The last mark opened the sector, however long that took. MEASURED (loop3-0552f): a look was read
//! in 2,177 and opened the sector in 2,618, and a player had come in 2,516, behind whom eight ships flew otherwise on one PC;
//! 20 other openings of that game came 3 to 21 steps behind the beginning of their look. So when the last mark comes more than
//! `AGED` steps behind the last reading, all look anew in that step, in the same round, for nothing was put. The mark in flight
//! has the step of that reading in it, so whoever finds the marks the same finds the same age. Each such look may be twice as old as the
//! one before: where marks are always late the sector opens all the same. `sown_eq_aged` counts them, the same on every PC.
//! NOR AS UNLIKE: then all begin with their looks anew, once (`fresh_looks`).
//! NOR WITH OTHER OCTREES, WHERE ONE LOOK MORE HELPS (`trees_anew`). Each PC says with its mark what it has of the octrees there, and
//! builds none from then on. Where that was otherwise somewhere the sector opened and all threw them away (`octrees::opens`), but its
//! ships had flown by them since the last reading, one PC's by a station the others had no octree of. MEASURED (s3-0553h-12-ring3):
//! `sown_ox_changed` 1 on all three PCs; that it harmed there is not shown. So all look anew, once in a stand: every PC may build
//! again before it says its next mark. Behind that it opens as before. `sown_eq_trees` counts them, the same on every PC.
//! Another sector with a player in it opens at once, and so do all for a resync: its save ends the session. For somebody who joins,
//! and for any other save, they stand: the session goes on in that world. Many stand at one time then, and a step reads more
//! of them (`at_once`).
//! A PC tells its mark when it has the octrees there, too (`octrees`), and with it what plans of interiors it has under way
//! (`plans::lane`). Where those are others somewhere the marks open nothing before each PC has said that it has made what not all
//! have (`plans::begins`), and what all have waits for the opening from then on (`Stand::rests`).
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::{component, zone};
use x4::{Address, Cell, Row, gate, lockstep, os, registry};

use super::pieces::{self, us_since};
use super::plans;
use super::records::{self, Numbers};
use super::singled::Alone;
use super::values::Reader;
use super::{
    PLAN, adrift, again, asks, bays, bends, berths, bodied, books, craft, flies, folk, forts, fought,
    fresh_looks, granted, hangs, holders, known, last_word, leave, left_over, local, lone, mend, missed,
    not_compared, octrees, owner_now, parked, pilot, poses, region_things, shots, singled, steered, strewn,
    sums, timed, touches, travel, turns, wounds, zones,
};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::determinism::creation::runtime_ids::routes_resolve;
use crate::session::join::join_world::STEER_NOBODY;

/// Ships that are put one by one, at most: more are told with their whole sector.
pub(super) const MOST: usize = 32;
/// The same in a sector that flies: with its last turns read in flight every ship that moves is some steps further on its owner's
/// PC, and is put. What is above that has the next round.
pub(super) const MOST_FLYING: usize = 200;
/// Rounds of putting and looking anew, at most,
const ROUNDS: u32 = 3;
/// where nothing but ships is otherwise, or the sector had no turn more yet: the second one may put those that were not put in the
/// first, and the turn more comes behind that,
const ROUNDS_IN_ALL: u32 = 4;
/// and in a sector that flies.
const ROUNDS_FLYING: u32 = 8;
/// From these rounds on, in a sector that stands and in one that flies, a ship that is otherwise still and lies in a dock lies there
/// on its owner's PC, too, as one that was put there just now (`lays`).
const LAYS_FROM: [u32; 2] = [2, 4];
/// and so many of one sector, at most, each once.
const LAIN_MOST: usize = 16;
/// A look at a sector that flies opens it up to so many steps behind its last reading, else all look anew.
const AGED: u64 = 60;
/// So many looks more, at most, for players who came behind the last reading of one.
const FOR_PLAYERS: u32 = 3;
/// Sectors that stand at one time, at most: another one opens at once. While nobody is to own a sector every PC hands over
/// `travel::SIDE_BY_SIDE`, of which few have come this far at the same time.
pub(super) const SIDE: usize = 64;
/// Readings in a step for one sector that stands, some 4 ms, for so many more sectors one more, and at most: some 15 ms, when
/// somebody waits for all of them.
const READINGS: [usize; 3] = [2, 4, 8];
/// The least while one flies, for somebody is in there or waits to come: some 10 ms, of `READING_US` each. MEASURED (near19-shot, 0519): two looks of 36 and
/// some 33 readings took 14.6 ms each, 0.4 for one, and nine steps each, with four in a step.
const FLYING_READINGS: usize = 10;
/// Ships of one sector that are compared: those the walk through it meets first.
const SHIPS: usize = 1 << 11;
/// Objects of ships read in a step, as a mean: 13 microseconds each and half a millisecond before them (MEASURED in the rows
/// about sectors of s79b-pairs: 0.6 ms for 7 objects, 5.2 for 381, 14 to 17 for 1,154). A group has up to twice as many, by
/// its keys: with 256 the longest reading of m82-late took 8.9 ms.
const EACH: u32 = 128;
/// Ships read in a step when each has a number of its own.
const SINGLES: usize = 6;
/// What a reading in a sector that flies costs, in microseconds: for each object,
const OBJECT_US: u32 = 13;
/// and for each ship before its first object. MEASURED (`small=` in the rows about sectors of near46f-shots, shipped45f-b and
/// shot45-off): 125 to 190 for a small ship as a mean, up to half of it for the capture, where a ship's motion solver took a
/// millisecond by itself and takes a thirtieth of that since (join_solver_fill). So this is a FORECAST.
const SHIP_US: u32 = 110;
/// So much one reading has to do, as a mean: `FLYING_READINGS` of them are a step's. MEASURED before, when a reading had 64 objects
/// whatever ships they were in (near43-shots, near46f-shots): some 20 small ships in each, and 38 to 55 ms in one step.
const READING_US: u32 = 1_000;
/// Things that have a number each in one look, by the owner's count: as many again have room, for another PC may have more,
/// and the ships' own numbers come behind them. MEASURED (t84-third): 3,182 of a battlefield's things were in groups that
/// were otherwise, a third found no room, each PC left out others, and it said 66 things were there on one PC alone; ten were.
const THINGS: u64 = 1 << 10;
/// Groups of ships in one sector, at most, and those of the keys of all else: a bit for each.
pub(super) const GROUPS: u32 = u64::BITS;
/// After so many steps the sector opens whatever the others have told: some 20 seconds.
const PATIENCE: u64 = 400;
/// The same of one that flies: a minute, from its hand-over or the last round that has put ships, `ROUNDS_FLYING` at most.
/// MEASURED (jump-88-fly): 109 ships of one were otherwise, 64 were put and none of those was otherwise in the next look.
/// Behind 2,000 records that waited a round took some 470 steps, so a minute in all was over before the third look, and the
/// sector opened with 46 ships put that nobody had looked at.
const PATIENCE_FLYING: u64 = 1_200;
/// Where a record without a piece has a PC's mark (`Stand::marks`),
const MARK: usize = 0;
/// and what it has of the octrees there (`octrees::mark`),
const TREES: usize = 2;
/// and what it has of plans under way.
const LANE: usize = 3;
/// and what it has as MORE: a list has 0 there, a row of plans another number (`plans::is_row`).
const IS_MARK: u64 = 1;
/// Bytes a number has in a list.
const BYTES: usize = 5 * size_of::<u32>();
/// The parts of what is no ship, of which only counts that it is there: a zone,
pub(super) const ZONE: u64 = 1 << 62;
/// and anything else. No part of a ship has these bits.
pub(super) const THING: u64 = 1 << 63;
/// The part of a ship that its sector's turn more does not tell, only a put does: what is ordered and done there
/// (`OWN_SNAP_PART_PEOPLE`, two bits a part).
const PEOPLE: u64 = 0b11 << (2 * 19);
/// And of the part that says where things are (`OWN_SNAP_PART_POSE`).
const POSE: u64 = 0b11 << 2;
/// One number, as one PC has it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Made {
    /// Of which ship or thing, by its key, or of which group; behind `GROUPS` those of the things.
    pub(super) of: u64,
    /// The number, 0: it could not be made,
    pub(super) sum: u32,
    /// and two bits of that of each part, the first part's the lowest (session/own_snap/sums.h). Of a group of things how
    /// many they are.
    pub(super) parts: u64,
}

/// What the owner waits for in a sector that stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Waits {
    /// The numbers of this look, his own and the others'.
    Numbers,
    /// Some ships are put (`again`): then all look anew.
    Puts,
    /// The sector has a whole turn more.
    Turn,
    /// Its ships make up for the steps they missed on the other PCs (`missed`): then all look for the first time.
    Level,
    /// All are told to look anew, or that it opens.
    Told,
    /// What the owner has said last of what one PC alone has (`last_word`): then all look anew.
    Word = 6,
}

/// In the line of a look (`Stand::note`), behind the last of `Waits`: it was too old to open the sector (`is_aged`), or a player was
/// there whom it had not read, or the octrees were others somewhere.
const TOO_OLD: u64 = Waits::Told as u64 + 2;

/// A sector that stands between its hand-over and its opening. Every PC has the same, but for what is said to be the owner's.
#[derive(Clone, Copy)]
struct Stand {
    /// Its place in the plan,
    place: usize,
    /// its owner's slot,
    owner: u32,
    /// that it flies,
    flies: bool,
    /// the step of its hand-over,
    since: u64,
    /// and in how many groups its ships are.
    groups: u32,
    /// How many readings a look at all of it has while it flies (`readings`).
    in_flight: u32,
    /// Which round it is, from 1 on,
    round: u32,
    /// and which look, from 1 on.
    look: u32,
    /// How many looks were too old when the last mark came (`is_aged`),
    aged: u32,
    /// and how many had not read a player who was there then.
    behind: u32,
    /// All have looked anew because their octrees were others.
    trees_anew: bool,
    /// The step its looks began anew in, 0: they did not (`fresh_looks`).
    anew: u64,
    /// Ships told once more since its hand-over.
    told_anew: usize,
    /// The groups whose ships have a number each in this look, a bit for each; 0: each group has one.
    picks: u64,
    /// The same of the groups of all else.
    things: u64,
    /// The step before the first reading,
    from: u64,
    /// and how many of so many steps' readings are done.
    read: [u32; 2],
    /// Its ships on this PC,
    ships: usize,
    /// and the numbers of this look.
    made: usize,
    /// What each slot has told of all it has in this look, 0: nothing yet,
    marks: [u64; PLAYERS_MAX],
    /// and with that of its octrees; behind a closer look they stand,
    trees: [u64; PLAYERS_MAX],
    /// and of its plans under way (`plans::lane`), which stands, too,
    lanes: [u64; PLAYERS_MAX],
    /// what this PC has of those: as it was in the step this look was done in, which is one for all,
    lane: u64,
    /// that it has said since that it has made what not all have,
    says_none: bool,
    /// that the plans were others somewhere in some look, and wait for the opening: the same on every PC,
    rests: bool,
    /// that this PC, which is not the owner's, has told its mark, and in a closer look any PC what it has of its plans,
    is_marked: bool,
    /// and that this PC has told what it had to: the owner his mark, another one his list.
    is_out: bool,
    /// The owner's: what he waits for,
    waits: Waits,
    /// the step his patience began in,
    patient: u64,
    /// how often he has said his last word of it (`last_word`),
    words: u32,
    /// and in which step,
    said: u64,
    /// the slots that have told their lists, bit slot - 1,
    told: u32,
    /// the step he had the last of these in,
    came: u64,
    /// and the one of the last reading here,
    ready: u64,
    /// the groups of ships that are otherwise somewhere, and those of all else,
    apart: [u64; 2],
    /// how many ships are,
    count: usize,
    /// and how many of those a put helps (`helps`),
    helped: usize,
    /// how many things and zones only one PC has,
    lone: usize,
    /// and how many the look at all has named (`singled`), which a closer one behind it keeps,
    named: usize,
    /// one of which has another look behind a turn more, as those of `ends`,
    named_ends: bool,
    /// and that some PC has more that is alone than could be named,
    is_over: bool,
    /// in how many rounds nothing but what drifts was put (`adrift`),
    drifts: u32,
    /// one of them has another look behind a turn more, and may end there (`lone`),
    ends: bool,
    /// and that it had its turn more. The first ships of those are in `ODD`.
    is_whole: bool,
}

impl Stand {
    /// In this look some ships and things have a number each; else all groups have one.
    const fn is_close(&self) -> bool {
        self.picks | self.things != 0
    }

    /// In this look at all of a sector that flies each ship has a number of its own; all else goes by groups.
    const fn tells_each(&self) -> bool {
        self.flies && !self.is_close()
    }

    /// Which look of which hand-over it is, as the marks and the lists say it: a sector that opened and was handed over anew
    /// begins with look 1 once more, and a list may still be on its way.
    const fn which(&self) -> u64 {
        self.since << u32::BITS | self.look as u64
    }

    /// What the lists of this look are found by (`pieces::post_named`).
    fn name(&self) -> u64 {
        lockstep::mix(lockstep::mix(key_of(self)) ^ self.which())
    }

    /// The owner: the line of this look in the log of a test (`timed::looked`), which ends in step `tick` with `what` he waits for
    /// next, from 1 on as in `Waits`, 0: nothing, for the marks open it, or `TOO_OLD`.
    fn note(&self, tick: u64, what: u64) {
        let steps = [self.from, self.ready, self.came, tick].map(|own| own.saturating_sub(self.since));
        let others = self.apart[1].count_ones() as usize + self.lone + self.named;
        timed::looked(key_of(self), self.look, self.since, steps, [what, self.count as u64, others as u64]);
    }

    /// See `are_named`.
    const fn has_names(&self) -> bool {
        are_named(self.named, self.is_over, [self.named_ends, self.is_whole])
    }

    /// Behind this look at all the owner knows as much as behind a closer one: all things that are alone are named, no group of ships
    /// is otherwise whose ships have no number of their own, and no PC alone has a ship.
    const fn knows_all(&self) -> bool {
        let is_to_look = self.apart[0] != 0 && !self.tells_each() || self.lone != 0;
        !self.is_close() && !is_to_look && self.has_names()
    }

    /// The readings of a look at all of it.
    const fn readings(&self) -> u32 {
        if self.flies { self.in_flight } else { self.groups }
    }

    /// So many steps before `tick` was the last reading of this look, or its beginning.
    fn age(&self, tick: u64) -> u64 {
        tick.saturating_sub(self.ready.max(self.from))
    }

    /// All groups are read, and its owner has not told his mark.
    fn has_no_mark(&self) -> bool {
        !self.is_close() && !self.is_out && self.waits == Waits::Numbers && self.read[0] == self.read[1]
    }

    /// All groups are read, and this PC, which is not the owner's, has not told its mark.
    fn has_to_mark(&self) -> bool {
        !self.is_close() && !self.is_marked && self.read[1] != 0 && self.read[0] == self.read[1]
    }

    /// This PC has not said yet that it has the octrees there. Behind that it builds none before the sector opens or all look
    /// anew: one that goes in between is gone on every PC, and none is to have it again before the others.
    const fn may_build(&self) -> bool {
        !self.is_close() && !self.is_marked && !self.is_out
    }

    /// Not all of those `there` have told the same of their plans.
    fn waits_for_plans(&self, there: u32) -> bool {
        plans::are_alike(&self.lanes, there) != Some(true)
    }

    /// In this closer look the others do not know what the PC of the slot `own` has of its plans: it had not told its mark when
    /// the look began, or that came behind it.
    fn owes_lane(&self, own: u32) -> bool {
        let told = self.lanes.get((own as usize).wrapping_sub(1));
        self.is_close() && !self.is_marked && told.is_some_and(|&told| told != self.lane)
    }
}

/// C's part (session/own_snap/sums.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// One number of all parts of the objects with these runtime IDs, so many, and of what hangs on them, as they are after
    /// this step, and two bits of each part; 0: they could not be read.
    ships: extern "C" fn(*const u64, usize, u64, *mut u64) -> u32,
    /// How many times of a probe that were over have been left out of these numbers on this PC.
    probes: extern "C" fn() -> u64,
    /// How many times of new offers have been, of ships that never have any.
    offers: extern "C" fn() -> u64,
    /// For a test's line, and the next one: `left_over`.
    parts: left_over::PartsFn,
    shields: left_over::ShieldsFn,
}

/// See `Doors`; None: nothing is compared, and every sector opens at once.
static DOORS: Cell<Option<Doors>> = Cell::new(None);
/// They.
static STANDS: [Cell<Option<Stand>>; SIDE] = [const { Cell::new(None) }; SIDE];
/// The ships of each, by their keys, and the runtime IDs they have here.
static ALL: [[Cell<(u64, u64)>; SHIPS]; SIDE] = [const { [const { Cell::new((0, 0)) }; SHIPS] }; SIDE];
/// The numbers of its look.
static MADE: [[Cell<Made>; SHIPS]; SIDE] =
    [const { [const { Cell::new(Made { of: 0, sum: 0, parts: 0 }) }; SHIPS] }; SIDE];
/// The owner's: the ships that are otherwise somewhere in this look, by their keys, the first ones.
static ODD: [[Cell<u64>; MOST_FLYING]; SIDE] = [const { [const { Cell::new(0) }; MOST_FLYING] }; SIDE];
/// The ships that were told once more, by their keys: the same on every PC.
static ANEW: [[Cell<u64>; MOST_FLYING]; SIDE] = [const { [const { Cell::new(0) }; MOST_FLYING] }; SIDE];
/// The owner's: the ships he laid into their docks anew since the hand-over (`lay`), by their keys.
static LAIN: [[Cell<u64>; LAIN_MOST]; SIDE] = [const { [const { Cell::new(0) }; LAIN_MOST] }; SIDE];
/// The keys of ships with a player in them that came in behind the list of the look at each of them; 0: none.
static CAME: [[Cell<u64>; PLAYERS_MAX]; SIDE] = [const { [const { Cell::new(0) }; PLAYERS_MAX] }; SIDE];
/// The runtime IDs of the ships that are read at once.
static GROUP: [Cell<u64>; SHIPS] = [const { Cell::new(0) }; SHIPS];

/// Hand-overs whose sector stood: the same on every PC.
static STOOD: AtomicU64 = AtomicU64::new(0);
/// Those that opened at once, for a player was in it: the same on every PC,
static INSIDE: AtomicU64 = AtomicU64::new(0);
/// and because too many stood. Must stay 0.
static NO_ROOM: AtomicU64 = AtomicU64::new(0);
/// Looks: the same on every PC.
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// Those at a sector that flies,
static FLYING: AtomicU64 = AtomicU64::new(0);
/// and ships with a player in them that one was at: both the same on every PC.
static ABOARD: AtomicU64 = AtomicU64::new(0);
/// Those of them that came in behind the list of a look, and were read in its last reading,
static CAME_IN: AtomicU64 = AtomicU64::new(0);
/// and those that came behind that, too, and were in a sector when it opened: both the same on every PC.
static UNSEEN: AtomicU64 = AtomicU64::new(0);
/// Numbers made,
static READ: AtomicU64 = AtomicU64::new(0);
/// and what could not be read: it counts as equal. Must stay 0.
static UNREAD: AtomicU64 = AtomicU64::new(0);
/// Made of all numbers: equal on all PCs, or a ship is otherwise somewhere.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The owner's: ships that were otherwise,
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// those of them that the first look after a hand-over found,
static FIRST: AtomicU64 = AtomicU64::new(0);
/// sectors that were found equal in the first round,
static EQUAL: AtomicU64 = AtomicU64::new(0);
/// those that were in a later one,
static HEALED: AtomicU64 = AtomicU64::new(0);
/// Marks that came in,
static MARKS: AtomicU64 = AtomicU64::new(0);
/// and sectors that opened by them, without another word of their owner: the same on every PC.
static QUICK: AtomicU64 = AtomicU64::new(0);
/// Lists this PC told its owner, for its mark was another one,
static LISTS: AtomicU64 = AtomicU64::new(0);
/// and those it had of others, as the owner.
static HEARD: AtomicU64 = AtomicU64::new(0);
/// those that had a whole turn more,
static WHOLE: AtomicU64 = AtomicU64::new(0);
/// and those that opened with ships that are otherwise, or that nobody told of. Must stay 0.
static LOUD: AtomicU64 = AtomicU64::new(0);
/// The owner's: zones that one PC had alone when a sector was handed over. X4's pathing pass makes some on its way through a
/// sector that stands still (`zones`).
static ZONES: AtomicU64 = AtomicU64::new(0);
/// All else that one had alone, but ships. Must stay 0;
static ALONE: AtomicU64 = AtomicU64::new(0);
/// the last one's key.
static LAST_ALONE: AtomicU64 = AtomicU64::new(0);
/// Numbers about a look that is over, and sectors that had to open for a resync.
static STALE: AtomicU64 = AtomicU64::new(0);
/// What could not be told or read. More than 0: the sector opened as it was.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Steps from a hand-over to the opening, at most: the same on every PC.
static STEPS_MAX: AtomicU64 = AtomicU64::new(0);
/// Steps in which a player was in a sector that stood: the same on every PC. Goal: 0.
static SEEN: AtomicU64 = AtomicU64::new(0);
/// Looks in which each ship had a number of its own: the same on every PC,
static EACH_ONE: AtomicU64 = AtomicU64::new(0);
/// what all readings took on this PC, in microseconds,
static READ_US: AtomicU64 = AtomicU64::new(0);
/// and the owner's: rounds that put what was otherwise by such a look alone.
static STRAIGHT: AtomicU64 = AtomicU64::new(0);
/// Those behind the first in a sector that stands, which put ships before it had its turn more.
static SECOND: AtomicU64 = AtomicU64::new(0);
/// The most microseconds the reading of a step took,
static MAX_US: AtomicU64 = AtomicU64::new(0);
/// and the list of what is in a sector, at the begin of a look.
static LIST_US: AtomicU64 = AtomicU64::new(0);
/// Zones without a name in the sectors that stood, at every look: the same on every PC. A radar that sees far takes the zones
/// in an order that is each PC's own among them.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Ships and things without a name there, at every look: nobody compares them, and no turn can tell of them. Must be the same
/// on every PC,
static UNNAMED: AtomicU64 = AtomicU64::new(0);
/// and the last one's class.
static LAST_UNNAMED: AtomicU64 = AtomicU64::new(0);
/// The last ship that was otherwise, by its key,
static LAST: AtomicU64 = AtomicU64::new(0);
/// in which parts: two bits each,
static LAST_PARTS: AtomicU64 = AtomicU64::new(0);
/// and in which round.
static LAST_ROUND: AtomicU32 = AtomicU32::new(0);
/// Ships this PC, their owner, laid into their docks anew before they were put once more,
static LAID: AtomicU64 = AtomicU64::new(0);
/// those X4 did not lay there,
static LAID_NOT: AtomicU64 = AtomicU64::new(0);
/// and the last one's key.
static LAID_LAST: AtomicU64 = AtomicU64::new(0);
/// Players' ships and suits whose place a look read of their bank (own_snap/sums.h, `own_snap_sum_helms`), the same on every PC,
static HELMS: AtomicU64 = AtomicU64::new(0);
/// and those of them that were elsewhere on another PC than on this one, their sector's owner.
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// Looks that were too old to open their sector,
static AGED_LOOKS: AtomicU64 = AtomicU64::new(0);
/// those that opened it not because a player had come in behind them,
static BEHIND: AtomicU64 = AtomicU64::new(0);
/// and because the octrees there were others somewhere.
static OTHER_TREES: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    STANDS.iter().for_each(|stand| stand.set(None));
    BESIDE.iter().for_each(|own| own.set(None));
    let own = [&STOOD, &INSIDE, &NO_ROOM, &LOOKS, &READ, &UNREAD, &SUM, &UNLIKE, &EQUAL, &HEALED, &WHOLE];
    let rest = [&LOUD, &ZONES, &ALONE, &LAST_ALONE, &STALE, &LOST, &STEPS_MAX, &SEEN, &NAMELESS, &UNNAMED];
    let last =
        [&MAX_US, &LIST_US, &LAST, &LAST_PARTS, &MARKS, &QUICK, &LISTS, &LAST_UNNAMED, &FLYING, &ABOARD];
    let newest = [&EACH_ONE, &STRAIGHT, &FIRST, &HEARD, &READ_US, &CAME_IN, &UNSEEN, &WENT, &WENT_LAST];
    let laid =
        [&LAID, &LAID_NOT, &LAID_LAST, &STEER_NOBODY, &AGED_LOOKS, &BEHIND, &OTHER_TREES, &HELMS, &ELSEWHERE];
    own.into_iter().chain(rest).chain(last).chain(newest).chain(laid).for_each(|own| own.store(0, Relaxed));
}

/// Those that stand, each with its place in `STANDS`.
fn stands() -> impl Iterator<Item = (usize, Stand)> {
    STANDS.iter().enumerate().filter_map(|(at, stand)| Some((at, stand.get()?)))
}

/// Some sector stands. The same on every PC.
pub(super) fn stands_any() -> bool {
    stands().next().is_some()
}

/// The one at `place` of the plan.
fn stand_at(place: usize) -> Option<(usize, Stand)> {
    stands().find(|(_, stand)| stand.place == place)
}

/// The key of its sector.
fn key_of(stand: &Stand) -> u64 {
    PLAN.named(stand.place).map_or(0, |(key, _)| key)
}

/// The sector at `place` was handed over, and is not open yet. The same on every PC.
pub(super) fn is_standing(place: usize) -> bool {
    stand_at(place).is_some()
}

/// The places of all that stand. The same on every PC.
pub(super) fn standing() -> impl Iterator<Item = usize> {
    stands().map(|(_, stand)| stand.place)
}

/// A player is in the sector `key`. The same on every PC.
pub(super) fn is_inside(key: u64) -> bool {
    let mut seats = [(0, 0); PLAYERS_MAX];
    view_points::player_sectors(&mut seats).iter().any(|&(_, seat)| seat == key)
}

/// The ships with a player in them, or in something that lies in them, each the one that is in no other: by slot, the same on
/// every PC in the same step.
pub(super) fn with_players() -> impl Iterator<Item = Address> {
    (1..=PLAYERS_MAX as u32).filter_map(with_player)
}

/// That one of them the player in slot `slot` is in.
pub(super) fn with_player(slot: u32) -> Option<Address> {
    let up = |own: &Address| hangs::ship_over(hangs::parent_of(*own));
    let own = view_points::player_ship(slot).map(Address::of)?;
    core::iter::successors(hangs::ship_over(own), up).last()
}

/// The ship with this key is one of `with_players`.
pub(super) fn is_a_players(key: u64) -> bool {
    leave::here(key).is_some_and(|ship| with_players().any(|theirs| theirs == ship))
}

/// The ships with a player in them that are in the sector `sector`, each with its key and its runtime ID; one with two of them is
/// there twice.
fn players_in(sector: u64) -> impl Iterator<Item = (u64, u64)> {
    let runtimes = with_players().map(|ship| ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
    let there = runtimes.filter(move |&runtime| mend::is_there(runtime, sector));
    there.filter_map(|runtime| Some((leave::key_by_all(runtime)?, runtime)))
}

/// A look has `made` no number of the ship `key`.
pub(super) fn is_unread(made: &[Cell<Made>], key: u64) -> bool {
    made.iter().all(|own| own.get().of != key)
}

/// The ship `key` is not in the list of a look (`listed`, by their keys) and none of those that `came` in behind it.
pub(super) fn is_new(listed: &[Cell<(u64, u64)>], came: &[Cell<u64>], key: u64) -> bool {
    listed.binary_search_by_key(&key, |own| own.get().0).is_err() && came.iter().all(|own| own.get() != key)
}

/// Every PC, in the step the sector `key` is handed over: it stands, or `flies`, until it is found equal. False: it opens now.
pub(super) fn is_to_stand(key: u64, flies: bool) -> bool {
    if DOORS.get().is_none() || travel::hurries() || !travel::others_are_there() {
        return false;
    }
    if !flies && is_inside(key) {
        INSIDE.fetch_add(1, Relaxed);
        return false;
    }
    let has_room = STANDS.iter().any(|stand| stand.get().is_none());
    NO_ROOM.fetch_add((!has_room).into(), Relaxed);
    has_room
}

/// The owner, before he hands a sector over: how many of its `objects` are ships or in one, and how many ships are aboard no other.
pub(super) fn in_ships(objects: &[Cell<u64>]) -> [u64; 2] {
    let all = objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    all.fold([0; 2], |[own, ships], object| match hangs::ship_over(object) {
        Some(ship) if ship == object && hangs::ship_over(hangs::parent_of(object)).is_none() => {
            [own + 1, ships + 1]
        }
        Some(_) => [own + 1, ships],
        None => [own, ships],
    })
}

/// Every PC, at the end of that step: the sector at `place`, which `owner` hands over, stands or `flies` from now on. On its owner's PC
/// so many `objects` were in so many `ships`. The first `met` in `travel::MET` are what is in it here.
pub(super) fn begin(place: usize, owner: u32, [objects, ships]: [u32; 2], flies: bool, met: usize) {
    let Some(at) = STANDS.iter().position(|stand| stand.get().is_none()) else {
        return;
    };
    let tick = gate::tick();
    let is_behind = missed::is_behind(place);
    let stand = Stand {
        place,
        owner,
        flies,
        since: tick,
        groups: groups(objects),
        in_flight: readings(objects, ships),
        round: 0,
        look: 0,
        aged: 0,
        behind: 0,
        trees_anew: false,
        anew: 0,
        told_anew: 0,
        picks: 0,
        things: 0,
        from: tick,
        read: [0, (!is_behind).into()],
        ships: 0,
        made: 0,
        marks: [0; PLAYERS_MAX],
        trees: [0; PLAYERS_MAX],
        lanes: [0; PLAYERS_MAX],
        lane: plans::UNSEEN,
        says_none: false,
        rests: false,
        is_marked: false,
        is_out: false,
        waits: if is_behind { Waits::Level } else { Waits::Numbers },
        patient: tick,
        words: 0,
        said: 0,
        told: 0,
        came: 0,
        ready: 0,
        apart: [0; 2],
        count: 0,
        helped: 0,
        lone: 0,
        named: 0,
        named_ends: false,
        is_over: false,
        drifts: 0,
        ends: false,
        is_whole: false,
    };
    STOOD.fetch_add(1, Relaxed);
    LAIN[at].iter().for_each(|own| own.set(0));
    holders::begins(key_of(&stand));
    if is_behind {
        STANDS[at].set(Some(stand)); // see `levels`
        return;
    }
    look(at, Stand { round: 1, ..stand }, [0; 2], 0, Some(met));
}

/// Every PC after the same step: the ships of the sector at `place` have made up for the steps they missed (`missed`).
pub(super) fn levels(place: usize) {
    if let Some((at, stand)) = stand_at(place).filter(|(_, own)| matches!(own.waits, Waits::Level)) {
        look(at, Stand { round: 1, ..stand }, [0; 2], 0, None);
        asks_for_bodies(place);
        // Its ships are the same on all PCs from here on, with their guns.
        if let Some((key, _)) = PLAN.named(place).filter(|_| flies::has_flown(place)) {
            poses::begins(leave::runtime_of(key));
        }
    }
}

/// Every PC in the same step: X4 is asked behind the next one who has a body in the sector at `place`.
fn asks_for_bodies(place: usize) {
    if let Some((key, _)) = PLAN.named(place) {
        bodied::begins(leave::runtime_of(key));
    }
}

/// Every PC in the same step: what was otherwise in the sector at `place` is put, and all look anew.
pub(super) fn put(place: usize) {
    if let Some((at, stand)) = stand_at(place) {
        if stand.round > 1 {
            steered::put_in_vain();
        }
        look(at, Stand { round: stand.round + 1, ..stand }, [0; 2], 0, None);
        asks_for_bodies(place);
    }
}

/// Every PC in the same step: the looks at the sector at `place` begin anew (`fresh_looks`), as behind its hand-over. It gets no whole turn
/// more for that (`is_whole`).
fn begins_looks(place: usize) {
    let Some((at, stand)) = stand_at(place) else { return };
    let tick = gate::tick();
    fresh_looks::begun(key_of(&stand), tick);
    LAIN[at].iter().for_each(|own| own.set(0));
    let first = Stand { round: 1, aged: 0, behind: 0, trees_anew: false, anew: tick, ..stand };
    look(at, Stand { patient: tick, words: 0, drifts: 0, ..first }, [0; 2], 0, None);
    asks_for_bodies(place);
}

/// Every PC in the same step: the ship with the key `ship`, in the sector at `place`, is told once more (`again`).
pub(super) fn tells_anew(place: usize, ship: u64) {
    let Some((at, stand)) = stand_at(place) else { return };
    if ANEW[at].iter().take(stand.told_anew).any(|own| own.get() == ship) {
        return;
    }
    if let Some(to) = ANEW[at].get(stand.told_anew) {
        to.set(ship);
    }
    STANDS[at].set(Some(Stand { told_anew: stand.told_anew + 1, ..stand }));
}

/// Every PC in the same step: the owner of the sector at `place` said how all look at it now (`tell`). None: it is no such
/// record.
pub(super) fn hears(place: usize, bytes: &[u8]) -> Option<()> {
    let mut from = Reader(bytes);
    let (picks, steps) = ([from.long()?, from.long()?], from.word()?);
    if picks == [0; 2] && steps == fresh_looks::ANEW {
        begins_looks(place);
    } else if picks == [0; 2] {
        put(place);
    } else if let Some((at, stand)) = stand_at(place) {
        look(at, stand, picks, steps, None);
    }
    Some(())
}

/// The next look at the sector in the place `at` begins with the step that follows; `picks` and `things`: see `Stand`, both 0: it
/// is at all, else it takes so many `steps`; `met`: see `begin`, None: nobody has gone through it in this step.
fn look(at: usize, stand: Stand, [picks, things]: [u64; 2], mut steps: u32, met: Option<usize>) {
    let from = os::performance_counter();
    if picks | things == 0 {
        steps = stand.readings();
    }
    FLYING.fetch_add(stand.flies.into(), Relaxed);
    let key = key_of(&stand);
    let met = met.or_else(|| under(key));
    if flies::is_so(key) {
        // A closer look has no ship behind it that was put.
        // The first one comes here when ships have made up for missed steps: what they shot meanwhile is one PC's alone.
        let is_anew = picks | things == 0;
        let is_first = is_anew && stand.round == 1;
        shots::looked(key, gate::tick(), &travel::MET[..met.unwrap_or(0)], is_anew, is_first);
    }
    let [guns, hurt] = [forts::are_in, wounds::are_in].map(|are_in| stand.flies && are_in(stand.round));
    if stand.flies && !guns {
        forts::leaves_out(key);
    }
    let with = [guns, stand.flies && adrift::is_in(), hurt];
    let (ships, made) = list(&ALL[at], &MADE[at], key, [picks, things], met, with);
    CAME[at].iter().for_each(|own| own.set(0));
    LIST_US.fetch_max(us_since(from), Relaxed);
    if picks | things == 0 {
        touches::begins_anew(&travel::MET[..met.unwrap_or(0)]); // right behind a hand-over or a put
    }
    let are_ships = picks != 0 && things == 0; // what the look before has named holds for one at ships alone
    if !are_ships {
        last_word::looks(at);
    }
    LOOKS.fetch_add(1, Relaxed);
    EACH_ONE.fetch_add((stand.flies && picks | things == 0).into(), Relaxed);
    STANDS[at].set(Some(Stand {
        look: stand.look + 1,
        picks,
        things,
        from: gate::tick(),
        read: [0, steps.max(1)],
        ships,
        made,
        marks: [0; PLAYERS_MAX],
        trees: if picks | things == 0 { [0; PLAYERS_MAX] } else { stand.trees },
        lanes: if picks | things == 0 { [0; PLAYERS_MAX] } else { stand.lanes },
        lane: if picks | things == 0 { plans::UNSEEN } else { stand.lane },
        says_none: false,
        is_marked: false,
        is_out: false,
        waits: Waits::Numbers,
        told: 0,
        came: 0,
        ready: 0,
        apart: [0; 2],
        count: 0,
        helped: 0,
        lone: 0,
        named: if are_ships { stand.named } else { 0 },
        named_ends: are_ships && stand.named_ends,
        is_over: false,
        ends: false,
        ..stand
    }));
}

/// In how many groups the ships of a sector are that have so many `objects`. Every PC takes the owner's count: its own may be
/// another.
pub(super) const fn groups(objects: u32) -> u32 {
    let own = objects.div_ceil(EACH);
    if own == 0 {
        1
    } else if own > GROUPS {
        GROUPS
    } else {
        own
    }
}

/// The group of `groups` the ship `key` is in.
pub(super) fn group_of(key: u64, groups: u32) -> u32 {
    (lockstep::mix(key) % u64::from(groups.max(1))) as u32
}

/// In which of `of` steps of a closer look the ship `key` is read. By its key alone: a PC that has a ship more reads all others
/// in the same steps as the PCs that have not, as a sector that flies meanwhile needs it (`flies`).
pub(super) fn step_of(key: u64, of: u32) -> u32 {
    (lockstep::mix(key) >> u32::BITS) as u32 % of.max(1)
}

/// How many readings a look at all of a sector that flies has, with so many `objects` in so many `ships`, each of which has a number
/// of its own: by what they cost. Every PC takes the owner's counts, as in `groups`.
pub(super) const fn readings(objects: u32, ships: u32) -> u32 {
    let all = objects.saturating_mul(OBJECT_US).saturating_add(ships.saturating_mul(SHIP_US));
    let own = all.div_ceil(READING_US);
    if own == 0 { 1 } else { own }
}

/// All that is in the sector `key`, into `travel::MET`: how many.
fn under(key: u64) -> Option<usize> {
    leave::here(key).and_then(|sector| pieces::under(sector, &travel::MET))
}

/// The ships of the sector `key` that are aboard no other, into `room` by their keys, and what this look has of all that is in no
/// ship, into `made`: a number for each group, or for each thing of the groups `things` when it is a close one (`picks`). How
/// many of both. Without the small ships of its traffic that end or have ended (`craft`). `with_stations`: those with guns are among
/// the ships, by another name (`forts`), and `with_adrift` the sector itself, in the same way, for what drifts in it, and by one more
/// name `with_wounds` for what is hurt in it.
fn list(
    room: &[Cell<(u64, u64)>],
    made: &[Cell<Made>],
    key: u64,
    [picks, things]: [u64; 2],
    met: Option<usize>,
    [with_stations, with_adrift, with_wounds]: [bool; 3],
) -> (usize, usize) {
    let count = met.or_else(|| under(key));
    let own = leave::here(key);
    let sector = own.filter(|_| with_adrift);
    let hurt = own.filter(|_| with_wounds).map(|own| (wounds::name_of(key), hangs::runtime_of(own)));
    LOST.fetch_add(count.is_none().into(), Relaxed);
    let is_close = picks | things != 0;
    let mut groups = [(0u64, 0u64); GROUPS as usize];
    let mut cells = (!is_close && made.len() > groups.len()).then(singled::Cells::new);
    let (mut ships, mut close) = (0, 0);
    let mut stations = forts::Stations::new();
    for runtime in travel::MET[..count.unwrap_or(0)].iter().map(Cell::get) {
        let Some(own) = registry::find(runtime) else { continue };
        let over = hangs::ship_over(Address::of(own));
        let is_ship = over == Some(Address::of(own));
        // Most of a sector is aboard its ships, and what is there is in their numbers.
        if over.is_some() && !is_ship
            || is_ship && hangs::ship_over(hangs::parent_of(Address::of(own))).is_some()
        {
            continue;
        }
        if is_ship && craft::is_over(Address::of(own)) {
            continue;
        }
        if !is_ship && strewn::is_shot_at(Address::of(own)) {
            continue; // each PC has those near its own player, and with the opening nobody has any
        }
        if !is_ship && last_word::leaves_out(Address::of(own), gate::tick()) {
            continue; // the others hang it as soon as its rock has a body there
        }
        if with_stations && !is_ship {
            forts::met(&mut stations, Address::of(own));
        }
        let is_zone = || own.is_class(zone::CLASS_ZONE as i32) == Some(true);
        let Some(key) = leave::key_by_all(runtime) else {
            if routes_resolve::was_for_looks(runtime) {
                continue; // each PC has those it saw
            }
            if is_zone() {
                NAMELESS.fetch_add(1, Relaxed);
            } else {
                UNNAMED.fetch_add(1, Relaxed);
                LAST_UNNAMED.store(known::class_of(Address::of(own)), Relaxed);
            }
            continue;
        };
        if is_zone() && zones::is_taken(Address::of(own)) {
            continue; // it is gone within two seconds, and nothing flies into it any longer
        }
        let mark = || if is_zone() { ZONE } else { THING };
        let is_room = if is_ship {
            ABOARD.fetch_add(with_players().any(|theirs| theirs == Address::of(own)).into(), Relaxed);
            ships += 1;
            room.get(ships - 1).map(|to| to.set((key, runtime)))
        } else if !is_close {
            let (group, count) = &mut groups[group_of(key, GROUPS) as usize];
            *group = group.wrapping_add(lockstep::mix(key));
            *count += 1;
            if let Some(cells) = &mut cells {
                cells.adds(key, mark());
            }
            Some(())
        } else if things >> group_of(key, GROUPS) & 1 == 1 {
            close += 1;
            made.get(close - 1).map(|to| to.set(Made { of: key, sum: 1, parts: mark() }))
        } else {
            Some(())
        };
        LOST.fetch_add(is_room.is_none().into(), Relaxed);
    }
    let others = stations.all().iter().copied().chain(sector.map(hangs::runtime_of));
    let named = others.filter_map(|own| leave::key_by_all(own).map(|key| (forts::name_of(key), own)));
    for one in named.chain(hurt) {
        ships += 1;
        let is_room = room.get(ships - 1).map(|to| to.set(one));
        LOST.fetch_add(is_room.is_none().into(), Relaxed);
    }
    let ships = ships.min(room.len());
    slice_mut(room.as_ptr().cast::<(u64, u64)>().cast_mut(), ships).sort_unstable();
    if is_close {
        return (ships, close.min(made.len()));
    }
    for ((of, (group, parts)), to) in (u64::from(GROUPS)..).zip(groups).zip(made) {
        to.set(Made { of, sum: (group >> u32::BITS) as u32 | 1, parts });
    }
    let room = made.get(groups.len()..).unwrap_or_default();
    let cells = cells.iter().flat_map(singled::Cells::made).zip(room);
    (ships, groups.len() + cells.map(|(own, to)| to.set(own)).count())
}

/// The numbers of all that is no ship in a sector that is listed for `mend`.
static ELSE: [Cell<Made>; GROUPS as usize] =
    [const { Cell::new(Made { of: 0, sum: 0, parts: 0 }) }; GROUPS as usize];

/// The ships of the sector `key`, which goes on, that are aboard no other, into `room` by their keys: how many; and one number
/// for the keys of all that is in no ship, never 0 (`mend`).
pub(super) fn listed(key: u64, room: &[Cell<(u64, u64)>]) -> (usize, u32) {
    let (ships, made) = list(room, &ELSE, key, [0; 2], None, [false; 3]);
    (ships, (mark_of(ELSE[..made].iter().map(Cell::get)) >> u32::BITS) as u32 | 1)
}

/// A number of a look at all is of a group of things, not of ships. X4's first hundred objects are its galaxy and clusters.
pub(super) const fn is_of_things(of: u64) -> bool {
    of >= GROUPS as u64 && of < 2 * GROUPS as u64
}

/// Of the groups of things that are otherwise (`apart`) those the next look goes through, a bit for each: as many as have
/// `THINGS` by what the owner has `made` of all groups, and one in any case. One thing that is there on one PC alone has the
/// whole sector told once more, and behind that all groups are looked at again.
pub(super) fn picked(apart: u64, made: impl Iterator<Item = Made>) -> u64 {
    let (mut picks, mut sum) = (0, 0);
    for Made { of, parts, .. } in made.filter(|own| is_of_things(own.of)) {
        let own = apart & 1 << (of % u64::from(GROUPS));
        if own != 0 && (picks == 0 || sum + parts <= THINGS) {
            picks |= own;
            sum += parts;
        }
    }
    picks
}

/// How many readings a step has while so many sectors stand, and one of them `flies` or none.
pub(super) const fn at_once(standing: usize, flies: bool) -> usize {
    let [least, each, most] = READINGS;
    let [least, most] = if flies { [FLYING_READINGS, FLYING_READINGS + each] } else { [least, most] };
    let own = least + standing / each;
    if own < most { own } else { most }
}

/// The owner, behind the step a look at all of a sector began in: who holds what there is told in that very step, so it is done
/// before the look is marked (`travel::may_open`).
fn tells_holders(tick: u64) {
    let own = view_points::local_slot_now();
    let is_new = |stand: &Stand| {
        stand.owner == own && stand.look != 0 && !stand.is_close() && stand.from == tick && !travel::hurries()
    };
    for (_, stand) in stands().filter(|(_, stand)| is_new(stand)) {
        let key = key_of(&stand);
        if let Some(count) = under(key) {
            holders::tells(key, &travel::MET[..count]);
        }
    }
}

/// Every PC after step `tick`: the next ships are read, and the owner does what comes next. Somebody plays in the slots `there`.
pub(super) fn go(tick: u64, there: u32) {
    if stands().next().is_none() {
        return;
    }
    tells_holders(tick);
    // One with a player in it first, then in the order they were handed over in.
    let mut lacking = [(true, u64::MAX, 0, 0); SIDE];
    for (at, stand) in stands() {
        let key = key_of(&stand);
        if owner_now(key) != stand.owner {
            STANDS[at].set(None); // he left, or plays alone: it is everybody's already (`travel`)
        } else {
            SEEN.fetch_add((!stand.flies && is_inside(key)).into(), Relaxed);
            if stand.may_build() {
                octrees::builds(key); // from the first step on: it may take some seconds
                lacking[at] = (!is_inside(key), stand.since, stand.place, key);
            }
        }
    }
    lacking.sort_unstable();
    let count = lacking.iter().take_while(|own| own.1 != u64::MAX).count();
    octrees::hurry(&lacking.map(|own| own.3)[..count]);
    let from = os::performance_counter();
    // In the order they were handed over in, which is the same on every PC, as is how many stand.
    let reads = |stand: &Stand| stand.from < tick && stand.read[0] < stand.read[1];
    for _ in 0..at_once(stands().count(), stands().any(|(_, stand)| stand.flies)) {
        let next = stands().filter(|(_, stand)| reads(stand));
        let Some((at, stand)) = next.min_by_key(|(_, stand)| (stand.since, stand.place)) else { break };
        read(tick, at, stand);
    }
    READ_US.fetch_add(us_since(from), Relaxed);
    let is_done =
        |stand: &Stand| stand.lane == plans::UNSEEN && !stand.is_close() && stand.read[0] == stand.read[1];
    for (at, stand) in stands().filter(|(_, stand)| stand.read[1] != 0 && is_done(stand)) {
        STANDS[at].set(Some(Stand { lane: plans::lane(), ..stand }));
    }
    let own = view_points::local_slot_now();
    let has_trees = |stand: &Stand| octrees::are_same(key_of(stand));
    for (at, stand) in stands().filter(|(_, stand)| stand.owner != own && stand.has_to_mark()) {
        if has_trees(&stand) {
            tell_mark(at, &stand);
            STANDS[at].set(Some(Stand { is_marked: true, ..stand }));
        }
    }
    for (at, stand) in stands().filter(|(_, stand)| stand.owes_lane(own)) {
        tell_mark(at, &stand);
        STANDS[at].set(Some(Stand { is_marked: true, ..stand }));
    }
    // The owner tells one mark in a step: it may be the last one, and an opening is a step's work alone.
    let may_tell = |stand: &Stand| {
        stand.owner == own
            && stand.has_no_mark()
            && travel::may_open(stand.place, stand.from)
            && has_trees(stand)
    };
    let next =
        stands().filter(|(_, stand)| may_tell(stand)).min_by_key(|(_, stand)| (stand.since, stand.place));
    if let Some((at, stand)) = next {
        tell_mark(at, &stand);
        STANDS[at].set(Some(Stand { is_out: true, ..stand }));
    }
    // Their plans are others somewhere: whoever has some says when those not all have are done. One in a step, as above.
    plans::go(tick, there);
    let is_over = |stand: &Stand| {
        !stand.says_none
            && stand.lane != plans::NOTHING
            && plans::are_alike(&stand.lanes, there) == Some(false)
            && plans::are_there(key_of(stand), tick.saturating_sub(stand.from))
            && (stand.owner != own || travel::may_open(stand.place, stand.from))
    };
    let next =
        stands().filter(|(_, stand)| is_over(stand)).min_by_key(|(_, stand)| (stand.since, stand.place));
    if let Some((at, stand)) = next {
        let stand = Stand { lane: plans::NOTHING, says_none: true, ..stand };
        tell_mark(at, &stand);
        STANDS[at].set(Some(stand));
    }
    hear(tick, there);
    for (at, stand) in stands() {
        if stand.owner == own {
            step(tick, at, stand, there);
        } else if !stand.is_out && has_another(&stand, there, own) {
            tell_list(at, &stand);
            LISTS.fetch_add(1, Relaxed);
            STANDS[at].set(Some(Stand { is_out: true, ..stand }));
        }
    }
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// The slots of those `there` that have another mark than the `owner` in this look, a bit for each; None: somebody has told
/// none yet.
pub(super) fn unlike(marks: &[u64; PLAYERS_MAX], there: u32, owner: u32) -> Option<u32> {
    let own = marks.get(owner as usize - 1).copied().filter(|&own| own != 0)?;
    (1..).zip(marks).filter(|&(slot, _)| there >> (slot - 1) & 1 == 1).try_fold(0, |slots, (slot, &mark)| {
        (mark != 0).then_some(slots | u32::from(mark != own) << (slot - 1))
    })
}

/// All have told their marks, and that of the slot `own` is not the owner's.
fn has_another(stand: &Stand, there: u32, own: u32) -> bool {
    !stand.is_close()
        && !stand.tells_each()
        && unlike(&stand.marks, there, stand.owner).is_some_and(|slots| slots >> (own - 1) & 1 == 1)
}

/// An EQUAL record with these numbers names no piece: it has a mark.
pub(super) const fn is_mark(numbers: &Numbers) -> bool {
    numbers[pieces::MORE] == IS_MARK
}

/// One number for all of `made`, never 0.
pub(super) fn mark_of(made: impl Iterator<Item = Made>) -> u64 {
    let one = |mark: u64, Made { of, sum, parts }: Made| {
        [of, u64::from(sum), parts].into_iter().fold(mark, |mark, own| lockstep::mix(mark ^ own))
    };
    made.fold(1, one).max(1)
}

/// The `mark` of a look at a sector that flies, whose last reading was in step `ready`. Never 0.
pub(super) fn mark_in_flight(mark: u64, ready: u64) -> u64 {
    lockstep::mix(mark ^ lockstep::mix(ready)).max(1)
}

/// The last mark comes so many `steps` behind the last reading of its look, and so many looks at that sector were too old
/// `before`: it opens nothing, and all look anew.
pub(super) const fn is_aged(steps: u64, before: u32) -> bool {
    let twice = if before < u16::BITS { before } else { u16::BITS };
    steps > AGED << twice
}

/// What this PC tells of sectors another one hands over, in its order, and since when it waits for a message.
static BESIDE: [Cell<Option<(Numbers, u64)>>; BESIDE_MOST] = [const { Cell::new(None) }; BESIDE_MOST];
/// More than ever wait at once: a mark or two of every sector that stands, and a row of plans.
const BESIDE_MOST: usize = 4 * SIDE;
/// So many went,
static WENT: AtomicU64 = AtomicU64::new(0);
/// and one of them waited so many steps at most.
static WENT_LAST: AtomicU64 = AtomicU64::new(0);

/// An EQUAL record of the PC that does not own the sector: it stands in no line. MEASURED (near17-shots-b): the list of player 2's
/// PC was with every PC after five steps and its record came after 59, for 1,750 others stood in front of it, and
/// 36 went in a step. The numbers are those of one step, which is the same on every PC, and each PC does all records in one order.
/// So it does not matter which of this PC's other records come before it, but those about the same sector keep their order. The
/// owner's mark stands in the line all the same: its records about the sector are only good while it owns it.
/// False: there is no room.
pub(super) fn tell_beside(numbers: &Numbers) -> bool {
    let free = BESIDE.iter().find(|own| own.get().is_none());
    free.map(|own| own.set(Some((*numbers, gate::tick())))).is_some()
}

/// The place of the next one a message may have: every PC has the piece it names, and it is the first of its sector.
pub(super) fn next_beside(
    all: impl Iterator<Item = Numbers> + Clone,
    is_held: impl Fn(&Numbers) -> bool,
) -> Option<usize> {
    let is_first = |at: usize, key: u64| !all.clone().take(at).any(|other| other[pieces::KEY] == key);
    all.clone()
        .enumerate()
        .find(|(at, own)| is_first(*at, own[pieces::KEY]) && is_held(own))
        .map(|(at, _)| at)
}

/// The next record of these for a message, and its place for `went`.
pub(super) fn due() -> Option<(usize, Numbers)> {
    BESIDE[0].get()?;
    let all = BESIDE.iter().map_while(Cell::get).map(|(numbers, _)| numbers);
    let at = next_beside(all, |numbers| pieces::is_held(records::EQUAL, numbers))?;
    Some((at, BESIDE[at].get()?.0))
}

/// The message of step `tick` has the one at the place `at`.
pub(super) fn went(at: usize, tick: u64) {
    let since = BESIDE[at].get().map_or(tick, |(_, since)| since);
    for (place, next) in BESIDE[at..].iter().zip(&BESIDE[at + 1..]) {
        place.set(next.get());
    }
    BESIDE[BESIDE_MOST - 1].set(None);
    WENT.fetch_add(1, Relaxed);
    WENT_LAST.fetch_max(tick.saturating_sub(since), Relaxed);
}

/// This PC tells that number of the sector of `stand`, in a record without a piece.
fn tell_mark(at: usize, stand: &Stand) {
    let mark = mark_of(in_order(&MADE[at][..stand.made]).iter().map(Cell::get));
    let mark = if stand.flies { mark_in_flight(mark, stand.ready) } else { mark };
    let mut numbers: Numbers = [0; records::NUMBERS];
    numbers[MARK] = mark;
    numbers[TREES] = octrees::mark(key_of(stand));
    numbers[LANE] = stand.lane;
    numbers[pieces::KEY] = key_of(stand);
    numbers[pieces::MORE] = IS_MARK;
    numbers[pieces::PART] = stand.which();
    let is_own = stand.owner == view_points::local_slot_now();
    let is_kept = if is_own { records::tell(records::EQUAL, &numbers) } else { tell_beside(&numbers) };
    LOST.fetch_add((!is_kept).into(), Relaxed);
}

/// This PC, which is not the owner's, tells all its numbers of the sector of `stand`: the owner alone reads them (`hear`).
fn tell_list(at: usize, stand: &Stand) {
    let own = in_order(&MADE[at][..stand.made]).iter().map(Cell::get);
    let is_sent = pieces::post_named(stand.name(), |room| write(room, own));
    LOST.fetch_add((!is_sent).into(), Relaxed);
}

/// The owner, after step `tick`: the lists of those `there` that are here by now, each as soon as it is. No record says that one has
/// come, for nobody else reads it, and what he does about it has a record of its own. MEASURED (near23-stay, 20 steps a
/// second): a list was 7 to 9 steps on its way until every PC had it, and came by its record some four steps behind that.
fn hear(tick: u64, there: u32) {
    let own = view_points::local_slot_now();
    let waits =
        |stand: &Stand| stand.owner == own && stand.waits == Waits::Numbers && stand.read[0] == stand.read[1];
    for (at, stand) in stands().filter(|(_, stand)| waits(stand)) {
        let missing = there & !(1 << (own - 1)) & !stand.told;
        for slot in (1..=PLAYERS_MAX as u32).filter(|slot| missing >> (slot - 1) & 1 == 1) {
            if let Some(bytes) = pieces::named(slot, stand.name()) {
                HEARD.fetch_add(1, Relaxed);
                takes(tick, at, slot, bytes);
            }
        }
    }
}

/// Make the numbers of the next step of a look. Behind the last one a PC that is not the owner's tells them: of single ships
/// the list, of all groups one mark (`go`).
fn read(tick: u64, at: usize, mut stand: Stand) {
    let [part, of] = stand.read;
    // From a sector that flies a ship may have left by a record since, on every PC in the same step.
    let sector = key_of(&stand);
    let is_here = |&(_, runtime): &(u64, u64)| !stand.flies || mend::is_there(runtime, sector);
    let ships = || ALL[at][..stand.ships].iter().map(Cell::get).filter(is_here);
    let mut made = stand.made;
    if stand.tells_each() {
        for ship in ships().filter(|&(key, _)| step_of(key, of) == part) {
            bends::is_read(ship.0, stand.round); // a test's
            make_one(tick, &MADE[at], &mut made, ship);
        }
    } else if !stand.is_close() {
        let of_group = ships().filter(|&(key, _)| group_of(key, stand.groups) == part);
        let count = of_group.zip(&GROUP).map(|((_, runtime), to)| to.set(runtime)).count();
        make(tick, &MADE[at], &mut made, u64::from(part), &GROUP[..count]);
    } else {
        let is_picked = |key: u64| stand.picks >> group_of(key, stand.groups) & 1 == 1;
        let of_step = ships().filter(|&(key, _)| is_picked(key) && step_of(key, of) == part);
        for ship in of_step {
            make_one(tick, &MADE[at], &mut made, ship);
        }
    }
    if stand.tells_each() && part + 1 == of {
        for (key, runtime) in players_in(sector) {
            let place = CAME[at].iter().find(|own| own.get() == 0);
            if let Some(place) = place.filter(|_| is_new(&ALL[at][..stand.ships], &CAME[at], key)) {
                place.set(key);
                make_one(tick, &MADE[at], &mut made, (key, runtime));
                CAME_IN.fetch_add(1, Relaxed);
            }
        }
    }
    stand.made = made;
    stand.read[0] = part + 1;
    stand.ready = tick;
    if part + 1 == of
        && (stand.is_close() || stand.tells_each())
        && stand.owner != view_points::local_slot_now()
    {
        tell_list(at, &stand);
        LISTS.fetch_add(stand.tells_each().into(), Relaxed);
        stand.is_out = stand.is_close(); // in a look at all its mark comes when it has the plans, too
    }
    STANDS[at].set(Some(stand));
}

/// `made` in the order of what the numbers are of, as `compare` wants them.
fn in_order(made: &[Cell<Made>]) -> &[Cell<Made>] {
    slice_mut(made.as_ptr().cast::<Made>().cast_mut(), made.len()).sort_unstable_by_key(|made| made.of);
    made
}

/// `make` for one ship by itself, its key and its runtime ID. The log of a test hears what its people do (`folk`). Of a station the
/// guns alone, under its name (`forts`), and of the sector what drifts in it (`adrift`) or what is hurt there (`wounds`).
fn make_one(tick: u64, room: &[Cell<Made>], made: &mut usize, (key, runtime): (u64, u64)) {
    if forts::is_one(runtime) {
        let own = match runtime {
            _ if wounds::key_of(key).is_some() => wounds::number(runtime),
            _ if adrift::is_one(runtime) => adrift::number(runtime),
            _ => forts::number(runtime),
        };
        let (sum, parts) = own.unwrap_or((0, 0));
        return keep(room, made, Made { of: key, sum, parts });
    }
    GROUP[0].set(runtime);
    make(tick, room, made, key, &GROUP[..1]);
    if let Some(doors) = DOORS.get().filter(|_| left_over::was_put(key, tick)) {
        let (halts, _) = fought::with_halts(&GROUP[..1], left_over::NO_HALT, 0);
        left_over::read(key, halts, doors.parts, doors.shields);
    }
    folk::note(key, runtime);
}

/// The number of the objects `runtimes`, which is that `of` a ship or a group, behind the `made` ones in `room`.
fn make(tick: u64, room: &[Cell<Made>], made: &mut usize, of: u64, runtimes: &[Cell<u64>]) {
    let Some(doors) = DOORS.get() else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    let (mut parts, helms, parks) = (0, sums::helms(), parked::read());
    let sum = if runtimes.is_empty() {
        1 // no ship is in this group
    } else {
        (doors.ships)(runtimes.as_ptr().cast::<u64>(), runtimes.len(), tick, &raw mut parts)
    };
    HELMS.fetch_add(sums::helms().wrapping_sub(helms), Relaxed);
    parked::looked(parked::read().wrapping_sub(parks));
    let (sum, parts) = fought::with_halts(runtimes, sum, parts);
    keep(room, made, Made { of, sum, parts });
}

/// The number `own` behind the `made` ones in `room`.
fn keep(room: &[Cell<Made>], made: &mut usize, own: Made) {
    let Some(to) = room.get(*made) else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    READ.fetch_add(1, Relaxed);
    UNREAD.fetch_add((own.sum == 0).into(), Relaxed);
    SUM.fetch_add(lockstep::mix(own.of ^ u64::from(own.sum) << u32::BITS), Relaxed);
    to.set(own);
    *made += 1;
}

/// The number of the ship with the runtime ID `runtime` as it is after step `tick`, and two bits of each of its parts. None: it
/// can not be read.
pub(super) fn number_of(runtime: u64, tick: u64) -> Option<(u32, u64)> {
    number_of_all(&[Cell::new(runtime)], tick)
}

/// The same for the ships `runtimes` together.
pub(super) fn number_of_all(runtimes: &[Cell<u64>], tick: u64) -> Option<(u32, u64)> {
    let mut parts = 0;
    let sum = (DOORS.get()?.ships)(runtimes.as_ptr().cast::<u64>(), runtimes.len(), tick, &raw mut parts);
    Some((sum, parts)).filter(|_| sum != 0)
}

/// In how many groups the ships of the sector at `place` are, while it stands. The same on every PC.
pub(super) fn groups_at(place: usize) -> Option<u32> {
    Some(stand_at(place)?.1.groups)
}

/// `all` into `room`; the bytes, None: they have no room.
pub(super) fn write(room: &mut [u8], all: impl Iterator<Item = Made>) -> Option<usize> {
    let mut used = 0;
    for Made { of, sum, parts } in all {
        let to = room.get_mut(used..used + BYTES)?;
        to[..8].copy_from_slice(&of.to_le_bytes());
        to[8..12].copy_from_slice(&sum.to_le_bytes());
        to[12..].copy_from_slice(&parts.to_le_bytes());
        used += BYTES;
    }
    Some(used)
}

/// What `write` wrote.
pub(super) fn numbers(bytes: &[u8]) -> impl Iterator<Item = Made> + '_ {
    let mut from = Reader(bytes);
    core::iter::from_fn(move || Some(Made { of: from.long()?, sum: from.word()?, parts: from.long()? }))
}

/// What two PCs have otherwise, both in the order of what the numbers are of: `note` gets each with the parts it is otherwise
/// in. When one of the two does not have it these are all bits, of what is no ship its mark (`ZONE`, `THING`). What one of
/// them could not read counts as equal.
pub(super) fn compare(
    own: impl Iterator<Item = Made>,
    its: impl Iterator<Item = Made>,
    mut note: impl FnMut(u64, u64),
) {
    let (mut own, mut its) = (own.peekable(), its.peekable());
    let lone = |own: Made| if own.parts >= ZONE { own.parts } else { u64::MAX };
    loop {
        match (own.peek().copied(), its.peek().copied()) {
            (None, None) => return,
            (Some(here), Some(there)) if here.of == there.of => {
                if here.sum != there.sum && here.sum != 0 && there.sum != 0 {
                    note(here.of, here.parts ^ there.parts);
                }
                own.next();
                its.next();
            }
            (Some(here), there) if there.is_none_or(|there| here.of < there.of) => {
                note(here.of, lone(here));
                own.next();
            }
            (_, Some(there)) => {
                note(there.of, lone(there));
                its.next();
            }
            (Some(_), None) => return, // the arm before the last has it
        }
    }
}

/// Every PC in the same step: `slot` told its mark of a sector that stands. When it was the last one, and all are the same, the
/// sector opens. In a closer look it is only about its plans, and the owner opens it (`step`).
fn marks(slot: u32, numbers: &Numbers) {
    let key = numbers[pieces::KEY];
    let stand = PLAN.place_of(key).and_then(stand_at);
    let is_now = |stand: &Stand| stand.which() == numbers[pieces::PART] && stand.owner == owner_now(key);
    let Some((at, mut stand)) = stand.filter(|(_, stand)| is_now(stand)) else {
        STALE.fetch_add(1, Relaxed);
        return;
    };
    let at_slot = slot as usize - 1;
    if at_slot >= PLAYERS_MAX {
        return;
    }
    if stand.marks[at_slot] == 0 && !stand.is_close() {
        // What it says of its octrees holds from then on, for it has built none since.
        [stand.marks[at_slot], stand.trees[at_slot]] = [numbers[MARK], numbers[TREES]];
    }
    let there = travel::there();
    let was_known = plans::are_alike(&stand.lanes, there).is_some();
    stand.lanes[at_slot] = numbers[LANE];
    MARKS.fetch_add(1, Relaxed);
    let are_others = !was_known && plans::are_alike(&stand.lanes, there) == Some(false);
    stand.rests |= are_others;
    STANDS[at].set(Some(stand));
    if are_others {
        plans::begins(key);
    }
    if stand.is_close() || unlike(&stand.marks, there, stand.owner) != Some(0) || stand.waits_for_plans(there)
    {
        return; // where the plans are others each says so when it has made what not all have (`go`)
    }
    if stand.flies && is_aged(gate::tick().saturating_sub(stand.ready), stand.aged) {
        AGED_LOOKS.fetch_add(1, Relaxed);
        if stand.owner == view_points::local_slot_now() {
            stand.note(gate::tick(), TOO_OLD);
        }
        look(at, Stand { aged: stand.aged + 1, ..stand }, [0; 2], 0, None);
        return;
    }
    if stand.flies {
        let unread = |&(key, _): &(u64, u64)| is_unread(&MADE[at][..stand.made], key);
        let unread = players_in(key_of(&stand)).filter(unread).count() as u64;
        if unread != 0 && stand.behind < FOR_PLAYERS {
            BEHIND.fetch_add(1, Relaxed);
            if stand.owner == view_points::local_slot_now() {
                stand.note(gate::tick(), TOO_OLD);
            }
            look(at, Stand { behind: stand.behind + 1, ..stand }, [0; 2], 0, None);
            return;
        }
        if !stand.trees_anew && !octrees::said_alike(&stand.trees) {
            OTHER_TREES.fetch_add(1, Relaxed);
            if stand.owner == view_points::local_slot_now() {
                stand.note(gate::tick(), TOO_OLD);
            }
            look(at, Stand { trees_anew: true, ..stand }, [0; 2], 0, None);
            return;
        }
        UNSEEN.fetch_add(unread, Relaxed);
    }
    QUICK.fetch_add(1, Relaxed);
    if stand.owner == view_points::local_slot_now() {
        (if stand.round == 1 { &EQUAL } else { &HEALED }).fetch_add(1, Relaxed);
        stand.note(gate::tick(), 0);
    }
    travel::opens_itself(stand.place);
}

/// Every PC: `slot` told its mark of a sector that stands, or its plans.
pub(super) fn record(slot: u32, _: u8, numbers: &Numbers) {
    if is_mark(numbers) {
        marks(slot, numbers);
    } else if plans::is_row(numbers) {
        plans::record(slot, numbers);
    } else {
        LOST.fetch_add(1, Relaxed);
    }
}

/// The owner, after step `tick`: `slot` told its numbers in this look at the sector that stands at `at`. He compares them.
fn takes(tick: u64, at: usize, slot: u32, bytes: &[u8]) {
    let Some(mut stand) = STANDS[at].get() else { return };
    let all = in_order(&MADE[at][..stand.made]);
    let own = || all.iter().map(Cell::get);
    let mut alone = [Alone::NONE; singled::MOST];
    let named = if stand.is_close() { None } else { singled::named(own(), self::numbers(bytes), &mut alone) };
    let named = named.filter(|&count| count != 0);
    for one in &alone[..named.unwrap_or(0)] {
        stand.named_ends |= helps_alone(&stand, one.key, one.parts, one.is_first);
        stand.named += 1;
        note_alone(at, &stand, one.key, one.parts);
    }
    let is_no_cell = |own: &Made| !singled::is_cell(own.of);
    let mut are_things = false;
    compare(own().filter(is_no_cell), self::numbers(bytes).filter(is_no_cell), |of, parts| {
        if !stand.is_close() {
            let is_thing = is_of_things(of);
            are_things |= is_thing;
            if is_thing || !stand.tells_each() {
                stand.apart[usize::from(is_thing)] |= 1 << (of % u64::from(GROUPS));
                return;
            }
            stand.apart[0] |= 1 << group_of(of, stand.groups); // for a closer look
            if parts == u64::MAX {
                stand.lone += 1; // one PC alone has it: whether it ends is asked behind a closer look, as ever (`lone`)
                return;
            }
        }
        let ends = helps_alone(&stand, of, parts, all.iter().any(|own| own.get().of == of));
        stand.ends |= ends;
        if ends || parts >= ZONE && parts != u64::MAX {
            stand.lone += 1;
            note_alone(at, &stand, of, parts);
        } else if ODD[at].iter().take(stand.count).all(|own| own.get() != of) {
            // One with a player in it has room in any case.
            let last = || is_a_players(of).then(|| &ODD[at][MOST_FLYING - 1]);
            if let Some(to) = ODD[at].get(stand.count).or_else(last) {
                to.set(of);
            }
            stand.count += 1;
            let anew = &ANEW[at][..stand.told_anew.min(MOST_FLYING)];
            stand.helped += usize::from(helps(anew, of, parts));
            note(&stand, of, parts);
        }
    });
    if named.is_some() || are_things {
        singled::counts(named);
        stand.is_over |= named.is_none();
    }
    stand.told |= 1 << (slot - 1);
    stand.came = tick;
    STANDS[at].set(Some(stand));
}

/// The owner: one PC alone has the thing or the zone with the key `of` in the sector of `stand`, or a ship, which is otherwise in
/// these `parts`. Is it his (`is_his`)? What a PC lacks can not be put there. What the owner has out of a region is told as a whole,
/// and made. A thing that was laid out or let fall ends instead. False: nothing helps.
fn helps_alone(stand: &Stand, of: u64, parts: u64, is_his: bool) -> bool {
    if parts == ZONE {
        return lone::takes_zone(of, key_of(stand), stand.since, stand.look, is_his);
    }
    // Both are asked: what is asked for in this look, and does not come, ends no look later for that.
    let may_come = parts > ZONE && region_things::takes(of);
    let may_end = parts > ZONE && lone::takes(of, stand.since, stand.look);
    may_come || may_end
}

/// See `helps_alone`, in the sector that stands at `at`: it is counted, and the log of a test says it.
fn note_alone(at: usize, stand: &Stand, of: u64, parts: u64) {
    let counter = if parts == ZONE { &ZONES } else { &ALONE };
    counter.fetch_add(1, Relaxed);
    if parts > ZONE {
        last_word::sees(at, of);
    }
    LAST_ALONE.store(of, Relaxed);
    if asks::wanted() {
        asks::of_ship(b'~', of, stand.round, parts, u64::from(stand.look));
    }
}

/// The ship `key`, otherwise in these `parts`, is to be put, and no turn more is needed for it: it is none of those `anew`, which
/// were put before, or that turn would not tell what is otherwise.
pub(super) fn helps(anew: &[Cell<u64>], key: u64, parts: u64) -> bool {
    parts & !PEOPLE == 0 || anew.iter().all(|own| own.get() != key)
}

/// Where the ship is, is among these `parts` in which it is otherwise; not of one that a PC has alone. Of four that are
/// elsewhere the two bits of a part show three.
pub(super) const fn is_elsewhere(parts: u64) -> bool {
    parts != u64::MAX && parts & POSE != 0
}

/// The ship `key` of `stand`, or the station of that name, or what drifts or is hurt in the sector, is otherwise in these `parts`.
fn note(stand: &Stand, key: u64, parts: u64) {
    let key = forts::key_of(key).or_else(|| wounds::key_of(key)).unwrap_or(key);
    UNLIKE.fetch_add(1, Relaxed);
    FIRST.fetch_add(u64::from(stand.round == 1), Relaxed);
    LAST.store(key, Relaxed);
    LAST_PARTS.store(parts, Relaxed);
    LAST_ROUND.store(stand.round, Relaxed);
    ELSEWHERE.fetch_add((is_elsewhere(parts) && is_a_players(key)).into(), Relaxed);
    if asks::wanted() {
        asks::of_ship(b'~', key, stand.round, parts, u64::from(stand.look));
    }
}

/// What the owner does next with a sector whose numbers all have told, or not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Do {
    /// Wait.
    Nothing,
    /// Have the ships and the things of the groups looked at one by one that are otherwise.
    Closer,
    /// Have the ships put that are otherwise,
    Put,
    /// or the whole sector told once more.
    Whole,
    /// Open it. False: something in it is otherwise still.
    Open(bool),
}

/// See `Do`: of the slots `others`, who are to tell their lists, those in `told` have. In this look the ships had a number each (`is_close`), or not;
/// so many groups or ships (`apart`) are otherwise, and so many things only one PC has (`lone`). The sector had a whole turn
/// more already (`is_whole`), or not, or something in it may have another one (`was_told`: it had one). What is otherwise in one
/// that `flies` is put, whatever it is, and what has no room goes with the next round. A put helps so many of the ships (`helped`):
/// one is enough in the second round, but in the third it is the turn's if another ship needs that.
pub(super) const fn next(
    [others, told]: [u32; 2],
    round: u32,
    is_close: bool,
    [apart, lone, helped]: [usize; 3],
    [is_whole, flies, was_told]: [bool; 3],
) -> Do {
    let rounds = if flies {
        ROUNDS_FLYING
    } else if lone == 0 || !was_told {
        ROUNDS_IN_ALL
    } else {
        ROUNDS
    };
    let helps = helped != 0 && (round < ROUNDS || helped == apart);
    match apart {
        _ if others & !told != 0 => Do::Nothing,
        0 if lone == 0 => Do::Open(true),
        _ if !is_close => Do::Closer,
        _ if round >= rounds => Do::Open(false),
        _ if lone != 0 && !is_whole => Do::Whole,
        0 => Do::Open(false),
        _ if flies => Do::Put,
        // Put twice it would be otherwise twice: a turn carries more, as the way of a ship that stays.
        ..=MOST if round == 1 || is_whole || helps => Do::Put,
        _ if is_whole => Do::Open(false),
        _ => Do::Whole,
    }
}

/// The same behind a look in which each ship had a number of its own, or each that was put: so many ships that all PCs have are
/// otherwise, and so many others only one has, or groups of all else. `are_marked`: all have told their marks, and that did not
/// open it. `is_worn`: nothing but what drifts is otherwise, and that held it for as long as it may (`adrift`): it opens as if that
/// were in no look, for a sector that opens with something otherwise is in no step's check from then on.
/// The first are put on this look alone.
pub(super) const fn next_of_each(
    [others, told]: [u32; 2],
    round: u32,
    apart: [usize; 2],
    [are_marked, is_worn]: [bool; 2],
) -> Do {
    match apart {
        _ if others & !told != 0 => Do::Nothing,
        [0, 0] if are_marked => Do::Open(true),
        [0, 0] => Do::Nothing, // the marks open it
        [_, 0] if is_worn => Do::Open(true),
        [_, 0] if round >= ROUNDS_FLYING => Do::Open(false),
        [_, 0] => Do::Put,
        _ => Do::Closer,
    }
}

/// A look at all has `named` so many things one PC alone has, and no PC has more of these (`is_over`). They hold as if a closer look had
/// found them while something may help: one of them comes or `ends` with a turn, or the sector had none yet (`is_whole`).
pub(super) const fn are_named(named: usize, is_over: bool, [ends, is_whole]: [bool; 2]) -> bool {
    named != 0 && !is_over && (ends || !is_whole)
}

/// Of all in the sector `key` only what drifts is otherwise: of the `count` there are the first of `odd` is the sector itself.
pub(super) fn only_drifts(odd: &[Cell<u64>], count: usize, key: u64) -> bool {
    count == 1 && odd.first().is_some_and(|own| own.get() == key)
}

/// Every PC in the same step: what is put now in the sector `key` came apart behind the looks what drifts may hold it for alone.
pub(super) fn is_late(key: u64) -> bool {
    let at = STANDS.iter().filter_map(Cell::get).find(|stand| key_of(stand) == key);
    at.is_some_and(|stand| stand.round > adrift::ROUNDS)
}

/// The owner's patience with a sector, that `flies`, is over at `tick`: it began in the step `from`.
pub(super) fn is_impatient(tick: u64, from: u64, flies: bool) -> bool {
    tick.saturating_sub(from) > if flies { PATIENCE_FLYING } else { PATIENCE }
}

/// The step his patience begins in when ships are put at `tick`: that one for a sector that `flies`. For one that stands it
/// goes on since `from`, for whoever is about to come waits for it.
pub(super) fn begins_anew(tick: u64, from: u64, flies: bool) -> u64 {
    if flies { tick } else { from }
}

/// In this `round` a ship that is otherwise still and lies in a dock is laid into it anew by its owner, before it is written down.
/// What its dock had begun with it is in no record in full. So a ship on its way out there, which did not begin to leave here, was
/// otherwise after every put, and the sector opened as it was (MEASURED, try50f-walk: 7,304, and the game parted in 7,361). One that
/// was put into its dock just now is the same on every PC, and its orders say what comes next. In the first rounds a put is tried
/// alone: a ship that just sets off would be seen to jump back.
pub(super) const fn lays(round: u32, flies: bool) -> bool {
    round >= LAYS_FROM[flies as usize]
}

/// `key` is not among `lain` yet, and has room there: it is one of them now.
pub(super) fn is_first(lain: &[Cell<u64>], key: u64) -> bool {
    let free = lain.iter().find(|own| [0, key].contains(&own.get()));
    let is_new = free.is_some_and(|own| own.get() == 0);
    if let Some(own) = free {
        own.set(key);
    }
    is_new
}

/// The owner: if the ship `key` is on its way into its dock or out of it, it lies there as one that was put there just now. Not one
/// a player is in, nor one in a store of many ships or one that lies still: it would be the last in its dock's list at its owner
/// alone. X4 is asked on this PC only, so by `local::by_some`. The owner's scripts hear that it left and came: the pilot's own looks
/// whether the ship still lies there, and begins the undocking again (READING, share-audit).
fn lay(key: u64, lain: &[Cell<u64>]) {
    let above = |ship: Address| ship.offset(component::PARENT.offset).read::<Address>();
    let ship = leave::here(key).filter(|&own| pilot::is_ship(own));
    let is_under_way = ship.zip(ship.and_then(above)).is_some_and(|(ship, dock)| {
        let is_docked = !dock.is_null() && berths::is_dock(dock) && !books::is_store(dock);
        is_docked && (books::is_under_way(dock, ship) || bays::is_moved_out(ship))
    });
    if is_under_way && is_first(lain, key) {
        let laid = if local::by_some(|| pieces::lies_anew(key)) { &LAID } else { &LAID_NOT };
        laid.fetch_add(1, Relaxed);
        LAID_LAST.store(key, Relaxed);
    }
}

/// The owner, after step `tick`: what comes next for the sector of `stand`. Somebody plays in the slots `there`.
fn step(tick: u64, at: usize, mut stand: Stand, there: u32) {
    if granted::is_held(stand.place, tick) {
        // It opens without a proof when it takes too long: a player's landing it waits for does not count.
        stand.patient = tick;
        STANDS[at].set(Some(stand));
    }
    let are_over = fresh_looks::are_over(tick, stand.anew, stand.words);
    let is_late = are_over || is_impatient(tick, stand.patient, stand.flies) || travel::hurries();
    let is_drift = stand.tells_each() && only_drifts(&ODD[at], stand.count, key_of(&stand));
    let is_worn = is_drift && stand.drifts >= adrift::ROUNDS;
    let what = match stand.waits {
        Waits::Told => return,
        Waits::Word if records::are_done_to(stand.said) => {
            stand.waits = tell(tick, &stand, [0; 2], 0);
            STANDS[at].set(Some(stand));
            return;
        }
        Waits::Word if !travel::hurries() => return,
        _ if is_late => Do::Open(false),
        Waits::Puts | Waits::Level | Waits::Word => return,
        Waits::Turn if turns::hands_over(stand.place) => {
            stand.waits = tell(tick, &stand, [0; 2], 0);
            STANDS[at].set(Some(stand));
            return;
        }
        Waits::Turn => return,
        Waits::Numbers if stand.read[0] < stand.read[1] => return,
        // As its mark: not while a player lands or starts there, nor before all that left it is told.
        Waits::Numbers if stand.tells_each() && !travel::may_open(stand.place, stand.from) => return,
        Waits::Numbers if stand.tells_each() && !stand.knows_all() => {
            let others = there & !(1 << (stand.owner - 1));
            let apart = [stand.count, stand.apart[1].count_ones() as usize + stand.lone];
            let are_marked =
                unlike(&stand.marks, there, stand.owner).is_some() && !stand.waits_for_plans(there);
            next_of_each([others, stand.told], stand.round, apart, [are_marked, is_worn])
        }
        Waits::Numbers => {
            let is_close = stand.is_close() || stand.knows_all();
            let others = if stand.is_close() || stand.tells_each() {
                there & !(1 << (stand.owner - 1))
            } else if let Some(slots) = unlike(&stand.marks, there, stand.owner) {
                slots // none: the last one that was waited for has left, and nobody's mark came behind that
            } else {
                return; // his own is told in `go`
            };
            let groups = stand.apart.iter().map(|own| own.count_ones() as usize).sum();
            let lone = stand.lone + stand.named;
            let apart = if is_close { [stand.count, lone, stand.helped] } else { [groups, 0, 0] };
            let had_its_turn = stand.is_whole && !stand.ends && !stand.named_ends;
            let how = [had_its_turn, stand.flies, stand.is_whole];
            next([others, stand.told], stand.round, is_close, apart, how)
        }
    };
    let is_otherwise = stand.tells_each() && matches!(what, Do::Put | Do::Closer);
    let by_test = is_otherwise.then(|| fresh_looks::by_test(stand.age(tick)));
    let what = match by_test {
        Some(fresh_looks::Test::Rests) => return,
        Some(fresh_looks::Test::Opens) => Do::Open(false),
        _ => what,
    };
    if what == Do::Open(true) && stand.waits_for_plans(there) {
        return; // its ships are the same, but not yet what people walk by
    }
    let before = stand.waits;
    let is_early = last_word::is_early(stand.flies, stand.round, stand.lone + stand.named, stand.is_whole);
    let puts = || {
        let count = stand.count.min(if stand.flies { MOST_FLYING } else { MOST });
        let mut keys: [u64; MOST_FLYING] = core::array::from_fn(|own| ODD[at][own].get());
        keys[..count].sort_unstable_by_key(|&key| (!is_a_players(key), key));
        let is_told = again::tell(stand.place, &keys[..count], tick);
        if is_told && lays(stand.round, stand.flies) {
            keys[..count].iter().for_each(|&key| lay(key, &LAIN[at])); // each is written down behind this
        }
        is_told
    };
    stand.waits = match what {
        Do::Nothing => return,
        Do::Open(false) => gives_up(tick, at, &stand),
        Do::Open(true) => {
            let own = open(tick, &stand, true);
            if is_worn && matches!(own, Waits::Told) {
                adrift::leaves();
            }
            own
        }
        Do::Closer => {
            let is_apart = |key: u64| stand.apart[0] >> group_of(key, stand.groups) & 1 == 1;
            let ships = ALL[at][..stand.ships].iter().filter(|own| is_apart(own.get().0)).count();
            let things = if stand.has_names() {
                0
            } else {
                picked(stand.apart[1], in_order(&MADE[at][..stand.made]).iter().map(Cell::get))
            };
            tell(tick, &stand, [stand.apart[0], things], ships.div_ceil(SINGLES).max(1) as u32)
        }
        Do::Put if last_word::says_early(at, stand.words + 1, is_early) => Waits::Word,
        Do::Put if puts() => {
            STRAIGHT.fetch_add(stand.tells_each().into(), Relaxed);
            let is_second = stand.round > 1 && !stand.flies && !stand.is_whole;
            SECOND.fetch_add(is_second.into(), Relaxed);
            stand.patient = begins_anew(tick, stand.patient, stand.flies);
            stand.drifts += u32::from(is_drift);
            Waits::Puts
        }
        Do::Put if stand.flies => return, // no room before others are put: asked again in the next step
        Do::Put | Do::Whole if !stand.is_whole || stand.ends || stand.named_ends => {
            WHOLE.fetch_add(1, Relaxed);
            turns::whole(stand.place);
            stand.is_whole = true;
            Waits::Turn
        }
        Do::Put | Do::Whole => gives_up(tick, at, &stand),
    };
    if matches!(stand.waits, Waits::Word) && stand.waits != before {
        let lasts = if stand.flies { PATIENCE_FLYING } else { PATIENCE };
        let patient = last_word::patient_from(tick, stand.patient, lasts);
        stand = Stand { words: stand.words + 1, said: tick, patient, ..stand };
    }
    if stand.waits != before {
        stand.note(tick, stand.waits as u64 + 1);
    }
    STANDS[at].set(Some(stand));
}

/// The owner: every PC looks at the sector of `stand` anew, so many `steps`, at each ship of the groups `picks` and at the
/// things of those behind; both 0: at all groups, as at first.
fn tell(tick: u64, stand: &Stand, [picks, things]: [u64; 2], steps: u32) -> Waits {
    let is_told = travel::look_at(stand.place, tick, |room| {
        let to = room.get_mut(..20)?;
        to[..8].copy_from_slice(&picks.to_le_bytes());
        to[8..16].copy_from_slice(&things.to_le_bytes());
        to[16..].copy_from_slice(&steps.to_le_bytes());
        Some(20)
    });
    LOST.fetch_add((!is_told).into(), Relaxed);
    Waits::Told
}

/// The owner finds nothing more that helps the sector of `stand`, which stands at `at`. Is the look he goes by an old one all begin anew,
/// once (`fresh_looks`). What is out of a field and one PC alone has goes by his last word, and all look once more (`last_word`). When
/// he has nothing to say the sector opens as it is.
fn gives_up(tick: u64, at: usize, stand: &Stand) -> Waits {
    let has_looked = matches!(stand.waits, Waits::Numbers | Waits::Turn) && !travel::hurries();
    if has_looked
        && travel::may_open(stand.place, stand.from)
        && fresh_looks::is_due(stand.age(tick), stand.anew)
    {
        return tell(tick, stand, [0; 2], fresh_looks::ANEW);
    }
    if has_looked && last_word::says(at, stand.words + 1) != 0 {
        return Waits::Word;
    }
    open(tick, stand, false)
}

/// The owner opens the sector of `stand`, when nothing told before is on its way still.
fn open(tick: u64, stand: &Stand, is_equal: bool) -> Waits {
    if !travel::open(stand.place, stand.from, tick, is_equal) {
        return stand.waits;
    }
    if !travel::hurries() {
        fresh_looks::opens(is_equal, stand.age(tick));
    }
    let counter = match (is_equal, stand.round) {
        (false, _) if travel::hurries() => &STALE, // all load one PC's world behind it
        (false, _) => &LOUD,
        (true, 1) => &EQUAL,
        (true, _) => &HEALED,
    };
    counter.fetch_add(1, Relaxed);
    Waits::Told
}

/// Every PC, in the step the sector at `place` opens, before `opens`: what each slot said of its octrees there, 0: nothing.
pub(super) fn trees(place: usize) -> [u64; PLAYERS_MAX] {
    stand_at(place).map_or([0; PLAYERS_MAX], |(_, stand)| stand.trees)
}

/// The plans of the sectors that stand wait for the opening of one of them. The same on every PC.
pub(super) fn plans_rest() -> bool {
    stands().any(|(_, stand)| stand.rests)
}

/// Every PC, in the step the sector at `place` opens, before `opens`: who of these `objects` came behind the list of the look that
/// opens it (`not_compared`).
pub(super) fn counts_late(place: usize, objects: &[Cell<u64>]) {
    if let Some((at, stand)) = stand_at(place).filter(|(_, stand)| stand.tells_each()) {
        let listed = &ALL[at][..stand.ships];
        not_compared::opens(gate::tick(), objects, |key| is_new(listed, &CAME[at], key));
    }
}

/// Every PC, in the step the sector at `place` opens.
pub(super) fn opens(place: usize) {
    if let Some((at, stand)) = stand_at(place) {
        STEPS_MAX.fetch_max(gate::tick().saturating_sub(stand.since), Relaxed);
        fresh_looks::opened(gate::tick(), stand.anew);
        plans::opens(&stand.lanes, travel::there());
        STANDS[at].set(None);
    }
}

/// The part of the `PERF_NEWER` row, which has more room.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    // Each PC's own: only who looks for a ship's offers gives it a time.
    row.u64("sown_eq_offers", DOORS.get().map_or(0, |doors| (doors.offers)()));
    row.u64("sown_eq_each", EACH_ONE.load(Relaxed));
    row.u64("sown_eq_straight", STRAIGHT.load(Relaxed));
    row.u64("sown_eq_first", FIRST.load(Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_eq_read_us", READ_US.load(Relaxed));
    row.u64("sown_eq_came", CAME_IN.load(Relaxed)).u64("sown_eq_unseen", UNSEEN.load(Relaxed));
    row.u64("sown_eq_beside", WENT.load(Relaxed)).u64("sown_eq_beside_max", WENT_LAST.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_eq_second", SECOND.load(Relaxed)).u64("sown_eq_heard", HEARD.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_eq_stood", STOOD.load(Relaxed));
    row.u64("sown_eq_inside", INSIDE.load(Relaxed));
    row.u64("sown_eq_no_room", NO_ROOM.load(Relaxed));
    row.u64("sown_eq_looks", LOOKS.load(Relaxed));
    row.u64("sown_eq_flying", FLYING.load(Relaxed));
    row.u64("sown_eq_aboard", ABOARD.load(Relaxed));
    row.u64("sown_eq_read", READ.load(Relaxed));
    row.u64("sown_eq_unread", UNREAD.load(Relaxed));
    // Each PC's own: one that has not steered a ship yet has no time of its probe.
    row.u64("sown_eq_probes", DOORS.get().map_or(0, |doors| (doors.probes)()));
    row.hex_u64("sown_eq_sum", SUM.load(Relaxed));
    row.u64("sown_eq_unlike", UNLIKE.load(Relaxed));
    row.u64("sown_eq_equal", EQUAL.load(Relaxed));
    row.u64("sown_eq_healed", HEALED.load(Relaxed));
    row.u64("sown_eq_numbers", MARKS.load(Relaxed));
    row.u64("sown_eq_quick", QUICK.load(Relaxed));
    row.u64("sown_eq_lists", LISTS.load(Relaxed));
    row.u64("sown_eq_whole", WHOLE.load(Relaxed));
    row.u64("sown_eq_loud", LOUD.load(Relaxed));
    row.u64("sown_eq_zones", ZONES.load(Relaxed));
    row.u64("sown_eq_alone", ALONE.load(Relaxed));
    row.hex_u64("sown_eq_alone_last", LAST_ALONE.load(Relaxed));
    row.u64("sown_eq_nameless", NAMELESS.load(Relaxed));
    row.u64("sown_eq_unnamed", UNNAMED.load(Relaxed));
    row.hex_u64("sown_eq_unnamed_last", LAST_UNNAMED.load(Relaxed));
    row.u64("sown_eq_stale", STALE.load(Relaxed));
    row.u64("sown_eq_lost", LOST.load(Relaxed));
    row.u64("sown_eq_steps", STEPS_MAX.load(Relaxed));
    row.u64("sown_eq_seen", SEEN.load(Relaxed));
    row.u64("sown_eq_us", MAX_US.load(Relaxed));
    row.u64("sown_eq_list_us", LIST_US.load(Relaxed));
    row.hex_u64("sown_eq_last", LAST.load(Relaxed));
    row.hex_u64("sown_eq_parts", LAST_PARTS.load(Relaxed));
    row.u64("sown_eq_round", LAST_ROUND.load(Relaxed).into());
}

/// What came later than those: the `PERF_NEWEST` row. Each PC's own, for its own sectors.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_eq_laid", LAID.load(Relaxed));
    row.u64("sown_eq_laid_not", LAID_NOT.load(Relaxed));
    row.hex_u64("sown_eq_laid_last", LAID_LAST.load(Relaxed));
    row.u64("sown_eq_elsewhere", ELSEWHERE.load(Relaxed));
    row.u64("sown_eq_nobody", STEER_NOBODY.load(Relaxed)); // `names` in session/join/join_world/admit/steering_splines.rs
}

/// And later still: the `PERF_YOUNG` row. The same on every PC.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_eq_aged", AGED_LOOKS.load(Relaxed)).u64("sown_eq_behind", BEHIND.load(Relaxed));
    row.u64("sown_eq_trees", OTHER_TREES.load(Relaxed)).u64("sown_eq_helms", HELMS.load(Relaxed));
}

/// What C calls (session/own_snap/sums.h, session/join/join_world/admit/steer.h).
mod to_c {
    x4::c_api_function! { [] x4sown equal_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
    x4::c_api_function! { [] x4sown steer_nobody() = super::super::events::count(&super::STEER_NOBODY) }
}
