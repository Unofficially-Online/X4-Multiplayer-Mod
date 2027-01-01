//! AN AUTOSAVE IS DUE, AND NO SECTOR GOES HOME FOR IT. A save is one PC's world, and everybody who goes on from it loads that
//! one: so it need not be the same on two PCs, it only has to be whole. What a PC lacks of a sector another one works out is
//! little: what the pilots are ordered to do, what everybody at a post does and keeps in mind, and what ships and stations
//! have for their weapons. All else comes with the sector's turns. Before this every sector was handed over for an autosave,
//! and some 3,000 steps went by until all had owners again (READING; no game had an autosave with owners by then).
//! So there is a round. From its first step on each PC tells that once of every sector it had then, right behind the
//! sector's next turn, so that it fits what the turn told: some people a record (`records::SAVED`). In the record's step the
//! other PCs put it into their copies. The owner does nothing: its ships fly on, and no player's place stands still.
//! In a copy, for each ship, in this order:
//! - The pilot's scripts end, as at a crossing (`resumes`). A copy's stand still, and an order a script stands in can not be
//!   taken away. What that would do to anybody else is not done.
//! - The orders are made anew as the owner wrote them (`orders::copy`). One the owner's scripts gave gets a number of this
//!   PC's own. A deal whose goods have come stays: its owner ends it on every PC.
//! - The ship leaves its formation, for its pilot begins anew. The next turn tells the formation again.
//! - The pilot begins. The script stands still like all of the sector here, and starts in whoever loads the save (`unbegun`).
//!   But not one who has none here and none at the owner: he is on his way to his seat, and when he takes it X4 starts him on
//!   every PC, with two numbers all PCs share, unless he has a script already. MEASURED (join50f-friend-r1, 4,637, both logs and
//!   both saves): a destroyer was finished in a yard while a save was due, X4 started its pilot on the owner's PC and not on the
//!   other one, whose save had that script already, and all numbers behind it were other ones. So the owner tells whose pilot has
//!   none (`write_unseated`). `sown_sa_unseated` counts those left so, `sown_sa_lacked` those begun as the owner's has a script
//!   and this PC's had none: each PC's own.
//! Whoever is at another post and does here what they do at the owner keeps the script, and only what they keep in mind is
//! set: X4 does not begin these scripts a second time by itself. With the last record of a sector nobody waits for a dock in
//! it, for every pilot asks anew.
//! NO SECTOR IS WAITED FOR LONGER THAN `PATIENCE`. In a big save the line is full and a sector has its turn every some thousand
//! steps (MEASURED, s88-save: some 40 turns in 900 steps for 141 sectors, and the round was not through after 6,000). So a round
//! that is not through by then goes on as a hurried one, on every PC in the same step (`is_too_long`), and what is left is told
//! at once: the ships of such a sector are saved where its last turn had them.
//! A RESYNC CAN GO THE SAME WAY, HURRIED (`is_hurried`; so far only by the host's word, `native_gate_sector_saves='round'`):
//! no sector waits for its turn, all of them are told one after the other as fast as the line takes them. Where a ship is and
//! what is left of it is then as old as its sector's last turn, half a minute at most, and all else is of now: what is made,
//! dies, crosses or changes hands is told at once anyway. Today all sectors go home for it, some 130 steps of 0.2 s in which
//! nothing goes on (MEASURED, three games of 0485: 24 to 29 s). FORECAST for this way: 60 to 100 ordinary steps.
//! NOBODY HEARS ANY OF IT: numbers, X4's random word, what all PCs count alike and what is raised stay as they were
//! (`local::by_some`, `leave::as_owner`), for it is done on some PCs and not on the owner's.
//! A SHIP THAT GOT AN ORDER BEHIND THE STEP IT WAS WRITTEN IN, from a player or a mission, or whose orders one of them called
//! off, is left as it is, and its owner tells it once more; so is one that went from a sector not told yet to one that was.
//! A PC that has told all of its own says so, twice, as before a resync's save (`settled`): then the save is made. Somebody
//! who joins, or a resync, ends the round, and the sectors go home as ever.
//! A SECTOR THAT IS HANDED OVER MEANWHILE, as it is every few minutes for a player who flies: from the first record of its
//! people to its opening none of them has a script on any PC, and who is to begin again no save says. So the save waits until
//! everybody has begun (`travel::is_whole`); and from the step in which every PC has said the first word no owner ends the
//! people of another sector until the save is made (`holds`), but for one a player waits for, as long as its PC has not said
//! the second word. It says that when it hands over no sector whose people it has ended (`travel::ends_people`), and none is waited
//! for; whoever begins to wait behind that word has all words said anew (`takes_back`, `waits_first`, row 624). What was told
//! grows old: a save that comes later has it told anew (`ticklog.sectors_ready`, native_gate_probe.lua).
//! WHAT A MISSION'S SCRIPT HEARD AND COULD NOT ANSWER YET is in no save: when its condition looks into a sector with an owner
//! it waits for that sector's turn (`looks`), one to two minutes by the rule `far`, and X4 keeps no event for later. So while a
//! save is due the owners answer such conditions by themselves (`truths`), 7 to 18 steps each, as by `near`. Those of the last
//! steps before the save are lost to whoever goes on from it: `sown_sa_unheard` counts them, the same on every PC. So are events
//! an owner has told whose record is not there yet; nobody counts these.
//! `sown_sa_records` and `sown_sa_sum` are the same on every PC: they say that the round was heard by all.
//! Not covered: a deal that is just ending is saved without its order; a script X4 did not start by itself stays as the copy
//! has it; somebody at another post whom X4 starts while the record is on its way has no script here then;
//! an order that is called off while its ship's record is on its way is in the save again; a ship a player flies
//! keeps its old orders in the copies (by the rule `far` there is none in a sector with an owner; by `near` one whose captain
//! flies while its player walks about is told like any other, by that player's PC); so does one that was given an order behind
//! the step it was written in and had done with it before the record's: its copy calls that newer and its owner no longer
//! (`sown_sa_newer` here, `sown_sa_again` 0 there). And a player who leaves in the 30 steps before the save: the people of
//! their sectors begin anew some steps later (`sown_sa_idle` counts them).
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::thread_state;
use x4::{Address, Cell, Row, gate, lockstep, os, tls};

