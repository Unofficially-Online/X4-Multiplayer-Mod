//! The carry of a sector without a player, spread over the steps. An owner takes its sectors one after the other. A sector
//! stands still from the step its turn begins. When every record the owner has told by then is done, it reads the sector
//! in portions (session/own_snap/turn.h), writes down what changed since it told last, with what mission scripts are to
//! hear from there, and tells a record. In the record's step the others take that in, and the sector is the same on every
//! PC: then the mission scripts hear, and look, and the sector goes on.
//! In the step a sector gets its first owner all PCs have the same of it. So it stands still until the owner has read its
//! own sums: those are what the others have, and nothing is sent. Of a sector that had an owner before one of the others
//! tells them, when the owner asks. Whether a turn makes a sector the same is looked at in its own step (`checks`).
//! Not seen: what all PCs, or a script an event woke, do to an object of the sector between its reading and the record.
//! The others lose it, and get it back with the next turn.
//! A sector that is handed over (`travel`) goes on for a pass or two (`loose`), has its turn before all others and stands
//! still until it is nobody's. X4's pathing pass leaves its ships alone as long (`paused`); an ordinary turn does not stop
//! the pass, and the ships fly on. An event may still change something on the owner's PC between the reading and the record of
//! a last turn, so the owner takes that one in, too. Nothing mends a sector once it is nobody's. So it goes only when one of the others has
//! shown that it has the same (`checks`): what it has otherwise goes with one turn more, twice at most. When a player waits
//! for the sector one of them says that before the last turn (`awaited`).
//! A sector can go on for most of its turns (`flow`).
//! WHO COMES INTO A SECTOR OF THEIR OWN PC IN THE MIDDLE OF SUCH A TURN DOES NOT WAIT FOR ITS END (row 448). Every turn of a sector
//! somebody plays in goes on, and so does each beside one; a far jump comes from elsewhere. MEASURED (arms554own-0595w13-on):
//! player 1 jumped into 787 in 6,341, the record of its turn came in 6,406, and for these 65 steps, 2.2 s, X4 did nothing with the
//! player's ship: 9 until all PCs had the word that the player is there, 57 behind it (`sown_tu_stood_in`). Two other jumps into
//! it cost a step each. The longest turn of that game stood 109 steps on PC 1 and 229 on PC 2. So from the step of that word on
//! the turn goes on as one the sector flows for (`flows_from_now`): it waits to be read, or what is left of it is read, and its
//! last part says what it was. `sown_tu_flowed`: such turns, this PC's own; above 0 this stands. `X4MP_TURN_FLOWS_ON=0`: as before.
//! Not covered: the last part has gone. Then the sector stands the steps its record takes, for some PC may look into it then, and
//! the steps until that word. `X4MP_TEST_TURN_WAITS=MACRO`, a test's: the turn of the sector of that macro is not read before
//! somebody plays there.
//! A turn can go in parts, so that nothing of it is one go (`parts`).
//! No clock decides a result: how fast an owner reads only says in which step its record comes, and that is one for all.
//! Goal: no step waits for a carry, however many sectors have an owner.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate, guard, lockstep, net, os};

use super::awaited::At;
use super::clock::{Lap, Laps};
use super::flow::{self, FLOWS};
use super::held::{self, Under};
use super::joiners;
use super::looks::{self, Same};
use super::loose::{self, PASSES};
use super::near::{self, Rule};
use super::pieces::{self, us_since};
use super::plan::{self, NAMED_MAX};
use super::proofs::Look;
use super::records::{self, Numbers};
use super::values::Reader;
use super::who_moved::{self, Seen};
use super::{
    Decides, PLAN, absent, after, awaited, bare, bases, bodies_along, builders, carry, checks, comes_off,
    courses, decides, dock_watch, equal, events, every_step, explored, first_answers, first_steps, flies,
    formed, grazes, guided, happened, helm_chairs, hold, in_wait, launched, leave, less, may_decide, mend,
    misfits, missed, missile_bodies, newborn, no_way, octrees, open_zones, opened, owner_now, parts, passes,
    passes_end, played_waits, points, proofs, pursuits, put_stays, quotas, region_things, roads, saves,
    steered, stepped, talk_lines, their_drives, told, trade, travel, undocked, undone, waits, whole_words,
    wings, word_census, zones,
};
use crate::determinism::attention::view_points;
use crate::determinism::creation::world_created::reads_guard;

/// Objects read at once: about half a millisecond.
const PORTION: u32 = 256;
/// Objects looked at at once for a sector's list, when that is not one go.
const LISTED: u32 = 2048;
/// No portion begins once a step has read for this many microseconds.
const BUDGET_US: u64 = 2_500;
/// So many milliseconds instead while a sector of this PC is not read yet, for it stands still until then, and no sector has
/// a turn. Unset: 5; under 3 it is as at any other time. Each PC has its own.
const FIRST_SWITCH: &CStr = c"X4MP_SECTOR_FIRST_MS";
/// So many milliseconds instead while all sectors go at once for a resync (`travel::hurries`), which ends the session. Unset:
/// 150. Each PC has its own. MEASURED in three resyncs with 25: 82 to 111 of their 200 steps read, 3 seconds of work in all,
/// while a step took 110 to 190 milliseconds.
const HURRY_SWITCH: &CStr = c"X4MP_SECTOR_HURRY_MS";
/// Longer than this no step should be held up, by the reading or by a turn that is taken in: goal of 25 Dec.
const LONG_US: u64 = 5_000;
/// What takes long at once, to list a sector's objects and to put what was read together, begins only in a step that has
/// read for less than this many microseconds.
const EARLY_US: u64 = 500;
/// Sums of others' sectors to be told, at most: each sector once.
const ASKED_MAX: usize = NAMED_MAX;
/// Sectors of one PC that stand still at one time, at most: a slow line makes the round longer, not the stop.
const STANDING_MAX: usize = 8;

/// What C does for a turn (session/own_snap/turn.h). A sector is named by its portable key.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Doors {
    /// Begin with a sector, and look at so many of its objects, `u32::MAX`: at all. As `list`.
    begin: extern "C" fn(u64, u32) -> i64,
    /// Look at so many more; 1: all are listed, 0: once more, -1: it can not be read.
    list: extern "C" fn(u32) -> i64,
    /// Read so many of them, after this step, and (1) write down what changed, in parts of so many bytes (0: in one); how
    /// many are left, -1: it failed.
    read: extern "C" fn(u64, u32, i32, u64) -> i64,
    /// All are read: put a portion of what came of it together; 0: once more; else it is ready, and (1) the piece has so many
    /// parts; -1: it failed.
    ready: extern "C" fn(i32) -> i64,
    /// All are read: the next part of the piece for the others; its bytes, -1: no room.
    piece: extern "C" fn(*mut u8, usize) -> i64,
    /// All are read: this PC's sums of them; the bytes, -1: no room.
    sums: extern "C" fn(*mut u8, usize) -> i64,
    /// Another PC has these sums of a sector, whatever was told; -1: they are none.
    know: extern "C" fn(u64, *const u8, usize) -> i64,
    /// Write a piece of a sector into this world, or the part of it with this place, that slot's; 1: others follow. How many
    /// of its objects are not here or otherwise, -1: it is none.
    set: extern "C" fn(u64, *const u8, usize, u32, u32, i32) -> i64,
    /// For the log: a sector's turn ended; its owner's slot, the bytes, the events told and the looks made.
    note: extern "C" fn(u64, u32, u64, u64, u64),
    /// The objects in a sector.
    under: Under,
    /// So many numbers made of what this PC told last of a sector (`checks`).
    pub(super) parts: extern "C" fn(u64, *mut u64),
    /// Read a sector as it is after this step, all at once, for the answer to these numbers; null: for the owner itself.
    /// How many objects it has, -1: it can not be read, and the answer says so.
    pub(super) now: extern "C" fn(u64, u64, *const u64) -> i64,
    /// The answer: the bytes, -1: no room.
    pub(super) answer: extern "C" fn(*mut u8, usize) -> i64,
    /// Another PC's answer about a sector; how many objects the two have otherwise, -1: it is none.
    pub(super) check: extern "C" fn(u64, *const u8, usize) -> i64,
    /// For the log: that slot's answer about a sector was compared.
    pub(super) checked: extern "C" fn(u64, u32),
    /// A look at a sector in portions (`proofs`): begin, and list so many of its objects; `u32::MAX`: all of them. 1: the
    /// list is whole, 0: not yet, -1: it can not be read.
    pub(super) look: extern "C" fn(u64, u32) -> i64,
    /// List so many more.
    pub(super) look_list: extern "C" fn(u32) -> i64,
    /// After this step, read what is in that portion of so many. 0; -1.
    pub(super) look_read: extern "C" fn(u64, u32, u32) -> i64,
    /// All is read. -1: it failed.
    pub(super) look_end: extern "C" fn() -> i64,
    /// The owner: the numbers of what it read of a sector. 0; -1: it read none.
    pub(super) look_tell: extern "C" fn(u64, *mut u64) -> i64,
    /// Another PC: these are the owner's; its `answer` is about them. -1: it read none, and the answer says so.
    pub(super) look_answer: extern "C" fn(u64, *const u64) -> i64,
    /// The owner has taken its own last turn in: the zones there that nobody was told of.
    alone: Under,
    /// The others have that object of the owner's sector; 0: it was not told yet.
    has: extern "C" fn(u64, u64) -> i32,
    /// Make the zone with that key at once in that sector, at these three numbers, unless it is here. 0: it is not here then.
    zone: extern "C" fn(u64, u64, *const f32) -> i32,
    /// For a test: every word of the things under those with these keys, so many, and of these players, so many, goes into the file
    /// with that number, as it is after this step, so many blocks deep (session/own_snap/words_of.h). Its bytes; 0: none.
    words: extern "C" fn(*const u64, usize, *const u64, usize, u64, u32, u32) -> i64,
    /// The first step in which the relay found two PCs otherwise, 0: none. Each PC hears of it in a step of its own.
    unlike: extern "C" fn() -> u64,
    /// What is left of the sector that is read is read while the frame waits (`in_wait`): what waits for its ships is carried
    /// out now, and of so many of its objects the sums are kept as they are after this step. How many these are; -1: it failed.
    pub(super) leave: extern "C" fn(u64, u32) -> i64,
    /// What was read since is compared with these. How many are otherwise, -1: none are kept; into three numbers how many were
    /// compared, the key of the first that is otherwise, and what of it.
    pub(super) same: extern "C" fn(*mut u64) -> i64,
}

/// See `Doors`.
static DOORS: Cell<Option<Doors>> = Cell::new(None);
/// Steps in which an owner takes each of its sectors once; 0: every carry is in one stop.
static EVERY: AtomicU64 = AtomicU64::new(0);
/// The slots somebody plays in, bit slot - 1.
static THERE: AtomicU32 = AtomicU32::new(0);

