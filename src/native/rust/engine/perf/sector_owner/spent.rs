//! What a step costs by whose sector it is spent on: nobody's (every PC works it out), this PC's own, or ANOTHER PC's, which
//! writes over it in its next turn. The last one is what sharing could still save. `clock` counts the owners' own work and
//! this PC's sectors; here is what a PC does for ships it does not decide for: their turns in the pathing pass (on all its
//! threads together, so more than the pass is long), their scripts, the events delivered to them, and the Moves of sectors
//! that fly while they are handed over.
//!
//! `X4MP_SECTOR_SPENT=N`, each PC's own (it changes nothing but the row; unset or 0: off): one step in N on average is
//! counted, picked by the step's number alone, so no rhythm of the game falls together with it. MEASURED: nothing yet. An
//! event's time has that of the scripts it starts in it, and those are not counted again.
//!
//! With it on, whatever N is, each sector that gets an owner is timed as well (`Laps`): its first notes are all taken in one
//! step. MEASURED on kits 0490 and 0491: up to 24 and 36 ms in one step, by what is not known.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{navigation_agent, sector};
use x4::{Address, Cell, Row, gate, image, lockstep, net, os};

use super::plan::{NAMED_MAX, number};
use super::{Decides, PLAN, decides, leave, local, paused};

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_SPENT";
/// Whose: `Decides` as an index.
const WHOSE: usize = 3;
/// What is counted: see `Kind`.
const KINDS: usize = 4;

/// What a step's time goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Ships in the pathing pass.
    Path,
    /// Scripts of ships and stations.
    Scripts,
    /// Events delivered to what lies in a sector.
    Events,
    /// Moves of whole sectors that have an owner.
    Moves,
}

/// One kind's time and number, by whose.
struct Spent {
    /// The nanoseconds.
    ns: [AtomicU64; WHOSE],
    /// How many ships, scripts, events or Moves.
    count: [AtomicU64; WHOSE],
}

impl Spent {
    /// Nothing yet.
    const fn new() -> Self {
        Self { ns: [const { AtomicU64::new(0) }; WHOSE], count: [const { AtomicU64::new(0) }; WHOSE] }
    }
}

/// One step in so many; 0: none.
static ONE_IN: AtomicU64 = AtomicU64::new(0);
/// The step that runs is counted,
static NOW: AtomicBool = AtomicBool::new(false);
/// and the pass released last, which may go on into the next one.
static IN_PASS: AtomicBool = AtomicBool::new(false);
/// How many were.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// By `Kind`.
static ALL: [Spent; KINDS] = [const { Spent::new() }; KINDS];
/// Ships whose turn in the pass was worked out in full, by whose.
static FULL: [AtomicU64; WHOSE] = [const { AtomicU64::new(0) }; WHOSE];
/// The named sectors in memory, in rising order, the lowest bits saying whose (`marked`): for the pass of this step.
static NAMED: [AtomicUsize; NAMED_MAX] = [const { AtomicUsize::new(0) }; NAMED_MAX];
/// How many.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// The bits of an address that are free for it.
const MARK: usize = 3;
/// On the frame thread: an event or a script is counted already.
static OPEN: Cell<bool> = Cell::new(false);
/// The scope of the script that is counted, its beginning and whose it is; a scope of 0: none.
static SCRIPT: Cell<(usize, u64, usize)> = Cell::new((0, 0, 0));
/// The beginning of the event that is counted and whose it is; a beginning of 0: none.
static EVENT: Cell<(u64, usize)> = Cell::new((0, 0));

/// What the first notes of a sector that gets an owner are made of (`told::begin`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum First {
    /// All that is in it is listed.
    List,
    /// The spaces ships have taken in its zones.
    Spaces,
    /// What stations and players' ships have in store.
    Stores,
    /// What the worn modules of stations make.
    Modules,
    /// All other notes of each object.
    Notes,
}

/// By `First`, in nanoseconds.
static FIRST: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// How many sectors got an owner,
static FIRST_SECTORS: AtomicU64 = AtomicU64::new(0);
/// the longest of them in nanoseconds,
static FIRST_LONGEST: AtomicU64 = AtomicU64::new(0);
/// and how many objects that one had.
static FIRST_OBJECTS: AtomicU64 = AtomicU64::new(0);

/// The time of one sector's first notes: when they began and when the last part of them ended; None: not timed.
pub(super) struct Laps(Option<[u64; 2]>);

/// A sector gets its owner.
pub(super) fn first_notes() -> Laps {
    Laps::new(ONE_IN.load(Relaxed) != 0)
}

impl Laps {
    /// It begins now.
    pub(super) fn new(timed: bool) -> Self {
        Self(timed.then(|| [os::now_ns(); 2]))
    }

    /// What was done since the last one was `part`.
    pub(super) fn lap(&mut self, part: First) {
        if let Some([_, last]) = &mut self.0 {
            let now = os::now_ns();
            FIRST[part as usize].fetch_add(now.saturating_sub(*last), Relaxed);
            *last = now;
        }
    }