use super::again::Line;
use super::events::{count, uncounted};
use super::near::Rule;
use super::pilot::{self, Work, Works};
use super::plan::NAMED_MAX;
use super::records::{self, Numbers};
use super::settled::Words;
use super::travel::{self, MET, OBJECTS};
use super::values::Reader;
use super::{
    PLAN, boards, books, borders, hushed, jumps, leave, local, orders, owner_now, pieces, resumes, sent_out,
    stores, trade, waits_first, wings,
};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// People told in one record, at most, but all of one ship or station, and the same when it hurries;
const PEOPLE_EACH: [usize; 2] = [32, 256];
/// and objects.
const OBJECTS_EACH: [usize; 2] = [1024, 8192];
/// Steps after which a round that is not through hurries.
const PATIENCE: u64 = 600;
/// Microseconds in which more records are written in one step when it hurries.
const HURRIED_US: u64 = 6_000;
/// So many records stay free for all else.
const SPARE: usize = records::ROOM / 4;
/// Ships that wait to be told by themselves, at most.
const SHIPS: usize = 1024;
/// Where a record says the step behind which its piece was written.
const WRITTEN: usize = 3;
/// `pieces::MORE` of the last record of a sector.
const LAST: u64 = 1;
/// The same of a record with no piece: the words about the step in the place of its sector hold somebody up (`waits_first`).
const TAKES_BACK: u64 = 1;
/// No sector.
const NO_PLACE: usize = usize::MAX;
/// The random word's domain, "X4LSAVES".
const DOMAIN: u64 = 0x5834_4c53_4156_4553;

/// What this PC has to tell in a round.
pub(super) struct Round<const N: usize> {
    /// The sectors, by their places in the plan, whose next turn has not gone yet,
    due: [AtomicBool; N],
    /// those whose turn has, in that order,
    line: Line<N>,
    /// and the one that is told now.
    now: AtomicUsize,
}

impl<const N: usize> Round<N> {
    /// Nothing.
    pub(super) const fn new() -> Self {
        Self {
            due: [const { AtomicBool::new(false) }; N],
            line: Line::new(),
            now: AtomicUsize::new(NO_PLACE),
        }
    }