/// What is read now.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    /// Nothing.
    None,
    /// The own sector with this place in the plan, for all others.
    Turn(usize),
    /// The same while it goes on, before it is handed over,
    Loose(usize),
    /// and for its turn.
    Flow(usize),
    /// This PC's sums of another's sector, for its owner.
    Sums(u64),
    /// The own sector with this place in the plan, for this PC alone: it has just become its own.
    Own(usize),
}

/// `pieces::MORE` of a sector's piece that was read while it went on.
pub(super) const LOOSE: u64 = 1;
/// Of a turn before a hand-over behind which nobody proves anything (`proofs::LAST`: somebody does).
const CLOSING: u64 = 5;

impl Job {
    /// What is read is told to the others.
    const fn is_told(self) -> bool {
        matches!(self, Self::Turn(_) | Self::Loose(_) | Self::Flow(_))
    }
}

/// How far it is.
#[derive(Clone, Copy)]
enum Far {
    /// The sector's objects are listed,
    Lists,
    /// then read,
    Reads,
    /// then what came of it is put together: only when that is not one go (`parts`).
    Puts,
    /// It goes, in this many parts of which so many have gone.
    Goes(u64, u64),
}

/// See `Job`.
static JOB: Cell<Job> = Cell::new(Job::None);
/// See `Far`.
static JOB_FAR: Cell<Far> = Cell::new(Far::Lists);
/// See `FIRST_SWITCH`.
static FIRST_MS: AtomicU64 = AtomicU64::new(0);
/// See `HURRY_SWITCH`.
static HURRY_MS: AtomicU64 = AtomicU64::new(0);
/// The objects the job has still to read; `u64::MAX`: its list is not made yet.
static LEFT: AtomicU64 = AtomicU64::new(u64::MAX);
/// Others' sectors whose sums they want.
static ASKED: [Cell<u64>; ASKED_MAX] = [const { Cell::new(0) }; ASKED_MAX];
/// What the owner knows of what the others have of each sector of the plan.
static KNOWN: [AtomicU32; NAMED_MAX] = [const { AtomicU32::new(NOTHING) }; NAMED_MAX];
/// Nothing yet, and nobody had it before: what they have is what this PC has, until it moves the sector. So the sector
/// stands still until it is read.
const NOTHING: u32 = 0;
/// It has asked.
const ASKING: u32 = 1;
/// The answer is here, and the turn comes next.
const ANSWERED: u32 = 2;
/// All of it.
const ALL: u32 = 3;
/// Nothing, and the sector had an owner before: one of them must be asked.
const UNKNOWN: u32 = 4;
/// Where each sector of the plan is in its turn, on its owner.
static STAGE: [AtomicU32; NAMED_MAX] = [const { AtomicU32::new(GOES) }; NAMED_MAX];
/// It has none now.
const GOES: u32 = 0;
/// It stands still, and records told before are on their way: what they do belongs into the piece.
const SETTLES: u32 = 1;
/// It stands still, and is read, or its piece is on its way.
const UNDER_WAY: u32 = 2;
/// Its turn is over, and it stands still until it is handed over (`travel`).
const HANDS_OVER: u32 = 3;
/// The same, and one of the others looks whether it has the same: one, also where more than two play. They all took in the
/// same turns.
const PROVES: u32 = 4;
/// Its turn is the last one before a hand-over, and tells what only that one does. Said when its reading begins: a sector that
/// is to go while it has another turn has one more.
static CLOSES: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// And it is a brief one: it tells what the others do not have, and what is gone (own_snap/turn.h, own_snap_turn_new). Of a
/// ship they have the place, the dock and the flight as of the turn before; all else is told in the step it happens.
static BRIEF: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// Every PC: what the sector's owner told last of it, or a part of that, was of a turn before a hand-over, so it stands
/// still everywhere. Called off, it goes on with the next that is told.
static SHUT: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// And parts of that turn follow.
static FOLLOWS: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// And it is the first of its last ones (`leaves_solvers`). Its ships' motion solvers, nearly all it would say in a battle, stay
/// as the others have them: the last one tells them all (own_snap/turn.h).
static EARLY: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// Such turns of this PC, and the solvers that were left to the last.
static EARLIES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Turns of this PC while all sectors go at once: brief ones, and whole ones.
static HURRIED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The step of each own sector's last turn that was no brief one; 0: none yet.
static LAST_WHOLE: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// How many steps old that was behind a brief turn: all of them together, and the most.
static BRIEF_AGES: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// So many such turns the sector had more, because the other PC had something otherwise,
static MORE: [AtomicU32; NAMED_MAX] = [const { AtomicU32::new(0) }; NAMED_MAX];
/// at most: then it goes as it is, and the log says so.
const MORE_MAX: u32 = 2;
/// Its last turn is still to come, whatever the look before it finds (`prove`).
static OWES: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// Nobody looks at it behind the turn it has now, or has next.
static FINAL: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// The step in which the reading of its newest turn began (`read_last`); 0: it had none yet.
static READ_IN: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// The step after which it stands still.
static STILL: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// It need not wait for what was told before that (`go_at_once`).
static NEXT: [AtomicBool; NAMED_MAX] = [const { AtomicBool::new(false) }; NAMED_MAX];
/// The place of the sector whose turn began last.
static LAST: AtomicU32 = AtomicU32::new(0);
/// See `turns_due`.
static PART: AtomicU64 = AtomicU64::new(0);

/// Pieces told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Their bytes: what this player sends for its sectors,
static BYTES: AtomicU64 = AtomicU64::new(0);
/// and those of the longest.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Sectors read when they became this PC's own.
static OWN_READ: AtomicU64 = AtomicU64::new(0);
/// The longest time in microseconds a sector was begun with,
static BEGIN_MAX_US: AtomicU64 = AtomicU64::new(0);
/// and what was read was put together and sent.
static END_MAX_US: AtomicU64 = AtomicU64::new(0);
/// Turns done, of every owner: the same on every PC.
static DONE: AtomicU64 = AtomicU64::new(0);
/// The same behind the step before (`one_was_done`).
static DONE_BEFORE: AtomicU64 = AtomicU64::new(0);
/// Sums asked for,
static QUESTIONS: AtomicU64 = AtomicU64::new(0);
/// and those of them for a sector as soon as a player of this PC was in it, not when its turn came.
static AHEAD: AtomicU64 = AtomicU64::new(0);
/// Last turns in flight that waited for the ends of the scripts alone (`last_in_flight`).
static ONE_WAIT: AtomicU64 = AtomicU64::new(0);
/// First ones that waited for nothing (`go_at_once`).
static AT_ONCE: AtomicU64 = AtomicU64::new(0);
/// Objects of the others' pieces that are not here, or otherwise.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// What could not be read, sent or taken in. More than 0: out of step.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Turns this PC's sectors had more before a hand-over (`MORE`),
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// those that were shown to be the same when they were handed over,
static PROVED: AtomicU64 = AtomicU64::new(0);
/// and those that went all the same: something was otherwise still, or nobody answered.
static UNPROVED: AtomicU64 = AtomicU64::new(0);
/// Of these the ones that went with something a turn should have mended, after all turns they may have; then how many objects
/// the last one had so, its sector and the step. More than 0: the sector is everybody's from then on, and not the same.
/// MEASURED (v3-register), s77-fly: two wrecks lay in two places at a hand-over, and 55 steps later the PCs were apart.
static UNLIKE: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// Turns that ended when another player had come into the sector: every PC works it out since then.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Steps a sector of this PC stood still, together
static STILL_STEPS: AtomicU64 = AtomicU64::new(0);
/// and at most in one turn.
static STILL_MAX: AtomicU64 = AtomicU64::new(0);
/// Steps in which no turn began because `STANDING_MAX` sectors stood still; `sown_tu_full`: because the line was full.
static MOST_STAND: AtomicU64 = AtomicU64::new(0);
/// The same because a sector that has just become this PC's own was not read yet, or one was about to get an owner.
static FIRST_READS: AtomicU64 = AtomicU64::new(0);
/// Steps in which a sector of this PC's with a player in it stood still for a turn, no hand-over. See `flow`.
static STOOD_IN: AtomicU64 = AtomicU64::new(0);
/// 0: a turn that stands does so to its end, whoever comes in.
const FLOWS_SWITCH: &CStr = c"X4MP_TURN_FLOWS_ON";
static FLOWS_ON: AtomicBool = AtomicBool::new(true);
/// Turns that stood and went on from the step somebody played there. See the head.
static FLOWED: AtomicU64 = AtomicU64::new(0);
/// A test's: the macro of a sector whose turn is not read before somebody plays there.
const WAITS_SWITCH: &CStr = c"X4MP_TEST_TURN_WAITS";
/// There is one.
static WAITS_FOR_ONE: AtomicBool = AtomicBool::new(false);
/// The first and the last step in which each sector of the plan was this PC's own and not read yet: it stands still.
static UNREAD: [Cell<[u64; 2]>; NAMED_MAX] = [const { Cell::new([0; 2]) }; NAMED_MAX];
/// Such steps, of all sectors together,
static UNREAD_STEPS: AtomicU64 = AtomicU64::new(0);
/// and of one, at most. `STILL_MAX` begins with a turn and has none of them.
static UNREAD_MAX: AtomicU64 = AtomicU64::new(0);
/// Microseconds of the reading, together
static READ_US: AtomicU64 = AtomicU64::new(0);
/// and at most in one step.
static READ_MAX_US: AtomicU64 = AtomicU64::new(0);
/// Steps in which it took more than `LONG_US`: one alone may be the PC's own pause,
static READ_OVER: AtomicU64 = AtomicU64::new(0);
/// and the most microseconds of what comes before it: who gets a sector, which one may stand.
static BEFORE_MAX_US: AtomicU64 = AtomicU64::new(0);
/// The most microseconds one turn's end took, without the wait for its piece.
static DONE_MAX_US: AtomicU64 = AtomicU64::new(0);
/// Those that took more than `LONG_US`.
static DONE_OVER: AtomicU64 = AtomicU64::new(0);

/// See `Doors::words`; 0 also when no sector has an owner in this session.
pub(super) fn write_words(keys: &[u64], players: &[u64], tick: u64, number: u32, deep: u32) -> i64 {
    let write = |doors: Doors| {
        (doors.words)(keys.as_ptr(), keys.len(), players.as_ptr(), players.len(), tick, number, deep)
    };
    DOORS.get().map_or(0, write)
}

/// See `Doors::unlike`.
pub(super) fn first_unlike() -> u64 {
    DOORS.get().map_or(0, |doors: Doors| (doors.unlike)())
}

/// The number in this environment variable, if it has one.
pub(super) fn number(name: &CStr) -> Option<u64> {
    let mut text = [0u8; 8];
    let length = net::environment_variable(name, &mut text) as usize;
    text.get(..length).and_then(plan::number)
}

