//! Owners that change while the players travel (`X4MP_SECTOR_OWNER=far`, or `near`, whose difference is in the file of
//! that name). By `far` a player's cluster and every cluster one jump from
//! it are nobody's: all PCs work them out alike, in full detail, whatever sector loading says (split_attention::mode_of).
//! So a player never flies in a sector that stands still, and two who meet are in one world.
//! When a player's new cluster comes next to an owned one, its owner hands it over, sector by sector: the sector has its
//! turn at once (`turns`) and stands still from then on; the owner tells what its ships and stations hold, the orders and
//! notes of everybody at a post there, some people a record, and every PC, the owner too, ends their scripts and makes
//! those orders anew. Then the sector has its last turn, and a last record says that it is nobody's. In that step it goes on
//! everywhere, and all these people begin their scripts anew, some a step. Whoever came in meanwhile begins anew, too.
//! There are two turns, for the orders name objects and zones that must be here first, and a script that ends stops its ship,
//! or sets its way, its speed or its order; each PC ends the script its own copy of the pilot stands in. MEASURED in
//! m68q-host, where nothing came behind the people: a sector was the same on both PCs after its turn, 7,525 objects, and
//! otherwise one step after its hand-over, in ways, flight, zones and orders. For a resync there is one: everybody loads
//! the host's world behind it (`hurries`), and two of all sectors take a minute. That one is brief (`turns::is_brief`) where
//! no player has anything: MEASURED, 130 whole ones of 0.45 MB took 600 steps.
//! A cluster that has been nobody's for half a minute with no player near gets an owner: the one whose sectors have the
//! fewest objects. That PC says so itself, and only when it has read nearly all it got before: a sector stands still from
//! that record until its owner has read it (`READS_AHEAD`). Its first turn tells what is apart. That is how a session
//! begins, too: all sectors are nobody's then, and each PC takes its own one after the other (`give`).
//! WHOEVER TRAVELS DOES NOT KEEP THE REST FROM AN OWNER (`free_since`). From a sector somebody comes to for the first time, or
//! is about to, the ways to all others are asked for, some in each look, and until then nobody knows who is near those. That
//! set the clock of every sector without an owner back, so each new sector anywhere cost them all half a minute more. MEASURED
//! (one2one-loop3b-d, 0550h, three players on a ring of highways): 72 to 103 of 152 sectors had no owner until step 4,580, and
//! 65 got one at once when no new sector had come for 900 steps; with three who came to no new one all had one by 1,220.
//! Now such a look leaves the clock alone, and nobody gets a sector in it. `sown_tr_clock_on`: clocks that went on through such
//! a look, all looks added up, the same on every PC. Above 0 says that this stands and was needed.
//! Who tells and when is this PC's own reading of where the players are; what is told is done by all in one step.
//! Somebody joins: from the step that names the save on, no sector gets an owner, and all owners hand theirs over; the
//! save is made when none has one. When they play every PC shows that its numbers of orders and trades, by which owners name
//! them (`trade::pairs`), are everybody's (`joiners`). Then the sectors get owners again; else it stays so until every PC
//! loads again.
//! Somebody leaves: their sectors are nobody's, one after the other, as every other PC had them at their last turn, and
//! everybody there begins anew. Who is left alone keeps their own as they are.
//! A save is made for a resync, a continued game or an autosave: it is one PC's whole world, and what a sector's ships are
//! ordered to do is only its owner's. So the same is done for it as for somebody who joins, but the owners come back
//! soon after it (`save`): nobody has loaded another save. While nobody is to own a sector an owner hands several over
//! side by side (`SIDE_BY_SIDE`), and none of them goes on until its turn: a save waits for the last. A step reads for as
//! long then, and as many people go in a record and begin in a step, as when a player waits for a sector (`awaited`).
//! A resync's save ends the session, so for it all sectors go at once (`hurries`): a step reads for longer and takes in
//! more, more people go in one record, and no sector's last turn is proved, for everybody loads what one PC saves. That
//! turn is a brief one, so behind the first sector handed over the PCs are no longer the same and there is no way back:
//! the probe calls such a resync off only while none was, and checks the steps the short way until the save is loaded.
//! MEASURED in m68q-host, before that: 1,690 steps, and in every one of them the reading took all it may.
//! Not covered: a script at a post that X4 did not start by itself is left as it is on each PC, and counted. And where three
//! or more play, what the end of a script changed on a PC that is not asked after the last turn (`checks`).
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicI64, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed,
};

use x4::c::{Opaque, slice_mut};
use x4::data::{gate as gates, thread_state, universe};
use x4::{Address, Cell, Row, gate, image, lockstep, net, os, registry, require, tls};

use super::at_posts::Whom;
use super::lean;
use super::looks::{self, Same};
use super::loose;
use super::near::{self, Due, Rule};
use super::pieces::{self, us_since};
use super::pilot::{self, Work, Works};
use super::plan::{NAMED_MAX, Plan, number};
use super::records::{self, Numbers};
use super::timed::{self, Point, Waits};
use super::values::{self, Maker, Reader, Writer};
use super::{
    PLAN, adrift, afoot, arrivals, at_posts, attention, awaited, back, banks, bends, boarded, boarding_pods,
    boarding_waits, boards, bodied, books, borders, broken_ore, built, chairs, clicks_wait, craft, crossed,
    dock_notes, dock_pairs, dock_watch, equal, events, every_step, exhaust, flies, fought, fronts, given_back,
    glides, granted, greetings, hand_models, handed_near, happened, highways, hit_here, holders, home_hears,
    homeward, how_hard, hushed, in_fields, influences, jams, joiners, jumps, just_open, kept, kids, knew,
    known, later_places, launch_ends, leave, level, list_missiles, local, lone, meanwhile, melts, mend, minds,
    missed, missiles, numbers, octrees, offered, open_zones, order_names, orders, owner_now, passes,
    people_list, persons, plans_apart, played_waits, poses, price_memory, props, published, radars, reach,
    remains, returning, roads, rooms_go, rooms_ready, salvage, same_places, saves, scans, settled, shots,
    signs, slow_lines, spaces, spots, standing, stock, stores, strewn, sums, takers, ties, to_and_fro, told,
    touches, trade, traffic, triggers, turned, turns, unattended, unnamed, unsteered, waits, waits_first,
    whole_words, whose, wings, worn, yard_ends, zones,
};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::determinism::creation::world_created::reads_guard;
use crate::players::factions::faction_present;

/// For a test game in which nobody flies: `<sector key>:<first step>:<last step>[,..]`, a player who is not there.
const TEST_SWITCH: &CStr = c"X4MP_SECTOR_TRAVEL";
/// For a test only, on every PC: the last record about a sector is settled, and written so many steps later, as if its trip took
/// that much longer. Whoever comes in meanwhile comes between the record and its step (row 565). `N`, or `N:MACRO` for the
/// sector of that macro alone: a sector's key is another one in every game.
const EARLY_SWITCH: &CStr = c"X4MP_TEST_SAYS_EARLY";
/// Such players at most.
const TEST_MAX: usize = 4;
/// `rank` in `look`: so much and more has a sector no player is in or sees.
const AHEAD: u32 = 2;
/// So many steps lie between two looks at where the players are.
pub(super) const LOOK_EVERY: u64 = 10;
/// Ways from sector to sector X4 is asked for in one look, at most: it keeps what it found, and so do we.
const WAYS_EACH: u32 = 32;
/// `pieces::MORE` of the people of a sector who are told last: then the books of its docks are closed.
const LAST: u64 = 1;
/// `pieces::MORE` of a hand-over that has been: only what the sector's scripts said to missions after its owner's last record.
const SAID_AFTER: u64 = 2;
/// The same of a record that is about transfers of the sector that are over, and hands nothing over.
const SAID_OVER: u64 = 3;
/// The same of one that says where a script put a player's ship in the sector, and hands nothing over (`jumps::told`).
const PUTS: u64 = 7;
/// The same of the record that opens a sector whose ships every PC has found equal (`equal`).
const OPENS: u64 = 4;
/// The same of one that has every PC look at such a sector anew.
const LOOKS: u64 = 5;
/// The same of the record that opens a sector although something in it is otherwise still, or nobody knows.
const OPENS_LOUD: u64 = 6;
/// So many steps after the last sector was handed over all that was told before is done, if nobody says so before (`settled`);
const SETTLES: u64 = 60;
/// and so many while all sectors go at once, when more is on its way.
const HURRIED_SETTLES: u64 = 300;
/// A PC takes the next cluster when it has fewer objects than these to read before, for each millisecond it reads in a step
/// (`turns::first_ms`): it reads some 160 in one, and the record is up to twenty steps on its way.
const READS_AHEAD: u64 = 3200;
/// So many steps a cluster stays nobody's after the last player near it (longer when they come and go: `to_and_fro`), and a player
/// counts where he was seen last.
pub(super) const STAYS: u64 = 900;
/// In so many steps after the plan's first the players' ways to all sectors are asked for (`WAYS_EACH` in one look): what is
/// found free until then was free from the session's begin.
const BEGINS: u64 = 300;
/// People told in one record, at most, but all of one ship or station;
const PEOPLE_EACH: usize = 24;
/// and objects whose holds are, also while all sectors go at once. MEASURED in s79-first (0479): with 1,024 a PC told some 300
/// records for its 306,000 objects, `OPEN_MAX` at a time, and the middle sector was nobody's 69 steps after its last turn.
const OBJECTS_EACH: [usize; 2] = [1024, 8192];
/// People who begin their scripts in one step, at most.
const STARTS_EACH: usize = 24;
/// `PEOPLE_EACH` and `STARTS_EACH` while all sectors go at once. MEASURED in s76-new: 23,000 people began, 256 in every step
/// of the last 90, and 256 take 10 to 14 milliseconds.
const HURRIED_EACH: [usize; 2] = [192, 1024];
/// Microseconds in one step after which a PC tells and lists no more people while all sectors go at once: who is told does
/// that work, too. MEASURED (s79-first): at most 8 milliseconds to write one record of 1,024 objects, 21 to do it.
const HURRIED_US: u64 = 150_000;
/// Records of people that are not done, at most: what ends with them tells records, too. And while all sectors go at once:
/// MEASURED (s71-busy, 25,334 people): with 16 the last sectors took 250 steps, and half of what the line took was used.
/// Or while a player waits for the sector: one has up to 24 of them. MEASURED (test-meets-0523, three jumps): the 17th record
/// waited until the first was done, 6, 26 and 36 of the 128 to 189 steps those players waited.
const OPEN_MAX: [u32; 2] = [16, 64];
/// Objects of one sector, at most.
pub(super) const OBJECTS: usize = 1 << 17;
/// Objects of the sectors this PC hands over at one time, at most.
const LISTED_MAX: usize = 1 << 19;
/// People of the sectors that are handed over at one time, at most.
const PEOPLE: usize = 1 << 16;
/// Words of one person's notes, at most.
const WORDS_MAX: usize = 1 << 13;
/// The random word's domain, "X4LTRAVL".
const DOMAIN: u64 = 0x5834_4c54_5241_564c;

/// X4's count of gates between two sectors: the galaxy, one, the other, 0, the rule, 0; less than 0: there is no way.
type JumpsFn = extern "C" fn(Address, Address, Address, u64, Address, u64) -> i32;

/// How far it is from the first sector (row) to the second, by their places in the plan.
static WAYS: [AtomicU8; NAMED_MAX * NAMED_MAX] = [const { AtomicU8::new(UNKNOWN) }; NAMED_MAX * NAMED_MAX];
/// X4 was not asked.
const UNKNOWN: u8 = 0;
/// One jump or none.
const NEXT: u8 = 1;
/// More, or no way.
const AWAY: u8 = 2;

/// The sector each slot was seen in last, and when.
static SEEN: [Cell<(u64, u64)>; PLAYERS_MAX + 1] = [const { Cell::new((0, 0)) }; PLAYERS_MAX + 1];
/// The players of a test, see `TEST_SWITCH`.
static TESTS: [Cell<Test>; TEST_MAX] = [const { Cell::new(Test { sector: 0, first: 0, last: 0 }) }; TEST_MAX];
/// The slots somebody plays in this step, bit slot - 1: the same on every PC.
static THERE: AtomicU32 = AtomicU32::new(0);
/// The slots somebody played in when the owners began, as `THERE`.
static BEGAN: AtomicU32 = AtomicU32::new(0);
/// The slots somebody joins in, or has joined in since then without having shown (`joiners`) that they have the others'
/// numbers, as `THERE`: while there is one, nobody is to own a sector.
static JOINED: AtomicU32 = AtomicU32::new(0);
/// A save is due, or was made just now: as while somebody joins, nobody is to own a sector. The same on every PC.
static SAVING: AtomicBool = AtomicBool::new(false);
/// It is a resync's: everybody loads it, and the session ends. The same on every PC.
static HURRIES: AtomicBool = AtomicBool::new(false);
/// Of `JOINED`, those who do not play yet: meanwhile no sector is compared.
static JOINING: AtomicU32 = AtomicU32::new(0);
/// On the PC that joins, until it knows the sectors: the plan's number and a letter for each, as `back::write` made them.
static SECTORS_JOINED: Cell<(u64, [u8; NAMED_MAX], usize)> = Cell::new((0, [0; NAMED_MAX], 0));
/// Since which step no sector has an owner and nobody is to begin a script; 0: that is not so. The same on every PC.
static WHOLE_SINCE: AtomicU64 = AtomicU64::new(0);
/// The step in which the sectors might have owners again behind the last join; 0: nobody joined. The same on every PC.
static REOPENED: AtomicU64 = AtomicU64::new(0);
/// Since which step each sector of the plan is nobody's with no player near; 0: it is not.
static FREE_SINCE: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// Clocks of these that went on through a look at which it was not known who is near.
static CLOCK_ON: AtomicU64 = AtomicU64::new(0);
/// Who is to have each, as of the last look; None: not known.
static DUE: [Cell<Option<Due>>; NAMED_MAX] = [const { Cell::new(None) }; NAMED_MAX];
/// This PC has told that it takes this sector, and the record is not done.
static COMING: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// Some cluster waits for its owner.
static GIVES: AtomicBool = AtomicBool::new(false);
/// Two players have been near it since it had an owner.
static SHARED: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// The players whose view counts on every PC, bit slot - 1, as of the last look: the same on every PC.
static VIEWS: AtomicU32 = AtomicU32::new(u32::MAX);

/// Sectors one PC hands over at one time when none is to have an owner, if not all at once. MEASURED with six (t81-third4, the
/// first game with owners somebody joined): one of 141 sectors went in 22 steps, so whoever joined would have waited for some
/// 3,300. Each is 300 to 500 steps on its way, and most of them it waits for records and answers.
pub(super) const SIDE_BY_SIDE: usize = 24;
/// No sector.
const NO_PLACE: usize = usize::MAX;

/// What this PC's steps were full of while all sectors went at once for a resync, see `count_step`.
#[derive(Clone, Copy)]
enum Full {
    /// It read, or took in, for as long as it may.
    Reads,
    /// It had more to tell than the line took.
    Line,
    /// What it told was on its way.
    Way,
    /// People began their scripts, or waited for that.
    Starts,
    /// Its own were through: it waited for the other PCs.
    Others,
}

/// The kinds of `Full`.
const FULL: usize = Full::Others as usize + 1;

/// See `EARLY_SWITCH`: the steps.
static SAYS_EARLY: AtomicU64 = AtomicU64::new(0);
/// In `Leave::said`: that record is not settled.
const NOT_SAID: u32 = 2;

/// A sector this PC hands over.
struct Leave {
    /// Its place, `NO_PLACE` for none.
    place: AtomicUsize,
    /// Since which step.
    since: AtomicU64,
    /// Where the runtime IDs of its objects begin in `LISTS`,
    first: AtomicUsize,
    /// how many they are, 0: they are not listed yet,
    listed: AtomicUsize,
    /// how many of them are told,
    told: AtomicUsize,
    /// the records of them that are not done,
    open: AtomicU32,
    /// the step they were listed in: where the sector stands all told until then is done before the first of these records is
    /// written (`go_behind`),
    listed_in: AtomicU64,
    /// the step of the latest of these records: all told until then is done before the last one is,
    settled_from: AtomicU64,
    /// that all these scripts have ended, and the sector's last turn begins or has begun,
    ended: AtomicBool,
    /// and that the last record is told.
    last_told: AtomicBool,
    /// What its owner went by as it settled that one: see `said_to_fly`;
    said: AtomicU32,
    /// what it says of the sector (`flies::say`, `missed::say`),
    number: AtomicU64,
    /// and since which step that is settled.
    said_in: AtomicU64,
    /// The sector flew on here since its turn was read standing, or since it began to leave.
    moved: AtomicBool,
    /// A player waits for it (`awaited`).
    is_quick: AtomicBool,
    /// Its objects were listed before its last turn, for a resync: they are listed once more behind it (`is_as_listed`).
    is_early: AtomicBool,
    /// What its steps go by with.
    times: timed::Times,
}

impl Leave {
    /// None.
    const fn new() -> Self {
        Self {
            place: AtomicUsize::new(NO_PLACE),
            since: AtomicU64::new(0),
            first: AtomicUsize::new(0),
            listed: AtomicUsize::new(0),
            told: AtomicUsize::new(0),
            open: AtomicU32::new(0),
            listed_in: AtomicU64::new(0),
            settled_from: AtomicU64::new(0),
            ended: AtomicBool::new(false),
            last_told: AtomicBool::new(false),
            said: AtomicU32::new(NOT_SAID),
            number: AtomicU64::new(0),
            said_in: AtomicU64::new(0),
            moved: AtomicBool::new(false),
            is_quick: AtomicBool::new(false),
            is_early: AtomicBool::new(false),
            times: timed::Times::new(),
        }
    }