    /// From now on the sectors `is_own` says yes to are to be told, and no other: each behind its turn, or `at_once`.
    pub(super) fn begin(&self, at_once: bool, is_own: impl Fn(usize) -> bool) {
        self.due.iter().enumerate().for_each(|(place, due)| due.store(is_own(place), Relaxed));
        self.line.clear();
        self.now.store(NO_PLACE, Relaxed);
        if at_once {
            self.waits_no_longer();
        }
    }

    /// Those that wait for their turn still are told without it.
    pub(super) fn waits_no_longer(&self) {
        (0..N).for_each(|place| _ = self.has_turned(place));
    }

    /// The turn of the sector at `place` has gone. True: it comes behind the others now.
    pub(super) fn has_turned(&self, place: usize) -> bool {
        self.due.get(place).is_some_and(|due| due.swap(false, Relaxed))
            && self.line.add(place, &[0], |_| false)
    }

    /// Whether the sector at `place` waits for its turn still.
    pub(super) fn waits(&self, place: usize) -> bool {
        self.due.get(place).is_some_and(|due| due.load(Relaxed))
    }

    /// Those `is_own` says no to have another owner since, or none: they need not be told.
    pub(super) fn keep(&self, is_own: impl Fn(usize) -> bool) {
        let others = self.due.iter().enumerate().filter(|&(place, due)| due.load(Relaxed) && !is_own(place));
        others.for_each(|(_, due)| due.store(false, Relaxed));
    }

    /// The sector that is told now, if need be the next in line. None: nobody waits.
    pub(super) fn now(&self) -> Option<usize> {
        if self.now.load(Relaxed) == NO_PLACE {
            self.now.store(self.line.first()?.place, Relaxed);
            self.line.drop_first();
        }
        Some(self.now.load(Relaxed))
    }

    /// The sector that is told now is through.
    pub(super) fn is_told(&self) {
        self.now.store(NO_PLACE, Relaxed);
    }

    /// Nothing is left to tell.
    pub(super) fn is_through(&self) -> bool {
        self.now.load(Relaxed) == NO_PLACE
            && self.line.first().is_none()
            && !self.due.iter().any(|due| due.load(Relaxed))
    }
}

/// The step the round began in; 0: there is none. The same on every PC.
static SINCE: AtomicU64 = AtomicU64::new(0);
/// It hurries: a resync waits for it. The same on every PC.
static HURRIES: AtomicBool = AtomicBool::new(false);
/// This PC's part of it.
static ROUND: Round<NAMED_MAX> = Round::new();
/// The keys of the ships it tells by themselves.
static ALONE: Line<SHIPS> = Line::new();
/// The runtime IDs of what is in the sector that is told now,
static LIST: [Cell<u64>; OBJECTS] = [const { Cell::new(0) }; OBJECTS];
/// how many they are, 0: they are not listed yet, and how many of them are told.
static LISTED: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// Who has told all.
static WORDS: Words = Words::new();
/// The sectors went home meanwhile, for somebody who joins: afterwards the round begins anew. The same on every PC.
static BROKEN: AtomicBool = AtomicBool::new(false);