/// Another session begins.
pub(super) fn forget() {
    FIRST_MS.store(number(FIRST_SWITCH).unwrap_or(5), Relaxed);
    HURRY_MS.store(number(HURRY_SWITCH).unwrap_or(150), Relaxed);
    FLOWS_ON.store(number(FLOWS_SWITCH) != Some(0), Relaxed);
    WAITS_FOR_ONE.store(net::environment_variable(WAITS_SWITCH, &mut [0u8; 128]) != 0, Relaxed);
    EVERY.store(0, Relaxed);
    JOB.set(Job::None);
    ASKED.iter().for_each(|asked| asked.set(0));
    KNOWN.iter().for_each(|known| known.store(NOTHING, Relaxed));
    STAGE.iter().for_each(|stage| stage.store(GOES, Relaxed));
    READ_IN.iter().for_each(|step| step.store(0, Relaxed));
    CLOSES.iter().for_each(|closes| closes.store(false, Relaxed));
    MORE.iter().for_each(|more| more.store(0, Relaxed));
    OWES.iter().chain(&FINAL).chain(&SHUT).chain(&FOLLOWS).for_each(|own| own.store(false, Relaxed));
    LAST.store(0, Relaxed);
    PART.store(0, Relaxed);
    LOST.store(0, Relaxed);
    checks::forget();
    hold::forget();
}

/// What went wrong. More than 0: out of step.
pub(super) fn lost() -> u64 {
    LOST.load(Relaxed)
}

/// The carries of this session are spread.
pub(super) fn are_spread() -> bool {
    EVERY.load(Relaxed) != 0
}

/// Every shared sector goes by turns, with a player in it or not, all session long.
pub(super) fn is_all_by_turns() -> bool {
    are_spread() && PLAN.is_far()
}

/// The sector `key` goes by turns: nobody plays in it. Else its carry is one stop, because it can not stand still. A plan
/// of far sectors gives them away before anybody comes.
pub(super) fn has_turn(key: u64) -> bool {
    are_spread() && (PLAN.is_far() || !view_points::is_player_sector_key(key))
}

/// The others have the object `key` of this PC's sector `sector`, for a turn or a record of its own (`launched`,
/// `newborn`, `open_zones`) told it: what this PC tells now comes behind.
pub(super) fn others_have(sector: u64, key: u64) -> bool {
    DOORS.get().is_some_and(|doors| (doors.has)(sector, key) != 0)
        || launched::has_told(key)
        || newborn::has_told(key)
        || region_things::has_told(key)
        || open_zones::has(key)
}

/// X4 makes the zone `key` here, in the sector `sector` at the place `at`, unless it is here.
pub(super) fn make_zone(key: u64, sector: u64, at: &[f32; 3]) {
    if let Some(doors) = DOORS.get() {
        (doors.zone)(key, sector, at.as_ptr());
    }
}

/// The steps the sector at `place` has stood still for this turn, until step `tick`.
pub(super) fn stood(place: usize, tick: u64) -> u64 {
    tick.saturating_sub(STILL[place].load(Relaxed))
}

/// This PC's sector at `place` waits to be handed over: all others have what it told.
pub(super) fn hands_over(place: usize) -> bool {
    STAGE[place].load(Relaxed) == HANDS_OVER
}

/// The sector at `place` is nobody's now, and the same on every PC.
pub(super) fn handed(place: usize) {
    STAGE[place].store(GOES, Relaxed);
    KNOWN[place].store(NOTHING, Relaxed);
    MORE[place].store(0, Relaxed);
    OWES[place].store(false, Relaxed);
    FINAL[place].store(false, Relaxed);
    begins(place);
    FLOWS.leave(place);
}

/// So many objects of this PC's own sector at `place` are still to be read for the first time; it stands still until then.
pub(super) fn left_unread(place: usize) -> u64 {
    if KNOWN[place].load(Relaxed) != NOTHING {
        return 0;
    }
    let left = if JOB.get() == Job::Own(place) { LEFT.load(Relaxed) } else { u64::MAX };
    PLAN.objects(place).min(left)
}

/// The sector at `place` stands still for a turn, and nothing of it is read yet.
pub(super) fn settles(place: usize) -> bool {
    STAGE[place].load(Relaxed) == SETTLES
}

/// Its turn waits until all that this PC tells until step `tick` is done.
pub(super) fn settle_from(place: usize, tick: u64) {
    if settles(place) {
        STILL[place].store(tick, Relaxed);
    }
}

/// It waits for nothing: the first of the last turns of a sector that flies through them. What was told before is on its way
/// then, done everywhere before the turn is, and may be undone by it on every PC but this one. The last turn tells that: it
/// has all that is not as the first one said. (One that stands still is written into this PC's world, too, so it waits.)
/// MEASURED in near14-meet: 15 of the 215 steps of a meeting.
pub(super) fn go_at_once(place: usize) {
    if settles(place) {
        AT_ONCE.fetch_add(1, Relaxed);
        NEXT[place].store(true, Relaxed);
    }
}

/// The sector at `place`, which this PC hands over: the step in which the reading of its last turn began. None: that turn is still to
/// come, and tells all that stands there by then. One comes behind the ends of its people's scripts (`leaves_solvers`), and
/// where two PCs look at the sector first, behind that look (`prove`).
pub(super) fn read_last(place: usize) -> Option<u64> {
    let owes = STAGE[place].load(Relaxed) == PROVES && OWES[place].load(Relaxed);
    let comes = settles(place) || owes || leaves_solvers(true, travel::have_ended(place), travel::hurries());
    (!comes).then(|| READ_IN[place].load(Relaxed))
}

/// The turn of the sector at `place` is told, and is on its way.
pub(super) fn is_told(place: usize) -> bool {
    STAGE[place].load(Relaxed) == UNDER_WAY && JOB.get() != Job::Turn(place)
}

/// What the sector at `place`, which this PC hands over, is at after this step.
pub(super) fn at(place: usize) -> At {
    match STAGE[place].load(Relaxed) {
        GOES => At::Goes,
        SETTLES => At::Waits,
        UNDER_WAY if JOB.get() == Job::Turn(place) => At::Reads,
        UNDER_WAY => At::OnItsWay,
        PROVES => At::Proves,
        _ => At::Over,
    }
}

/// So is its last one, which nobody proves: the hand-over may go right behind it.
pub(super) fn is_told_last(place: usize) -> bool {
    is_told(place) && is_final(place)
}

/// Nobody looks at the own sector at `place` behind the turn it has now: said before, or it flies through it (`flies`).
fn is_final(place: usize) -> bool {
    FINAL[place].load(Relaxed) || PLAN.named(place).is_some_and(|(key, _)| flies::closes(key))
}

/// Every PC, in the step in which the scripts of the last people of the sector `key` at `place` end, which the `owner` hands
/// over and a player waits for: two PCs look at its `objects` now, before its last turn. What they have otherwise goes
/// with that one, and nothing is proved behind it.
pub(super) fn prove(owner: u32, key: u64, place: usize, objects: u32) {
    let name = lockstep::mix(gate::tick() ^ key).max(1);
    let look = |asked| Look { key, owner, asked, name, objects, is_quick: true };
    let is_noted = asked_slot(owner, name, THERE.load(Relaxed)).is_some_and(|asked| proofs::add(look(asked)));
    if view_points::local_slot_now() == owner {
        OWES[place].store(true, Relaxed);
        STAGE[place].store(PROVES, Relaxed);
        checks::expect(place, if is_noted { name } else { 0 });
    }
}

/// The sector `key`, which this PC hands over, is read for one of its last turns or was.
pub(crate) fn is_closed(key: u64) -> bool {
    let is_read = |place: usize| STAGE[place].load(Relaxed) >= UNDER_WAY || travel::have_ended(place);
    PLAN.place_of(key).is_some_and(|place| closes(place) && is_read(place))
}

/// A turn of this PC's own sector `key` is written into its world here, too: one of the last, so that all have what was told.
/// Not where the sector has flown on since it was read (`flies`).
fn is_written_here(key: u64) -> bool {
    is_closed(key) && !flies::closes(key)
}

/// The turn of the sector at `place` is one of the last before this PC hands it over: the one before its people are told, or
/// one behind them.
fn closes(place: usize) -> bool {
    travel::leaves(place) && CLOSES[place].load(Relaxed)
}

/// The turn of the sector `key` that is read is a brief one.
fn is_brief(key: u64) -> bool {
    PLAN.place_of(key).is_some_and(|place| closes(place) && BRIEF[place].load(Relaxed))
}

/// A turn of a sector that `leaves` its owner, the scripts of whose people `have_ended` or not, tells no motion solver the others have
/// one of: another turn comes behind those ends, on every way a hand-over goes but for a resync, when all go at once (`hurries`),
/// and that one tells them all. FOR ONE THAT FLIES THROUGH ITS LAST TURNS AND FOR ONE THAT STANDS. It was made for the first
/// alone. MEASURED: in four battles somebody jumped to (near17-shots-b, 18, 25, 26: 223, 207, 215 and 184 steps before the
/// sector) nobody was in there, so it stood, and both turns told the same 440 solvers. In near25-shots each had some 49 MB,
/// 2.5 MB packed, and took a second of its owner's time: 67 of the 215 steps went by with the first.
/// On the others nobody flies by a solver in a sector that stands, and its owner keeps his own: what is not told is not written.
pub(super) const fn leaves_solvers(leaves: bool, have_ended: bool, hurries: bool) -> bool {
    leaves && !have_ended && !hurries
}

/// The turn of the sector `key` that is read is an early one: see `EARLY`.
fn is_early(key: u64) -> bool {
    PLAN.place_of(key).is_some_and(|place| closes(place) && EARLY[place].load(Relaxed))
}

/// The turn of the sector `key` that is read is the last one before this PC hands it over.
pub(super) fn is_the_last(key: u64) -> bool {
    is_closed(key) && !is_early(key)
}

/// So many solvers are left to the last turn.
fn leave_solvers(count: u32) {
    EARLIES[1].fetch_add(count.into(), Relaxed);
}

/// The turn of the own sector at `place` is done after step `tick`.
fn note_age(place: usize, tick: u64) {
    let is_brief = closes(place) && BRIEF[place].load(Relaxed);
    if travel::hurries() {
        HURRIED[usize::from(!is_brief)].fetch_add(1, Relaxed);
    }
    if is_brief {
        let age = tick.saturating_sub(LAST_WHOLE[place].load(Relaxed));
        BRIEF_AGES[0].fetch_add(age, Relaxed);
        BRIEF_AGES[1].fetch_max(age, Relaxed);
    } else {
        LAST_WHOLE[place].store(tick, Relaxed);
    }
}

/// The stage of a sector that `closes`, or not, once its turn is done; the scripts of its people `have_ended`, or not. Only
/// what is told behind them is proved: they change the sector. Nothing is when `none_proves`.
pub(super) const fn after_turn(closes: bool, have_ended: bool, none_proves: bool) -> u32 {
    match (closes, have_ended) {
        (false, _) => GOES,
        (true, true) if !none_proves => PROVES,
        (true, _) => HANDS_OVER,
    }
}