    /// After step `tick`: what the last record says of its sector `key` at `place` is settled, once. True: it may be written.
    fn says(&self, key: u64, place: usize, tick: u64) -> bool {
        if self.said.load(Relaxed) == NOT_SAID {
            let counts = equal::in_ships(self.list());
            let number = flies::say(key, counts, self.moved.load(Relaxed)) | missed::say(place, key, tick);
            self.number.store(number, Relaxed);
            self.said_in.store(tick, Relaxed);
            self.said.store(flies::closes(key).into(), Relaxed);
        }
        let steps = SAYS_EARLY.load(Relaxed);
        steps == 0 || tick >= self.said_in.load(Relaxed) + steps || !is_to_be_early(key)
    }

    /// It is the sector at `place`.
    fn is(&self, place: usize) -> bool {
        place != NO_PLACE && self.place.load(Relaxed) == place
    }

    /// It is none.
    fn is_free(&self) -> bool {
        self.place.load(Relaxed) == NO_PLACE
    }

    /// The first of its people are told, and their scripts end on every PC.
    fn ends_people(&self) -> bool {
        !self.is_free() && self.told.load(Relaxed) > 0
    }

    /// The part of `LISTS` its objects have; None: they are not listed yet.
    fn run(&self) -> Option<[usize; 2]> {
        let (first, count) = (self.first.load(Relaxed), self.listed.load(Relaxed));
        (count > 0).then_some([first, first + count])
    }

    /// The runtime IDs of its objects.
    fn list(&self) -> &'static [Cell<u64>] {
        self.run().map_or(&[], |[from, to]| &LISTS[from..to])
    }

    /// The sector at `place` is handed over here from step `tick` on. `is_quick`: a player waits for it.
    fn begin(&self, place: usize, tick: u64, is_quick: bool) {
        self.place.store(place, Relaxed);
        self.since.store(tick, Relaxed);
        self.is_quick.store(is_quick, Relaxed);
        self.times.begins(tick);
        LEAVING.fetch_add(1, Relaxed);
    }

    /// Nothing is handed over here any longer.
    fn end(&self) {
        if self.place.swap(NO_PLACE, Relaxed) != NO_PLACE {
            LEAVING.fetch_sub(1, Relaxed);
        }
        self.listed.store(0, Relaxed);
        self.told.store(0, Relaxed);
        self.open.store(0, Relaxed);
        self.ended.store(false, Relaxed);
        self.last_told.store(false, Relaxed);
        self.said.store(NOT_SAID, Relaxed);
        self.moved.store(false, Relaxed);
        self.is_quick.store(false, Relaxed);
        self.is_early.store(false, Relaxed);
    }
}

/// One while the players travel, two while a player sees one of them, and at once each one a player waits for (`awaited`); see
/// `SIDE_BY_SIDE` and `hurries`. Only the first one goes on for some passes (`loose`) before it stands still. The first free
/// one is taken, so there are never more in use than sectors: who looks at them in every step looks at that part (`Plan::part`).
static LEAVES: [Leave; NAMED_MAX] = [const { Leave::new() }; NAMED_MAX];
/// The runtime IDs of what is in them, each sector's in one part.
static LISTS: [Cell<u64>; LISTED_MAX] = [const { Cell::new(0) }; LISTED_MAX];

/// The runtime IDs in a sector that is nobody's in this step.
pub(super) static MET: [Cell<u64>; OBJECTS] = [const { Cell::new(0) }; OBJECTS];
/// People who are to begin their scripts anew, the same list on every PC.
static STARTS: [Cell<Start>; PEOPLE] = [const { Cell::new(Start::NOBODY) }; PEOPLE];
/// How many.
static STARTS_USED: AtomicUsize = AtomicUsize::new(0);
/// People who are to begin theirs beside these, for not every PC has them (`same_places`),
static BESIDE: [Cell<Start>; same_places::BESIDE] = [const { Cell::new(Start::NOBODY) }; same_places::BESIDE];
/// and how many.
static BESIDE_USED: AtomicUsize = AtomicUsize::new(0);
/// The words of the person that is written.
static WORDS: [Cell<u32>; WORDS_MAX] = [const { Cell::new(0) }; WORDS_MAX];

/// Of `LEAVES`, those that are some.
static LEAVING: AtomicUsize = AtomicUsize::new(0);
/// A player waits for one of them,
static IS_QUICK: AtomicBool = AtomicBool::new(false);
/// and everything else of this PC does, too.
static OTHERS_REST: AtomicBool = AtomicBool::new(false);
/// `LISTS` had no room for the sector asked for last: until others have gone nothing waits for it.
static NO_ROOM: AtomicBool = AtomicBool::new(false);
/// Since when nobody is to own a sector (`is_closed`); 0: some are to,
static CLOSES_FROM: AtomicU64 = AtomicU64::new(0);
/// and how many steps it took last until nobody did.
static CLOSES_FOR: AtomicU64 = AtomicU64::new(0);

/// When the latest resync's save began to wait for the sectors, by this PC's clock,
static HURRY_FROM: AtomicI64 = AtomicI64::new(0);
/// the microseconds it has taken since,
static HURRY_US: AtomicU64 = AtomicU64::new(0);
/// those of its longest step,
static HURRY_LONGEST: AtomicU64 = AtomicU64::new(0);
/// the number of that one, and its `Full`,
static HURRY_LONGEST_AT: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// and its steps, by what they were full of on this PC.
static HURRY_STEPS: [AtomicU64; FULL] = [const { AtomicU64::new(0) }; FULL];

/// Sectors that became nobody's: the same on every PC.
static HANDED: AtomicU64 = AtomicU64::new(0);
/// Of these, those of a resync's save: all at once.
static HURRIED: AtomicU64 = AtomicU64::new(0);
/// Sectors listed once more behind their last turn (`is_as_listed`): each PC counts its own.
static ANEW: AtomicU64 = AtomicU64::new(0);
/// Hand-overs of a resync that came when it had been called off: the sector stays its owner's, until an ordinary one.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// Of all, those of somebody who left.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Sectors that got an owner: the same on every PC.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// Clusters somebody took that had an owner already: as before, the same on every PC.
static VOID: AtomicU64 = AtomicU64::new(0);
/// People whose orders or notes were made anew,
static RENEWED: AtomicU64 = AtomicU64::new(0);
/// and who began anew: the same on every PC.
static STARTED: AtomicU64 = AtomicU64::new(0);
/// Of these, those who came in while the sector stood still.
static CAME: AtomicU64 = AtomicU64::new(0);
/// Of all who began, those aboard a drone that was sent out while its sector had an owner. More than 0: that they are named
/// was needed (`leave::key_with_drones`). The same on every PC.
static DRONES: AtomicU64 = AtomicU64::new(0);
/// Pilots who did not begin, for a player flew their ship. The same on every PC, and more than 0 where somebody was met whose
/// ship has a pilot of its crew.
static FLOWN: AtomicU64 = AtomicU64::new(0);
/// Of all who began, those X4 had given a script meanwhile.
static EARLY: AtomicU64 = AtomicU64::new(0);
/// People with a script X4 did not start by itself: left as they are.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// People whose notes this PC could not tell, at a hand-over or in a ship that crossed: each PC keeps its own.
static NOTES_UNTOLD: AtomicU64 = AtomicU64::new(0);
/// People whose turn to begin came and who are not here, or could not. More than 0: the PCs are apart there.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// People a hand-over named and this PC had not. They wait here all the same (`begin_later`),
static LACKS: AtomicU64 = AtomicU64::new(0);
/// and the key of the last one's ship or station.
static LAST_LACK: AtomicU64 = AtomicU64::new(0);
/// Ships and people that had crossed the border when the record of the hand-over they were listed for was done, which leaves
/// them as they are (`people`),
static CROSSED: AtomicU64 = AtomicU64::new(0);
/// and which, in which step. Both the same on every PC, but for a ship only its owner had (`same_places`).
static CROSSED_SUM: AtomicU64 = AtomicU64::new(0);
/// Ships that did not steer here when their sector was handed over, just let out of a dock, or had no flight model, and do
/// since. Each PC's own.
static WHEELS: AtomicU64 = AtomicU64::new(0);
/// Records about a sector whose owner had gone meanwhile: nothing is done, on no PC.
static STALE: AtomicU64 = AtomicU64::new(0);
/// A sector of this PC was handed over: something may have been said in it since its last record.
static MAY_BE_LEFT: AtomicBool = AtomicBool::new(false);
/// Records with only that, the same on every PC.
static AFTER: AtomicU64 = AtomicU64::new(0);
/// Records about transfers that were over, the same on every PC.
static OVER: AtomicU64 = AtomicU64::new(0);
/// Steps this PC's player was in a sector that has an owner: it stood still around him.
static INSIDE: AtomicU64 = AtomicU64::new(0);
/// Steps from the look that saw a player near to the last record, at most.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Steps it stood still of these, at most.
static STOOD: AtomicU64 = AtomicU64::new(0);
/// Records of people that did not wait for what was told before (`go_behind`).
static WENT_BEHIND: AtomicU64 = AtomicU64::new(0);
/// Bytes told, before packing.
static BYTES: AtomicU64 = AtomicU64::new(0);
/// The most microseconds one look at the players took,
static LOOK_US: AtomicU64 = AtomicU64::new(0);
/// writing some people down,
static WRITE_US: AtomicU64 = AtomicU64::new(0);
/// making them anew,
static PEOPLE_US: AtomicU64 = AtomicU64::new(0);
/// the last record,
static HANDED_US: AtomicU64 = AtomicU64::new(0);
/// and the scripts begun in one step.
static STARTS_US: AtomicU64 = AtomicU64::new(0);
/// What could not be told, read or kept. More than 0: out of step.
static LOST: AtomicU64 = AtomicU64::new(0);

/// One player of a test.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Test {
    /// The key of the sector,
    pub(super) sector: u64,
    /// the first step there
    pub(super) first: u64,
    /// and the last.
    pub(super) last: u64,
}

/// Somebody who is to begin a script anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Start {
    /// The place of the sector in the plan: when it is nobody's.
    place: usize,
    /// The key of the ship or station.
    object: u64,
    /// The post there.
    post: u32,
    /// The number of the script; `PILOT`: the first order.
    script: u32,
}

/// See `Start::script`.
pub(super) const PILOT: u32 = u32::MAX;
/// Nothing: the script of this person ends, and none begins.
const NO_WORK: u32 = u32::MAX - 1;

impl Start {
    /// Nobody.
    const NOBODY: Self = Self { place: NO_PLACE, object: 0, post: 0, script: NO_WORK };
}

/// X4's functions this needs are those we know.
pub(super) fn prepared() -> bool {
    pilot::prepared() && require::pin_ok(&gates::proposed::function::JUMPS_BETWEEN)
}

/// Another session begins.
pub(super) fn forget() {
    look_anew(0);
    GIVES.store(false, Relaxed);
    MAY_BE_LEFT.store(false, Relaxed);
    VIEWS.store(u32::MAX, Relaxed);
    end_leaving();
    STARTS_USED.store(0, Relaxed);
    BESIDE_USED.store(0, Relaxed);
    THERE.store(0, Relaxed);
    BEGAN.store(0, Relaxed);
    JOINED.store(0, Relaxed);
    JOINING.store(0, Relaxed);
    save(0);
    awaited::forget();
    waits_first::forget();
    boarded::forget();
    boarding_waits::forget();
    boarding_pods::forget();
    jumps::forget();
    joiners::forget();
    SECTORS_JOINED.set((0, [0; NAMED_MAX], 0));
    WHOLE_SINCE.store(0, Relaxed);
    LOST.store(0, Relaxed);
    let mut text = [0u8; 256];
    let length = net::environment_variable(TEST_SWITCH, &mut text) as usize;
    let tests = text.get(..length).and_then(tests).unwrap_or_default();
    TESTS.iter().zip(tests).for_each(|(to, test)| to.set(test));
    let length = net::environment_variable(EARLY_SWITCH, &mut text) as usize;
    let steps = text.get(..length).and_then(|text| text.split(|&letter| letter == b':').next());
    SAYS_EARLY.store(steps.and_then(number).unwrap_or(0), Relaxed);
}

/// `EARLY_SWITCH` is for the sector `key`.
fn is_to_be_early(key: u64) -> bool {
    let mut text = [0u8; 256];
    let length = net::environment_variable(EARLY_SWITCH, &mut text) as usize;
    let name = text.get(..length).and_then(|text| text.split(|&letter| letter == b':').nth(1));
    name.is_none_or(|name| leave::here(key).is_some_and(|sector| reads_guard::has_macro(sector, name)))
}

/// The players of a test in `text`; None: it is no such text.
pub(super) fn tests(text: &[u8]) -> Option<[Test; TEST_MAX]> {
    let mut all = [Test::default(); TEST_MAX];
    let items = text.split(|&letter| letter == b',').filter(|item| !item.is_empty());
    for (at, item) in items.enumerate() {
        let mut parts = item.split(|&letter| letter == b':').map(number);
        let (sector, first, last) = (parts.next()??, parts.next()??, parts.next()??);
        *all.get_mut(at).filter(|_| parts.next().is_none())? = Test { sector, first, last };
    }
    Some(all)
}

/// What went wrong. More than 0: out of step.
pub(super) fn lost() -> u64 {
    LOST.load(Relaxed)
}

/// Every PC in the same step: somebody joins in `slot` (`on`), so nobody is to own a sector; or nobody does after all.
fn join(slot: u32, on: bool) {
    let bit = 1u32.checked_shl(slot.wrapping_sub(1)).unwrap_or(0);
    if on {
        JOINED.fetch_or(bit, Relaxed);
        JOINING.fetch_or(bit, Relaxed);
        back::stop();
    } else {
        JOINING.fetch_and(!bit, Relaxed);
        // What is given back goes back at once since the save: the proof ends that.
        if !numbers::is_parted() {
            JOINED.fetch_and(!bit, Relaxed);
        }
    }
}

/// Every PC in the same step: a save is due, so all owners hand their sectors over, side by side (1) or for a resync all at
/// once (2), or keep them and tell what the save lacks (3, or 4 for a resync: `saves`); or it is made (0), and they get some
/// again.
fn save(how: i32) {
    SAVING.store(how == 1 || how == 2, Relaxed);
    if how == 0 {
        order_names::is_saved();
        saves::is_made(STARTS_USED.load(Relaxed), looks::events_wait());
    }
    let tick = if how >= 3 { gate::tick() } else { 0 }; // nobody waits: no step counts, and there may be none yet
    saves::begin(tick, (how >= 3).then_some(how == 4));
    let hurried = HURRIES.swap(how == 2, Relaxed);
    if how == 2 && !hurried {
        HURRY_FROM.store(os::performance_counter(), Relaxed);
        HURRY_US.store(0, Relaxed);
        HURRY_LONGEST.store(0, Relaxed);
        HURRY_STEPS.iter().for_each(|steps| steps.store(0, Relaxed));
    }
    if how == 0 && hurried {
        let_go();
    }
}

/// The resync is called off before all sectors are through. Those of this PC whose turn has not begun stay with it: they
/// have an ordinary turn next, and go on. The others are handed over.
fn let_go() {
    let is_listed = |leave: &Leave| leave.run().is_some() && !leave.is_early.load(Relaxed);
    let has_begun = |leave: &Leave| is_listed(leave) || turns::has_begun(leave.place.load(Relaxed));
    LEAVES.iter().filter(|leave| !leave.is_free() && !has_begun(leave)).for_each(Leave::end);
    if LEAVES[0].is_free() {
        loose::PASSES.clear(false);
    }
}

/// After every step while all sectors go at once: what it was full of. This PC `reads` for as long as it may.
pub(super) fn count_step(reads: bool) {
    if WHOLE_SINCE.load(Relaxed) != 0 {
        return;
    }
    let leaves = LEAVING.load(Relaxed) > 0;
    let full = match STARTS_USED.load(Relaxed) {
        _ if reads => Full::Reads,
        _ if leaves && !pieces::sectors_have_way() => Full::Line,
        _ if leaves => Full::Way,
        1.. => Full::Starts,
        0 => Full::Others,
    };
    HURRY_STEPS[full as usize].fetch_add(1, Relaxed);
    let now = us_since(HURRY_FROM.load(Relaxed));
    let own = now.saturating_sub(HURRY_US.swap(now, Relaxed));
    if own > HURRY_LONGEST.fetch_max(own, Relaxed) {
        HURRY_LONGEST_AT[0].store(gate::tick(), Relaxed);
        HURRY_LONGEST_AT[1].store(full as u64, Relaxed);
    }
}

/// For the log, about the latest resync's save: ` took=<milliseconds> full=<steps by Full, with a / between them>
/// longest=<milliseconds of one step> longest_at=<its number>/<its Full>`, into `out`; its bytes.
fn write_took(out: &mut [u8]) -> Option<usize> {
    let mut at = 0;
    let mut put = |text: &[u8], number: u64| {
        out.get_mut(at..at + text.len())?.copy_from_slice(text);
        at += text.len();
        at += write_number(number, out.get_mut(at..)?)?;
        Some(())
    };
    put(b" took=", HURRY_US.load(Relaxed) / 1_000)?;
    for (kind, steps) in HURRY_STEPS.iter().enumerate() {
        put(if kind == 0 { b" full=" } else { b"/" }, steps.load(Relaxed))?;
    }
    put(b" longest=", HURRY_LONGEST.load(Relaxed) / 1_000)?;
    put(b" longest_at=", HURRY_LONGEST_AT[0].load(Relaxed))?;
    put(b"/", HURRY_LONGEST_AT[1].load(Relaxed))?;
    Some(at)
}