    /// `run` is `part`, in the middle of the notes.
    pub(super) fn apart(&mut self, part: First, run: impl FnOnce()) {
        self.lap(First::Notes);
        run();
        self.lap(part);
    }

    /// The notes of a sector with so many `objects` are taken. The nanoseconds.
    pub(super) fn over(mut self, objects: usize) -> u64 {
        self.lap(First::Notes);
        let Some([begun, last]) = self.0 else { return 0 };
        let whole = last.saturating_sub(begun);
        FIRST_SECTORS.fetch_add(1, Relaxed);
        if whole > FIRST_LONGEST.load(Relaxed) {
            FIRST_LONGEST.store(whole, Relaxed);
            FIRST_OBJECTS.store(objects as u64, Relaxed);
        }
        whole
    }
}

/// `Decides` as an index of the tables here.
const fn index(decides: Decides) -> usize {
    match decides {
        Decides::Everyone => 0,
        Decides::Here => 1,
        Decides::Elsewhere => 2,
    }
}

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 8];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    ONE_IN.store(text.get(..length).and_then(number).unwrap_or(0), Relaxed);
    NOW.store(false, Relaxed);
    IN_PASS.store(false, Relaxed);
    STEPS.store(0, Relaxed);
    COUNT.store(0, Relaxed);
    OPEN.set(false);
    SCRIPT.set((0, 0, 0));
    EVENT.set((0, 0));
    for spent in &ALL {
        spent.ns.iter().chain(&spent.count).for_each(|number| number.store(0, Relaxed));
    }
    FULL.iter().chain(&FIRST).for_each(|number| number.store(0, Relaxed));
    [&FIRST_SECTORS, &FIRST_LONGEST, &FIRST_OBJECTS].map(|number| number.store(0, Relaxed));
}

/// Step `tick` is counted when one in `one_in` is (0: none).
pub(super) fn is_counted(tick: u64, one_in: u64) -> bool {
    one_in != 0 && lockstep::mix(tick).is_multiple_of(one_in)
}

/// A step begins, on the frame thread.
pub(crate) fn step_begin() {
    let one_in = ONE_IN.load(Relaxed);
    if one_in == 0 {
        return;
    }
    let counted = super::requested() && is_counted(gate::tick(), one_in);
    NOW.store(counted, Relaxed);
    STEPS.fetch_add(u64::from(counted), Relaxed);
    OPEN.set(false); // X4 may have thrown out of one
    SCRIPT.set((0, 0, 0));
    EVENT.set((0, 0));
}

/// Right before a pass is released, on the frame thread: whose the sectors are.
pub(super) fn before_pass() {
    let counted = NOW.load(Relaxed);
    IN_PASS.store(counted, Relaxed);
    if !counted {
        return;
    }
    let mut all = [0; NAMED_MAX];
    let mut count = 0;
    let named = (0..PLAN.count()).filter_map(|place| PLAN.named(place));
    let own = named.filter_map(|(key, _)| Some(leave::here(key)?.value() | index(decides(key))));
    for (to, own) in all.iter_mut().zip(own) {
        *to = own;
        count += 1;
    }
    all[..count].sort_unstable();
    NAMED.iter().zip(&all[..count]).for_each(|(to, &own)| to.store(own, Relaxed));
    COUNT.store(count, Relaxed); // the release is behind this
}

/// Whose the sector at `own` is among `count` marked ones of `all`, which rise.
pub(super) fn marked(all: &[AtomicUsize], own: usize) -> usize {
    let place = all.partition_point(|marked| marked.load(Relaxed) & !MARK < own);
    let found = all.get(place).map_or(0, |marked| marked.load(Relaxed));
    if own != 0 && found & !MARK == own { found & MARK } else { 0 }
}

/// Any thread of a pass: the beginning of what is counted; None in a step that is not.
#[inline]
pub(crate) fn begins() -> Option<u64> {
    IN_PASS.load(Relaxed).then(os::now_ns)
}

/// Any thread of a pass: `agent` and what flies with it, `count` ships of which `full` were worked out in full, are done.
pub(crate) fn flown(since: Option<u64>, agent: usize, count: u32, full: u32) {
    let Some(since) = since else {
        return;
    };
    let spent = os::now_ns().saturating_sub(since);
    if !image::mapped(sector::global::VTABLE.rva) {
        return;
    }
    let ship = Address::new(agent).offset(navigation_agent::COMPONENT).load_plain::<Address>();
    let own = paused::sector_of(ship, image::address(sector::global::VTABLE.rva).value());
    let whose = marked(&NAMED[..COUNT.load(Relaxed)], own);
    add(Kind::Path, whose, spent, u64::from(count));
    FULL[whose].fetch_add(u64::from(full), Relaxed);
}

/// Count it.
fn add(kind: Kind, whose: usize, ns: u64, count: u64) {
    let spent = &ALL[kind as usize];
    spent.ns[whose].fetch_add(ns, Relaxed);
    spent.count[whose].fetch_add(count, Relaxed);
}

/// Whose the object at `object` is.
fn whose(object: usize) -> usize {
    index(decides(local::sector_key(object)))
}