/// The same for the own sector at `place`. When all go for a resync everybody loads one PC's world. One that flies through
/// its last turns is some steps further on this PC than what it told: the looks behind the hand-over are the proof (`flies`).
fn stage_after(place: usize) -> u32 {
    let none_proves = travel::hurries() || is_final(place);
    after_turn(closes(place), travel::have_ended(place), none_proves)
}

/// The turn of the sector at `place` that is written now is its last one, and is proved.
fn is_proved(place: usize) -> bool {
    stage_after(place) == PROVES
}

/// The sector at `place`, which stands still to be handed over, has a turn more after step `tick`.
pub(super) fn once_more(place: usize, tick: u64) {
    STILL[place].store(tick, Relaxed);
    STAGE[place].store(SETTLES, Relaxed);
}

/// The sector at `place`, which stands still to be handed over and flies from then on, has its last turn: what this PC told until
/// step `from` is done. Nobody proves it, for all look behind the hand-over, and whoever waits is in there by then.
pub(super) fn last_one(place: usize, from: u64) {
    FINAL[place].store(true, Relaxed);
    once_more(place, from);
}

/// The same for one that flies through its last turns: what the ends of its people's scripts told, until step `from`, is done.
/// It waited once more here, for all that was told since. In flight there is more of that in every step, six records in the
/// middle of near14-meet and some hundred on their way whenever a turn was read, so a wait only changes which ones; they are
/// done everywhere before the turn is, for its own record goes behind them. MEASURED there: 26 of the 215 steps of a meeting.
/// How many ships the first look finds otherwise (`sown_eq_first`) says whether it did more.
pub(super) fn last_in_flight(place: usize, from: u64) {
    ONE_WAIT.fetch_add(1, Relaxed);
    once_more(place, from);
}

/// `pieces::MORE` of a turn that is proved, or not, of a sector that is handed over next, or not.
pub(super) const fn kind_of(is_proved: bool, closes: bool) -> u64 {
    match (is_proved, closes) {
        (true, _) => proofs::LAST,
        (false, true) => CLOSING,
        _ => 0,
    }
}

/// See `SHUT`; a turn of the `kind` says it.
pub(super) const fn shuts(kind: u64) -> bool {
    matches!(kind, proofs::LAST | CLOSING | parts::CLOSES)
}

/// Every PC: a record of the `kind` about the sector `key` is done, which its owner told.
fn shut(key: u64, kind: u64) {
    if let Some(place) = PLAN.place_of(key) {
        SHUT[place].store(shuts(kind), Relaxed);
        FOLLOWS[place].store(kind == parts::CLOSES, Relaxed);
    }
}

/// Every PC: from now on somebody else decides for the sector at `place`, or somebody at all.
pub(super) fn begins(place: usize) {
    if let Some((key, _)) = PLAN.named(place) {
        bases::ends(key);
    }
    SHUT[place].store(false, Relaxed);
    FOLLOWS[place].store(false, Relaxed);
    misfits::begins(place);
}

/// The own sector at `place`, which stands behind its hand-over (`equal`), has one turn more: what one of the others says it
/// has now counts, not what this PC told. Nobody proves it: all look at it anew behind it.
pub(super) fn whole(place: usize) {
    KNOWN[place].store(UNKNOWN, Relaxed);
    FINAL[place].store(true, Relaxed);
    STAGE[place].store(GOES, Relaxed);
}

/// The turn of the sector at `place` has begun to be read, or is over and the sector stands still behind it.
pub(super) fn has_begun(place: usize) -> bool {
    ![GOES, SETTLES].contains(&STAGE[place].load(Relaxed))
}

/// The scripts of the own sector `key` run on: it does not stand still for a turn.
pub(super) fn goes(key: u64) -> bool {
    PLAN.place_of(key).is_some_and(|place| STAGE[place].load(Relaxed) == GOES)
}

/// Whether a sector has one turn more before its hand-over, that had `more` of them: the other PC has so many of its objects
/// otherwise in what a turn `mends`. Where X4's pathing pass has a ship go is not that: the pass went over a sector that
/// stands still, on every PC for itself, before `paused`. MEASURED, s73-busy: two of four turns more were for that alone, 9 s
/// each.
pub(super) const fn has_one_more(mends: u64, more: u32) -> bool {
    mends != 0 && more < MORE_MAX
}

/// Whether a sector that has no turn more goes with something a turn should have mended (`proved`). Nobody answered: not known.
pub(super) const fn goes_unlike(apart: Option<[u64; 2]>) -> bool {
    matches!(apart, Some([_, mends]) if mends != 0)
}

/// One of the others has some objects of this PC's sector at `place` otherwise after its last turn, or before it (`prove`):
/// all of them, and those a turn mends. None: it did not say.
fn proved(place: usize, apart: Option<[u64; 2]>) {
    if STAGE[place].load(Relaxed) != PROVES {
        return;
    }
    let settled = travel::settled_from(place).filter(|_| OWES[place].swap(false, Relaxed));
    let mends = apart.map_or(0, |[_, mends]| mends);
    // Who plays alone has nobody to ask.
    let has_asked = asked_slot(view_points::local_slot_now(), 0, THERE.load(Relaxed)).is_some();
    if settled.is_some() && apart.is_none() && has_asked {
        // Its last turn still comes, and nobody looks at it behind that one.
        UNPROVED.fetch_add(1, Relaxed);
    }
    if settled.is_some() || has_one_more(mends, MORE[place].load(Relaxed)) {
        if settled.is_none() {
            AGAIN.fetch_add(1, Relaxed);
            MORE[place].fetch_add(1, Relaxed);
        }
        FINAL[place].store(settled.is_some() || travel::is_quick(place), Relaxed);
        once_more(place, settled.unwrap_or_else(gate::tick));
        return;
    }
    if goes_unlike(apart) {
        UNLIKE[0].fetch_add(1, Relaxed);
        let key = PLAN.named(place).map_or(0, |(key, _)| key);
        UNLIKE[1..].iter().zip([mends, key, gate::tick()]).for_each(|(own, now)| own.store(now, Relaxed));
    }
    if has_asked {
        let is_same = apart.is_some_and(|[all, _]| all == 0);
        (if is_same { &PROVED } else { &UNPROVED }).fetch_add(1, Relaxed);
    }
    STAGE[place].store(HANDS_OVER, Relaxed);
}

/// This PC's own sector `key` has the last turns before its hand-over: they are asked for, read, on their way or proved. Not
/// one that is still to be read for the first time, and none that was handed over.
pub(super) fn has_last_turns(key: u64) -> bool {
    PLAN.place_of(key).is_some_and(|place| {
        STAGE[place].load(Relaxed) != GOES
            && KNOWN[place].load(Relaxed) != NOTHING
            && travel::leaves(place)
            && !equal::is_standing(place)
    })
}

/// A player is in the sector `key`, and it has an owner all the same (the rule `near`): it never stands still for a turn.
pub(super) fn is_played(key: u64) -> bool {
    PLAN.rule() == Some(Rule::Near) && view_points::is_player_sector_key(key)
}

/// The sector `key`, for which this PC decides, stands still now: it has its turn, or has just become its own.
pub(crate) fn is_still(key: u64) -> bool {
    let stands = |place: usize| {
        STAGE[place].load(Relaxed) != GOES
            || KNOWN[place].load(Relaxed) == NOTHING && !is_played(key)
            || equal::is_standing(place)
    };
    let in_all = || {
        let mut still = (0..PLAN.count()).filter(|&place| stands(place));
        still.any(|place| PLAN.named(place).is_some_and(|(named, _)| named == key))
    };
    // No two places have one key.
    has_turn(key) && less::answer(less::Part::Plan, || PLAN.place_of(key).is_some_and(stands), in_all)
}

/// The keys of all sectors that stand still for a hand-over: this PC's own since the first of their last turns is read,
/// those of others since its first part is here. Behind that it is so on every PC, until the sector is nobody's. With
/// `for_turns` only as long as such a turn is read, or parts of it are on their way.
pub(super) fn all_shut(for_turns: bool) -> impl Iterator<Item = u64> {
    let is_so = move |&(place, key): &(usize, u64)| match decides(key) {
        Decides::Everyone => false,
        Decides::Here if for_turns => closes(place) && STAGE[place].load(Relaxed) == UNDER_WAY,
        Decides::Here => is_closed(key),
        Decides::Elsewhere if for_turns => FOLLOWS[place].load(Relaxed),
        Decides::Elsewhere => SHUT[place].load(Relaxed),
    };
    let named = |place: usize| PLAN.named(place).map(|(key, _)| (place, key));
    (0..PLAN.count()).filter_map(named).filter(is_so).map(|(_, key)| key)
}

/// The sectors of the plan this PC decides for now, that go by turns.
fn own() -> impl Iterator<Item = (usize, u64)> + Clone {
    (0..PLAN.count()).filter_map(|place| PLAN.named(place).map(|(key, _)| (place, key))).filter(
        |&(place, key)| {
            let slot = view_points::local_slot_now();
            let by_key = || slot != 0 && owner_now(key) == slot && has_turn(key);
            less::answer(less::Part::Plan, || is_own(place), by_key)
        },
    )
}

/// The sector at `place` is one of `own`.
fn is_own(place: usize) -> bool {
    let slot = view_points::local_slot_now();
    PLAN.named(place).is_some_and(|(key, named)| {
        // Who is named there owns it or nobody does, and by a rule it is always the first: nobody keeps it from having it.
        slot != 0
            && named == slot
            && has_turn(key)
            && if PLAN.is_far() { may_decide() } else { owner_now(key) == slot }
    })
}

/// How many of `sectors` begin their turn in a step when each has one in `every` steps; `part` is what the steps before
/// left over, in parts of `every`, and what this one leaves.
pub(super) fn turns_due(part: &mut u64, sectors: u64, every: u64) -> u64 {
    *part += sectors;
    let turns = part.checked_div(every).unwrap_or(0);
    *part -= turns * every;
    turns
}

/// The slot that tells its sums when `owner` asks for the `question`-th time: the others of the slots `there` (bit
/// slot - 1), one after the other. None: there is nobody else.
pub(super) fn asked_slot(owner: u32, question: u64, there: u32) -> Option<u32> {
    let mut others = (1..=u32::BITS).filter(|&slot| slot != owner && there >> (slot - 1) & 1 == 1);
    let count = others.clone().count().max(1);
    others.nth((question % count as u64) as usize)
}

/// The slots there: bit slot - 1.
pub(super) fn who_is_there() -> u32 {
    THERE.load(Relaxed)
}

/// Who was asked may have gone: every question that waits is asked anew.
pub(super) fn ask_again() {
    let waits = |known: &&AtomicU32| known.load(Relaxed) == ASKING;
    KNOWN.iter().filter(waits).for_each(|known| known.store(UNKNOWN, Relaxed));
    checks::wait_for_none();
}

/// `text`: the steps of a round and the PCs of the session. None: it is not that.
fn numbers_of(text: &[u8]) -> Option<(u64, u32)> {
    let mut parts = text.split(|&letter| letter == b' ').map(super::plan::number);
    let (every, pcs) = (parts.next()??, parts.next()??);
    (every > 0 && (2..=8).contains(&pcs) && parts.next().is_none()).then_some((every, pcs as u32))
}