/// All sectors are handed over at once, for a resync: the session ends behind it, or the host calls it off, and it goes on.
/// The same on every PC.
pub(super) fn hurries() -> bool {
    HURRIES.load(Relaxed)
}

/// The people told in one record at most.
fn people_each() -> usize {
    match hurries() {
        true => HURRIED_EACH[0],
        false if is_closed() || is_quick_now() => awaited::PEOPLE,
        false => PEOPLE_EACH,
    }
}

/// Those who begin in one step at most, the first `used` of `STARTS`: more where a player is among them, and while a save or
/// somebody who joins waits for all sectors, and while the repair has found many (`at_posts`). The same on every PC.
fn starts_each(used: usize) -> usize {
    let is_home = |place: usize| homes(gate::tick()).any(|(_, home)| home == place);
    // They stand together by their places.
    let is_with_player = || {
        let mut last = [NO_PLACE; 2];
        STARTS[..used].iter().map(|start| start.get().place).any(|place| {
            let is_new = !last.contains(&place);
            if is_new {
                last = [place, last[0]];
            }
            is_new && is_home(place)
        })
    };
    match hurries() {
        true => HURRIED_EACH[1],
        false if is_closed() || at_posts::mends() || is_with_player() => awaited::PEOPLE,
        false => STARTS_EACH,
    }
}

/// This PC hands a sector over a player waits for: that one goes as fast as it can.
pub(super) fn is_quick_now() -> bool {
    IS_QUICK.load(Relaxed) && !NO_ROOM.load(Relaxed)
}

/// And all other sectors of this PC's rest for it: not for ever (`waits_first`).
pub(super) fn others_rest() -> bool {
    OTHERS_REST.load(Relaxed) && is_quick_now()
}

/// It is the sector at `place`, or one of them.
pub(super) fn is_quick(place: usize) -> bool {
    leave_of(place).is_some_and(|leave| leave.is_quick.load(Relaxed))
}

/// Its objects are listed, and what it was about to do with others has ended.
pub(super) fn is_listed(place: usize) -> bool {
    leave_of(place).is_some_and(|leave| leave.listed.load(Relaxed) > 0)
}

/// The sector at `place`, which stands still for a turn, need not wait for its list: nobody hurries, or there is no room for
/// it until others have gone, and it is listed behind its turn.
pub(super) fn may_be_read(place: usize) -> bool {
    let is_first = is_quick(place) || hurries() && leaves(place) && !NO_ROOM.load(Relaxed);
    !is_first || is_listed(place)
}

/// The step in which the last people of the sector at `place` were told: what their ends said was told by then.
pub(super) fn settled_from(place: usize) -> Option<u64> {
    leave_of(place).map(|leave| leave.settled_from.load(Relaxed))
}

/// The PC of the player in `slot` does not work out the sector at `home`, another does: they wait for it. By the rule `far`
/// nobody's own PC has what is near them; by `near` it does, and then nobody waits.
fn is_anothers(slot: u32, home: usize) -> bool {
    let owner = PLAN.named(home).map_or(0, |(_, owner)| owner);
    near::is_anothers(PLAN.rule(), owner, slot)
}

/// A player is in the sector at `place`, or about to be, and it has another owner than their PC. The same on every PC.
pub(super) fn is_awaited(place: usize) -> bool {
    let waits = |(slot, home)| home == place && is_anothers(slot, home);
    awaited::somebody() && homes(gate::tick()).any(waits)
}

/// The slots somebody plays in (bit slot - 1), and how many people have still to begin their scripts. The same on every PC.
pub(super) fn who_has_to_begin() -> [u64; 2] {
    [THERE.load(Relaxed).into(), STARTS_USED.load(Relaxed) as u64]
}

/// Somebody waits for a sector of this PC's.
pub(super) fn awaits_own() -> bool {
    let own = view_points::local_slot_now();
    let is_own = |home: usize| PLAN.named(home).is_some_and(|(_, slot)| slot != 0 && slot == own);
    awaited::somebody() && homes(gate::tick()).any(|(slot, home)| is_own(home) && is_anothers(slot, home))
}

/// The sector `key`, which has an owner, is to be everybody's as soon as it can be: somebody waits for it, or all are wanted. The
/// same on every PC.
pub(super) fn is_opened(key: u64) -> bool {
    is_closed() || hurries() || PLAN.place_of(key).is_some_and(is_awaited)
}

/// Every PC after step `tick`: who waits for a sector. True: somebody more than before.
fn who_waits(tick: u64) -> bool {
    let waiting = homes(tick).filter(|&(slot, home)| !is_closed() && is_anothers(slot, home));
    awaited::note(tick, waiting.fold(0, |all, (slot, _)| all | awaited::bit(slot)))
}

/// What a player has come to while it was handed over goes quickly from now on.
fn quicken() {
    let mut first = None;
    for (at, leave) in LEAVES.iter().enumerate().filter(|(_, leave)| !leave.is_free()) {
        let place = leave.place.load(Relaxed);
        if !leave.is_quick.load(Relaxed) && is_awaited(place) {
            leave.is_quick.store(true, Relaxed);
            if at == 0 {
                loose::PASSES.clear(true);
            }
        }
        first = first
            .or_else(|| leave.is_quick.load(Relaxed).then(|| (turns::at(place), leave.ended.load(Relaxed))));
    }
    let is_one = first.is_some() && !is_closed();
    IS_QUICK.store(is_one, Relaxed);
    OTHERS_REST.store(waits_first::rest(gate::tick(), is_one), Relaxed);
    if let Some((at, have_ended)) = first.filter(|_| is_quick_now()) {
        awaited::count_step(at, have_ended);
    }
}

/// What somebody who joins needs beside the save: `<joined>.<joining>.<the plan's number>.<a letter for each sector>`, the
/// slots as bits. The bytes, None without room.
pub(super) fn write_joined(plan: &Plan, [joined, joining]: [u32; 2], out: &mut [u8]) -> Option<usize> {
    let mut at = 0;
    for number in [joined.into(), joining.into(), plan.sum()] {
        at += write_number(number, out.get_mut(at..)?)?;
        *out.get_mut(at)? = b'.';
        at += 1;
    }
    Some(at + back::write(plan, out.get_mut(at..)?)?)
}

/// `number` in decimal into `out`; the bytes, None without room.
fn write_number(number: u64, out: &mut [u8]) -> Option<usize> {
    let digits = number.checked_ilog10().map_or(1, |more| more as usize + 1);
    let mut left = number;
    for to in out.get_mut(..digits)?.iter_mut().rev() {
        *to = b'0' + (left % 10) as u8;
        left /= 10;
    }
    Some(digits)
}

/// The slots, the plan's number and the letters in what `write_joined` wrote.
pub(super) fn read_joined(text: &[u8]) -> Option<([u32; 2], u64, &[u8])> {
    let mut parts = text.splitn(4, |&letter| letter == b'.');
    let mut next = || number(parts.next()?);
    let (joined, joining, sum) = (next()?, next()?, next()?);
    Some(([joined.try_into().ok()?, joining.try_into().ok()?], sum, parts.next()?))
}

/// On the PC that joins, before its first step: these slots have been joined in, its numbers are not the others', and the
/// step's check leaves out the sectors it leaves out there. None: it is no such text.
fn joined(text: &[u8]) -> Option<()> {
    let ([slots, joining], sum, letters) = read_joined(text)?;
    let mut kept = [0; NAMED_MAX];
    kept.get_mut(..letters.len())?.copy_from_slice(letters);
    JOINED.store(slots, Relaxed);
    JOINING.store(joining, Relaxed);
    SECTORS_JOINED.set((sum, kept, letters.len()));
    if super::requested() {
        numbers::part();
    }
    (PLAN.count() == 0 || take_joined()).then_some(())
}

/// The sectors are named: what was told about them to this PC, which joined, counts now. False: the session it joined has
/// others, and it must not play.
pub(super) fn take_joined() -> bool {
    joiners::plan_is_there();
    let (sum, letters, count) = SECTORS_JOINED.get();
    SECTORS_JOINED.set((0, [0; NAMED_MAX], 0));
    count == 0 || sum == PLAN.sum() && back::set(&PLAN, &letters[..count]).is_some()
}

/// Nobody is to own a sector: somebody joins or has joined, or a save is due.
pub(super) fn is_closed() -> bool {
    JOINED.load(Relaxed) != 0 || SAVING.load(Relaxed)
}

/// Since when no sector has an owner, as `WHOLE_SINCE`.
pub(super) fn whole_since() -> u64 {
    WHOLE_SINCE.load(Relaxed)
}

/// On the PC that joins: since when that is so for the others.
pub(super) fn set_whole_since(tick: u64) {
    WHOLE_SINCE.store(tick, Relaxed);
}

/// A save for somebody who joins, due right behind step `tick`, is made: nobody owns a sector.
pub(super) fn is_saved_for_a_join(tick: u64) -> bool {
    is_joining() && (tick < super::from() || whole_since() != 0)
}

/// Somebody joins who does not play yet. The same on every PC, theirs too.
pub(super) fn is_joining() -> bool {
    JOINING.load(Relaxed) != 0
}

/// All is told for a save, and it is made in one of the next steps. So no deal begins that only some PCs have the drones of
/// (`trade::air`). The same on every PC.
pub(super) fn is_about_to_save() -> bool {
    saves::is_on() && !is_closed() && saves::is_done(THERE.load(Relaxed))
}

/// Nobody owns a sector, and what was told about one is done: a save has all there is. The same on every PC. None: the
/// plan never changes, so there is no such step.
fn is_whole(tick: u64) -> Option<bool> {
    if !super::requested() || tick < super::from() {
        return Some(true);
    }
    if saves::is_on() && !is_closed() && PLAN.is_far() {
        let are_told = saves::is_done(THERE.load(Relaxed)) && !trade::air::is_any();
        let have_begun = are_told && saves::all_have_begun(STARTS_USED.load(Relaxed));
        return Some(have_begun && !crossed::is_any()); // that is over in the next step
    }
    let since = WHOLE_SINCE.load(Relaxed);
    // Whoever joins needs the lists of numbers as all have them when everything told is done.
    let longest = if hurries() || is_joining() { HURRIED_SETTLES } else { SETTLES };
    let is_done = || {
        let is_said = settled::are_said(THERE.load(Relaxed)) && !clicks_wait::is_any();
        let is_up = tick >= since + longest;
        if is_up && !is_said {
            settled::goes_unsaid(since);
        }
        is_said || is_up
    };
    // Nor may somebody join while a sector has yet to ask for what its stations lack: those who play do that by themselves.
    let is_settling = || octrees::is_settling() || props::is_settling() || crossed::is_any();
    let is_settled = || !is_joining() || !is_settling();
    PLAN.is_far().then(|| since != 0 && is_done() && is_settled())
}

/// What the probe asks before a save: 1: now; 0: not yet; -1: never in this session.
mod to_c {
    x4::c_api_function! { [] x4sown join(slot: u32, on: i32) = super::join(slot, on != 0) }
    x4::c_api_function! { [] x4sown save(how: i32) = super::save(how) }
    x4::c_api_function! { [] x4sown joined(text: *const u8, length: usize) -> i32 =
    i32::from(super::joined(x4::c::slice(text, length)).is_some()) }
    x4::c_api_function! { [] x4sown joins_text(out: *mut u8, room: usize) -> usize = super::write_joined(
        &super::PLAN,
        [&super::JOINED, &super::JOINING].map(|slots| slots.load(super::Relaxed)),
        x4::c::slice_mut(out, room)
    ).unwrap_or(0) }
    x4::c_api_function! { [] x4sown joins() -> u32 = super::JOINED.load(super::Relaxed) }
    x4::c_api_function! { [] x4sown whole(tick: u64) -> i32 = super::is_whole(tick).map_or(-1, i32::from) }
    x4::c_api_function! { [] x4sown owned() -> i32 = super::owned() as i32 }
    x4::c_api_function! { [] x4sown ships_left() -> u32 = super::ships_left() }
    x4::c_api_function! { [] x4sown took(out: *mut u8, room: usize) -> usize =
    super::write_took(x4::c::slice_mut(out, room)).unwrap_or(0) }
    x4::c_api_function! { [] x4sown is_far() -> i32 =
    i32::from(super::super::requested() && super::PLAN.is_far()) }
}

/// Something in the sector `key` belongs to a player: a ship, or a station.
pub(super) fn has_players(key: u64) -> bool {
    let count = leave::here(key).and_then(|sector| pieces::under(sector, &MET));
    let in_it = MET[..count.unwrap_or(0)].iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    let mut some = in_it.filter(|&own| pilot::has_posts(own));
    count.is_none() || some.any(|own| faction_present::is_a_players(Opaque::of_value(own.value())))
}

/// Do `each` with whatever is in the sector with the key `key`. Only for a test.
pub(super) fn each_in(key: u64, each: impl FnMut(Address)) {
    let count = leave::here(key).and_then(|sector| pieces::under(sector, &MET)).unwrap_or(0);
    MET[..count].iter().filter_map(|own| object(own.get())).for_each(each);
}

/// Of what is in the sector with the key `key` and passes `is_it`, the one with the lowest `name`. Only for a test.
pub(super) fn first_in(
    key: u64,
    is_it: impl Fn(Address) -> bool,
    name: impl Fn(Address) -> u64,
) -> Option<Address> {
    let count = leave::here(key).and_then(|sector| pieces::under(sector, &MET))?;
    let all = MET[..count].iter().filter_map(|own| object(own.get()));
    all.filter(|&own| is_it(own)).min_by_key(|&own| name(own))
}

/// So many ships are in sectors that have an owner. Only for the log: it looks at every object there.
fn ships_left() -> u32 {
    let owned = (0..PLAN.count()).filter_map(|place| PLAN.named(place)).filter(|&(_, slot)| slot != 0);
    let ships = owned.map(|(key, _)| {
        let count = leave::here(key).and_then(|sector| pieces::under(sector, &MET)).unwrap_or(0);
        MET[..count].iter().filter_map(|own| object(own.get())).filter(|&own| pilot::is_ship(own)).count()
    });
    ships.sum::<usize>() as u32
}

/// So many have yet to begin their script, also those of this PC's own. On any thread.
pub(super) fn waiting() -> u64 {
    (STARTS_USED.load(Relaxed) + BESIDE_USED.load(Relaxed)) as u64
}

/// Somebody has yet to begin their script. The same on every PC.
pub(super) fn somebody_waits() -> bool {
    STARTS_USED.load(Relaxed) > 0
}

/// So many sectors have an owner. The same on every PC.
fn owned() -> usize {
    (0..PLAN.count()).filter(|&place| PLAN.named(place).is_some_and(|(_, slot)| slot != 0)).count()
}

/// Sectors nobody is near that one of `slots` (bit slot - 1) has, as of the last look; the same on every PC.
pub(super) fn far_of(slots: u32) -> usize {
    let is_far = |&place: &usize| {
        DUE[place].get() == Some(Due::Anyone)
            && PLAN.named(place).is_some_and(|(_, slot)| slot != 0 && slots >> (slot - 1) & 1 == 1)
    };
    (0..PLAN.count()).filter(is_far).count()
}

/// The slots somebody plays in (bit slot - 1), the same on every PC; 0: the sectors have no owners yet.
pub(super) fn there() -> u32 {
    THERE.load(Relaxed)
}

/// Somebody plays in `slot`.
pub(super) fn is_there(slot: u32) -> bool {
    (1..=PLAYERS_MAX as u32).contains(&slot) && THERE.load(Relaxed) >> (slot - 1) & 1 == 1
}

/// Somebody in the sector at `place` has yet to begin a script. The same on every PC.
pub(super) fn somebody_begins(place: usize) -> bool {
    STARTS[..STARTS_USED.load(Relaxed)].iter().any(|start| start.get().place == place)
}

/// Something could not be told: the session stops.
pub(super) fn count_lost() {
    LOST.fetch_add(1, Relaxed);
}

/// The sector at `place`, if this PC hands it over.
fn leave_of(place: usize) -> Option<&'static Leave> {
    if LEAVING.load(Relaxed) == 0 {
        return None; // as in nearly every step, and each own sector asks more than once
    }
    PLAN.part(&LEAVES).iter().find(|leave| leave.is(place))
}

/// This PC hands the sector at `place` over.
pub(super) fn leaves(place: usize) -> bool {
    leave_of(place).is_some()
}

/// The record that hands the sector `key` over is settled here and not heard yet: whether the sector flew through its last turns
/// then (`flies::closes`). None: there is none.
pub(super) fn said_to_fly(key: u64) -> Option<bool> {
    if LEAVING.load(Relaxed) == 0 {
        return None;
    }
    let said = PLAN.place_of(key).and_then(leave_of)?.said.load(Relaxed);
    (said != NOT_SAID).then_some(said != 0)
}

/// This PC's sector `key` flies on though it has its last turns (`flies::closes`): the others have it as it was read.
pub(super) fn flies_on(key: u64) {
    if let Some(leave) = PLAN.place_of(key).and_then(leave_of) {
        leave.moved.store(true, Relaxed);
    }
}

/// This PC's sector at `place` begins to be read for a turn while it stands: all will have it as it is.
pub(super) fn is_read_standing(place: usize) {
    if let Some(leave) = leave_of(place) {
        leave.moved.store(false, Relaxed);
    }
}

/// This PC hands over some sector whose people's scripts it has begun to end, on every PC.
pub(super) fn ends_people() -> bool {
    LEAVING.load(Relaxed) != 0 && PLAN.part(&LEAVES).iter().any(Leave::ends_people)
}