/// On the frame thread: something begins to be counted, unless it lies in something that is.
fn opens() -> bool {
    let opens = !OPEN.get();
    OPEN.set(true);
    opens
}

/// On the frame thread: X4 delivers an event to the object at `source`; 0: the outermost delivery is over.
pub(super) fn event(source: usize) {
    if !NOW.load(Relaxed) {
        return;
    }
    let (since, of) = EVENT.get();
    if source == 0 && since != 0 {
        EVENT.set((0, 0));
        OPEN.set(false);
        add(Kind::Events, of, os::now_ns().saturating_sub(since), 1);
    } else if source != 0 && opens() {
        let of = whose(source);
        EVENT.set((os::now_ns(), of));
    }
}

/// On the frame thread: `run` is the Move of a sector that `decides` works out.
pub(crate) fn moved<R>(decides: Decides, run: impl FnOnce() -> R) -> R {
    let since = NOW.load(Relaxed).then(os::now_ns);
    let result = run();
    if let Some(since) = since {
        add(Kind::Moves, index(decides), os::now_ns().saturating_sub(since), 1);
    }
    result
}

/// On the frame thread: X4 begins the script `context` of a ship or a station (0: a mission's) in the outermost scope
/// `scope`.
pub(super) fn script_begins(scope: usize, context: usize) {
    if context == 0 || !NOW.load(Relaxed) || !opens() {
        return;
    }
    let whose = index(decides(local::context_sector(context)));
    SCRIPT.set((scope, os::now_ns(), whose));
}

/// On the frame thread: the scope `scope` ends.
pub(super) fn script_ends(scope: usize) {
    let (counted, since, whose) = SCRIPT.get();
    if counted != 0 && counted == scope {
        SCRIPT.set((0, 0, 0));
        OPEN.set(false);
        add(Kind::Scripts, whose, os::now_ns().saturating_sub(since), 1);
    }
}

/// Add this file's counters to their row: each PC's own. The microseconds are those of the counted steps (`sown_fs_steps`)
/// alone; `all`: sectors nobody owns, `own`: this PC's, `away`: another's.
pub(super) fn fields(row: &mut Row<'_>) {
    if ONE_IN.load(Relaxed) == 0 {
        return;
    }
    row.u64("sown_fs_steps", STEPS.load(Relaxed));
    let us = |kind: Kind, whose: usize| ALL[kind as usize].ns[whose].load(Relaxed) / 1_000;
    let count = |kind: Kind, whose: usize| ALL[kind as usize].count[whose].load(Relaxed);
    row.u64("sown_fs_path_all_us", us(Kind::Path, 0)).u64("sown_fs_path_all", count(Kind::Path, 0));
    row.u64("sown_fs_path_own_us", us(Kind::Path, 1)).u64("sown_fs_path_own", count(Kind::Path, 1));
    row.u64("sown_fs_path_away_us", us(Kind::Path, 2)).u64("sown_fs_path_away", count(Kind::Path, 2));
    row.u64("sown_fs_full_all", FULL[0].load(Relaxed)).u64("sown_fs_full_own", FULL[1].load(Relaxed));
    row.u64("sown_fs_full_away", FULL[2].load(Relaxed));
    row.u64("sown_fs_script_all_us", us(Kind::Scripts, 0)).u64("sown_fs_script_all", count(Kind::Scripts, 0));
    row.u64("sown_fs_script_own_us", us(Kind::Scripts, 1)).u64("sown_fs_script_own", count(Kind::Scripts, 1));
    row.u64("sown_fs_script_away_us", us(Kind::Scripts, 2))
        .u64("sown_fs_script_away", count(Kind::Scripts, 2));
    row.u64("sown_fs_event_all_us", us(Kind::Events, 0)).u64("sown_fs_event_all", count(Kind::Events, 0));
    row.u64("sown_fs_event_own_us", us(Kind::Events, 1)).u64("sown_fs_event_own", count(Kind::Events, 1));
    row.u64("sown_fs_event_away_us", us(Kind::Events, 2)).u64("sown_fs_event_away", count(Kind::Events, 2));
    row.u64("sown_fs_move_own_us", us(Kind::Moves, 1)).u64("sown_fs_move_own", count(Kind::Moves, 1));
    row.u64("sown_fs_move_away_us", us(Kind::Moves, 2)).u64("sown_fs_move_away", count(Kind::Moves, 2));
    let first = |part: First| FIRST[part as usize].load(Relaxed) / 1_000;
    row.u64("sown_fs_first", FIRST_SECTORS.load(Relaxed));
    row.u64("sown_fs_first_list_us", first(First::List)).u64("sown_fs_first_spaces_us", first(First::Spaces));
    row.u64("sown_fs_first_stores_us", first(First::Stores));
    row.u64("sown_fs_first_modules_us", first(First::Modules));
    row.u64("sown_fs_first_notes_us", first(First::Notes));
    row.u64("sown_fs_first_longest_us", FIRST_LONGEST.load(Relaxed) / 1_000);
    row.u64("sown_fs_first_longest_objects", FIRST_OBJECTS.load(Relaxed));
}