/// After step `tick`, on every PC: go on reading.
fn go(tick: u64, text: &[u8]) {
    let Some((doors, (every, pcs))) = DOORS.get().zip(numbers_of(text)) else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    EVERY.store(every, Relaxed);
    THERE.store(super::there(pcs), Relaxed);
    joiners::step(tick);
    if !gate::on_frame_thread() {
        return;
    }
    super::strewn::go(tick);
    super::cells_anew::go();
    super::crystals::behind(tick);
    super::rock_ore::go_test(tick);
    if tick < super::from() {
        return;
    }
    super::fronts::begins(tick);
    who_moved::look(Seen::Step);
    let mut laps = Laps::begin();
    in_wait::closes(&doors);
    missed::note();
    held::go(doors.under);
    laps.over(Lap::Held);
    let from = os::performance_counter();
    leave_out();
    wings::begin((0..PLAN.count()).filter_map(|place| PLAN.named(place)));
    waits::stand();
    laps.over(Lap::Left);
    trade::air::go();
    trade::purges::go();
    builders::go(tick);
    newborn::tell_noted(); // before a sector can have its last turn
    super::claim_marks::tell_noted();
    travel::go(tick, THERE.load(Relaxed));
    quotas::go();
    laps.over(Lap::Travels);
    stand(tick, every);
    laps.over(Lap::Stands);
    BEFORE_MAX_US.fetch_max(us_since(from), Relaxed);
    proofs::go(&doors, tick);
    laps.over(Lap::Proofs);
    missed::go(tick);
    equal::go(tick, THERE.load(Relaxed));
    octrees::look_who_flies(); // behind what makes a sector stand or have its last turns
    mend::go(tick, THERE.load(Relaxed));
    after::go(tick);
    whole_words::go(tick);
    stepped::go(tick);
    steered::go(tick);
    their_drives::go(tick);
    courses::go(tick);
    no_way::go(tick);
    pursuits::go(tick);
    explored::go(tick);
    undocked::go(tick);
    dock_watch::go(tick);
    first_answers::go();
    first_steps::go(tick);
    opened::go(tick);
    roads::left();
    comes_off::go();
    guided::go(tick);
    helm_chairs::go(tick);
    missile_bodies::go(tick);
    grazes::go(tick);
    passes::go(tick);
    passes_end::go(tick);
    points::go(tick);
    bare::go(tick);
    formed::go(tick);
    word_census::go(tick);
    undone::go(tick);
    talk_lines::wait();
    laps.over(Lap::Mended);
    // Not from the step's begin: what goes before it takes as long as the plan is, and once took longer than `EARLY_US` in
    // every step. Then nothing was ever read, and the next owners waited for that (`travel::give`).
    let reads = os::performance_counter();
    // A save, or who joins, waits for sectors that stand still for it: they are read as the first ones are.
    let is_first = travel::all_leave() || own().any(|(place, _)| KNOWN[place].load(Relaxed) == NOTHING);
    let first = may_read(if is_first { FIRST_MS.load(Relaxed) } else { 0 });
    let is_quick = travel::is_quick_now() || travel::all_leave();
    let [budget, begins] = match travel::hurries() {
        true => hurried(HURRY_MS.load(Relaxed), first),
        false if is_quick => hurried(awaited::MS, first),
        false => first,
    };
    let mut worked = false;
    let mut is_new = false; // the sector that is read was chosen in this step
    let mut calls = every_step::READS.begin();
    while us_since(reads) < budget {
        let early = us_since(reads) < begins;
        let (job, far) = (JOB.get(), JOB_FAR.get());
        if is_new && reads_still() {
            is_new = false;
            if in_wait::takes(tick) {
                break;
            }
        }
        let goes_on = match (job, far) {
            (Job::None, _) => early && next(&doors),
            (_, Far::Lists) => list_on(&doors),
            (_, Far::Reads) => read_on(&doors, tick, PORTION),
            (_, Far::Puts) => put_on(&doors, job),
            (_, Far::Goes(all, gone)) if gone + 1 < all => send_on(&doors, tick, job, [all, gone]),
            (_, Far::Goes(all, _)) => early && end(&doors, tick, job, all),
        };
        is_new |= job == Job::None;
        calls.was(part_of(job, far, JOB.get()));
        if !goes_on {
            break;
        }
        worked = true;
    }
    laps.over(Lap::Reads);
    saves::go(tick, THERE.load(Relaxed));
    laps.over(Lap::Saves);
    if travel::hurries() {
        travel::count_step(us_since(reads) >= begins);
    }
    if worked {
        let us = us_since(from);
        READ_US.fetch_add(us, Relaxed);
        if !travel::hurries() && !is_quick {
            READ_MAX_US.fetch_max(us, Relaxed);
            READ_OVER.fetch_add((us > LONG_US).into(), Relaxed);
        }
    }
    in_wait::opens(&doors, tick, reads_still());
    who_moved::look(Seen::After);
}

/// The sector that is read stands still for its turn, and no other PC waits for it; its objects are listed, and not all of them
/// are read.
fn reads_still() -> bool {
    matches!((JOB.get(), JOB_FAR.get()), (Job::Turn(place), Far::Reads) if !travel::leaves(place))
}

/// The frame waits: read `most` more objects of that sector, as they are after step `tick`. True: some are left.
pub(super) fn read_left(tick: u64, most: u32) -> bool {
    let doors = DOORS.get().filter(|_| reads_still());
    doors.is_some_and(|doors| read_on(&doors, tick, most) && reads_still())
}

/// The place in `every_step::READS` of a portion of `job`, which was so `far` before it; behind it `now` is the job.
const fn part_of(job: Job, far: Far, now: Job) -> usize {
    match (job, far, now) {
        (Job::None, _, Job::Turn(_)) => 0,
        (Job::Turn(_), Far::Lists, _) => 1,
        (Job::Turn(_), Far::Reads, _) => 2,
        (Job::Turn(_), Far::Puts | Far::Goes(..), _) => 3,
        (Job::None, _, Job::None) => 5,
        _ => 4,
    }
}

/// The microseconds a step may read for, and those in which something that takes long at once may begin. With `first`
/// milliseconds for sectors that are not read yet several of them fit into a step.
pub(super) const fn may_read(first: u64) -> [u64; 2] {
    let first = 1_000 * if first < LONG_US / 1_000 { first } else { LONG_US / 1_000 };
    if first > BUDGET_US { [first, first / 2] } else { [BUDGET_US, EARLY_US] }
}

/// The same with `ms` milliseconds for a step while all sectors go at once, but not less than `first`, as at other times.
pub(super) const fn hurried(ms: u64, first: [u64; 2]) -> [u64; 2] {
    let ms = if ms < 1_000 { ms } else { 1_000 };
    if 1_000 * ms > first[0] { [1_000 * ms, 800 * ms] } else { first }
}

/// The milliseconds this PC reads in a step while a sector is not read yet.
pub(super) fn first_ms() -> u64 {
    may_read(FIRST_MS.load(Relaxed))[0].div_ceil(1_000)
}

/// A turn, or a part of it, is taken in; that began at `from`.
fn count_done(from: i64) {
    let us = us_since(from);
    DONE_MAX_US.fetch_max(us, Relaxed);
    DONE_OVER.fetch_add((us > LONG_US).into(), Relaxed);
}

/// The sectors a player has come into, and those of other owners, have no turn: what the others have of them is not known
/// any longer.
fn leave_out() {
    let is_own = |place: usize| {
        less::answer(less::Part::Plan, || is_own(place), || own().any(|(own, _)| own == place))
    };
    let has_owner = |place: usize| PLAN.named(place).is_some_and(|(key, _)| owner_now(key) != 0);
    for place in 0..PLAN.count() {
        let known = KNOWN[place].load(Relaxed);
        // `is_own` looks through the whole plan, and before the owners are dealt out most sectors are nobody's.
        if known == UNKNOWN || known == NOTHING && !has_owner(place) || is_own(place) {
            continue;
        }
        KNOWN[place].store(UNKNOWN, Relaxed);
        checks::begin(place);
        let is_read =
            [Job::Turn(place), Job::Loose(place), Job::Flow(place), Job::Own(place)].contains(&JOB.get());
        if is_read {
            JOB.set(Job::None);
        }
        if is_read || FLOWS.is_due(place) {
            FLOWS.leave(place);
        }
        if is_read || STAGE[place].load(Relaxed) == SETTLES {
            STAGE[place].store(GOES, Relaxed);
        }
    }
}

/// The turns that begin after step `tick`: those that waited for an answer, and the next ones of the round. None while the
/// pieces before them need the line: `every` steps is the shortest round, and no other PC counts on it.
fn stand(tick: u64, every: u64) {
    // What a player plays in goes on, so it is not read before it moves: one of the others says what they have. It stands still
    // there until its first turn, so they are asked at once: MEASURED in test-meets-0512, where the round had not come to it yet
    // when another player asked to come in, 69 to 80 steps of that player's wait went by with the question and its answer.
    let has_others = THERE.load(Relaxed).count_ones() > 1;
    for (place, key) in own().filter(|&(_, key)| is_played(key)) {
        let _ = KNOWN[place].compare_exchange(NOTHING, UNKNOWN, Relaxed, Relaxed);
        if has_others && KNOWN[place].load(Relaxed) == UNKNOWN && STAGE[place].load(Relaxed) == GOES {
            ask_first(place, key);
            AHEAD.fetch_add(1, Relaxed);
        }
        if !travel::leaves(place) {
            flows_from_now(place, tick);
            STOOD_IN.fetch_add((STAGE[place].load(Relaxed) != GOES).into(), Relaxed);
        }
    }
    let unread = count_unread(tick);
    for (place, key) in own().filter(|&(place, _)| travel::leaves(place)) {
        if STAGE[place].load(Relaxed) == PROVES && !checks::waits(place) {
            proved(place, None);
        }
        match KNOWN[place].load(Relaxed) {
            UNKNOWN => ask_first(place, key),
            NOTHING | ASKING => {} // it is read, or told, first
            _ if goes_on(place) => KNOWN[place].store(ALL, Relaxed),
            _ if FLOWS.is_under_way(place) => {} // every PC gets that first
            _ => stand_still(place, tick),
        }
    }
    // Nothing else stands still while a player waits for one of them.
    if travel::all_leave() || travel::others_rest() {
        return;
    }
    // What has just become this PC's own is read before any turn (`next`), and stands still until then. When a session begins
    // that goes on for 600 steps, and eight that were read already stood still for their turns all along.
    if unread || travel::is_giving() {
        FIRST_READS.fetch_add(1, Relaxed);
        return;
    }
    let has_one = |place: usize| STAGE[place].load(Relaxed) != GOES || FLOWS.is_under_way(place);
    let standing = own().filter(|&(place, _)| has_one(place)).count();
    if standing >= STANDING_MAX {
        MOST_STAND.fetch_add(1, Relaxed);
        return;
    }
    // Those that have begun and told nothing yet: each needs its share of the line.
    let begun = || own().filter(|&(place, _)| tells_nothing_yet(place)).count();
    for (place, key) in own().filter(|&(place, _)| KNOWN[place].load(Relaxed) == ANSWERED) {
        if !pieces::sectors_have_way_behind(begun()) {
            break;
        }
        if is_played(key) || flow::goes_beside(near::is_beside(place), || looks::wait_for(key)) {
            KNOWN[place].store(ALL, Relaxed);
            FLOWS.call(place);
        } else {
            stand_still(place, tick);
        }
    }
    if !pieces::sectors_have_way_behind(begun()) {
        pieces::count_sectors_full();
        return;
    }
    let mut part = PART.load(Relaxed);
    for _ in 0..turns_due(&mut part, own().count() as u64, every) {
        if !pieces::sectors_have_way_behind(begun()) {
            break;
        }
        let last = LAST.load(Relaxed) as usize;
        let Some((place, key)) = own().find(|&(place, _)| place > last).or_else(|| own().next()) else {
            break;
        };
        LAST.store(place as u32, Relaxed);
        match KNOWN[place].load(Relaxed) {
            // unless its last piece is on its way still
            ALL if goes_on(place) || has_one(place) => {}
            ALL if is_played(key) => {
                flow::count_played(looks::wait_for(key));
                FLOWS.call(place);
            }
            ALL if flow::goes_beside(near::is_beside(place), || looks::wait_for(key)) => FLOWS.call(place),
            ALL if flow::go_on(place, || looks::wait_for(key)) => FLOWS.call(place),
            ALL => stand_still(place, tick),
            UNKNOWN => ask_first(place, key),
            _ => {}
        }
    }
    PART.store(part, Relaxed);
}