/// So it does with the sector at `place`.
pub(super) fn ends_people_of(place: usize) -> bool {
    leave_of(place).is_some_and(Leave::ends_people)
}

/// This PC hands its own sector `key` over, and has begun to tell its people for the last time, or the sector stands since then:
/// what a script does there now, or to somebody there, no turn tells any more.
pub(super) fn has_told_people(key: u64) -> bool {
    let is_any = LEAVING.load(Relaxed) != 0 || equal::stands_any(); // none in nearly every step, and every event asks
    is_any && PLAN.place_of(key).is_some_and(|place| ends_people_of(place) || equal::is_standing(place))
}

/// The sector `key` is handed over, and some of its people have been made anew by its owner's word, or it stands since then: what
/// somebody's script ends with leaves them alone. The same on every PC.
pub(super) fn are_anew(key: u64) -> bool {
    PLAN.place_of(key).is_some_and(|place| somebody_begins(place) || equal::is_standing(place))
}

/// This PC hands the sector at `place` over, and the scripts of its people have ended on every PC: nobody there does anything
/// until it goes on, and the turn it has now is its last one.
pub(super) fn have_ended(place: usize) -> bool {
    leave_of(place).is_some_and(|leave| leave.ended.load(Relaxed))
}

/// It is the one that may go on for some passes (`loose`).
pub(super) fn leaves_first(place: usize) -> bool {
    LEAVES[0].is(place)
}

/// Nobody is to own a sector: there are no turns but those before a hand-over.
pub(super) fn all_leave() -> bool {
    PLAN.is_far() && is_closed()
}

/// Nothing is handed over by this PC.
fn end_leaving() {
    LEAVES.iter().for_each(Leave::end);
    loose::PASSES.clear(false);
}

/// A carry in one stop is asked for: owners can not change without turns, so a player would fly into a sector that stands
/// still.
pub(super) fn count_unspread() {
    if PLAN.is_far() && !turns::are_spread() && gate::tick() > super::from() {
        LOST.fetch_add(1, Relaxed);
    }
}

/// X4's count of the gates on the way from the sector with the key `from` to the one with the key `to` says that they are
/// next to each other. False also when one is not here.
fn are_next(from: u64, to: u64) -> bool {
    let universe = image::load_global(&universe::global::INSTANCE);
    let ends = leave::here(from).zip(leave::here(to)).filter(|_| !universe.is_null());
    ends.is_some_and(|(from, to)| {
        let galaxy = universe.offset(universe::proposed::ROOT).load_plain::<Address>();
        let jumps = gates::proposed::function::JUMPS_BETWEEN.as_c_fn::<JumpsFn>();
        let rule = image::address(gates::proposed::global::ANY_WAY.rva);
        !galaxy.is_null() && (0..=1).contains(&jumps(galaxy, from, to, 0, rule, 0))
    })
}

/// The places of the sectors in the cluster `cluster`.
fn members(plan: &Plan, cluster: u64) -> impl Iterator<Item = usize> + '_ {
    (0..plan.count()).filter(move |&place| plan.cluster(place) == cluster)
}

/// Whether the cluster of the sector at `place` is that of one at `homes`, or next to it, as far as `way` knows between two
/// places. None: it does not know all of it.
pub(super) fn is_near(
    plan: &Plan,
    homes: impl Iterator<Item = usize>,
    place: usize,
    mut way: impl FnMut(usize, usize) -> Option<bool>,
) -> Option<bool> {
    let cluster = plan.cluster(place);
    let mut known = true;
    for home in homes {
        if plan.cluster(home) == cluster {
            return Some(true);
        }
        for from in members(plan, plan.cluster(home)) {
            for to in members(plan, cluster) {
                match way(from, to) {
                    Some(true) => return Some(true),
                    Some(false) => {}
                    None => known = false,
                }
            }
        }
    }
    known.then_some(false)
}

/// By the rule `near`: the players whose view counts on every PC, bit slot - 1, as of the last look.
pub(super) fn views() -> u32 {
    VIEWS.load(Relaxed)
}

/// By the rule `near`: the view of the player in `slot` counts on every PC.
pub(super) fn view_counts(slot: u32) -> bool {
    slot.checked_sub(1).and_then(|at| VIEWS.load(Relaxed).checked_shr(at)).is_none_or(|own| own & 1 == 1)
}

/// The slots of the players, 0 for those of a test, and the keys of the sectors they were in last, wait to arrive in or are
/// about to fly to, in step `tick`.
fn keys_at(tick: u64) -> impl Iterator<Item = (u32, u64)> {
    let seen = (1..).zip(&SEEN[1..]).map(|(slot, seen)| (slot, seen.get()));
    let seen = seen.chain(arrivals::all()).chain(reach::next()).filter(|&(slot, _)| is_there(slot));
    let seen = seen.filter(move |&(_, (_, when))| when != 0 && tick <= when + STAYS);
    let tests = TESTS.iter().map(Cell::get).filter(move |test| (test.first..=test.last).contains(&tick));
    seen.map(|(slot, (key, _))| (slot, key)).chain(tests.map(|test| (0, test.sector)))
}

/// The same with the places of those sectors, as far as the plan has them.
fn players_at(tick: u64) -> impl Iterator<Item = (u32, usize)> {
    keys_at(tick).filter_map(|(slot, key)| Some((slot, PLAN.place_of(key)?)))
}

/// The places of the sectors in which a ship is being boarded.
fn boardings() -> impl Iterator<Item = usize> {
    boarded::sectors().filter_map(|key| PLAN.place_of(key))
}

/// All that is waited for: `players_at`, and with slot 0 where the pods of a boarding have landed (`boarded`).
fn homes(tick: u64) -> impl Iterator<Item = (u32, usize)> {
    players_at(tick).chain(boardings().map(|place| (0, place)))
}

/// Every PC after step `tick`, from the plan's first step on; somebody plays in the slots `there` (bit slot - 1).
pub(super) fn go(tick: u64, there: u32) {
    if !PLAN.is_far() {
        return;
    }
    let mut calls = every_step::TRAVELS.begin();
    if THERE.swap(there, Relaxed) != there {
        others_play(there);
    }
    if there.count_ones() < 2 {
        let own = |&place: &usize| PLAN.named(place).is_some_and(|(_, slot)| is_there(slot));
        (0..PLAN.count()).filter(own).for_each(keep_alone);
    }
    if STARTS_USED.load(Relaxed) < PEOPLE / 2 {
        let left = |&place: &usize| PLAN.named(place).is_some_and(|(_, slot)| slot != 0 && !is_there(slot));
        if let Some(place) = (0..PLAN.count()).find(left) {
            between_steps(|| free(place));
        }
    }
    if is_about_to_save() && trade::air::is_any() {
        between_steps(|| trade::air::lands(None));
    }
    calls.next();
    just_open::go(tick); // ahead of those who begin
    calls.next();
    start_some();
    calls.next();
    knew::look();
    published::look();
    let joining = JOINING.fetch_and(!there, Relaxed) & !there;
    calls.next();
    salvage::step(tick, joining != 0);
    remains::step(tick, joining != 0);
    later_places::step();
    rooms_ready::step(tick, there, joining != 0);
    plans_apart::step(joining != 0);
    calls.next();
    level::step(tick);
    calls.next();
    offered::step(tick, joining != 0);
    calls.next();
    octrees::go(tick);
    calls.next();
    props::step(tick);
    calls.next();
    attention::looked(tick);
    calls.next();
    crossed::go(tick);
    greetings::go(tick);
    calls.next();
    bodied::go(tick); // behind it all bodies are posed
    given_back::tells(); // with those that went in there
    turned::go(tick);
    calls.next();
    poses::go(tick);
    calls.next();
    chairs::go(tick);
    calls.next();
    persons::go_on();
    calls.next();
    back::go(tick, there, joining == 0);
    calls.next();
    let is_whole = STARTS_USED.load(Relaxed) == 0
        && !mend::is_busy()
        && !meanwhile::has_some()
        && (0..PLAN.count()).all(|place| PLAN.named(place).is_none_or(|(_, slot)| slot == 0));
    if !is_closed() {
        CLOSES_FROM.store(0, Relaxed);
    } else if CLOSES_FROM.load(Relaxed) == 0 {
        CLOSES_FROM.store(tick, Relaxed);
    }
    if !is_whole {
        WHOLE_SINCE.store(0, Relaxed);
    } else if WHOLE_SINCE.load(Relaxed) == 0 {
        WHOLE_SINCE.store(tick, Relaxed);
        if let from @ 1.. = CLOSES_FROM.load(Relaxed) {
            CLOSES_FOR.store(tick - from, Relaxed);
        }
    }
    settled::go(tick, WHOLE_SINCE.load(Relaxed), there);
    calls.next();
    if joiners::go(tick, there, joining != 0, JOINED.load(Relaxed) != 0) {
        JOINED.store(0, Relaxed);
        BEGAN.store(there, Relaxed);
        look_anew(tick);
    }
    built::try_again(tick);
    calls.next();
    let own = view_points::local_slot_now();
    let mut seats = [(0, 0); PLAYERS_MAX];
    let seats = view_points::player_sectors(&mut seats);
    let stands = |key: u64| {
        let is_others = match PLAN.rule() {
            Some(Rule::Near) => ![0, own].contains(&owner_now(key)),
            _ => owner_now(key) != 0,
        };
        is_others && !flies::lets_in(key)
    };
    if seats.iter().any(|&(slot, key)| slot == own && stands(key)) {
        INSIDE.fetch_add(1, Relaxed);
    }
    for &(slot, key) in seats {
        if let Some(seen) = SEEN.get(slot as usize) {
            seen.set((key, tick));
        }
    }
    boarded::look();
    how_hard::look();
    calls.next();
    waits_first::turns_go(tick, owned() != 0, turns::one_was_done());
    // Who arrives without a flight is seen at once.
    if who_waits(tick) || tick.is_multiple_of(LOOK_EVERY) {
        let from = os::performance_counter();
        look(tick, own);
        LOOK_US.fetch_max(us_since(from), Relaxed);
    }
    calls.next();
    quicken();
    if !is_closed() {
        slow_lines::step(tick);
    }
    let is_looked_through = is_closed() || at_posts::step(tick);
    let waits = there.count_ones() > 1 && !is_closed() && is_looked_through && give(tick, own, there);
    GIVES.store(waits, Relaxed);
    calls.next();
    let goes_on = |leave: &&Leave| !others_rest() || leave.is_quick.load(Relaxed);
    let from = os::performance_counter();
    PLAN.part(&LEAVES).iter().filter(goes_on).for_each(|leave| hand_over(leave, tick, from));
    calls.next();
    // A script that hears of a change asks how near somebody is, and for a free place on the docks.
    afoot::look();
    afoot::say();
    calls.next();
    let are_told = attention::say() && spots::say();
    persons::say();
    jams::say();
    calls.next();
    if are_told {
        props::say();
        happened::say();
    }
    rooms_go::say();
    calls.next();
    clicks_wait::say();
    scans::say();
    price_memory::say();
    say_over();
    if MAY_BE_LEFT.load(Relaxed) {
        say_after(tick);
    }
    jumps::go(tick);
    boarding_waits::go();
    calls.next();
}

/// Who handed sectors over: what their scripts said to missions between the last record and that one's step goes after it.
/// Nobody heard it before (MEASURED, s74-new: one event was left at three of four hand-overs of all sectors). All of it goes in
/// the step of the hand-over: later a sector may have a new owner, and the save of a resync is made.
fn say_after(tick: u64) {
    while let Some(key) = events::left_over(|key| owner_now(key) == 0) {
        let mut is_taken = false;
        let sent = pieces::post(records::HANDED, tick, [key, SAID_AFTER], |room| {
            let bytes = events::take(room, |of| of == key);
            is_taken = bytes.is_some();
            bytes
        });
        let Some(bytes) = sent else {
            // What was not taken stays for the next step.
            LOST.fetch_add(is_taken.into(), Relaxed);
            return;
        };
        BYTES.fetch_add(bytes as u64, Relaxed);
    }
    MAY_BE_LEFT.store(false, Relaxed);
}

/// Nobody reads what a piece brought: there is one room for all of them. In a record's step a mission script may work as its
/// owner's (`leave::as_owner`) and end a deal there, so that `leave::is_as_is` does not say it.
pub(super) fn is_room_free() -> bool {
    !local::in_records() && !events::is_telling()
}

/// What missions are to hear of transfers that are over goes at once: before the end of a deal is told, for they ask the
/// deal, and after each step. Where the room for a piece is not free it goes after the step, and so it does on a full line:
/// what was taken and did not go would be lost.
pub(super) fn say_over() {
    let may_go = || gate::on_frame_thread() && is_room_free() && pieces::small_ones_have_way();
    while let Some(key) = events::over_from().filter(|_| may_go()) {
        let mut is_taken = false;
        let sent = pieces::post(records::HANDED, gate::tick(), [key, SAID_OVER], |room| {
            let is_one = |sector, keyword| sector == key && events::OVER.contains(&keyword);
            let bytes = events::take_those(room, is_one);
            is_taken = bytes.is_some();
            bytes
        });
        let Some(bytes) = sent else {
            LOST.fetch_add(is_taken.into(), Relaxed);
            return;
        };
        BYTES.fetch_add(bytes as u64, Relaxed);
    }
}

/// Every PC in the same step: from now on somebody plays in the slots `there`.
fn others_play(there: u32) {
    if BEGAN.load(Relaxed) == 0 {
        BEGAN.store(there, Relaxed);
    }
    let new = there & !BEGAN.load(Relaxed);
    if new != 0 {
        JOINED.fetch_or(new, Relaxed);
        numbers::part();
    }
    numbers::others_tell(there);
    turns::ask_again();
}

/// Nobody else plays: the sector at `place`, this PC's own, goes on as it is, and needs no owner.
fn keep_alone(place: usize) {
    let Some((key, _)) = PLAN.named(place) else {
        return;
    };
    let same = Same::One(key);
    match pieces::with_room(|room| events::take(room, |of| of == key)) {
        Some(heard) => between_steps(|| looks::while_same(same, || events::tell(heard))),
        None => {
            LOST.fetch_add(1, Relaxed);
        }
    }
    between_steps(|| {
        looks::go(same);
    });
    PLAN.give(place, 0);
    let all = leave::here(key).and_then(|own| pieces::under(own, &MET)).unwrap_or(0);
    MET[..all].iter().filter_map(|own| registry::find(own.get())).map(Address::of).for_each(worn::settle);
    turns::handed(place);
    end_leaving();
}

/// Every PC in the same step, in which the sectors may have owners again behind a join. Where players were and which sectors
/// lie next to each other every PC has learnt step by step, and the one who joined began later: so all begin now, as at the
/// session's begin. Nobody has owned a sector for as long as the join took, and so nobody waits for one to settle.
fn look_anew(tick: u64) {
    REOPENED.store(tick, Relaxed);
    WAYS.iter().for_each(|way| way.store(UNKNOWN, Relaxed));
    SEEN.iter().for_each(|seen| seen.set((0, 0)));
    DUE.iter().for_each(|due| due.set(None));
    FREE_SINCE.iter().for_each(|since| since.store(0, Relaxed));
    SHARED.iter().for_each(|shared| shared.store(false, Relaxed));
    COMING.iter().for_each(|coming| coming.store(false, Relaxed));
    arrivals::look_anew();
    reach::look_anew();
    to_and_fro::look_anew();
    signs::again();
    slow_lines::again();
    at_posts::again();
}

/// Every PC in the same step: the owner of the sector at `place` has left. It goes on as all others have it, and everybody
/// there begins anew.
fn free(place: usize) {
    let Some((key, _)) = PLAN.named(place) else {
        return;
    };
    PLAN.give(place, 0);
    looks::go(Same::One(key));
    match came(place, key, granted::Step::Opens) {
        Some(met) => {
            if !hurries() {
                traffic::opens(&MET[..met]);
            }
            craft::opens(place, &MET[..met]);
            strewn::ends_shot_at(&MET[..met]);
            strewn::opens_without(gate::tick(), &MET[..met]);
            in_fields::opens(&MET[..met]);
            broken_ore::opens(key, &MET[..met]);
        }
        None => _ = LOST.fetch_add(1, Relaxed),
    }
    octrees::opens(key, false);
    roads::opens(key);
    strewn::opens(key);
    super::cells_anew::opens(key);
    known::leaves(leave::runtime_of(key), 0);
    LEFT.fetch_add(1, Relaxed);
    sums::soon(place);
}