/// Rounds, records and one number of all of them: the same on every PC.
static ROUNDS: AtomicU64 = AtomicU64::new(0);
/// See `ROUNDS`.
static RECORDS: AtomicU64 = AtomicU64::new(0);
/// See `ROUNDS`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The steps the last round took until all had told all. The same on every PC.
static TOOK: AtomicU64 = AtomicU64::new(0);
/// Ships whose orders were made anew in this PC's copies: each PC's own number, as all that follow.
static PUT: AtomicU64 = AtomicU64::new(0);
/// People at other posts who were set so,
static POSTS: AtomicU64 = AtomicU64::new(0);
/// and those of them who began another script than the copy had.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// Told ships and people that are not here, or in another sector by now.
static ABSENT: AtomicU64 = AtomicU64::new(0);
/// Ships left as they are, for they have got an order since,
static NEWER: AtomicU64 = AtomicU64::new(0);
/// or a player flies them, or one is aboard who is not the teller.
static PLAYERS: AtomicU64 = AtomicU64::new(0);
/// Ships this PC told by themselves.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Records of a sector that had another owner by then, on every PC the same.
static STALE: AtomicU64 = AtomicU64::new(0);
/// What could not be told, read or made: the save has something old there. The goal is 0.
static MISSED: AtomicU64 = AtomicU64::new(0);
/// Pilots on the way to their seats, without a script here and at the owner: they got none.
static UNSEATED: AtomicU64 = AtomicU64::new(0);
/// Pilots who had none here, and began for the owner's has one.
static LACKED: AtomicU64 = AtomicU64::new(0);
/// Orders left out, for this PC has not heard of their deal yet: the save lacks them. The goal is 0.
static EARLY: AtomicU64 = AtomicU64::new(0);
/// The round a save has waited in for people who had yet to begin,
static WAITED_IN: AtomicU64 = AtomicU64::new(0);
/// and how many rounds there were like it. The same on every PC.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// People who had no script when a save was made. The goal is 0, the same on every PC.
static IDLE: AtomicU64 = AtomicU64::new(0);
/// Rounds that took too long and went on as hurried ones. The same on every PC.
static HASTENED: AtomicU64 = AtomicU64::new(0);
/// Checks for an event that waited when a save was made: it lacks them. The same on every PC.
static UNHEARD: AtomicU64 = AtomicU64::new(0);
/// The steps this PC held its hand-overs back for a save, all together.
static HELD: AtomicU64 = AtomicU64::new(0);
/// Microseconds of the longest time one record took to write, and to do.
static LONGEST_US: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Another session begins.
pub(super) fn forget() {
    begin(0, None);
    [
        &ROUNDS, &RECORDS, &SUM, &TOOK, &PUT, &POSTS, &BEGUN, &ABSENT, &NEWER, &PLAYERS, &AGAIN, &STALE,
        &MISSED, &EARLY, &WAITED_IN, &WAITED, &IDLE, &HASTENED, &UNHEARD, &HELD, &UNSEATED, &LACKED,
    ]
    .into_iter()
    .chain(&LONGEST_US)
    .for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step, behind step `tick`: a save is due and the sectors stay where they are, and whether it hurries;
/// None: it is made, or they go home for it.
pub(super) fn begin(tick: u64, hurries: Option<bool>) {
    let on = hurries.is_some();
    SINCE.store(if on { tick.max(1) } else { 0 }, Relaxed);
    HURRIES.store(hurries == Some(true), Relaxed);
    ROUND.begin(is_hurried(), |place| on && is_own(place));
    ALONE.clear();
    end_sector();
    WORDS.are_about(SINCE.load(Relaxed));
    BROKEN.store(false, Relaxed);
    ROUNDS.fetch_add(on.into(), Relaxed);
}

/// A save waits for a round, as `begin` said. The same on every PC.
pub(super) fn is_on() -> bool {
    SINCE.load(Relaxed) != 0
}

/// And a resync waits for it: this PC's line may be filled.
pub(super) fn is_hurried() -> bool {
    HURRIES.load(Relaxed)
}

/// Behind step `tick` a round that began in step `since` has gone on for too long to wait for anybody's turn.
pub(super) const fn is_too_long(since: u64, tick: u64) -> bool {
    tick.saturating_sub(since) >= PATIENCE
}

/// Everybody `there` (bit slot - 1) has told all of theirs, and it is done. The same on every PC.
pub(super) fn is_done(there: u32) -> bool {
    WORDS.are_said(there)
}

/// Every PC in the same step, when all is told: `yet` people have still to begin their scripts. The save can be made.
pub(super) fn all_have_begun(yet: usize) -> bool {
    if yet > 0 && WAITED_IN.swap(SINCE.load(Relaxed), Relaxed) != SINCE.load(Relaxed) {
        count(&WAITED);
    }
    yet == 0
}

/// Every PC in the same step, right behind a save: so many people had no script in it, and so many events are not answered.
pub(super) fn is_made(idle: usize, unheard: usize) {
    if is_on() {
        IDLE.fetch_add(idle as u64, Relaxed);
        UNHEARD.fetch_add(unheard as u64, Relaxed);
    }
}

/// The owner: a save is near, so it does not end the people of another of its sectors now. `is_awaited`: a player waits for
/// the sector. Somebody plays in the slots `there` (bit slot - 1).
pub(super) fn holds(there: u32, is_awaited: bool) -> bool {
    let is_held = is_on() && !travel::is_closed() && is_near(&WORDS, there, is_awaited);
    HELD.fetch_add(is_held.into(), Relaxed);
    if is_held && is_awaited {
        let tick = gate::tick();
        let word = [0, 0, 0, tick, WORDS.about(), TAKES_BACK, 0, 0];
        waits_first::holds_one(tick, || records::free() > 0 && records::tell(records::SAVED, &word));
    }
    is_held
}

/// See `holds`.
pub(super) fn is_near(words: &Words, there: u32, is_awaited: bool) -> bool {
    words.has_told_all() || !is_awaited && words.rounds(there) > 0
}

/// A PC that has told all may say so. The second time it also says that nobody of its sectors is without a script for a
/// hand-over, as somebody is while it `ends_people`, nor will be: no sector of its own `is_awaited` (`waits_first`).
pub(super) fn may_say(words: &Words, there: u32, ends_people: bool, is_awaited: bool) -> bool {
    words.rounds(there) == 0 || !ends_people && !is_awaited
}

/// Every PC in the step of a record: its teller holds back a sector somebody waits for, by the word it said about `since`. All say
/// theirs anew (`waits_first`).
fn takes_back(since: u64) {
    let [there, yet] = travel::who_has_to_begin();
    if is_on() && !travel::is_closed() && are_in_the_way(&WORDS, [since, there, yet]) {
        WORDS.are_about(gate::tick().max(1));
        waits_first::are_back();
    }
}

/// The `words` are about `since` still, and the save can not be made now: not everybody of those `there` (bit slot - 1) has said the last
/// one, or `yet` people have still to begin their scripts.
pub(super) fn are_in_the_way(words: &Words, [since, there, yet]: [u64; 3]) -> bool {
    words.is_about(since) && !(words.are_said(there as u32) && yet == 0)
}

/// The sector at `place` is this PC's.
fn is_own(place: usize) -> bool {
    let own = view_points::local_slot_now();
    own != 0 && PLAN.named(place).is_some_and(|(_, slot)| slot == own)
}

/// The sector at `place` is this PC's to tell now: with its first people whose scripts end a hand-over begins to tell it, and
/// goes to its end (`may_say`). One that is only to be handed over is still told here, for that may be held back (`holds`).
fn goes_on(place: usize) -> bool {
    is_own(place) && !travel::ends_people_of(place)
}

/// The owner: a turn of its sector at `place` has just gone, what it tells is on its way.
pub(super) fn has_turned(place: usize) {
    if is_on() && goes_on(place) {
        ROUND.has_turned(place);
    }
}

/// The owner, in the step its `ship` goes from one of its sectors to the one with the key `to`: when that one was told already
/// nobody would tell the ship.
pub(super) fn has_moved(ship: u64, to: u64) {
    if is_on() && PLAN.place_of(to).is_some_and(|place| !ROUND.waits(place)) {
        tell_alone(ship);
    }
}

/// The owner tells the ship with the key `ship` by itself.
fn tell_alone(ship: u64) {
    if !ALONE.add(0, &[ship], |_| false) {
        count(&MISSED);
    }
}

/// No sector is told now.
fn end_sector() {
    ROUND.is_told();
    LISTED.iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC after step `tick`, behind its turns: tell the next people, and say when all are told. Somebody plays in the slots
/// `there` (bit slot - 1).
pub(super) fn go(tick: u64, there: u32) {
    if !is_on() {
        return;
    }
    if travel::is_closed() {
        ROUND.begin(false, |_| false);
        ALONE.clear();
        BROKEN.store(true, Relaxed);
        return end_sector();
    }
    if BROKEN.load(Relaxed) {
        begin(tick, Some(is_hurried()));
    }
    let was_done = is_done(there);
    ROUND.keep(is_own);
    if !is_hurried() && !was_done && is_too_long(SINCE.load(Relaxed), tick) {
        HURRIES.store(true, Relaxed);
        ROUND.waits_no_longer();
        count(&HASTENED);
    }
    let from = os::performance_counter();
    while records::free() > SPARE && pieces::sectors_have_way() && tell_some(tick) {
        if !is_hurried() || pieces::us_since(from) >= HURRIED_US {
            break;
        }
    }
    let is_through = ROUND.is_through() && ALONE.first().is_none();
    let plays =
        there.checked_shr(view_points::local_slot_now().wrapping_sub(1)).is_some_and(|own| own & 1 == 1);
    let is_awaited = || waits_first::is_on() && travel::awaits_own();
    if is_through && plays && may_say(&WORDS, there, travel::ends_people(), is_awaited()) {
        let word = |since| [0, 0, 0, tick, since, 0, 0, 0];
        WORDS.say(there, |since| records::free() > 0 && records::tell(records::SAVED, &word(since)));
    }
    if !was_done && is_done(there) {
        TOOK.store(tick.saturating_sub(SINCE.load(Relaxed)), Relaxed);
    }
}

/// The owner: the next record, of the sector that is told now, or of a ship by itself. False: there is none.
fn tell_some(tick: u64) -> bool {
    let from = os::performance_counter();
    let Some(place) = ROUND.now() else {
        return tell_ship(tick);
    };
    let key = PLAN.named(place).map(|(key, _)| key).filter(|_| goes_on(place));
    let Some(key) = key else {
        end_sector();
        return true;
    };
    if LISTED[0].load(Relaxed) == 0 {
        match leave::here(key).and_then(|sector| pieces::under(sector, &LIST)) {
            Some(listed @ 1..) => LISTED[0].store(listed, Relaxed),
            _ => {
                count(&MISSED);
                end_sector();
                return true;
            }
        }
    }
    let [listed, told] = [0, 1].map(|at: usize| LISTED[at].load(Relaxed));
    let left = &LIST[told..listed];
    let each = usize::from(is_hurried());
    let some = &left[..travel::some(left, PEOPLE_EACH[each], OBJECTS_EACH[each])];
    let is_last = told + some.len() == listed;
    tell(tick, [key, if is_last { LAST } else { 0 }], some);
    if is_last {
        end_sector();
    } else {
        LISTED[1].store(told + some.len(), Relaxed);
    }
    LONGEST_US[0].fetch_max(pieces::us_since(from), Relaxed);
    true
}

/// The next of the ships that are told by themselves, with all in its docks. False: there is none.
fn tell_ship(tick: u64) -> bool {
    let Some(due) = ALONE.first() else {
        return false;
    };
    ALONE.drop_first();
    let own = leave::here(due.ship).map(|ship| (ship, local::sector_key(ship.value())));
    // One that has left all of this PC's sectors was told by that.
    if let Some((ship, key)) = own.filter(|&(_, key)| PLAN.place_of(key).is_some_and(goes_on)) {
        match pieces::under(ship, &LIST) {
            Some(listed) => tell(tick, [key, 0], &LIST[..listed]),
            None => count(&MISSED),
        }
        count(&AGAIN);
    }
    true
}

/// Tell the objects `some` of the sector `key` as they are behind step `tick`.
fn tell(tick: u64, about: [u64; 2], some: &[Cell<u64>]) {
    let sent = pieces::post(records::SAVED, tick, about, |room| {
        let mut piece = pieces::Writing::bare(room);
        piece.part(|room| write_unseated(room, some))?;
        piece.end(|room| travel::write_people(room, some))
    });
    MISSED.fetch_add(sent.is_none().into(), Relaxed);
}

/// The keys of the ships among the objects `some` whose pilot has no script, into `room`; the bytes, None: there is no room.
fn write_unseated(room: &mut [u8], some: &[Cell<u64>]) -> Option<usize> {
    let works = Works::find();
    let is_unseated = |own: Address| {
        pilot::is_ship(own) && pilot::of(own).is_some_and(|pilot| works.of(pilot) == Work::None)
    };
    let known = some.iter().map(Cell::get);
    let ships = known.filter(|&runtime| travel::object(runtime).is_some_and(is_unseated));
    write_keys(room, ships.filter_map(leave::key_with_drones))
}

/// `keys` into `room`; the bytes, None: there is no room.
pub(super) fn write_keys(room: &mut [u8], keys: impl Iterator<Item = u64>) -> Option<usize> {
    let mut used = 0;
    for key in keys {
        let to = room.get_mut(used..)?.first_chunk_mut()?;
        *to = key.to_le_bytes();
        used += to.len();
    }
    Some(used)
}

/// `key` is one of those `write_keys` wrote.
pub(super) fn has_key(keys: &[u8], key: u64) -> bool {
    keys.chunks_exact(size_of::<u64>()).any(|own| own == key.to_le_bytes())
}

/// Do a record of `slot`: every PC, between two steps.
pub(super) fn record(slot: u32, _: u8, numbers: &Numbers) {
    if names_none(numbers) {
        let since = numbers[pieces::KEY];
        return if numbers[pieces::MORE] == TAKES_BACK { takes_back(since) } else { WORDS.hear(slot, since) };
    }
    count(&RECORDS);
    SUM.store(sum(SUM.load(Relaxed), numbers), Relaxed);
    if owner_now(numbers[pieces::KEY]) != slot {
        return count(&STALE);
    }
    let from = os::performance_counter();
    let is_own = slot == view_points::local_slot_now();
    let done = if is_own { look_back(slot, numbers) } else { copy(slot, numbers) };
    MISSED.fetch_add(done.is_none().into(), Relaxed);
    LONGEST_US[1].fetch_max(pieces::us_since(from), Relaxed);
}

/// It is a PC's word that it has told all, and names no piece.
pub(super) const fn names_none(numbers: &Numbers) -> bool {
    numbers[pieces::BYTES_AT] == 0
}

/// `before` with one record more: what it names, and the step it was written in.
pub(super) const fn sum(before: u64, numbers: &Numbers) -> u64 {
    let [_, bytes, mark, tick, key, more, ..] = *numbers;
    let sum = lockstep::mix(lockstep::mix(before ^ mark) ^ bytes);
    lockstep::mix(lockstep::mix(sum ^ key) ^ (tick << 1 | more & 1))
}

/// The parts of a piece as `tell` writes them: whose pilot has no script (`write_unseated`), and the three of
/// `travel::write_people`, orders, people, what they have for their weapons.
fn parts(piece: &[u8]) -> Option<[&[u8]; 4]> {
    let mut from = Reader(piece);
    let mut part = || {
        let bytes = from.word()? as usize;
        from.bytes(bytes)
    };
    Some([part()?, part()?, part()?, from.0])
}

/// The owner, in the step its record is done: the others have left those as they were that got an order since.
fn look_back(slot: u32, numbers: &Numbers) -> Option<()> {
    let [_, ships, ..] = parts(pieces::fetch(slot, numbers)?)?;
    let is_newer = |&ship: &u64| {
        leave::here(ship).is_some_and(|own| orders::is_ordered_since(own, ship, numbers[WRITTEN]))
    };
    orders::ships(ships).filter(is_newer).for_each(tell_alone);
    Some(())
}

/// Another PC than the owner, in the record's step: its copies are what the owner wrote. None: the record is not whole.
fn copy(slot: u32, numbers: &Numbers) -> Option<()> {
    let [unseated, ships, people, stores] = parts(pieces::fetch(slot, numbers)?)?;
    let key = numbers[pieces::KEY];
    let block = tls::x4_block();
    let sector = leave::here(key).filter(|_| !block.is_null())?;
    let word = block.offset(thread_state::RNG_STATE);
    let draw = |stream: u64, object: u64| {
        word.store_plain::<u64>(lockstep::seed(DOMAIN, gate::tick(), object, stream, 0, 0));
    };
    let is_in = |own: &Address| local::sector_key(own.value()) == key;
    let is_played = (1..=PLAYERS_MAX as u32)
        .any(|slot| view_points::player_ship_addr(slot).is_some_and(|own| is_in(&own)));
    // By `far` a player may be there for the few steps until the sector is handed over: any ship with one aboard stays.
    let their_own = (PLAN.rule() == Some(Rule::Near)).then_some(slot);
    let has_player = |own: Address| {
        let is_left = || borders::is_flown(own) || resumes::is_anothers(jumps::aboard(own), their_own);
        is_played && pilot::is_ship(own) && is_left()
    };
    let mut is_whole = true;
    let mut put_all = || {
        let works = Works::find();
        for ship in orders::ships(ships) {
            let here = leave::here(ship).filter(is_in).and_then(|own| Some((own, pilot::of(own)?)));
            match here {
                None => count(&ABSENT),
                Some((own, _)) if has_player(own) => count(&PLAYERS),
                Some((own, _)) if orders::is_ordered_since(own, ship, numbers[WRITTEN]) => count(&NEWER),
                Some((own, pilot)) => {
                    let begins = begins(has_key(unseated, ship), works.of(pilot));
                    put(ship, own, (pilot, begins), ships, &draw);
                }
            }
        }
        for told in travel::aboard(people) {
            let here = told.person().filter(|&(object, _)| {
                leave::here(object).is_some_and(|own| is_in(&own) && !has_player(own))
            });
            match here {
                None => count(&ABSENT),
                Some((object, person)) => {
                    draw(4, object);
                    set(&told, person, works.of(person));
                }
            }
        }
        is_whole = stores::copy(stores, |own| is_in(&own));
        if numbers[pieces::MORE] == LAST {
            draw(5, key);
            match pieces::under(sector, &MET) {
                Some(count) => books::copy(&MET[..count], key),
                None => count(&MISSED),
            }
        }
    };
    uncounted(boards::counters(), || {
        uncounted(sent_out::counters(), || local::by_some(|| leave::as_owner(false, &mut put_all)));
    });
    is_whole.then_some(())
}

/// The scripts of `person`, a copy, end: nothing is cleaned up by them, and nobody hears of it.
fn ends(person: Address) {
    hushed::ending(|| trade::ending(person, false, || pilot::stop(person)));
}

/// A copy's pilot, who does `work`, begins anew; `is_unseated`: the owner's had no script.
pub(super) fn begins(is_unseated: bool, work: Work) -> bool {
    if work == Work::None {
        count(if is_unseated { &UNSEATED } else { &LACKED });
    }
    !is_unseated || work != Work::None
}

/// The copy `own` of the ship `ship` gets the orders the owner wrote in `told`, and its `pilot` begins with them if he `begins`.
fn put(ship: u64, own: Address, (pilot, begins): (Address, bool), told: &[u8], draw: &impl Fn(u64, u64)) {
    draw(1, ship);
    ends(pilot);
    hushed::flight(own);
    hushed::orders(own);
    draw(2, ship);
    match orders::copy(own, ship, pilot, told) {
        Some(early) => EARLY.fetch_add(early, Relaxed),
        None => MISSED.fetch_add(1, Relaxed),
    };
    // Neither that the old ones were called off nor that the new ones may begin: this PC alone would hear it.
    hushed::orders(own);
    wings::let_go(own);
    draw(3, ship);
    if begins {
        pilot::start(pilot);
    }
    count(&PUT);
}

/// `person`, a copy at another post who does `work`, keeps in mind what was `told`, and does what the owner's does.
fn set(told: &travel::Told<'_>, person: Address, work: Work) {
    let is_set = if told.is_at(work) {
        told.note(person)
    } else {
        ends(person);
        count(&BEGUN);
        told.begin_now(person)
    };
    count(if is_set { &POSTS } else { &MISSED });
}

/// The part of the `PERF_NEAR` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_sa_rounds", ROUNDS.load(Relaxed));
    row.u64("sown_sa_waited", WAITED.load(Relaxed));
    row.u64("sown_sa_idle", IDLE.load(Relaxed));
    row.u64("sown_sa_held", HELD.load(Relaxed));
    row.u64("sown_sa_records", RECORDS.load(Relaxed));
    row.hex64("sown_sa_sum", SUM.load(Relaxed));
    row.u64("sown_sa_took", TOOK.load(Relaxed));
    row.u64("sown_sa_stale", STALE.load(Relaxed));
    row.u64("sown_sa_put", PUT.load(Relaxed));
    row.u64("sown_sa_posts", POSTS.load(Relaxed));
    row.u64("sown_sa_begun", BEGUN.load(Relaxed));
    row.u64("sown_sa_absent", ABSENT.load(Relaxed));
    row.u64("sown_sa_newer", NEWER.load(Relaxed));
    row.u64("sown_sa_player", PLAYERS.load(Relaxed));
    row.u64("sown_sa_again", AGAIN.load(Relaxed));
    row.u64("sown_sa_missed", MISSED.load(Relaxed));
    row.u64("sown_sa_early", EARLY.load(Relaxed));
    row.u64("sown_sa_write_us", LONGEST_US[0].load(Relaxed));
    row.u64("sown_sa_do_us", LONGEST_US[1].load(Relaxed));
}

/// The part of the `PERF_NEAR` row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_sa_unheard", UNHEARD.load(Relaxed));
    row.u64("sown_sa_hastened", HASTENED.load(Relaxed));
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_sa_unseated", UNSEATED.load(Relaxed));
    row.u64("sown_sa_lacked", LACKED.load(Relaxed));
}