/// The part of the `PERF_HANDS` row: each PC's own numbers.
pub(super) fn ahead_fields(row: &mut Row<'_>) {
    row.u64("sown_tu_ahead", AHEAD.load(Relaxed));
    row.u64("sown_tu_one_wait", ONE_WAIT.load(Relaxed));
    row.u64("sown_tu_stood_in", STOOD_IN.load(Relaxed));
    row.u64("sown_tu_at_once", AT_ONCE.load(Relaxed));
    row.u64("sown_tu_early", EARLIES[0].load(Relaxed)).u64("sown_tu_early_left", EARLIES[1].load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_tu_flowed", FLOWED.load(Relaxed));
}

/// Count how long own sectors stand still because they are not read yet, once after every step. There are some.
fn count_unread(tick: u64) -> bool {
    let mut some = false;
    for (place, _) in own().filter(|&(place, _)| KNOWN[place].load(Relaxed) == NOTHING) {
        let steps = steps_in_a_row(UNREAD[place].get(), tick);
        UNREAD[place].set(steps);
        UNREAD_STEPS.fetch_add(1, Relaxed);
        UNREAD_MAX.fetch_max(steps[1] - steps[0] + 1, Relaxed);
        some = true;
    }
    some
}

/// Every PC, once after each step: a turn was done since the step before.
pub(super) fn one_was_done() -> bool {
    let done = DONE.load(Relaxed);
    DONE_BEFORE.swap(done, Relaxed) != done
}

/// The first and the last of the steps in a row that end with `tick`, after those `before`.
pub(super) const fn steps_in_a_row(before: [u64; 2], tick: u64) -> [u64; 2] {
    if before[1] + 1 == tick { [before[0], tick] } else { [tick, tick] }
}

/// The turn of the sector at `place` has begun, and nothing of it is in the line.
fn tells_nothing_yet(place: usize) -> bool {
    STAGE[place].load(Relaxed) == SETTLES
        || FLOWS.is_due(place)
        || [Job::Turn(place), Job::Flow(place)].contains(&JOB.get())
}

/// The sector at `place` is to be handed over, and goes on until its passes are done.
fn goes_on(place: usize) -> bool {
    travel::leaves_first(place)
        && STAGE[place].load(Relaxed) == GOES
        && !equal::is_standing(place)
        && loose::go_on()
}

/// The turn of the sector at `place` begins after step `tick`, unless it has one.
fn stand_still(place: usize, tick: u64) {
    if STAGE[place].load(Relaxed) == GOES {
        STAGE[place].store(SETTLES, Relaxed);
        STILL[place].store(tick, Relaxed);
        NEXT[place].store(false, Relaxed);
        KNOWN[place].store(ALL, Relaxed);
        FLOWS.leave(place);
    }
}

/// How a turn goes on that stood until now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flowing {
    /// It waits to be read,
    Waits,
    /// or is read.
    Reads,
}

/// See `Flowing`, by where the sector is in its turn (`STAGE`) and whether its turn is what is read now. None: it does not stand, or the
/// last part of its turn has gone.
pub(super) const fn flowing_from(stage: u32, is_read: bool) -> Option<Flowing> {
    match stage {
        SETTLES => Some(Flowing::Waits),
        UNDER_WAY if is_read => Some(Flowing::Reads),
        _ => None,
    }
}

/// Somebody plays in the own sector at `place`, which nobody is to get: after step `tick` its turn is one it goes on for. See the head.
fn flows_from_now(place: usize, tick: u64) {
    let is_read = JOB.get() == Job::Turn(place);
    let how = flowing_from(STAGE[place].load(Relaxed), is_read).filter(|_| FLOWS_ON.load(Relaxed));
    match how {
        None => return,
        Some(Flowing::Waits) => FLOWS.call(place),
        Some(Flowing::Reads) => {
            FLOWS.begin(place);
            JOB.set(Job::Flow(place));
        }
    }
    STAGE[place].store(GOES, Relaxed);
    count_still(stood(place, tick));
    FLOWED.fetch_add(1, Relaxed);
}

/// A sector of this PC stood still for a turn for so many steps.
fn count_still(steps: u64) {
    STILL_STEPS.fetch_add(steps, Relaxed);
    STILL_MAX.fetch_max(steps, Relaxed);
}

/// A test has the turn of the sector at `place` wait for somebody who plays there.
fn waits_for_one(place: usize) -> bool {
    if !WAITS_FOR_ONE.load(Relaxed) || travel::leaves(place) {
        return false;
    }
    let mut text = [0u8; 128];
    let length = net::environment_variable(WAITS_SWITCH, &mut text) as usize;
    let name = text.get(..length).unwrap_or_default();
    let is_it = |key: u64| leave::here(key).is_some_and(|sector| reads_guard::has_macro(sector, name));
    PLAN.named(place).is_some_and(|(key, _)| !is_played(key) && is_it(key))
}

/// Ask what the others have of the sector `key` at `place` before its first turn.
fn ask_first(place: usize, key: u64) {
    KNOWN[place].store(ASKING, Relaxed);
    let question = QUESTIONS.fetch_add(1, Relaxed);
    let slot = asked_slot(view_points::local_slot_now(), question, THERE.load(Relaxed));
    let told = slot.is_some_and(|slot| records::tell(records::ASK, &[key, slot.into(), 0, 0, 0, 0, 0, 0]));
    if !told {
        LOST.fetch_add(1, Relaxed);
    }
}

/// Begin to read what comes next, when something does: what has just become this PC's own, then what others wait for.
fn next(doors: &Doors) -> bool {
    // While a player waits for a sector of this PC's, that one alone.
    let others_rest = travel::others_rest();
    let own = || own().filter(move |&(place, _)| !others_rest || travel::is_quick(place));
    if let Some((place, key)) = own().find(|&(place, _)| KNOWN[place].load(Relaxed) == NOTHING) {
        return begin(doors, Job::Own(place), key);
    }
    let asked = ASKED.iter().find(|asked| asked.get() != 0);
    if let Some(asked) = asked.filter(|_| pieces::sectors_have_way()) {
        let key = asked.get();
        asked.set(0);
        return begin(doors, Job::Sums(key), key);
    }
    let is_known = |place: usize| KNOWN[place].load(Relaxed) == ALL && !checks::waits(place);
    let passes = own().find(|&(place, _)| goes_on(place) && is_known(place) && PASSES.are_due());
    if let Some((place, key)) = passes.filter(|_| pieces::sectors_have_way()) {
        PASSES.begin();
        return begin(doors, Job::Loose(place), key);
    }
    let since = |place: usize| STILL[place].load(Relaxed);
    let is_ready = |place: usize| settles(place) && travel::may_be_read(place) && !waits_for_one(place);
    let has_waited = |place: usize| NEXT[place].load(Relaxed) || records::are_done_to(since(place));
    let ready = own()
        .filter(|&(place, _)| is_ready(place) && has_waited(place))
        .min_by_key(|&(place, _)| (!travel::leaves(place), since(place)))
        // It stands still anyway: what other sectors tell need not wait behind it, too. A player comes to one that leaves.
        // When all go at once the line would not hold them.
        .filter(|&(place, _)| travel::leaves(place) && !travel::all_leave() || pieces::sectors_have_way());
    // One that stands costs its sector time, so it goes before one that goes on.
    if let Some((place, key)) = ready {
        STAGE[place].store(UNDER_WAY, Relaxed);
        READ_IN[place].store(gate::tick(), Relaxed);
        NEXT[place].store(false, Relaxed);
        CLOSES[place].store(travel::leaves(place), Relaxed);
        BRIEF[place].store(travel::hurries() && travel::leaves(place) && !travel::has_players(key), Relaxed);
        checks::begin(place);
        let in_flight = travel::leaves(place) && flies::closes(key) && !travel::hurries();
        if !in_flight {
            travel::is_read_standing(place);
        }
        let is_early = leaves_solvers(travel::leaves(place), travel::have_ended(place), travel::hurries());
        EARLY[place].store(is_early, Relaxed);
        EARLIES[0].fetch_add(is_early.into(), Relaxed);
        bases::begin(key, in_flight);
        return begin(doors, Job::Turn(place), key);
    }
    let stays = |place: usize| !travel::leaves(place);
    // The one a player is in goes first, then who has waited longest: there are some around a player, and by their places in the
    // plan alone the first of them would go again and again before the player's own.
    let flows = own()
        .filter(|&(place, _)| FLOWS.is_due(place) && stays(place) && is_known(place))
        .min_by_key(|&(place, key)| (!is_played(key), FLOWS.called(place)));
    flows.filter(|_| pieces::sectors_have_way()).is_some_and(|(place, key)| {
        FLOWS.begin(place);
        begin(doors, Job::Flow(place), key)
    })
}

/// Begin with `job`, which reads the sector `key`. False: it can not be read, and the session stops.
fn begin(doors: &Doors, job: Job, key: u64) -> bool {
    let from = os::performance_counter();
    told::begin_read(job.is_told());
    let listed = (doors.begin)(key, if parts::are_on() { LISTED } else { u32::MAX });
    BEGIN_MAX_US.fetch_max(us_since(from), Relaxed);
    JOB.set(job);
    LEFT.store(u64::MAX, Relaxed);
    is_listed(listed)
}