/// Look where the players are: which sector this PC hands over next, which ones are free, and whose view counts.
fn look(tick: u64, own: u32) {
    let Some(rule) = PLAN.rule() else {
        return;
    };
    let mut asks = WAYS_EACH;
    let mut way = |from: usize, to: usize| {
        let known = &WAYS[from * NAMED_MAX + to];
        if known.load(Relaxed) == UNKNOWN && asks > 0 {
            asks -= 1;
            let ends = PLAN.named(from).zip(PLAN.named(to));
            let next = ends.is_some_and(|((from, _), (to, _))| are_next(from, to));
            known.store(if next { NEXT } else { AWAY }, Relaxed);
        }
        match known.load(Relaxed) {
            UNKNOWN => None,
            way => Some(way == NEXT),
        }
    };
    let mut to_leave = [false; NAMED_MAX];
    let mut near_each = [0; NAMED_MAX];
    for (place, free_since) in FREE_SINCE.iter().enumerate().take(PLAN.count()) {
        let mut players = [(0, Some(false)); 3 * PLAYERS_MAX + TEST_MAX];
        if !is_closed() {
            for (own, (slot, home)) in players.iter_mut().zip(players_at(tick)) {
                *own = (slot, is_near(&PLAN, [home].into_iter(), place, &mut way));
            }
        }
        let is_seen = |&&(slot, is_near): &&(u32, Option<bool>)| slot != 0 && is_near != Some(false);
        near_each[place] = players.iter().filter(is_seen).fold(0, |all, &(slot, _)| all | 1 << (slot - 1));
        near::beside(
            place,
            players.iter().any(|&(slot, is_near)| slot != 0 && slot == own && is_near == Some(true)),
        );
        // A boarding counts for its own cluster alone: nobody sees it from the next one.
        let is_boarded = boardings().any(|home| PLAN.cluster(home) == PLAN.cluster(place));
        let is_everybodys = is_closed() || is_boarded;
        let due = if is_everybodys { Some(Due::Nobody) } else { near::due(rule, players.into_iter()) };
        DUE[place].set(due);
        let slot = PLAN.named(place).map_or(0, |(_, slot)| slot);
        if slot != 0 {
            SHARED[place].store(false, Relaxed);
        } else if due == Some(Due::Nobody) {
            SHARED[place].store(true, Relaxed);
        }
        let found = found_free(tick, super::from().max(REOPENED.load(Relaxed)));
        let since = if slot == 0 { self::free_since(free_since.load(Relaxed), due, found) } else { 0 };
        free_since.store(since, Relaxed);
        CLOCK_ON.fetch_add((since != 0 && due.is_none()).into(), Relaxed);
        to_leave[place] = own != 0 && slot == own && due.is_some_and(|due| due.leaves(own)) && !leaves(place);
        if to_leave[place] && !is_closed() {
            let key = PLAN.named(place).map_or(0, |(key, _)| key);
            let is_hurried = homes(tick).any(|(slot, home)| slot != own && home == place);
            to_leave[place] = octrees::are_there(place, key, tick, is_hurried);
        }
    }
    let owner = |place: usize| PLAN.named(place).map_or(0, |(_, slot)| slot);
    let places = (0..PLAN.count()).map(|place| (owner(place), DUE[place].get(), near_each[place]));
    if !is_closed() {
        between_steps(signs::renew);
    }
    let aside = near::aside(keys_at(tick), |key| PLAN.place_of(key).is_some());
    // By a join everybody's counts: the one who joins has not looked before.
    VIEWS.store(near::seen((!is_closed()).then(|| near::views(places) | aside), tick), Relaxed);
    near::looked((!is_closed()).then_some(&near_each), aside);
    highways::look(players_at(tick).map(|(_, home)| home), is_closed());
    roads::look();
    let is_home = |place: usize| homes(tick).any(|(_, home)| PLAN.cluster(home) == PLAN.cluster(place));
    reach::look(players_at(tick), tick);
    // The sector a player is in, then those a player sees from there, then the clusters they may fly to, the nearest gate
    // first.
    let rank = |place: usize| match homes(tick).any(|(_, home)| home == place) {
        true => 0,
        false if is_home(place) => 1,
        false => AHEAD + reach::turn(players_at(tick), place),
    };
    let somebody_waits = (0..PLAN.count()).any(|place| to_leave[place] && is_home(place));
    let mut ranks = [0; NAMED_MAX];
    for (place, to) in ranks.iter_mut().enumerate().filter(|&(place, _)| to_leave[place]) {
        *to = rank(place);
    }
    // One a player is in, or waits for, goes at once, whatever goes already, and until it has gone no other begins.
    let is_quick = |place: usize| !is_closed() && ranks[place] == 0;
    let is_one_quick = (0..PLAN.count()).any(|place| to_leave[place] && is_quick(place))
        || PLAN.part(&LEAVES).iter().any(|leave| !is_closed() && leave.is_quick.load(Relaxed));
    let at_one_time = match is_closed() {
        true if hurries() => LEAVES.len(),
        true => SIDE_BY_SIDE,
        false if is_one_quick => LEAVES.len(),
        false => 1 + usize::from(somebody_waits),
    };
    for (at, leave) in LEAVES.iter().enumerate().take(at_one_time).filter(|(_, leave)| leave.is_free()) {
        let Some(place) = next_to_leave(&to_leave, |place| ranks[place]) else {
            break;
        };
        if is_one_quick && !is_quick(place) {
            break;
        }
        if ranks[place] >= AHEAD {
            reach::goes(place, (0..place).find(|&other| to_leave[other]));
        }
        to_leave[place] = false;
        leave.begin(place, tick, is_quick(place));
        if !is_closed() {
            to_and_fro::begins();
        }
        if at == 0 {
            loose::PASSES.clear(is_closed() || is_home(place));
        }
    }
}

/// Which of the sectors `to_leave` (by their places) this PC hands over next: the first of the lowest `rank`.
pub(super) fn next_to_leave(to_leave: &[bool], rank: impl Fn(usize) -> u32) -> Option<usize> {
    (0..to_leave.len()).filter(|&place| to_leave[place]).min_by_key(|&place| rank(place))
}

/// Since when a sector is free that is found so at step `tick`, `from` being the first one in which one may have an owner, at
/// the session's begin or behind a join: nobody has been near.
pub(super) const fn found_free(tick: u64, from: u64) -> u64 {
    if tick < from + BEGINS { 1 } else { tick }
}

/// Since when a sector that is nobody's is free (0: it is not), when it was `since`, a look says who is `due` to have it, and one
/// that it finds free is so since `found`. None: too little is known, and all stays as it is.
pub(super) fn free_since(since: u64, due: Option<Due>, found: u64) -> u64 {
    match due {
        Some(Due::Nobody) => 0,
        Some(_) if since == 0 => found,
        _ => since,
    }
}

/// A sector of nobody's that is free `since` (0: it is not) may get its owner in step `tick`. Not while it is not known who is
/// `due` to have it: somebody may be near. `shared` and `stays` as in `Due::waits`.
pub(super) fn is_ripe(since: u64, due: Option<Due>, shared: bool, stays: u64, tick: u64) -> bool {
    due.is_some_and(|due| since != 0 && tick >= since + due.waits(shared, SETTLES, stays))
}

/// Clusters that are free for long enough get an owner. Every PC deals all of them out in its head, in the plan's order, each
/// to who is alone there or to the one of the slots `there` who has the least by then, of those whose line carries it
/// (`slow_lines`): the plan and the clusters are the same on every PC, and so are the hands. Each PC, this one is in slot `own`,
/// says that it takes its own, one after the other, when it has little left to read. Two that take the same one do no harm: the
/// second record gives nothing. True: one waits still, for this PC or another.
fn give(tick: u64, own: u32, there: u32) -> bool {
    let is_free = |place: usize| {
        let since = FREE_SINCE[place].load(Relaxed);
        let shared = SHARED[place].load(Relaxed);
        let is_nobodys = PLAN.named(place).is_some_and(|(_, slot)| slot == 0);
        is_ripe(since, DUE[place].get(), shared, to_and_fro::stays(place), tick)
            && is_nobodys
            && !somebody_begins(place)
    };
    let alone = |place: usize| match DUE[place].get() {
        Some(Due::Slot(slot)) => slot,
        _ => 0,
    };
    // Who is alone there may have a part of it already.
    let has = |place: usize| PLAN.named(place).is_some_and(|(_, slot)| slot != 0 && slot == alone(place));
    let mut to_read = to_read(own);
    let reads_ahead = READS_AHEAD * turns::first_ms();
    let mut loads = [0; PLAYERS_MAX];
    (1..).zip(&mut loads).for_each(|(slot, load)| *load = PLAN.load_of(slot));
    lean::add_to(&mut loads);
    let may_have = slow_lines::may_take(tick, there);
    let mut one_waits = false;
    for (place, coming) in COMING.iter().enumerate().take(PLAN.count()) {
        if one_waits && (own == 0 || to_read >= reads_ahead) {
            break; // the rest changes nothing now
        }
        if !is_free(place) {
            continue;
        }
        let cluster = PLAN.cluster(place);
        let free = || members(&PLAN, cluster).filter(|&at| is_free(at));
        // A cluster is dealt at its first sector.
        if free().next() != Some(place) || !members(&PLAN, cluster).all(|at| is_free(at) || has(at)) {
            continue;
        }
        // Nobody is near, and nobody gets it, or not yet: every PC goes on working it out, and no turn waits for it.
        if !is_dealt(may_have, alone(place)) {
            continue;
        }
        one_waits = true;
        let objects = free().map(|at| PLAN.objects(at)).sum();
        let slot = deal(&mut loads, may_have, alone(place), objects);
        if slot != own || coming.load(Relaxed) || to_read >= reads_ahead {
            continue;
        }
        if !records::tell(records::TAKEN, &[cluster, own.into(), 0, 0, 0, 0, 0, 0]) {
            LOST.fetch_add(1, Relaxed);
        }
        free().for_each(|at| COMING[at].store(true, Relaxed));
        to_read += objects;
    }
    one_waits
}

/// A cluster gets an owner now: who is `alone` there, else (0) one of the `takers` (bit slot - 1), if there are any.
pub(super) const fn is_dealt(takers: u32, alone: u32) -> bool {
    alone != 0 || takers != 0
}

/// Who gets a cluster with so many `objects`: who is `alone` there, else (0) the one of the slots `there` (bit slot - 1) who has
/// the least, the lower one of two. It has them from now on in `loads`, which begin with slot 1.
pub(super) fn deal(loads: &mut [u64; PLAYERS_MAX], there: u32, alone: u32, objects: u64) -> u32 {
    let plays = |&(slot, _): &(u32, &mut u64)| {
        if alone == 0 { there >> (slot - 1) & 1 == 1 } else { slot == alone }
    };
    let least = (1..).zip(loads).filter(plays).min_by_key(|(slot, load)| (**load, *slot));
    least.map_or(0, |(slot, load)| {
        *load += objects;
        slot
    })
}

/// The objects in sectors that are this PC's (its slot is `own`), or are about to be, and that it has not read yet.
fn to_read(own: u32) -> u64 {
    let left = |place: usize| {
        if COMING[place].load(Relaxed) {
            return PLAN.objects(place);
        }
        let is_own = PLAN.named(place).is_some_and(|(_, slot)| slot != 0 && slot == own);
        if is_own { turns::left_unread(place) } else { 0 }
    };
    (0..PLAN.count()).map(left).sum()
}

/// Sectors get an owner now, or are about to: no turn begins meanwhile.
pub(super) fn is_giving() -> bool {
    GIVES.load(Relaxed) || PLAN.part(&COMING).iter().any(|coming| coming.load(Relaxed))
}

/// The owner: the next part of the sector that is handed over, when its turn is over. When a player waits for it, or all wait
/// for a resync, its objects are listed before that turn, and what comes behind a turn goes right behind it: a list behind it
/// had all its people wait until everything told before was done everywhere, and then once more (s82-busy: the last turn
/// was done 62 steps behind the shut, the last sector was nobody's some 45 later). `began`: when this step's first began.
/// Where a player waits and the sector flies through its last turns its people do not wait for what was told before the list,
/// as its first turn does not (`turns::go_at_once`; see `go_behind`).
fn hand_over(leave: &Leave, tick: u64, began: i64) {
    let place = leave.place.load(Relaxed);
    let (told, listed) = (leave.told.load(Relaxed), leave.listed.load(Relaxed));
    let is_quick = leave.is_quick.load(Relaxed) || hurries();
    let ended = leave.ended.load(Relaxed);
    let is_next = |place: usize| {
        turns::hands_over(place)
            || is_quick
                && match listed {
                    0 => turns::settles(place),
                    _ if ended => turns::is_told_last(place),
                    _ => told < listed && turns::is_told(place),
                }
    };
    // Its people wait for it: a test's log says for what.
    let waits_for = |what: Waits| {
        if listed > 0 && !ended {
            leave.times.waits(what);
        }
    };
    let sector = (!leave.is_free() && is_next(place)).then(|| PLAN.named(place)).flatten();
    let Some((key, _)) = sector else {
        waits_for(Waits::Turn);
        return;
    };
    if leave.open.load(Relaxed) > 0 && told == listed || leave.last_told.load(Relaxed) {
        waits_for(Waits::People);
        return;
    }
    if told == 0 && saves::holds(THERE.load(Relaxed), leave.is_quick.load(Relaxed)) {
        leave.listed.store(0, Relaxed); // (others are here when it goes on)
        return;
    }
    // What ends with the people of many sectors tells many records, and they must have room, also when a resync
    // is called off and many are left.
    let open = || PLAN.part(&LEAVES).iter().map(|leave| leave.open.load(Relaxed)).sum::<u32>();
    let ends_some = listed == 0 || told < listed;
    let open_max = OPEN_MAX[usize::from(is_closed() || is_quick)];
    if ends_some && (records::free() < records::ROOM / 2 || open() >= open_max) {
        waits_for(Waits::Room);
        return;
    }
    if ends_some && hurries() && us_since(began) > HURRIED_US {
        return;
    }
    if listed == 0 {
        leave.is_early.store(hurries() && turns::settles(place), Relaxed);
        let is_listed = list(leave, key, tick);
        NO_ROOM.store(!is_listed, Relaxed);
        // Without room it is read as it is, and listed behind that.
        if is_quick && (is_listed || !hurries()) {
            if flies::closes(key) && !hurries() {
                turns::go_at_once(place);
            } else {
                turns::settle_from(place, tick);
            }
        }
        return;
    }
    if leave.is_early.swap(false, Relaxed) && !is_as_listed(leave, key) {
        ANEW.fetch_add(1, Relaxed);
        leave.listed.store(0, Relaxed);
        NO_ROOM.store(!list(leave, key, tick), Relaxed);
        return;
    }
    let before = if told < listed { &leave.listed_in } else { &leave.settled_from };
    // Whoever is told waits in a list until a sector is nobody's: it has room for those of the other PCs, too.
    if told < listed && STARTS_USED.load(Relaxed) > PEOPLE / 2 {
        waits_for(Waits::Room);
        return;
    }
    let is_behind = go_behind(told < listed, is_quick && flies::closes(key), hurries());
    let is_on_its_way = !records::are_done_to(before.load(Relaxed));
    if is_on_its_way && !is_behind {
        waits_for(if told < listed { Waits::Before } else { Waits::Ends });
        return;
    }
    // Their few bytes stand in one line with those of that turn, which are on their way: they wait for no way of their own.
    if !(is_behind && pieces::parts_have_room() || pieces::sectors_have_way()) {
        waits_for(Waits::Line);
        return;
    }
    let from = os::performance_counter();
    let sent = if told < listed {
        let left = &leave.list()[told..];
        let some_here = &left[..some(left, people_each(), OBJECTS_EACH[usize::from(hurries())])];
        leave.told.store(told + some_here.len(), Relaxed);
        leave.open.fetch_add(1, Relaxed);
        WENT_BEHIND.fetch_add(is_on_its_way.into(), Relaxed);
        let is_last = told + some_here.len() == listed;
        leave.times.tells(tick, is_last);
        let last = if is_last { LAST } else { 0 };
        // Every PC begins the proof when the last ones are here, and has to know of how many objects. A sector that flies behind
        // its hand-over has none: who waits does not wait for the looks there.
        let is_proved = is_last && is_quick && !hurries() && !flies::is_to_fly(key);
        let proof = if is_proved { listed as u64 } else { 0 };
        pieces::post_part(records::PEOPLE, tick, [key, last, proof], |room| {
            write(room, some_here, place, told == 0)
        })
    } else if leave::untold().any(|crossing| {
        leave::here(crossing.ship()).is_some_and(|ship| local::sector_key(ship.value()) == key)
    }) {
        waits_for(Waits::Leaves);
        return; // a ship that wants to leave goes first
    } else if !hurries() && !leave.ended.swap(true, Relaxed) {
        leave.times.comes(Point::LastTurn, tick);
        if flies::closes(key) {
            turns::last_in_flight(place, before.load(Relaxed));
        } else if is_quick && flies::is_to_fly(key) {
            turns::last_one(place, before.load(Relaxed));
        } else {
            turns::once_more(place, tick);
        }
        return;
    } else if !leave.says(key, place, tick) {
        return; // a test's trip is longer
    } else {
        leave.last_told.store(true, Relaxed);
        broken_ore::says_all(key, leave.list());
        let number = leave.number.load(Relaxed);
        pieces::post_part(records::HANDED, tick, [key, hurries().into(), number], |room| {
            let mut piece = pieces::Writing::bare(room);
            piece.part(|room| yard_ends::write(leave.list(), room))?;
            piece.end(|room| events::take(room, |of| of == key))
        })
    };
    match sent {
        Some(bytes) => BYTES.fetch_add(bytes as u64, Relaxed),
        None => {
            leave.said.store(NOT_SAID, Relaxed);
            LOST.fetch_add(1, Relaxed)
        }
    };
    WRITE_US.fetch_max(us_since(from), Relaxed);
}

/// What is told next of a sector goes though something told before its list is on its way still: its `people`, when somebody
/// waits for it and it `flies` through its last turns, but not in a resync. While it flies more is told in every step, so a wait
/// only changes which records are on their way when they are written down: as many as a trip takes, with it and without. All
/// of them are done before the people's own, on every PC and in one order, and what they do meanwhile is counted there: a ship
/// that crossed is left alone (`Found::Crossed`), goods that moved are added (`trade::holds`), a new order is given again
/// (`newer`), and an order that has ended is left out, for the trade it was about ends in front of them (`list`).
/// FORECAST: some 15 steps of a jump into such a sector. A test's log says what its people waited for (`timed`).
pub(super) const fn go_behind(people: bool, flies: bool, hurries: bool) -> bool {
    people && flies && !hurries
}