/// The list of the job's sector: 1: it is whole, 0: not yet, -1: the sector can not be read, and the session stops.
fn is_listed(listed: i64) -> bool {
    JOB_FAR.set(if listed > 0 { Far::Reads } else { Far::Lists });
    goes_on_with(listed)
}

/// `done`, less than 0: the job failed, and the session stops.
fn goes_on_with(done: i64) -> bool {
    if done < 0 {
        JOB.set(Job::None);
        LOST.fetch_add(1, Relaxed);
    }
    done >= 0
}

/// Go on with the list of the job's sector.
fn list_on(doors: &Doors) -> bool {
    let from = os::performance_counter();
    let listed = (doors.list)(LISTED);
    BEGIN_MAX_US.fetch_max(us_since(from), Relaxed);
    is_listed(listed)
}

/// Read the next portion of the job, `most` objects.
fn read_on(doors: &Doors, tick: u64, most: u32) -> bool {
    let from = os::performance_counter();
    let has_all_ships = match JOB.get() {
        Job::Turn(place) if LEFT.load(Relaxed) == u64::MAX => missed::is_read(place, tick),
        _ => false,
    };
    let left = (doors.read)(tick, most, JOB.get().is_told().into(), parts::now());
    if has_all_ships {
        missed::was_read(from);
    }
    LEFT.store(u64::try_from(left).unwrap_or(0), Relaxed);
    if left == 0 {
        JOB_FAR.set(if parts::are_on() { Far::Puts } else { Far::Goes(1, 0) });
    }
    goes_on_with(left)
}

/// Put a portion of what was read together.
fn put_on(doors: &Doors, job: Job) -> bool {
    let from = os::performance_counter();
    let parts = (doors.ready)(job.is_told().into());
    END_MAX_US.fetch_max(us_since(from), Relaxed);
    if let Ok(all @ 1..) = u64::try_from(parts) {
        JOB_FAR.set(Far::Goes(all, 0));
    }
    goes_on_with(parts)
}

/// The sector `job` tells of, by its key.
fn told_key(job: Job) -> Option<u64> {
    match job {
        Job::Turn(place) | Job::Loose(place) | Job::Flow(place) => PLAN.named(place).map(|(key, _)| key),
        _ => None,
    }
}

/// Send the next part of the job, not the last one: `gone` of `all` have gone. False: it waits until there is a way for the
/// first ones, so that nothing comes between them, and until the parts before them have gone into messages. A message takes few
/// of them: what this PC tells behind them would wait for the parts of all its turns, and the lane keeps no piece for ever. So
/// the parts behind the first ones of a large turn go as those before them have gone (`parts::may_go`).
fn send_on(doors: &Doors, tick: u64, job: Job, [all, gone]: [u64; 2]) -> bool {
    if !parts::may_go(gone, records::parts_waiting(), pieces::parts_have_way(), pieces::parts_have_room()) {
        parts::count_held(gone);
        return false;
    }
    let from = os::performance_counter();
    let closes = matches!(job, Job::Turn(place) if closes(place));
    let bytes = told_key(job).and_then(|key| {
        let about = [key, parts::kind_of(closes), gone + 1];
        pieces::post_part(records::TURN, tick, about, |room| piece(doors, room))
    });
    BYTES.fetch_add(bytes.unwrap_or(0) as u64, Relaxed);
    LONGEST.fetch_max(bytes.unwrap_or(0) as u64, Relaxed);
    END_MAX_US.fetch_max(us_since(from), Relaxed);
    JOB_FAR.set(Far::Goes(all, gone + 1));
    goes_on_with(if bytes.is_some() { 0 } else { -1 })
}

/// The job's sector is read, and all parts but the last of `all` have gone: send that, and what else came of it.
fn end(doors: &Doors, tick: u64, job: Job, all: u64) -> bool {
    JOB.set(Job::None);
    let from = os::performance_counter();
    let part = if all > 1 { all } else { 0 };
    absent::ends(tick);
    if job.is_told() {
        parts::count_told(all);
    }
    let sent = match job {
        Job::Turn(place) => PLAN.named(place).and_then(|(key, _)| {
            let about = [key, kind_of(is_proved(place), closes(place)), part];
            let bytes = pieces::post_part(records::TURN, tick, about, |room| write(doors, room, place, key))?;
            TOLD.fetch_add(1, Relaxed);
            BYTES.fetch_add(bytes as u64, Relaxed);
            LONGEST.fetch_max(bytes as u64, Relaxed);
            saves::has_turned(place);
            Some(())
        }),
        Job::Loose(place) => PLAN.named(place).and_then(|(key, _)| {
            let about = [key, LOOSE, part];
            let bytes = pieces::post_part(records::TURN, tick, about, |room| state(doors, room))?;
            loose::sent(bytes as u64);
            Some(())
        }),
        Job::Flow(place) => PLAN.named(place).and_then(|(key, _)| {
            let about = [key, flow::GOES_ON, part];
            let bytes = pieces::post_part(records::TURN, tick, about, |room| heard(doors, room, key))?;
            flow::sent(bytes as u64);
            saves::has_turned(place);
            Some(())
        }),
        Job::Sums(key) => pieces::post(records::SUMS, tick, [key, 0], |room| {
            usize::try_from((doors.sums)(room.as_mut_ptr(), room.len())).ok()
        })
        .map(|_| ()),
        Job::Own(place) => PLAN.named(place).and_then(|(key, _)| {
            let room = pieces::room();
            let bytes = usize::try_from((doors.sums)(room.as_mut_ptr(), room.len())).ok()?;
            let bytes = zones::known_to_all(key, &mut room[..bytes]);
            KNOWN[place].store(ALL, Relaxed);
            LAST_WHOLE[place].store(gate::tick(), Relaxed); // it is the same on every PC
            checks::begin(place);
            OWN_READ.fetch_add(1, Relaxed);
            ((doors.know)(key, room.as_ptr(), bytes) >= 0).then_some(())
        }),
        Job::None => Some(()),
    };
    END_MAX_US.fetch_max(us_since(from), Relaxed);
    if sent.is_none() {
        LOST.fetch_add(1, Relaxed);
    }
    true
}

/// The piece of the sector `key`, which is read, with this place in the plan: the numbers of what was held after its last
/// turn, those for the check, then as `heard`. Its bytes.
fn write(doors: &Doors, room: &mut [u8], place: usize, key: u64) -> Option<usize> {
    let (held, rest) = room.split_first_chunk_mut()?;
    *held = held::told(place);
    let (checked, rest) = rest.split_first_chunk_mut::<{ checks::TOLD }>()?;
    let bytes = heard(doors, rest, key)?;
    checks::tell(doors, checked, place, key, THERE.load(Relaxed), is_proved(place));
    Some(held.len() + checked.len() + bytes)
}

/// What the scripts are to hear from the sector `key`, which is read, and its state: the count of the events' bytes, the
/// events, the state. Its bytes.
fn heard(doors: &Doors, room: &mut [u8], key: u64) -> Option<usize> {
    let (length, rest) = room.split_first_chunk_mut()?;
    // What came from a sector nobody could name goes with the next one, if it could not go at once.
    happened::is_written(key);
    let events = events::take(rest, |of| of == key || of == 0)?;
    *length = (events as u32).to_le_bytes();
    let rest = rest.get_mut(events..)?;
    Some(length.len() + events + state(doors, rest)?)
}

/// What scripts are to see of the ships of the sector that is read (`told`), and what changed in it, into `room`; its bytes.
fn state(doors: &Doors, room: &mut [u8]) -> Option<usize> {
    let told = told::write(room)?;
    Some(told + piece(doors, room.get_mut(told..)?)?)
}

/// A turn of this PC's sector `key` is being read, or its parts go.
pub(super) fn is_read_now(key: u64) -> bool {
    told_key(JOB.get()) == Some(key)
}

/// The next part of what changed in the sector that is read, into `room`; its bytes.
fn piece(doors: &Doors, room: &mut [u8]) -> Option<usize> {
    usize::try_from((doors.piece)(room.as_mut_ptr(), room.len())).ok()
}

/// Do a record of `slot`: every PC, between two steps.
pub(super) fn record(slot: u32, kind: u8, numbers: &Numbers) {
    match kind {
        records::ASK => {
            if numbers[1] == u64::from(view_points::local_slot_now()) {
                match ASKED.iter().find(|asked| asked.get() == 0) {
                    Some(free) => free.set(numbers[0]),
                    None => {
                        LOST.fetch_add(1, Relaxed);
                    }
                }
            }
        }
        records::SUMS => {
            let key = numbers[pieces::KEY];
            if absent::is_word(numbers) {
                absent::heard(slot, numbers);
            } else if proofs::is_told(numbers) {
                if let Some(doors) = DOORS.get() {
                    proofs::answer(&doors, slot, key, numbers);
                }
            } else if checks::answers(numbers) != 0 {
                let known = DOORS
                    .get()
                    .and_then(|doors| checks::know(&doors, slot, key, PLAN.place_of(key), numbers));
                if let Some((place, apart)) = known {
                    proved(place, Some(apart));
                }
            } else if owner_now(key) == view_points::local_slot_now() {
                know(slot, key, numbers);
            }
        }
        _ if !parts::takes(slot, numbers) => {
            LOST.fetch_add(1, Relaxed);
        }
        _ => match numbers[pieces::MORE] {
            more if parts::is_followed(more) => part(slot, numbers),
            LOOSE => pass(slot, numbers),
            flow::GOES_ON => flowing(slot, numbers),
            _ => turn(slot, numbers),
        },
    }
}

/// Every PC: a part of a turn is here, and others follow. The others write it down, and the owner before a hand-over; nobody
/// hears or sees anything of it.
fn part(slot: u32, numbers: &Numbers) {
    let key = numbers[pieces::KEY];
    if owner_now(key) != slot {
        return; // the last part counts a turn that is late
    }
    shut(key, numbers[pieces::MORE]);
    if slot == view_points::local_slot_now() && !is_written_here(key) {
        return bases::keep_own(slot, numbers);
    }
    let Some((doors, state)) = DOORS.get().zip(bases::fetch(slot, numbers)) else {
        absent::breaks(slot);
        LOST.fetch_add(1, Relaxed);
        return;
    };
    let from = os::performance_counter();
    match u64::try_from(set(&doors, slot, numbers, state)) {
        Ok(apart) => MISSING.fetch_add(apart, Relaxed),
        Err(_) => {
            absent::breaks(slot);
            LOST.fetch_add(1, Relaxed)
        }
    };
    count_done(from);
}

/// The owner: another PC's sums of its sector `key` are here, which it asked for before the sector's first turn.
fn know(slot: u32, key: u64, numbers: &Numbers) {
    let here = DOORS.get().zip(pieces::fetch(slot, numbers)).zip(PLAN.place_of(key));
    let Some(((doors, sums), place)) = here else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    if KNOWN[place].load(Relaxed) != ASKING {
        return; // the answer is about an older turn: what the others have now is known better
    }
    KNOWN[place].store(ANSWERED, Relaxed);
    if (doors.know)(key, sums.as_ptr(), sums.len()) < 0 {
        LOST.fetch_add(1, Relaxed);
    }
}