/// The owner, after step `tick`: the sector at `place`, which stands since its hand-over, opens, for its ships are the same on
/// every PC. False: something told up to step `from` is on its way still, or a ship wants to leave.
/// `is_equal`: they are; else it opens all the same, and stays out of the step's check (`back`).
pub(super) fn open(place: usize, from: u64, tick: u64, is_equal: bool) -> bool {
    let Some((key, _)) = PLAN.named(place) else {
        return true;
    };
    if !may_open(place, from) {
        return false;
    }
    let how = if is_equal { OPENS } else { OPENS_LOUD };
    let sent = pieces::post(records::HANDED, tick, [key, how], |room| events::take(room, |of| of == key));
    LOST.fetch_add(sent.is_none().into(), Relaxed);
    true
}

/// The owner: nothing told up to step `from` is on its way still, no ship wants to leave the sector at `place`, and no landing
/// of a player is under way there on this PC alone (for a resync nobody waits for that).
pub(super) fn may_open(place: usize, from: u64) -> bool {
    let is_there = |crossing: leave::Leaving, key: u64| {
        leave::here(crossing.ship()).is_some_and(|ship| local::sector_key(ship.value()) == key)
    };
    let is_left = |(key, _)| leave::untold().any(|crossing| is_there(crossing, key));
    let is_all_told = records::are_done_to(from) && !PLAN.named(place).is_some_and(is_left);
    is_all_told && (hurries() || !granted::holds(place))
}

/// Every PC in the same step: all have told that the sector at `place` is the same on theirs (`equal`), so it opens without
/// another word of its owner. What was raised in it and not told yet is told behind that (`say_after`).
pub(super) fn opens_itself(place: usize) {
    let Some((key, _)) = PLAN.named(place) else {
        return;
    };
    let from = os::performance_counter();
    LOST.fetch_add(everybodys(owner_now(key), place, key, None, true, &[]).is_none().into(), Relaxed);
    HANDED_US.fetch_max(us_since(from), Relaxed);
}

/// The owner, after step `tick`: every PC looks anew at the sector at `place`, as `write` says (`equal::hears`). False: it could
/// not be told.
pub(super) fn look_at(place: usize, tick: u64, write: impl FnOnce(&mut [u8]) -> Option<usize>) -> bool {
    let key = PLAN.named(place).map(|(key, _)| key);
    key.and_then(|key| pieces::post(records::HANDED, tick, [key, LOOKS], write)).is_some()
}

/// This PC, after step `tick`: every PC hears where a script put a ship in the sector `key`, as `write` says. False: it could not be
/// told.
pub(super) fn tell_put(key: u64, tick: u64, write: impl FnOnce(&mut [u8]) -> Option<usize>) -> bool {
    pieces::post(records::HANDED, tick, [key, PUTS], write).is_some()
}

/// Somebody else plays. The same on every PC.
pub(super) fn others_are_there() -> bool {
    THERE.load(Relaxed).count_ones() > 1
}

/// The longest part of `room` places that none of the parts `taken` has; they do not overlap.
pub(super) fn longest_gap(taken: impl Iterator<Item = [usize; 2]> + Clone, room: usize) -> [usize; 2] {
    let behind = |from: usize| {
        let next = taken.clone().map(|[first, _]| first).filter(|&first| first >= from).min();
        [from, next.unwrap_or(room)]
    };
    let gaps = taken.clone().map(|[_, to]| to).chain([0]).map(behind);
    gaps.max_by_key(|&[from, to]| (to - from, room - from)).unwrap_or([0, 0])
}

/// The owner: list the objects of the sector `key`, which stands still, and end what its ships are about to do with others.
/// False: there is no room for them now.
fn list(leave: &Leave, key: u64, tick: u64) -> bool {
    let [from, to] = longest_gap(LEAVES.iter().filter_map(Leave::run), LISTS.len());
    let count = leave::here(key).and_then(|sector| pieces::under(sector, &LISTS[from..to]));
    let Some(count) = count.filter(|&count| count > 0) else {
        // With less room than one sector may have it waits until others have gone.
        if to - from >= OBJECTS {
            LOST.fetch_add(1, Relaxed);
        }
        return false;
    };
    leave.first.store(from, Relaxed);
    leave.listed.store(count, Relaxed);
    leave.told.store(0, Relaxed);
    // An order that has ended is not told: the trade it is about ends first, on every PC.
    let ships = leave.list().iter().filter_map(|own| object(own.get())).filter(|&own| pilot::is_ship(own));
    ships.for_each(orders::end_trades);
    melts::end_all(leave.list());
    leave.listed_in.store(tick, Relaxed);
    leave.settled_from.store(tick, Relaxed);
    leave.times.comes(Point::Listed, tick);
    true
}

/// What is in the sector `key` now is what was listed. A ship that was on its way over the border when all sectors were told to
/// stop may have come in since: its people would be told to nobody.
fn is_as_listed(leave: &Leave, key: u64) -> bool {
    let count = leave::here(key).and_then(|sector| pieces::under(sector, &MET));
    let now = count.map(|count| &MET[..count]);
    now.is_some_and(|now| now.iter().map(Cell::get).eq(leave.list().iter().map(Cell::get)))
}

/// The live object with the runtime ID `runtime`; a drone that was sent out under the sector's owner is one, too.
pub(super) fn object(runtime: u64) -> Option<Address> {
    leave::key_with_drones(runtime).and_then(leave::here)
}

/// How many of the objects `list` go with the next record, which has room for so many `people` and `objects`.
pub(super) fn some(list: &[Cell<u64>], most: usize, objects: usize) -> usize {
    let mut people = 0;
    let mut count = 0;
    for own in list.iter().take(objects) {
        if people >= most {
            break;
        }
        if let Some(own) = object(own.get()).filter(|&own| pilot::has_posts(own)) {
            people += pilot::posts(own).count();
        }
        count += 1;
    }
    count
}

/// The runtime IDs of the objects a record is written of, too many for the stack.
static WRITTEN: [Cell<u64>; OBJECTS_EACH[1]] = [const { Cell::new(0) }; OBJECTS_EACH[1]];

/// Write the objects `list` down: the orders of the ships, what the others at a post do and keep in mind, whom the radars know,
/// the holds. `is_first`: with these the hand-over of the sector at `place` begins. The bytes, None: there is no room.
fn write(room: &mut [u8], list: &[Cell<u64>], place: usize, is_first: bool) -> Option<usize> {
    let runtimes = plain(list)?;
    let mut piece = pieces::Writing::bare(room);
    write_parts(&mut piece, runtimes)?;
    piece.part(|room| stores::write(runtimes, room))?;
    piece.part(|room| knew::write(place, is_first, runtimes, room))?;
    piece.end(|room| trade::holds::write(runtimes, room))
}

/// The same without the holds, which are told as they change: what a save lacks (`saves`).
pub(super) fn write_people(room: &mut [u8], list: &[Cell<u64>]) -> Option<usize> {
    let runtimes = plain(list)?;
    let mut piece = pieces::Writing::bare(room);
    write_parts(&mut piece, runtimes)?;
    piece.end(|room| stores::write(runtimes, room))
}

/// The runtime IDs `list`, where nothing changes them.
fn plain(list: &[Cell<u64>]) -> Option<&'static [u64]> {
    let runtimes = WRITTEN.get(..list.len())?;
    runtimes.iter().zip(list).for_each(|(to, own)| to.set(own.get()));
    Some(&*slice_mut(runtimes.as_ptr().cast::<u64>().cast_mut(), runtimes.len()))
}

/// The orders of the ships among the objects `runtimes`, and what everybody else at a post does and keeps in mind.
fn write_parts(piece: &mut pieces::Writing<'_>, runtimes: &[u64]) -> Option<()> {
    let with_posts = || {
        let known = |&runtime: &u64| Some((leave::key_with_drones(runtime)?, object(runtime)?));
        runtimes.iter().filter_map(known).filter(|&(_, own)| pilot::has_posts(own))
    };
    piece.part(|room| {
        let ships = with_posts().filter(|&(_, own)| pilot::is_ship(own) && pilot::of(own).is_some());
        orders::take(room, ships.map(|(key, _)| key), leave::key_told)
    })?;
    piece.part(|room| write_posts(room, runtimes))
}

/// What everybody at a post of the objects `runtimes` but a ship's pilot does and keeps in mind, into `room`; the bytes,
/// None: there is no room.
pub(super) fn write_posts(room: &mut [u8], runtimes: &[u64]) -> Option<usize> {
    let works = Works::find();
    let mut at = 0;
    for &runtime in runtimes {
        let known = leave::key_with_drones(runtime).zip(object(runtime));
        let Some((key, own)) = known.filter(|&(_, own)| pilot::has_posts(own)) else {
            continue;
        };
        for (post, person) in others(own) {
            let work = at_posts::told(own, person, &works);
            at += write_person(room.get_mut(at..)?, [key, post.into()], work, person)?;
        }
    }
    Some(at)
}

/// Everybody at a post of `object` but a ship's pilot.
pub(super) fn others(object: Address) -> impl Iterator<Item = (u32, Address)> {
    let pilot = if pilot::is_ship(object) { pilot::post() } else { None };
    pilot::posts(object).filter(move |&(post, _)| Some(post) != pilot)
}

/// What a person at a post does, as a word of a record; None: a script X4 did not start by itself.
pub(super) const fn word_of(work: Work) -> Option<u32> {
    match work {
        Work::None => Some(NO_WORK),
        Work::Script(script) => Some(script),
        Work::Other => None,
    }
}

/// Write `person`, who does `work` at `[object, post]`, into `out`; the bytes, None without room. Nothing for a script X4
/// did not start by itself.
fn write_person(out: &mut [u8], [object, post]: [u64; 2], work: Work, person: Address) -> Option<usize> {
    let Some(work) = word_of(work) else {
        OTHERS.fetch_add(1, Relaxed);
        return Some(0);
    };
    let words = write_notes(person, leave::key_told);
    NOTES_UNTOLD.fetch_add(u64::from(words == 0), Relaxed);
    let head = [object as u32, (object >> 32) as u32, post as u32, work, words as u32];
    let bytes = (head.len() + words) * size_of::<u32>();
    let all = head.into_iter().chain(WORDS[..words].iter().map(Cell::get));
    for (to, word) in out.get_mut(..bytes)?.chunks_exact_mut(size_of::<u32>()).zip(all) {
        to.copy_from_slice(&word.to_le_bytes());
    }
    Some(bytes)
}

/// What the scripts of `person` keep in mind, into `WORDS`, objects by their `key`; how many words, 0: it can not be told.
fn write_notes(person: Address, key: fn(u64) -> Option<u64>) -> usize {
    let mut to = Writer::new(&WORDS, key, |_| ());
    boards::write(person, boards::NOTED, &mut to).and_then(|()| to.end()).unwrap_or(0)
}

/// Every PC in the same step: one number for the orders of the ships among the objects `runtimes`, and for what everybody
/// at a post there does and keeps in mind. How far a script has come is not in it. (`folk` has its parts, for a test's log.)
pub(super) fn sum_people(runtimes: &[u64]) -> u64 {
    let works = Works::find();
    let known = |&runtime: &u64| Some((leave::key_with_drones(runtime)?, object(runtime)?));
    let mut all = 0u64;
    for (key, own) in runtimes.iter().filter_map(known).filter(|&(_, own)| pilot::has_posts(own)) {
        let mut sum = lockstep::mix(key);
        if pilot::is_ship(own) && pilot::of(own).is_some() {
            sum = lockstep::mix(sum ^ orders::sum(own));
        }
        for (post, person) in others(own) {
            let work = word_of(works.of(person)).map_or(0, |work| 1 + u64::from(work));
            let words = write_notes(person, leave::key_by_all);
            sum = lockstep::mix(sum ^ (u64::from(post) << 40 | work));
            sum = lockstep::mix(sum ^ values::sum(&WORDS[..words]));
        }
        all = all.wrapping_add(sum);
    }
    all
}

/// One person as told.
pub(super) struct Told<'a> {
    /// Who begins what.
    start: Start,
    /// What the scripts kept in mind; empty: it could not be told.
    notes: &'a [u8],
}

impl Told<'_> {
    /// The person, and the key of the ship or station; None: nobody is at that post here.
    pub(super) fn person(&self) -> Option<(u64, Address)> {
        let object = leave::here(self.start.object)?;
        Some((self.start.object, pilot::at_post(object, self.start.post)?))
    }

    /// Give `person`, whose scripts have ended, what the owner's kept in mind, and begin the script the owner's had: at
    /// once, as a ship's pilot does when it crosses. False: it could not be done.
    pub(super) fn begin_now(&self, person: Address) -> bool {
        self.note(person) && (self.start.script == NO_WORK || pilot::start_script(person, self.start.script))
    }

    /// Who does `work` does what the owner's does.
    pub(super) fn is_at(&self, work: Work) -> bool {
        word_of(work) == Some(self.start.script)
    }

    /// Give `person`, whose scripts have ended, what the owner's keeps in mind. False: it could not be done.
    pub(super) fn note(&self, person: Address) -> bool {
        let maker = Maker::of_x4(leave::runtime_of);
        self.notes.is_empty()
            || boards::Boards::ours().make(person, &maker, &mut Reader(self.notes)).is_some()
    }
}

/// The scripts of `person` end, who should not be at work, for the sector stands still; `own`: see `trade::ending`.
pub(super) fn ends_early(person: Address, own: bool) {
    if Works::find().of(person) != Work::None {
        EARLY.fetch_add(1, Relaxed);
        trade::ending(person, own, || pilot::stop(person));
    }
}

/// The people in the bytes of `write_posts` of a ship that crosses.
pub(super) fn aboard(bytes: &[u8]) -> impl Iterator<Item = Told<'_>> {
    told(bytes, 0)
}

/// The people in the bytes of `write_person`, in a sector at `place`. The iterator ends early on bytes that are none.
fn told(bytes: &[u8], place: usize) -> impl Iterator<Item = Told<'_>> {
    let mut from = Reader(bytes);
    core::iter::from_fn(move || {
        let object = from.long()?;
        let [post, script] = [from.word()?, from.word()?];
        let words = from.word()? as usize;
        let notes = from.bytes(words * size_of::<u32>())?;
        Some(Told { start: Start { place, object, post, script }, notes })
    })
}

/// Do a record of `slot`: every PC, between two steps.
pub(super) fn record(slot: u32, kind: u8, numbers: &Numbers) {
    if kind == records::BACK {
        back::record(slot, numbers);
        return;
    }
    let from = os::performance_counter();
    let (done, longest) = match kind {
        records::PEOPLE => (people(slot, numbers), &PEOPLE_US),
        records::HANDED => (handed(slot, numbers), &HANDED_US),
        _ => (taken(numbers), &HANDED_US),
    };
    if done.is_none() {
        LOST.fetch_add(1, Relaxed);
    }
    longest.fetch_max(us_since(from), Relaxed);
}

/// A random word of its own for the part `stream` of what is done about `key` in this step, however much the part before
/// it drew. The records put X4's own word back after all of them.
pub(super) fn draw(stream: u64, key: u64) {
    let word = tls::x4_block().offset(thread_state::RNG_STATE);
    word.store_plain::<u64>(lockstep::seed(DOMAIN, gate::tick(), key, stream, 0, 0));
}

/// Where an object that a record about a sector names is when the record is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Found<T> {
    /// In that sector.
    There(T),
    /// Elsewhere: it has crossed the border since.
    Crossed,
    /// There is none any more.
    Gone,
}

impl<T> Found<T> {
    /// The object that is `here`, and whether it lies in that sector.
    pub(super) fn of(here: Option<(T, bool)>) -> Self {
        match here {
            Some((own, true)) => Self::There(own),
            Some((_, false)) => Self::Crossed,
            None => Self::Gone,
        }
    }

    /// The object, if it is in that sector.
    pub(super) fn there(self) -> Option<T> {
        if let Self::There(own) = self { Some(own) } else { None }
    }
}

/// Every PC in the same step: whoever was to begin `start` is left as they are, for their ship has crossed. Where only its
/// owner had it the others have an entry for it (`lacks`), so an empty place waits here (`same_places`). None: there are too many.
fn note_crossed(start: Start) -> Option<()> {
    CROSSED.fetch_add(1, Relaxed);
    CROSSED_SUM.fetch_add(lockstep::mix(start.object ^ gate::tick()), Relaxed);
    if start.script == NO_WORK || !same_places::leaves_one(start.object) {
        return Some(());
    }
    begin_later(Start { object: 0, ..start })
}