/// Every PC: what changed in a sector that goes on at its owner's is here. The others write it down; nobody hears of it,
/// but from now on scripts see its ships as it says (`told`).
fn pass(slot: u32, numbers: &Numbers) {
    let key = numbers[pieces::KEY];
    let own = slot == view_points::local_slot_now();
    loose::count_done();
    if own && PLAN.place_of(key).is_some_and(travel::leaves_first) {
        PASSES.end();
    }
    if owner_now(key) != slot {
        LATE.fetch_add(1, Relaxed);
        return;
    }
    shut(key, LOOSE);
    let from = os::performance_counter();
    let parts = pieces::fetch(slot, numbers).and_then(told::parts);
    let Some((doors, (told, state))) = DOORS.get().zip(parts) else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    let mut is_written = !own;
    if !own {
        match u64::try_from(set(&doors, slot, numbers, state)) {
            Ok(missing) => loose::count_written(us_since(from), missing),
            Err(_) => {
                is_written = false;
                LOST.fetch_add(1, Relaxed);
            }
        }
    }
    absent::seen(slot, numbers, is_written);
    told::tell(key, told);
}

/// Every PC: the turn of a sector that goes on at its owner's is here. The others write it down; from now on scripts see
/// the sector as it says, also on the owner (`told`), and hear what happened in it.
fn flowing(slot: u32, numbers: &Numbers) {
    let key = numbers[pieces::KEY];
    let own = slot == view_points::local_slot_now();
    let parts = pieces::fetch(slot, numbers).and_then(|piece| {
        let mut from = Reader(piece);
        let bytes = from.word()? as usize;
        Some((from.bytes(bytes)?, told::parts(from.0)?))
    });
    let Some((doors, (happened, (told, state)))) = DOORS.get().zip(parts) else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    let from = os::performance_counter();
    let mut missing = 0;
    if owner_now(key) != slot {
        LATE.fetch_add(1, Relaxed);
    } else {
        shut(key, flow::GOES_ON);
        let mut is_written = !own;
        if !own {
            match u64::try_from(set(&doors, slot, numbers, state)) {
                Ok(apart) => missing = apart,
                Err(_) => {
                    is_written = false;
                    LOST.fetch_add(1, Relaxed);
                }
            }
        }
        absent::seen(slot, numbers, is_written);
        told::tell(key, told);
    }
    events::tell(happened);
    if own && let Some(place) = PLAN.place_of(key) {
        FLOWS.end(place);
        note_age(place, gate::tick());
    }
    flow::count_done(us_since(from), missing);
}

/// Write what `slot`, the owner, told of a sector into this world, with a record of these numbers; how many of its objects are
/// not here or otherwise, less than 0: it is no such piece.
fn set(doors: &Doors, slot: u32, numbers: &Numbers, state: &[u8]) -> i64 {
    let (key, part) = (numbers[pieces::KEY], numbers[pieces::PART] as u32);
    let is_followed = parts::is_followed(numbers[pieces::MORE]);
    put_stays::begins(numbers);
    carry(true);
    let apart = guard::finally(
        || (doors.set)(key, state.as_ptr(), state.len(), slot, part, is_followed.into()),
        || {
            carry(false);
            leave::as_is(true); // as every record is done
        },
    );
    leave::dead_stay();
    if numbers[pieces::MORE] != kind_of(false, false) {
        put_stays::ends(); // else behind the look at what the turn has made of the sector (`turn`)
    }
    apart
}

/// This PC hands its `sector` over in this step: the zones X4 made in it since its last turn go (`zones`), but for some when
/// all PCs look at the sector behind this (`is_looked_at`).
pub(super) fn end_untold(sector: u64, is_looked_at: bool) {
    if let Some(doors) = DOORS.get() {
        zones::end_untold(sector, true, is_looked_at, doors.alone);
    }
}

/// Every PC: a sector's piece is here; afterwards the sector is the same everywhere.
fn turn(slot: u32, numbers: &Numbers) {
    let key = numbers[pieces::KEY];
    let own = slot == view_points::local_slot_now();
    let is_owners = owner_now(key) == slot;
    // A sector a player has come into since does not stand still: scripts look into it at its next carry.
    let same = played_waits::behind(key, is_owners && has_turn(key));
    let parts = bases::fetch(slot, numbers).and_then(|piece| {
        let mut from = Reader(piece);
        let (held, checked) = (from.bytes(held::TOLD)?, from.bytes(checks::TOLD)?);
        let bytes = from.word()? as usize;
        Some((held, checked, from.bytes(bytes)?, told::parts(from.0)?))
    });
    let Some((doors, (held, checked, heard, (told, state)))) = DOORS.get().zip(parts) else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    let from = os::performance_counter();
    if !is_owners {
        LATE.fetch_add(1, Relaxed);
    } else {
        let mut is_written = false;
        if !own || is_written_here(key) {
            match u64::try_from(set(&doors, slot, numbers, state)) {
                Ok(apart) => {
                    is_written = true;
                    MISSING.fetch_add(apart, Relaxed)
                }
                Err(_) => LOST.fetch_add(1, Relaxed),
            };
        }
        absent::seen(slot, numbers, is_written);
        let closes = if own { is_closed(key) } else { shuts(numbers[pieces::MORE]) };
        if closes && own {
            zones::end_untold(key, false, true, doors.alone);
        }
        if closes {
            zones::end_strays(key, false);
        }
        if closes
            && is_written
            && let Some(sector) = leave::here(key)
        {
            bodies_along::behind_a_turn(sector);
        }
    }
    if is_owners {
        shut(key, numbers[pieces::MORE]);
    }
    let asked = os::performance_counter();
    let is_last = numbers[pieces::MORE] == proofs::LAST;
    let answer =
        is_owners.then(|| checks::look(&doors, slot, key, checked, THERE.load(Relaxed), is_last)).flatten();
    put_stays::ends();
    let from = from + (os::performance_counter() - asked); // a test's own time is in no goal
    if let Some(place) = PLAN.place_of(key).filter(|_| same == Same::One(key)) {
        if !own {
            held::compare(place, key, held);
        }
        held::begin(place, key);
    }
    if is_owners {
        told::tell(key, told);
    }
    let before = events::told();
    looks::while_same(same, || events::tell(heard));
    let looked = looks::go(same);
    if own && let Some(place) = PLAN.place_of(key) {
        let stage = stage_after(place);
        note_age(place, gate::tick());
        STAGE[place].store(stage, Relaxed);
        checks::is_here(place);
        count_still(stood(place, gate::tick()));
    }
    DONE.fetch_add(1, Relaxed);
    count_done(from);
    if let Some(name) = answer {
        checks::answer(&doors, slot, key, name); // into the room the turn was in: nothing of that is wanted any longer
    }
    (doors.note)(key, slot, numbers[pieces::BYTES_AT], events::told() - before, looked);
}

/// What C asks (session/own_snap/own_snap.h, ops 20 and 21).
mod to_c {
    use x4::c::slice;

    use super::super::clock::{Part, count};

    x4::c_api_function! { [] x4sown turns_by(doors: *const super::Doors) =
    super::DOORS.set(slice(doors, 1).first().copied()) }
    x4::c_api_function! { [] x4sown turns_go(tick: u64, text: *const u8, length: usize) =
    count(Part::Turns, || super::go(tick, slice(text, length))) }
    x4::c_api_function! { [] x4sown turn_closes(sector: u64) -> i32 = super::is_closed(sector).into() }
    x4::c_api_function! { [] x4sown turn_brief(sector: u64) -> i32 = super::is_brief(sector).into() }
    x4::c_api_function! { [] x4sown turn_early(sector: u64) -> i32 = super::is_early(sector).into() }
    x4::c_api_function! { [] x4sown solvers_later(n: u32) = super::leave_solvers(n) }
    x4::c_api_function! { [] x4sown turn_flies(sector: u64) -> i32 = super::missed::is_listed(sector).into() }
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_tu_told", TOLD.load(Relaxed));
    row.u64("sown_tu_bytes", BYTES.load(Relaxed));
    row.u64("sown_tu_longest", LONGEST.load(Relaxed));
    row.u64("sown_tu_done", DONE.load(Relaxed));
    row.u64("sown_tu_asked", QUESTIONS.load(Relaxed));
    row.u64("sown_tu_own", OWN_READ.load(Relaxed));
    checks::fields(row);
    proofs::fields(row);
    row.u64("sown_tu_missing", MISSING.load(Relaxed));
    row.u64("sown_tu_late", LATE.load(Relaxed));
    row.u64("sown_tu_proved", PROVED.load(Relaxed));
    row.u64("sown_tu_unproved", UNPROVED.load(Relaxed));
    row.u64("sown_tu_again", AGAIN.load(Relaxed));
    row.u64("sown_tu_lost", LOST.load(Relaxed));
    row.u64("sown_tu_still", STILL_STEPS.load(Relaxed));
    row.u64("sown_tu_still_max", STILL_MAX.load(Relaxed));
    row.u64("sown_tu_most", MOST_STAND.load(Relaxed));
    row.u64("sown_tu_us", READ_US.load(Relaxed));
    row.u64("sown_tu_us_max", READ_MAX_US.load(Relaxed));
    row.u64("sown_tu_begin_max", BEGIN_MAX_US.load(Relaxed));
    row.u64("sown_tu_end_max", END_MAX_US.load(Relaxed));
    row.u64("sown_tu_done_max", DONE_MAX_US.load(Relaxed));
}

/// That part of the PERF_MORE row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_tu_unlike", UNLIKE[0].load(Relaxed));
    row.u64("sown_tu_unlike_n", UNLIKE[1].load(Relaxed));
    row.hex_u64("sown_tu_unlike_in", UNLIKE[2].load(Relaxed));
    row.u64("sown_tu_unlike_at", UNLIKE[3].load(Relaxed));
    row.u64("sown_tu_first", FIRST_READS.load(Relaxed));
    row.u64("sown_tu_unread", UNREAD_STEPS.load(Relaxed));
    row.u64("sown_tu_unread_max", UNREAD_MAX.load(Relaxed));
    row.u64("sown_tu_us_over", READ_OVER.load(Relaxed));
    row.u64("sown_tu_us_before", BEFORE_MAX_US.load(Relaxed));
    row.u64("sown_tu_done_over", DONE_OVER.load(Relaxed));
    let [brief, whole] = [0, 1].map(|at: usize| HURRIED[at].load(Relaxed));
    row.u64("sown_tu_brief", brief);
    row.u64("sown_tu_whole", whole);
    row.u64("sown_tu_brief_age", BRIEF_AGES[0].load(Relaxed).checked_div(brief).unwrap_or(0));
    row.u64("sown_tu_brief_age_max", BRIEF_AGES[1].load(Relaxed));
}