/// Some people of a sector that is handed over: their scripts end, their orders and notes are what the owner told, and
/// they wait. None: the record is not whole.
/// Not those who have crossed the border since the owner listed them. Of a sector that stands he writes the record when all he
/// told before is done, a crossing too; of one that flies crossings may be on their way (`go_behind`), and are done before this.
/// Every PC has moved such a ship in the same step, and its orders, its holds and its pilot came with that. It was ended a second time here, in the middle of its flight on the other side, and what the end told its
/// autopilot stayed on its owner's PC alone, for the turn that tells it to the others no longer had the ship. MEASURED
/// (hl03-loop): the ship 91066 crossed in step 3,399; in 3,422 it was told to stop on the owner's PC and flew on on the
/// other, 85 m apart at 3,464.
fn people(slot: u32, numbers: &Numbers) -> Option<()> {
    let own = slot == view_points::local_slot_now();
    let key = numbers[pieces::KEY];
    let place = PLAN.place_of(key)?;
    if owner_now(key) != slot {
        STALE.fetch_add(1, Relaxed);
        return Some(());
    }
    let mut from = Reader(pieces::fetch(slot, numbers)?);
    let mut part = || {
        let bytes = from.word()? as usize;
        from.bytes(bytes)
    };
    let (ships, people, stores, contacts) = (part()?, part()?, part()?, part()?);
    let holds = from.0;
    if let Some(leave) = leave_of(place).filter(|_| own) {
        leave.open.fetch_sub(1, Relaxed);
        // What the ends of the scripts tell goes before the last record.
        leave.settled_from.store(gate::tick(), Relaxed);
        leave.times.comes(Point::AllDone, gate::tick());
    }
    let is_in = |own: Address| local::sector_key(own.value()) == key;
    let find = |object: u64| Found::of(leave::here(object).map(|own| (own, is_in(own))));
    if !trade::holds::set_in(holds, own, is_in) || !stores::set_in(stores, is_in) {
        return None;
    }
    knew::take(slot, place, contacts)?;
    let pilots = || orders::ships(ships).filter_map(|key| Some((key, find(key).there()?)));
    let pilots = || pilots().filter_map(|(key, ship)| Some((key, ship, pilot::of(ship)?)));
    let at_post = |start: &Start| find(start.object).there().and_then(|own| pilot::at_post(own, start.post));
    // The end of the scripts is the sector's work still: what they clean up and raise is told by its owner.
    local::carry(true);
    let end = |key: u64, person: Address| {
        draw(1, key);
        leave::as_owner(own, || trade::ending(person, own, || pilot::stop(person)));
    };
    let stop = || {
        pilots().for_each(|(key, _, person)| end(key, person));
        for told in told(people, place) {
            if let Some(person) = at_post(&told.start) {
                end(told.start.object, person);
            }
        }
    };
    // What the owner's autopilots do then goes with its last turn; the others' would do what their own scripts left. A ship with a
    // player in it flies on.
    if own {
        hushed::handing_over(stop, |ship| object(ship).is_some_and(jumps::is_their_ship));
    } else {
        hushed::ending(stop);
    }
    // Nobody of the sector asks for a dock from now on until it goes, and nobody flies in a formation.
    let mut is_closed = true;
    if numbers[pieces::MORE] == LAST {
        leave::as_owner(own, || {
            is_closed = close_books(key, own);
            wings::opens(key);
        });
    }
    local::carry(false);
    if !is_closed {
        return None;
    }
    if numbers[pieces::MORE] == LAST {
        meanwhile::have_ended(place);
        if own {
            glides::call_off(key); // before the last turn is read, which tells it
        }
    }
    // One that was just let out of its dock drifts, or is held still, on some PCs, and steers already on others: no turn tells
    // that (own_snap/steers_of.h). Its pilot begins anew on all of them, and would have it steer with the next order.
    let theirs = orders::ships(ships).filter(|&ship| find(ship) != Found::Crossed);
    WHEELS.fetch_add(pieces::steer(theirs), Relaxed);
    let post = pilot::post().unwrap_or(0);
    orders::go_on(ships);
    for ship in orders::ships(ships) {
        let found = find(ship);
        if found == Found::Crossed {
            note_crossed(Start { place, object: ship, post, script: PILOT })?;
            continue;
        }
        let Some((ship_here, person)) = found.there().and_then(|own| Some((own, pilot::of(own)?))) else {
            lacks(Start { place, object: ship, post, script: PILOT })?;
            continue;
        };
        draw(2, ship);
        let written = orders::Written { bytes: ships, behind: numbers[pieces::WRITTEN_AT] };
        orders::rebuild(ship_here, ship, person, written);
        begin_later(Start { place, object: ship, post, script: PILOT })?;
    }
    orders::went_on(ships);
    let maker = Maker::of_x4(leave::runtime_of);
    for told in told(people, place) {
        if find(told.start.object) == Found::Crossed {
            note_crossed(told.start)?;
            continue;
        }
        let Some(person) = at_post(&told.start) else {
            lacks(told.start)?;
            continue;
        };
        draw(3, told.start.object);
        if !told.notes.is_empty() {
            boards::Boards::ours().make(person, &maker, &mut Reader(told.notes))?;
        }
        if told.start.script != NO_WORK {
            begin_later(told.start)?;
        }
    }
    // Somebody waits for the sector: two PCs look now at what the ends of the scripts have left, and the last turn tells it.
    let objects = numbers[pieces::PART] as u32;
    if objects > 0 {
        if let Some(leave) = leave_of(place).filter(|_| own) {
            leave.ended.store(true, Relaxed);
        }
        turns::prove(slot, key, place, objects);
    }
    Some(())
}

/// The books of the docks in the sector `key`, this PC's `own` or another one's, are closed. False: X4 keeps its objects
/// otherwise.
fn close_books(key: u64, own: bool) -> bool {
    let count = leave::here(key).and_then(|sector| pieces::under(sector, &MET));
    if let Some(count) = count {
        let step = granted::Step::People(own);
        let goes_on = granted::goes_on(key, step, false);
        books::close(&MET[..count], key, &goes_on);
        granted::give(key, step, &goes_on);
    }
    count.is_some()
}

/// `start` waits until its sector is nobody's. None: there are too many.
/// SOMEBODY WHO IS NOT ON THIS PC WAITS HERE, TOO (`lacks`). Only some begin in one step (`starts_each`), the first ones of the list:
/// with one fewer in it everybody behind that one is a place further on, and at each step's end somebody begins a step sooner than on
/// the other PC. MEASURED (near18-meet): one of 398 was not on player 2's PC at 1,533, the sector opened at 1,704 with every ship
/// found equal, and from 1,705 on a fight, a trade and two escorts began a step sooner there: the numbers were apart in 1,706.
fn begin_later(start: Start) -> Option<()> {
    let used = STARTS_USED.load(Relaxed);
    STARTS.get(used)?.set(start);
    STARTS_USED.store(used + 1, Relaxed);
    RENEWED.fetch_add(1, Relaxed);
    Some(())
}

/// A hand-over names `start`, and this PC has nobody there. None: there are too many.
fn lacks(start: Start) -> Option<()> {
    LACKS.fetch_add(1, Relaxed);
    LAST_LACK.store(start.object, Relaxed);
    if start.script == NO_WORK { Some(()) } else { begin_later(start) }
}

/// The sector is nobody's from now on: every PC works it out. None: it was not that slot's, or the record is not whole.
/// Two records say so. In the step of the first every PC does all there is to do, and the sector stays its owner's and stands
/// still until its ships are found equal everywhere (`equal`); the second opens it, and all that is done once more, for
/// whoever came in meanwhile and for the ships that were put. When all are found equal at once there is no second one: every
/// PC knows it in the same step (`opens_itself`).
/// In a resync it was told once, and briefly, for everybody was to load one PC's world. When that was called off while this
/// record was on its way the sector stays its owner's, on every PC, and is told whole and proved before the next one.
fn handed(slot: u32, numbers: &Numbers) -> Option<()> {
    let key = numbers[pieces::KEY];
    if numbers[pieces::MORE] == SAID_AFTER {
        events::tell(pieces::fetch(slot, numbers)?);
        AFTER.fetch_add(1, Relaxed);
        return Some(());
    }
    if numbers[pieces::MORE] == SAID_OVER {
        // They ask whose the sides are, and that is the same everywhere.
        let heard = pieces::fetch(slot, numbers)?;
        looks::while_same(Same::One(key), || events::tell(heard));
        OVER.fetch_add(1, Relaxed);
        return Some(());
    }
    if numbers[pieces::MORE] == PUTS {
        return jumps::told(pieces::fetch(slot, numbers)?);
    }
    let place = PLAN.place_of(key)?;
    if owner_now(key) != slot {
        STALE.fetch_add(1, Relaxed);
        // It opened itself while this was on its way: what was raised in it is told all the same, whatever the owner's word.
        if matches!(numbers[pieces::MORE], OPENS | OPENS_LOUD) {
            let raised = pieces::fetch(slot, numbers)?;
            back::word_too_late(numbers[pieces::MORE] == OPENS_LOUD, raised.len());
            events::tell(raised);
        }
        return Some(());
    }
    if numbers[pieces::MORE] == LOOKS {
        return equal::hears(place, pieces::fetch(slot, numbers)?);
    }
    let is_equal = numbers[pieces::MORE] == OPENS;
    let opens = is_equal || numbers[pieces::MORE] == OPENS_LOUD;
    let mut from = Reader(pieces::fetch(slot, numbers)?);
    // The one that opens a sector which stands has no yards in front: they were set as it was handed over.
    let yards = if opens {
        &[][..]
    } else {
        let bytes = from.word()? as usize;
        from.bytes(bytes)?
    };
    let same = if opens { Same::One(key) } else { played_waits::behind(key, true) };
    looks::while_same(same, || events::tell(from.0));
    if !opens && is_too_late(numbers[pieces::MORE], hurries()) {
        KEPT.fetch_add(1, Relaxed);
        meanwhile::is_over(place);
        if let Some(leave) = leave_of(place).filter(|_| slot == view_points::local_slot_now()) {
            leave.last_told.store(false, Relaxed);
            leave.said.store(NOT_SAID, Relaxed);
        }
        return Some(());
    }
    if opens && !is_equal {
        back::opens_otherwise(key, hurries());
    }
    everybodys(slot, place, key, (!opens).then_some(numbers[pieces::PART]), is_equal, yards)
}

/// Every PC in the same step: the sector `key` at `place`, which is that of `slot`, is everybody's. `number`: it stands or
/// flies until it is found equal, and its owner says this of it (`flies::say`); None: it opens. `is_equal`: every PC has its
/// ships the same, so the step's check looks at them from now on (`back`). `yards`: see `yard_ends::write`. None: X4 keeps its
/// objects otherwise.
fn everybodys(
    slot: u32,
    place: usize,
    key: u64,
    number: Option<u64>,
    is_equal: bool,
    yards: &[u8],
) -> Option<()> {
    let mut calls = every_step::HANDED.begin();
    // A save has one PC's world: every sector is proved before it.
    let opens_now = mend::opens_all() && !is_closed();
    let number = number.map(|own| flies::for_all(key, own));
    let stands = number.filter(|&own| !opens_now && equal::is_to_stand(key, flies::says_so(own)));
    // Where it opens in this step, proved or not, no other step lets go what waits.
    looks::go(if stands.is_none() { Same::One(key) } else { played_waits::behind(key, true) });
    meanwhile::is_over(place);
    // Behind an opening without a proof all look at it while it goes on.
    let groups = number.map(|own| equal::groups(flies::counts(own)[0])).or_else(|| equal::groups_at(place));
    let groups = groups.filter(|_| !is_equal);
    calls.next();
    if !hurries() {
        if slot == view_points::local_slot_now() {
            turns::end_untold(key, stands.is_some());
        }
        zones::end_strays(key, stands.is_none());
    }
    open_zones::handed(key);
    triggers::handed(key);
    PLAN.give(place, 0);
    handed_near::begins(key, if stands.is_some() { slot } else { 0 });
    if is_equal {
        back::at_once(place);
    }
    wings::opens(key);
    waits::opens(key);
    fronts::opens(key); // before what steers a ship is asked for what it keeps
    kept::opens(key, stands.is_some_and(flies::says_so));
    if stands.is_none() {
        unsteered::opens(key);
    }
    let is_own = slot == view_points::local_slot_now();
    calls.next();
    let met = came(place, key, stands.map_or(granted::Step::Opens, |_| granted::Step::HandedOver(is_own)))?;
    yard_ends::set(yards); // behind the ends of the traffic
    if stands.is_none() {
        yard_ends::opens(&MET[..met]);
        returning::opens(&MET[..met]);
    }
    if !hurries() {
        returning::astray(&MET[..met], stands.is_none());
    }
    calls.next();
    if !flies::has_flown(place) {
        shots::handed(key, gate::tick());
    }
    if !hurries() {
        poses::rests(&MET[..met]);
        launch_ends::handed(&MET[..met]);
    }
    if let Some(number) = stands {
        calls.next();
        craft::handed(place, &MET[..met]);
        bends::handed(&MET[..met]);
        hand_models::handed(&MET[..met]);
        adrift::handed(&MET[..met]);
        PLAN.give(place, slot);
        lone::handed(key, slot);
        handed_near::ends();
        if !flies::says_so(number) {
            missiles::stood(&MET[..met]);
        }
        missed::begins(place, number);
        if missed::is_behind(place) {
            homeward::begins(place, &MET[..met]);
        }
        calls.next();
        equal::begin(place, slot, flies::counts(number), flies::says_so(number), met);
        calls.next();
        flies::begins(place, number);
        if !hurries() {
            turned::handed(place);
        }
        if flies::says_so(number) {
            roads::flies(key);
            if !hurries() {
                poses::begins(leave::runtime_of(key));
            }
        }
        octrees::look_who_flies();
        if let Some(leave) = leave_of(place).filter(|_| is_own) {
            leave.times.comes(Point::Flies, gate::tick());
        }
        calls.next();
        return Some(());
    }
    calls.go_to(every_step::OPENS);
    turned::opens(place);
    if !hurries() {
        adrift::opens(key, is_equal);
        traffic::opens(&MET[..met]);
        calls.next();
        touches::begins_anew(&MET[..met]);
        poses::begins(leave::runtime_of(key));
        // Behind a hand-over that nobody looked at, too.
        if flies::has_flown(place) || number.is_some() {
            fought::opens(key, &MET[..met]);
        } else {
            hit_here::opens(key, &MET[..met], is_own);
        }
        influences::opens(key, &MET[..met]);
        how_hard::opens(&MET[..met]);
        equal::counts_late(place, &MET[..met]);
    }
    calls.go_to(every_step::OPENS + 2);
    attention::opens(key, slot);
    handed_near::ends(); // from here on `just_open` holds it back
    calls.next();
    craft::opens(place, &MET[..met]);
    plans_apart::opens(&MET[..met]);
    calls.next();
    strewn::ends_shot_at(&MET[..met]);
    strewn::opens_without(gate::tick(), &MET[..met]);
    in_fields::opens(&MET[..met]);
    if !hurries() {
        holders::opens(key, &MET[..met]);
    }
    broken_ore::opens(key, &MET[..met]);
    octrees::opens(key, is_equal && octrees::are_alike(&equal::trees(place)));
    calls.next();
    roads::opens(key);
    strewn::opens(key);
    super::cells_anew::opens(key);
    calls.next();
    equal::opens(place);
    granted::opens(place);
    flies::ends(place);
    afoot::look();
    octrees::look_who_flies();
    calls.next();
    known::leaves(leave::runtime_of(key), slot);
    HANDED.fetch_add(1, Relaxed);
    HURRIED.fetch_add(hurries().into(), Relaxed);
    if !hurries() {
        to_and_fro::opens(place, gate::tick());
        whole_words::opens(key);
        people_list::opens(key);
    }
    if let Some(groups) = groups.filter(|_| !hurries()) {
        mend::begin(place, slot, groups);
    }
    sums::soon(place);
    turns::handed(place);
    if slot == view_points::local_slot_now() {
        MAY_BE_LEFT.store(true, Relaxed);
    }
    if let Some(leave) = leave_of(place).filter(|_| slot == view_points::local_slot_now()) {
        LONGEST.fetch_max(gate::tick().saturating_sub(leave.since.load(Relaxed)), Relaxed);
        if leave.is_quick.load(Relaxed) {
            awaited::count_handed();
        }
        STOOD.fetch_max(turns::stood(place, gate::tick()), Relaxed);
        if !hurries() {
            to_and_fro::held(leave.settled_from.load(Relaxed), gate::tick());
            leave.times.opens(key, gate::tick());
        }
        if leaves_first(place) {
            loose::PASSES.clear(false);
        }
        leave.end();
    }
    calls.next();
    Some(())
}

/// A hand-over of a resync (`hurried` 1), and none is under way any longer.
pub(super) const fn is_too_late(hurried: u64, hurries: bool) -> bool {
    hurried != 0 && !hurries
}

/// Whoever came into the sector `key` since its people were told begins anew as well: on the PCs it was not worked out on
/// their scripts were kept from going on. `step`: whether it opens. How many objects are in it, the first ones in `MET`; None:
/// there are too many.
fn came(place: usize, key: u64, step: granted::Step) -> Option<usize> {
    let mut calls = every_step::CAME.begin();
    let sector = leave::here(key)?;
    kids::handed(key, &MET[..pieces::under(sector, &MET)?], step);
    let count = pieces::under(sector, &MET)?; // in the new order
    whose::handed(key, &MET[..count]);
    let known = STARTS_USED.load(Relaxed);
    let beside = BESIDE_USED.load(Relaxed);
    let is_known = |object: u64| {
        let mut all = STARTS[..known].iter().chain(&BESIDE[..beside]).map(Cell::get);
        all.any(|start| start.place == place && start.object == object)
    };
    calls.next();
    let in_it = MET[..count].iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    in_it.for_each(|own| {
        standing::settle(own);
        stock::settle(own);
        built::settle(own);
        worn::settle(own);
    });
    calls.next();
    let works = Works::find();
    let post = pilot::post();
    let mut used = known;
    for runtime in MET[..count].iter().map(Cell::get) {
        let here = object(runtime).filter(|&own| pilot::has_posts(own));
        let Some((own, object)) =
            here.zip(leave::key_with_drones(runtime)).filter(|&(_, object)| !is_known(object))
        else {
            continue;
        };
        for (at, person) in pilot::posts(own) {
            let is_pilot = pilot::is_ship(own) && Some(at) == post;
            let work = || word_of(at_posts::came(own, person, &works));
            let work = if is_pilot { Some(PILOT) } else { work() };
            if let Some(script) = work.filter(|&script| script != NO_WORK) {
                STARTS.get(used)?.set(Start { place, object, post: at, script });
                used += 1;
            }
        }
    }
    calls.next();
    // X4 lists the objects in the order they came in here.
    let new = slice_mut(STARTS[known..used].as_ptr().cast::<Start>().cast_mut(), used - known);
    new.sort_unstable_by_key(|start| (start.object, start.post));
    // What it tells the autopilots is each PC's own, and no turn follows.
    hushed::ending(|| {
        for start in new.iter() {
            let person = leave::here(start.object).and_then(|own| pilot::at_post(own, start.post))?;
            draw(4, start.object);
            trade::ending(person, false, || pilot::stop(person));
        }
        calls.next();
        // Nobody hears it: who is told of a sector that is everybody's was never told of this.
        local::written(true);
        let goes_on = granted::goes_on(key, step, flies::has_flown(place));
        ties::test_stores(&MET[..count], 1);
        books::close_late(&MET[..count], key, &goes_on, step == granted::Step::Opens);
        // In one that opens and has flown they are as every PC made them when it was handed over.
        if step != granted::Step::Opens || !flies::has_flown(place) {
            ties::as_told(&MET[..count], key);
        }
        ties::test_stores(&MET[..count], 2);
        granted::give(key, step, &goes_on);
        dock_notes::anew(key);
        local::written(false);
        if step == granted::Step::Opens {
            dock_watch::opens(key, &MET[..count]);
        }
        Some(())
    })?;
    calls.next();
    // Behind all that ends here: a script that is stopped raises the end of its ship's flight again.
    let ships = MET[..count].iter().filter_map(|own| object(own.get())).filter(|&own| pilot::is_ship(own));
    ships.for_each(|ship| {
        hushed::flight(ship);
        hushed::orders(ship);
        takers::anew(ship);
    });
    calls.next();
    zones::handed(&MET[..count], step == granted::Step::Opens);
    if step == granted::Step::Opens {
        zones::opens(&MET[..count]);
    }
    calls.next();
    if !hurries() {
        exhaust::handed(sector); // before X4 looks at all of it
    }
    calls.next();
    attention::looks_anew(&MET[..count]);
    calls.next();
    bodied::begins(leave::runtime_of(key)); // behind that
    calls.next();
    trade::air::lands(Some(key));
    traffic::handed(&MET[..count], !hurries());
    if !hurries() {
        returning::handed(&MET[..count]); // behind the ends of the traffic
    }
    calls.next();
    radars::handed(place, leave::here(key)?, &MET[..count]);
    calls.next();
    if step == granted::Step::Opens {
        knew::opens(place, &MET[..count]);
        published::opens(leave::here(key)?, &MET[..count]);
    }
    calls.next();
    banks::handed(leave::here(key)?, &MET[..count]);
    dock_pairs::go(&MET[..count], step == granted::Step::Opens); // behind the end of the scripts
    home_hears::go(&MET[..count]); // so is this
    if step == granted::Step::Opens {
        passes::opens(key);
        minds::opens(&MET[..count]);
    }
    calls.next();
    list_missiles::go(&MET[..count]); // before the last turn is written
    missiles::handed(&MET[..count]);
    spaces::handed(&MET[..count]);
    calls.next();
    let is_in_it = |id: u64| MET[..count].iter().any(|own| own.get() == id);
    hushed::count_waiting(|id| Some(id).filter(|&id| is_in_it(id)).and_then(leave::key_with_drones));
    CAME.fetch_add((used - known) as u64, Relaxed);
    set_beside(known, used);
    calls.next();
    Some(count)
}

/// Those of `STARTS` from `known` to `used` came into a sector. Whoever has a number of this PC's own waits beside the list.
fn set_beside(known: usize, used: usize) {
    let mut left = known;
    let mut beside = BESIDE_USED.load(Relaxed);
    for start in STARTS[known..used].iter().map(Cell::get) {
        let is_own = leave::only_here(leave::runtime_of(start.object));
        if is_own && same_places::goes_beside(beside) {
            BESIDE[beside].set(start);
            beside += 1;
        } else {
            STARTS[left].set(start);
            left += 1;
        }
    }
    STARTS_USED.store(left, Relaxed);
    BESIDE_USED.store(beside, Relaxed);
}

/// The sectors of a cluster that are nobody's have an owner from now on, the slot told.
fn taken(numbers: &Numbers) -> Option<()> {
    let [cluster, slot, ..] = *numbers;
    let slot = u32::try_from(slot).ok().filter(|&slot| slot != 0)?;
    if slot == view_points::local_slot_now() {
        members(&PLAN, cluster).for_each(|place| COMING[place].store(false, Relaxed));
    }
    // It was told when nobody was near. Who flies there is seen long before; a teleport may come while it is on its way.
    let is_due = |place: usize| DUE[place].get().is_some_and(|due| due != Due::Anyone && due.leaves(slot));
    let comes = |(own, home)| PLAN.cluster(home) == cluster && near::is_anothers(PLAN.rule(), slot, own);
    let is_awaited = members(&PLAN, cluster).any(is_due) || homes(gate::tick()).any(comes);
    if is_closed() || is_awaited {
        STALE.fetch_add(1, Relaxed);
        return Some(());
    }
    // What a player is alone near is theirs. What nobody is near goes to none whose line does not carry it.
    let is_alone = members(&PLAN, cluster).any(|place| DUE[place].get() == Some(Due::Slot(slot)));
    if !is_alone && slow_lines::refuses(slot) {
        return Some(());
    }
    let before = TAKEN.load(Relaxed);
    for place in members(&PLAN, cluster) {
        if let Some((key, 0)) = PLAN.named(place) {
            let mut calls = every_step::TAKEN.begin();
            if let Some(sector) = leave::here(key) {
                trade::freights::closes(sector);
                unnamed::closes(sector);
            }
            calls.next();
            afoot::gets_owner(key);
            fronts::taken(key);
            PLAN.give(place, slot);
            to_and_fro::given(place, FREE_SINCE[place].load(Relaxed), gate::tick());
            turns::begins(place);
            calls.next();
            told::begin(key);
            calls.next();
            TAKEN.fetch_add(1, Relaxed);
        }
    }
    VOID.fetch_add((TAKEN.load(Relaxed) == before).into(), Relaxed);
    let mut calls = every_step::TAKEN.begin();
    calls.go_to(every_step::WINGS);
    members(&PLAN, cluster).filter_map(|place| PLAN.named(place)).for_each(|(key, _)| wings::closes(key));
    calls.next();
    Some(())
}

/// `what` runs between two steps, on every PC alike: X4's functions as they are, and X4's random word is back after it.
pub(super) fn between_steps(what: impl FnOnce()) {
    let block = tls::x4_block();
    if block.is_null() {
        return;
    }
    let word = block.offset(thread_state::RNG_STATE);
    let before = word.load_plain::<u64>();
    leave::as_is(true);
    x4::guard::finally(what, || {
        word.store_plain::<u64>(before);
        leave::as_is(false);
    });
}

/// Every PC in the same step, for the sectors at `places` that nobody owns (`at_posts`): whoever holds a post there and has no script
/// waits with all others who are to begin one, if this `mends`: those of `whom`. `is_test`: some lose theirs first, no pilots.
pub(super) fn begins_idle(places: core::ops::Range<usize>, whom: Whom, is_test: bool, mends: bool) {
    let (works, pilots_post) = (Works::find(), pilot::post());
    let is_pilots = |own: Address, post: u32| pilot::is_ship(own) && Some(post) == pilots_post;
    let are_pilots = whom == Whom::Pilots;
    for place in places {
        let Some((key, 0)) = PLAN.named(place) else { continue };
        let Some(count) = leave::here(key).and_then(|sector| pieces::under(sector, &MET)) else {
            LOST.fetch_add(1, Relaxed);
            continue;
        };
        let known = STARTS_USED.load(Relaxed);
        if is_test && !are_pilots {
            let loses = list_at_posts(place, count, known, |own, object, post, _| {
                (!is_pilots(own, post) && at_posts::is_tests(object, post)).then_some(NO_WORK)
            });
            between_steps(|| {
                for start in STARTS[known..loses].iter().map(Cell::get) {
                    let person = leave::here(start.object).and_then(|own| pilot::at_post(own, start.post));
                    if let Some(person) = person {
                        draw(6, start.object);
                        hushed::ending(|| trade::ending(person, false, || pilot::stop(person)));
                    }
                }
            });
        }
        if mends {
            let used = list_at_posts(place, count, known, |own, object, post, person| {
                if is_pilots(own, post) != are_pilots || works.of(person) != Work::None {
                    return None;
                }
                if are_pilots {
                    let begins = !borders::is_flown(own) && !pilot::is_smallest(own);
                    return begins.then(|| {
                        at_posts::found_pilot();
                        PILOT
                    });
                }
                let script = pilot::due(own, person, &works);
                at_posts::found(object, post, script.is_some());
                script
            });
            STARTS_USED.store(used, Relaxed);
        }
    }
}

/// Of the first `count` objects of `MET`, which lie in the sector at `place`: whoever at a post is to begin a script by `which`, asked
/// with the object, its key, the post and the person, into `STARTS` from `known` on, in one order on every PC. Where they end there.
fn list_at_posts(
    place: usize,
    count: usize,
    known: usize,
    which: impl Fn(Address, u64, u32, Address) -> Option<u32>,
) -> usize {
    let mut used = known;
    for runtime in MET[..count].iter().map(Cell::get) {
        let here = object(runtime).filter(|&own| pilot::has_posts(own));
        let Some((own, object)) = here.zip(leave::key_with_drones(runtime)) else { continue };
        for (post, person) in pilot::posts(own) {
            let Some(script) = which(own, object, post, person) else { continue };
            let Some(to) = STARTS.get(used) else {
                LOST.fetch_add(1, Relaxed);
                continue;
            };
            to.set(Start { place, object, post, script });
            used += 1;
        }
    }
    // X4 lists the objects in the order they came in here.
    let new = slice_mut(STARTS[known..used].as_ptr().cast::<Start>().cast_mut(), used - known);
    new.sort_unstable_by_key(|start| (start.object, start.post));
    used
}

/// Every PC after every step: the next people of the sectors that are nobody's now begin their scripts.
fn start_some() {
    let [used, beside] = [STARTS_USED.load(Relaxed), BESIDE_USED.load(Relaxed)];
    same_places::note(gate::tick(), used);
    if used + beside == 0 {
        return;
    }
    let from = os::performance_counter();
    between_steps(|| {
        let works = Works::find();
        // Nor does anybody begin before X4 has looked how near a player is to them: their scripts go by it.
        let waits = |start: &Start| {
            PLAN.named(start.place).is_some_and(|(key, slot)| slot != 0 || just_open::waits(key))
        };
        let begins = |start: &Start| {
            draw(5, start.object);
            begin(start, &works);
        };
        let left = same_places::begin_first(&STARTS[..used], starts_each(used), waits, begins);
        STARTS_USED.store(left, Relaxed);
        let left = same_places::begin_first(&BESIDE[..beside], beside, waits, begins);
        BESIDE_USED.store(left, Relaxed);
    });
    STARTS_US.fetch_max(us_since(from), Relaxed);
}

/// Everybody who waits begins now, whoever has their sector: nobody plays on behind this (`last_save`). How many places there were.
pub(super) fn all_begin() -> usize {
    let [used, beside] = [STARTS_USED.load(Relaxed), BESIDE_USED.load(Relaxed)];
    let mut begun = 0;
    if used + beside > 0 {
        between_steps(|| {
            let works = Works::find();
            for start in STARTS[..used].iter().chain(&BESIDE[..beside]).map(Cell::get) {
                draw(5, start.object);
                begin(&start, &works);
            }
            STARTS_USED.store(0, Relaxed);
            BESIDE_USED.store(0, Relaxed);
            begun = used + beside;
        });
    }
    begun
}

/// Somebody who does `script` is to begin aboard a ship a player flies (`is_flown`) or does not: not the pilot of its crew.
pub(super) const fn is_theirs_to_begin(script: u32, is_flown: bool) -> bool {
    script != PILOT || !is_flown
}

/// The person of `start` begins. X4 starts nobody who has a script, so one it began by itself since ends first.
/// While a player sits at the controls the pilot of the crew has no script: X4's own ends them when he leaves the chair to the
/// player and starts them when he is back in it (READING; for players 2 and up `players/slots/pilot_helm` sends the same
/// signals). Begun here he took up the ship's first order under the player's hands. MEASURED (docks17-own2, docks17-start2):
/// player 2 lay in a dock, their friend came, and behind the opening the ship undocked by itself and went for a dock again, for
/// an order of long ago; in docks17-own2 it lay in the dock on one PC in the end and hung outside on the other. Who sits at the
/// controls is asked in the step the pilot would begin in, and is the same on every PC, as at a crossing (`pilot::Pilots`).
fn begin(start: &Start, works: &Works) {
    if start.object == 0 {
        return; // an empty place
    }
    let ship = leave::here(start.object);
    if !is_theirs_to_begin(start.script, ship.is_some_and(borders::is_flown)) {
        FLOWN.fetch_add(1, Relaxed);
        return;
    }
    let person = ship.and_then(|own| pilot::at_post(own, start.post));
    let is_drones = person.is_some() && leave::only_here(leave::runtime_of(start.object));
    DRONES.fetch_add(is_drones.into(), Relaxed);
    let begun = person.is_some_and(|person| {
        if works.of(person) != Work::None {
            EARLY.fetch_add(1, Relaxed);
            local::luck_kept(|| hushed::ending(|| trade::ending(person, false, || pilot::stop(person))));
        }
        match start.script {
            PILOT => {
                if let Some(ship) = ship {
                    unattended::pilot_begins(gate::tick(), ship, start.object);
                }
                pilot::start(person);
                true
            }
            NO_WORK => true,
            script => pilot::start_script(person, script),
        }
    });
    (if begun { &STARTED } else { &MISSING }).fetch_add(1, Relaxed);
}

/// The part of the `PERF_LATEST` row: the owner's own.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_tr_behind", WENT_BEHIND.load(Relaxed));
    row.u64("sown_tr_clock_on", CLOCK_ON.load(Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_tr_flown", FLOWN.load(Relaxed));
    row.u64("sown_tr_no_drones", leave::no_drones());
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    if !PLAN.is_far() {
        return;
    }
    let nobodys = (0..PLAN.count()).filter(|&place| PLAN.named(place).is_some_and(|(_, slot)| slot == 0));
    row.u64("sown_tr_nobodys", nobodys.count() as u64);
    row.u64("sown_tr_handed", HANDED.load(Relaxed));
    row.u64("sown_tr_after", AFTER.load(Relaxed));
    row.u64("sown_tr_over", OVER.load(Relaxed));
    row.u64("sown_tr_kept", KEPT.load(Relaxed));
    row.u64("sown_tr_left", LEFT.load(Relaxed));
    row.u64("sown_tr_taken", TAKEN.load(Relaxed));
    row.uint("sown_tr_joined", JOINED.load(Relaxed));
    row.u64("sown_tr_whole", WHOLE_SINCE.load(Relaxed));
    row.u64("sown_tr_stale", STALE.load(Relaxed));
    row.u64("sown_tr_renewed", RENEWED.load(Relaxed));
    row.u64("sown_tr_started", STARTED.load(Relaxed));
    row.u64("sown_tr_waiting", STARTS_USED.load(Relaxed) as u64);
    row.u64("sown_tr_came", CAME.load(Relaxed));
    row.u64("sown_tr_drones", DRONES.load(Relaxed));
    row.u64("sown_tr_early", EARLY.load(Relaxed));
    row.u64("sown_tr_others", OTHERS.load(Relaxed));
    row.u64("sown_tr_missing", MISSING.load(Relaxed));
    row.u64("sown_tr_wheels", WHEELS.load(Relaxed));
    row.u64("sown_tr_inside", INSIDE.load(Relaxed));
    row.u64("sown_tr_longest", LONGEST.load(Relaxed));
    row.u64("sown_tr_stood", STOOD.load(Relaxed));
    row.u64("sown_tr_bytes", BYTES.load(Relaxed));
    row.u64("sown_tr_look_us", LOOK_US.load(Relaxed));
    row.u64("sown_tr_write_us", WRITE_US.load(Relaxed));
    row.u64("sown_tr_people_us", PEOPLE_US.load(Relaxed));
    row.u64("sown_tr_handed_us", HANDED_US.load(Relaxed));
    row.u64("sown_tr_starts_us", STARTS_US.load(Relaxed));
    row.u64("sown_tr_lost", LOST.load(Relaxed));
    back::fields(row);
}

/// That part of the PERF_HANDS row: each PC's own, the goal is 0.
pub(super) fn lacks_fields(row: &mut Row<'_>) {
    row.u64("sown_tr_lacks", LACKS.load(Relaxed));
    row.hex_u64("sown_tr_lacks_last", LAST_LACK.load(Relaxed));
}

/// That part of the PERF_MORE row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_tr_whole_in", CLOSES_FOR.load(Relaxed));
    row.u64("sown_tr_void", VOID.load(Relaxed));
    row.u64("sown_tr_hurried", HURRIED.load(Relaxed));
    row.u64("sown_tr_listed_anew", ANEW.load(Relaxed));
    row.u64("sown_tr_notes_untold", NOTES_UNTOLD.load(Relaxed));
    row.u64("sown_tr_crossed", CROSSED.load(Relaxed));
    row.hex_u64("sown_tr_crossed_sum", CROSSED_SUM.load(Relaxed));
}
