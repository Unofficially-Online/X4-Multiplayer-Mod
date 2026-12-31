//! The controllers' walk (path_determinism's list, path_stamp's plain stamps) made where the pass has each ship's
//! lines at hand: in the key stage, on its threads.
//!
//! The walk reads every ship's links (agent, ship, controller and back) one guarded word at a time, looks its key up
//! and stamps its controller with the step's time, all on the frame thread while the pass waits for it or it for the
//! pass. The key stage has just loaded the same ship and its key. Here each of its threads compares its ships' links and
//! keys with the last walk's records (`Linker`), keeps the ones that differ, and gives a controller whose refresh would
//! only store the time and the bank both. The frame thread then has the answer in one count: every ship as it was, or
//! the few that are new put in their places (`answer`), and the hash over the stamps (`stamped`). What is left to it as
//! ever: players' controllers, controllers that post events, their order, the sort.
//!
//! The same list, the same stamps and the same hashes as the walk's own; anything not covered is refused and the walk
//! runs. X4MP_PIPE_FAR=1 runs the walk all the same and compares.
use core::mem::offset_of;
use core::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use core::sync::atomic::{AtomicU32, AtomicU64};

use x4::data::{
    component, navigation_agent, navigation_controller, pathing_batch, pathing_batch_node, pathing_state,
    positional,
};
use x4::guard::{self, Filter};
use x4::mem::prefetch;
use x4::{Address, Cell, Row, image, os};

use super::third::{self, Jobs};
use super::{ON, VERIFY};
use crate::determinism::navigation::path_determinism::{
    self as walk, Item, KEY_CREATED, KEY_NONE, Member, Walked,
};
use crate::determinism::navigation::path_parallel::Task;
use crate::determinism::navigation::path_stamp::{self as stamp, ENTRY_BYTES, Kind};
use crate::perf::v3_register;

/// The most ships one walk takes (path_determinism's CAPACITY, path_parallel's MAX_TASKS).
const SHIPS: usize = 131_072;
/// The most batches of one pass (path_parallel's MAX_BATCHES).
const BATCHES: usize = 64;
/// The most controllers a step leaves to X4's refresh, or to the frame thread, that are kept here.
const FEW: usize = 512;
/// The bytes of one task (path_parallel's Task) and where its node is.
const TASK_BYTES: usize = size_of::<crate::determinism::navigation::path_parallel::Task>();
/// A task's node.
const TASK_NODE: usize = offset_of!(crate::determinism::navigation::path_parallel::Task, node);
/// A ship whose links or key are not the last walk's.
const NEW: u8 = 1;
/// A ship whose record is the last walk's, at another place (`Fresh::object`).
const MOVED: u8 = 2;

/// One batch as the last walk had it, or as this pass laid it out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    /// The batch.
    batch: usize,
    /// The cursor the pass leaves in it (0: the batch's own).
    cursor: usize,
    /// Its first record (walk) or task (pass).
    first: u32,
    /// Its ships.
    count: u32,
    /// The place of its list's first node among its tasks (the pass starts at the batch's own cursor).
    lead: u32,
}

impl Span {
    /// No batch.
    const NONE: Self = Self { batch: 0, cursor: 0, first: 0, count: 0, lead: 0 };

    /// The record of the `q`th task of the batch.
    #[inline(always)]
    fn record(&self, q: u32) -> u32 {
        self.first + if q >= self.lead { q - self.lead } else { q + self.count - self.lead }
    }

    /// The task of the batch's `p`th ship in its list's order.
    #[inline(always)]
    fn task(&self, p: u32) -> u32 {
        let q = p + self.lead;
        self.first + if q >= self.count { q - self.count } else { q }
    }
}

/// The batches of one layout.
#[derive(Clone, Copy)]
struct Spans {
    /// How many (0: not known).
    n: usize,
    /// Each one.
    at: [Span; BATCHES],
}

impl Spans {
    /// Not known.
    const NONE: Self = Self { n: 0, at: [Span::NONE; BATCHES] };

    /// The spans of the batches that are in the pass (`jobs`; None: all are), by job.
    fn of_pass(&self, jobs: Option<&Jobs>, batches: usize) -> Self {
        let Some(jobs) = jobs else { return *self };
        let mut spans = Self::NONE;
        if self.n != 0 {
            spans.n = batches.min(BATCHES);
            for (span, &place) in spans.at[..spans.n].iter_mut().zip(&jobs.places) {
                *span = self.at.get(usize::from(place)).copied().unwrap_or(Span::NONE);
            }
        }
        spans
    }

    /// All batches, these with those of `laid` (the pass's, by job) in their places.
    fn with(&self, jobs: &Jobs, laid: &Self) -> Self {
        let mut spans = *self;
        for (span, &place) in laid.at[..laid.n].iter().zip(&jobs.places) {
            spans.at[usize::from(place)] = *span;
        }
        let mut first = 0;
        for span in &mut spans.at[..spans.n] {
            span.first = first;
            first += span.count;
        }
        spans
    }

    /// The ships of all.
    fn ships(&self) -> u32 {
        self.at[..self.n].iter().map(|span| span.count).sum()
    }
}

/// One batch as path_parallel lays its tasks out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Start {
    /// The batch.
    pub batch: usize,
    /// Its first task's node.
    pub node: usize,
    /// Its first task.
    pub first: u32,
    /// Its tasks.
    pub count: u32,
}

impl Start {
    /// No batch.
    pub(crate) const NONE: Self = Self { batch: 0, node: 0, first: 0, count: 0 };
}

/// The pass whose tasks the agent map holds.
#[derive(Clone, Copy)]
struct Mapped {
    /// Its number (0: none).
    pass: u64,
    /// Its batches.
    n: usize,
    /// Each one.
    at: [Start; BATCHES],
}

/// What the walk would read of a ship that is not as the last walk had it.
#[derive(Clone, Copy)]
#[repr(C)]
struct Fresh {
    /// The ship.
    object: usize,
    /// Its controller.
    controller: usize,
    /// Its runtime ID.
    runtime: u64,
    /// 1: a stamped controller.
    admitted: u64,
}
x4::plain_struct!(Fresh { object, controller, runtime, admitted });

/// The walk's totals of the last list.
#[derive(Clone, Copy)]
struct Tally {
    /// Members not admitted.
    skipped: u64,
    /// Admitted without a key.
    unmapped: u64,
    /// Admitted with a created key.
    created: u64,
}

/// What the frame thread prepared before the release, for the pass to stamp.
#[derive(Clone, Copy)]
struct Clock {
    /// The step's game time, its bits.
    now: u64,
    /// The bank the controllers are refreshed from.
    bank: u32,
    /// Stamps may be made (path_stamp on, X4's refresh direct).
    ready: bool,
    /// X4's limit of the waypoint time.
    limit: f64,
    /// The time of the last step's stamps, its bits (0: not known).
    before: u64,
}

/// The last walk's batches: `seq`'s order (frame thread; the pass reads it).
static LAST: Cell<Spans> = Cell::new(Spans::NONE);
/// This pass's batches (pathing thread, read once `LAID` is).
static LAID_OUT: Cell<Spans> = Cell::new(Spans::NONE);
/// The tasks of the pass that is laid out, + 1; 0: no answer (the frame thread takes it).
static LAID: AtomicU32 = AtomicU32::new(0);
/// The passes that linked their ships, this one's number while it does (pathing thread).
static PASS: Cell<u64> = Cell::new(0);
/// The pass whose layout `LAST` is of (frame thread; the pathing thread reads it in a later pass).
static LAST_PASS: Cell<u64> = Cell::new(0);
/// The pass path_parallel's agent map holds the tasks of, and that pass's batches (pathing thread).
static MAPPED: Cell<Mapped> = Cell::new(Mapped { pass: 0, n: 0, at: [Start::NONE; BATCHES] });
/// The key stage links the ships in this pass (pathing thread, before the stage).
static LINKING: AtomicU32 = AtomicU32::new(0);
/// By task: 0 as the last walk had it, else `NEW`.
static LINK: Cell<[u8; SHIPS]> = Cell::new([0; SHIPS]);
/// By task: the links of a `NEW` one.
static FRESH: Cell<[Fresh; SHIPS]> =
    Cell::new([Fresh { object: 0, controller: 0, runtime: 0, admitted: 0 }; SHIPS]);
/// The records of a changed list while they are put together (frame thread).
static MADE: Cell<[Member; SHIPS]> = Cell::new([Member::ZERO; SHIPS]);
/// The totals of the last list.
static TALLY: Cell<Tally> = Cell::new(Tally { skipped: 0, unmapped: 0, created: 0 });
/// The gate stopped since the last release: the next one forgets the lists (they are another session's).
static STOPPED: AtomicU32 = AtomicU32::new(0);
/// The clock of this step.
static CLOCK: Cell<Clock> = Cell::new(Clock { now: 0, bank: 0, ready: false, limit: 0.0, before: 0 });
/// The list is this module's and the pass stamped at `CLOCK` (frame thread).
static STAMPED: Cell<bool> = Cell::new(false);
/// The order hash of the sorted list number `.0` (path_determinism's rebuilds).
static ORDER: Cell<(u64, u64)> = Cell::new((u64::MAX, 0));

/// Controllers with an owner other than X4's own controller class: tasks.
static OTHERS: Few<u32> = Few::new(0);
/// Controllers X4's refresh posts events for.
static EVENTS: Few<Item> = Few::new(Item::ZERO);
/// The ships as the last walk had them.
static MATCHED: AtomicU32 = AtomicU32::new(0);
/// The controllers stamped.
static PLAIN: AtomicU32 = AtomicU32::new(0);
/// The controllers neither stamped nor for X4's refresh.
static ODD: AtomicU32 = AtomicU32::new(0);

/// What happened (the status row).
struct Counters {
    /// Ships asked by the pass's threads (none of them the frame thread), and those threads' time in the key stage, ns.
    helped: [AtomicU64; 2],
    /// Lists answered from the key stage.
    lists: AtomicU64,
    /// Of those, every ship as it was.
    same: AtomicU64,
    /// Lists the walk made (refused here).
    walked: AtomicU64,
    /// Ships that were new.
    fresh: AtomicU64,
    /// Steps whose plain stamps the pass had made.
    stamps: AtomicU64,
    /// Controllers it stamped.
    stamped: AtomicU64,
    /// Steps whose stamps were refused.
    unstamped: AtomicU64,
    /// Verify: "not the same" for a list that was.
    careful: AtomicU64,
    /// Passes that kept the agent map.
    maps: AtomicU64,
    /// Verify: a list that is not the walk's, stamps that are not, a map that does not hold.
    wrong: [AtomicU64; 3],
}

/// The one record.
static COUNTERS: Counters = Counters {
    helped: [const { AtomicU64::new(0) }; 2],
    lists: AtomicU64::new(0),
    same: AtomicU64::new(0),
    walked: AtomicU64::new(0),
    fresh: AtomicU64::new(0),
    stamps: AtomicU64::new(0),
    stamped: AtomicU64::new(0),
    unstamped: AtomicU64::new(0),
    careful: AtomicU64::new(0),
    maps: AtomicU64::new(0),
    wrong: [const { AtomicU64::new(0) }; 3],
};

/// A few things any thread of the pass puts down and the frame thread reads after the layout.
struct Few<T: Copy + 'static> {
    /// How many were put down (more than `FEW`: some are lost).
    n: AtomicU32,
    /// They, in no order.
    at: Cell<[T; FEW]>,
}

impl<T: Copy> Few<T> {
    /// None yet; `empty` fills the table.
    const fn new(empty: T) -> Self {
        Self { n: AtomicU32::new(0), at: Cell::new([empty; FEW]) }
    }

    /// One more.
    fn put(&self, one: T) {
        let i = self.n.fetch_add(1, Relaxed) as usize;
        if i < FEW {
            self.at.set_at(i, one);
        }
    }

    /// How many; None: some were lost.
    fn count(&self) -> Option<usize> {
        let n = self.n.load(Relaxed) as usize;
        (n <= FEW).then_some(n)
    }
}

/// At the gate's stop: the next session of this process begins as a fresh process does.
pub(crate) fn restore() {
    STOPPED.store(1, Relaxed);
}

/// The frame thread, right before the pass's release: no answer yet; the clock the pass may stamp at.
pub(crate) fn before_release() {
    LAID.store(0, Relaxed);
    STAMPED.set(false);
    if STOPPED.swap(0, Relaxed) != 0 {
        // no pass runs here
        LAST.set(Spans::NONE);
        MAPPED.set(Mapped { pass: 0, n: 0, at: [Start::NONE; BATCHES] });
        CLOCK.set(Clock { now: 0, bank: 0, ready: false, limit: 0.0, before: 0 });
    }
    let last = CLOCK.get();
    let before = if last.ready { last.now } else { 0 };
    let mut clock = Clock { now: 0, bank: 0, ready: false, limit: 0.0, before };
    if super::mode() != 0
        && super::parts() & super::STAMPS != 0
        && let Some((now, bank, limit)) = stamp::clock()
    {
        clock = Clock { now, bank, ready: true, limit, before };
    }
    CLOCK.set(clock);
}

/// The pathing thread, before the key stage of a pass whose layout is announced after it (`late`).
pub(super) fn pass_begin(mode: u32, late: bool) {
    let on = mode != 0 && late && super::parts() & super::LISTS != 0;
    if on {
        PASS.set(PASS.get() + 1);
        OTHERS.n.store(0, Relaxed);
        EVENTS.n.store(0, Relaxed);
        for n in [&MATCHED, &PLAIN, &ODD] {
            n.store(0, Relaxed);
        }
    }
    LINKING.store(u32::from(on), Relaxed);
}

/// This pass's ships are linked (pathing thread).
pub(crate) fn linking() -> bool {
    LINKING.load(Relaxed) != 0
}

/// The pathing thread, every key piece done and the layout not told yet: every task has the agent it had in the last
/// pass, so the agent map still holds (the caller fills it otherwise). `starts`: this pass's batches.
pub(crate) fn same_tasks(tasks: u32, starts: impl Iterator<Item = Start>) -> bool {
    let was = MAPPED.get();
    let mut now = Mapped { pass: 0, n: 0, at: [Start::NONE; BATCHES] };
    if LINKING.load(Relaxed) == 0 {
        if was.pass != 0 {
            MAPPED.set(now);
        }
        return false;
    }
    now.pass = PASS.get();
    for start in starts {
        if now.n == BATCHES {
            now.pass = 0;
            break;
        }
        now.at[now.n] = start;
        now.n += 1;
    }
    MAPPED.set(now);
    // each task was compared with the record of `LAST`, the last pass's layout: the same place there, the same agent
    let same = now.pass != 0
        && (was.pass + 1, LAST_PASS.get() + 1) == (now.pass, now.pass)
        && MATCHED.load(Relaxed) == tasks
        && was.n == now.n
        && was.at[..was.n] == now.at[..now.n];
    COUNTERS.maps.fetch_add(u64::from(same), Relaxed);
    same
}

/// The last list is the last pass's, whole (the pathing thread, before a pass): what `Linker` compares with is what
/// that pass laid out.
pub(crate) fn follows() -> bool {
    let pass = PASS.get();
    pass != 0
        && LAST_PASS.get() == pass
        && MAPPED.get().pass == pass
        && LAST.get().n != 0
        && walk::STATE.walk.valid.is_set()
}

/// Every one of the `visits` ships of this pass is as the last walk had it (pathing thread, the key stage done).
pub(crate) fn as_before(visits: u32) -> bool {
    MATCHED.load(Relaxed) == visits
}

/// Verify: the kept map does not hold this pass's tasks.
pub(crate) fn map_wrong() {
    COUNTERS.wrong[2].fetch_add(1, Relaxed);
}

/// The last list is whole and of `batches` batches, and this step's stamps may be made (the pathing thread, before a
/// pass).
pub(super) fn whole(batches: u32) -> bool {
    CLOCK.get().ready
        && walk::STATE.walk.valid.is_set()
        && walk::STATE.order.valid.is_set()
        && LAST.get().n == batches as usize
}

/// Batch number `b` of the last list is `batch`, with `members` ships (the pathing thread, before a pass).
pub(super) fn as_last(b: usize, batch: usize, members: u64) -> bool {
    let last = LAST.get();
    b < last.n && last.at[b].batch == batch && u64::from(last.at[b].count) == members
}

/// One batch of the layout.
#[derive(Clone, Copy)]
pub(crate) struct Laid {
    /// The batch.
    pub batch: usize,
    /// Its first task.
    pub first: u32,
    /// Its tasks.
    pub count: u32,
    /// The cursor the pass leaves in it (0: its own).
    pub cursor_after: usize,
}

/// The pathing thread, the pass laid out (`tasks` in `batches`) and right before it says so.
pub(crate) fn laid_out(tasks: u32, batches: impl Iterator<Item = Laid>) {
    if LINKING.load(Relaxed) == 0 {
        return;
    }
    let mut spans = Spans::NONE;
    for laid in batches {
        if spans.n == BATCHES {
            return;
        }
        spans.at[spans.n] = Span {
            batch: laid.batch,
            cursor: laid.cursor_after,
            first: laid.first,
            count: laid.count,
            lead: 0,
        };
        spans.n += 1;
    }
    LAID_OUT.set(spans);
    LAID.store(tasks + 1, Release);
}

/// The key stage's view, one a chunk.
pub(crate) struct Linker {
    /// The last walk's batches (none when that walk is not whole).
    last: Spans,
    /// This pass's first tasks by batch.
    firsts: [u32; BATCHES],
    /// path_determinism's `seq`.
    seq: Address,
    /// X4's NavigationController vtable.
    vtable: usize,
    /// The step's clock.
    clock: Clock,
    /// The stamps are stored (not only told: verify).
    stores: bool,
    /// X4MP_V3_REGISTER left ships out of earlier steps.
    slept: bool,
    /// The chunk's ships as they were.
    matched: u32,
    /// The controllers stamped.
    plain: u32,
    /// The controllers neither stamped nor for X4's refresh.
    odd: u32,
    /// The ships asked.
    asked: u32,
    /// When the chunk began, ns.
    start: u64,
}

/// What the key stage knows of one task.
#[derive(Clone, Copy)]
pub(crate) struct Ship {
    /// The task.
    pub i: u32,
    /// Its batch.
    pub batch: u16,
    /// Its node.
    pub node: usize,
    /// The Agent.
    pub agent: usize,
    /// The ship (0: none).
    pub object: usize,
    /// Its key.
    pub key: u64,
    /// The key's class.
    pub klass: u32,
}

/// What the last walk's record says of a ship that nobody needs to look at (X4MP_V3_CARRY).
#[derive(Clone, Copy)]
pub(crate) struct Kept {
    /// Its key.
    pub key: u64,
    /// The key's class.
    pub klass: u32,
    /// The record.
    record: u32,
    /// It is where the pass looks for it (`Linker::record`).
    same: bool,
}

/// The place of `at` in the table `cell` of `T`.
#[inline(always)]
fn place<T: Copy, const N: usize>(cell: &Cell<[T; N]>, i: usize) -> Address {
    Address::new(cell.as_ptr() as usize + i * size_of::<T>())
}

impl Linker {
    /// For one chunk; None while the pass does not link.
    pub(crate) fn capture(firsts: impl Iterator<Item = u32>) -> Option<Self> {
        if LINKING.load(Relaxed) == 0 {
            return None;
        }
        let mut at = [0; BATCHES];
        let mut batches = 0;
        for (slot, first) in at.iter_mut().zip(firsts) {
            *slot = first;
            batches += 1;
        }
        let clock = CLOCK.get();
        let last = if walk::STATE.walk.valid.is_set() { LAST.get() } else { Spans::NONE };
        Some(Self {
            last: last.of_pass(third::jobs().as_ref(), batches),
            firsts: at,
            seq: Address::new(walk::TABLES.seq.as_ptr() as usize),
            vtable: image::address(navigation_controller::global::VTABLE.rva).value(),
            clock,
            stores: super::mode() == ON,
            slept: v3_register::leaving(),
            matched: 0,
            plain: 0,
            odd: 0,
            asked: 0,
            start: os::now_ns(),
        })
    }

    /// The line that names the ship's controller, asked for.
    #[inline]
    pub(crate) fn lines(&self, object: usize) {
        if object != 0 {
            prefetch(Address::new(object).offset(positional::MOVEMENT_CONTROLLER));
        }
    }

    /// The controller's lines and the bank's event bytes, asked for.
    #[inline]
    pub(crate) fn second_lines(&self, agent: usize, object: usize) {
        if object == 0 {
            return;
        }
        let controller = Address::new(object).offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
        if controller.is_null() {
            return;
        }
        prefetch(controller);
        prefetch(controller.offset(navigation_controller::AGENT));
        if self.clock.ready {
            prefetch(controller.offset(navigation_controller::proposed::REFRESH_TIME));
            prefetch(Address::new(agent).offset(
                navigation_agent::STATE_BANKS
                    + self.clock.bank as usize * pathing_state::BANK_SIZE as usize
                    + pathing_state::APPROACHING_WAYPOINT_TIME,
            ));
        }
    }

    /// The last walk's record of the ship's place (NULL: none).
    #[inline]
    fn record(&self, ship: &Ship) -> Address {
        let b = usize::from(ship.batch);
        if b >= self.last.n {
            return Address::NULL;
        }
        let q = ship.i - self.firsts[b];
        let span = &self.last.at[b];
        if q >= span.count {
            return Address::NULL;
        }
        self.seq.offset(span.record(q) as usize * size_of::<Member>())
    }

    /// Task `i`, whose ship was task `was` in the last pass, with the last walk's record of it: a stamped controller
    /// and a key, the same node in the same batch (the batches are the last pass's, in its order). None: it is looked
    /// at.
    #[inline]
    pub(crate) fn kept(&self, i: u32, task: &Task, was: u32) -> Option<Kept> {
        let b = usize::from(task.batch);
        if b >= self.last.n {
            return None;
        }
        let span = &self.last.at[b];
        let q = was.wrapping_sub(span.first);
        if q >= span.count {
            return None;
        }
        let record = span.record(q);
        let at = self.seq.offset(record as usize * size_of::<Member>());
        let key = at.offset(offset_of!(Member, saved)).load_plain::<u64>();
        let known = at.offset(offset_of!(Member, node)).load_plain::<usize>() == task.node
            && at.offset(offset_of!(Member, agent)).load_plain::<usize>() == task.agent
            && at.offset(offset_of!(Member, admitted)).load_plain::<u16>() != 0
            && key != 0;
        known.then(|| Kept {
            key,
            klass: u32::from(at.offset(offset_of!(Member, klass)).load_plain::<u16>()),
            record,
            same: i.wrapping_sub(self.firsts[b]) == q,
        })
    }

    /// `link` for a ship that nobody looks at: its record is `kept`'s. Its controller gets no stamp
    /// (`v3_register::unstamped`).
    #[inline]
    pub(crate) fn carries(&mut self, i: u32, kept: &Kept) {
        self.matched += u32::from(kept.same);
        if !kept.same {
            place(&FRESH, i as usize)
                .offset(offset_of!(Fresh, object))
                .store_plain::<usize>(kept.record as usize);
        }
        place(&LINK, i as usize).store_plain::<u8>(if kept.same { 0 } else { MOVED });
    }

    /// What `link` found of task `i` is what `kept` says.
    pub(crate) fn agrees(&self, i: u32, kept: &Kept) -> bool {
        let i = i as usize;
        let link = place(&LINK, i).load_plain::<u8>();
        if link == 0 || kept.same {
            return link == 0 && kept.same;
        }
        let record = self.seq.offset(kept.record as usize * size_of::<Member>());
        let fresh = place(&FRESH, i).load_plain::<Fresh>();
        fresh.object == record.offset(offset_of!(Member, object)).load_plain::<usize>()
            && fresh.controller == record.offset(offset_of!(Member, controller)).load_plain::<usize>()
            && fresh.runtime == record.offset(offset_of!(Member, runtime)).load_plain::<u64>()
            && fresh.admitted == 1
    }

    /// The walk's questions about one ship: its links and its key against the last walk's record, then its stamp. True:
    /// the controller is the ship's own and its refresh would only have stored the stamp.
    #[inline]
    pub(crate) fn link(&mut self, ship: &Ship) -> bool {
        self.asked += 1;
        let agent = Address::new(ship.agent);
        let object = Address::new(ship.object);
        let mut controller = Address::NULL;
        let mut runtime = 0u64;
        let mut own = true;
        let mut rides = false;
        // as the walk: every word is read only when the one before it holds
        let admitted = !object.is_null()
            && {
                let first = object.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
                (controller, rides) = walk::path_of(first, Address::new(self.vtable), |at| at.load_plain());
                !controller.is_null()
            }
            && {
                own = !rides && controller.load_plain::<usize>() == self.vtable;
                controller.offset(navigation_controller::OWNER).load_plain::<Address>() == object
            }
            && controller.offset(navigation_controller::AGENT).load_plain::<Address>() == agent
            && controller.offset(navigation_controller::STATE_SLOTS).load_plain::<Address>()
                == agent.offset(navigation_agent::STATE_BANKS)
            && {
                runtime = object.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
                runtime != 0
            };
        let (key, klass) = if admitted { (ship.key, ship.klass) } else { (0, KEY_NONE) };
        let record = self.record(ship);
        let same = !record.is_null()
            && record.offset(offset_of!(Member, node)).load_plain::<usize>() == ship.node
            && record.offset(offset_of!(Member, agent)).load_plain::<Address>() == agent
            && record.offset(offset_of!(Member, object)).load_plain::<Address>() == object
            && record.offset(offset_of!(Member, controller)).load_plain::<Address>() == controller
            && record.offset(offset_of!(Member, runtime)).load_plain::<u64>() == runtime
            && record.offset(offset_of!(Member, saved)).load_plain::<u64>() == key
            && record.offset(offset_of!(Member, admitted)).load_plain::<u16>() == u16::from(admitted)
            && u32::from(record.offset(offset_of!(Member, klass)).load_plain::<u16>()) == klass;
        let i = ship.i as usize;
        if same {
            self.matched += 1;
            place(&LINK, i).store_plain::<u8>(0);
        } else {
            place(&FRESH, i).store_plain(Fresh {
                object: ship.object,
                controller: controller.value(),
                runtime,
                admitted: u64::from(admitted),
            });
            place(&LINK, i).store_plain::<u8>(NEW);
        }
        if !own && admitted {
            if rides && self.slept && self.clock.ready {
                slept(controller, &self.clock);
            }
            OTHERS.put(ship.i); // a player's, a riding ship's, or none of ours: the frame thread asks
            return false;
        }
        admitted && self.clock.ready && self.stamp(controller, key, klass, runtime)
    }

    /// The stamp of a ship's own controller: X4's refresh would only store the two words, or it is kept for X4.
    #[inline]
    fn stamp(&mut self, controller: Address, key: u64, klass: u32, runtime: u64) -> bool {
        if self.slept {
            slept(controller, &self.clock);
        }
        let kind = kind(controller, &self.clock);
        match kind {
            Kind::Plain => {
                if self.stores {
                    store(controller, &self.clock);
                }
                self.plain += 1;
            }
            Kind::Event => EVENTS.put(Item::of(key, klass, runtime, controller)),
            Kind::Current | Kind::Stale => self.odd += 1,
        }
        matches!(kind, Kind::Plain)
    }

    /// The chunk's counts.
    pub(crate) fn done(&self) {
        MATCHED.fetch_add(self.matched, Relaxed);
        PLAIN.fetch_add(self.plain, Relaxed);
        COUNTERS.helped[0].fetch_add(u64::from(self.asked), Relaxed);
        COUNTERS.helped[1].fetch_add(os::now_ns().saturating_sub(self.start), Relaxed);
        if self.odd != 0 {
            ODD.fetch_add(self.odd, Relaxed);
        }
    }
}

/// What X4's refresh would do with `controller` at the step's clock (path_stamp's question).
#[inline]
fn kind(controller: Address, clock: &Clock) -> Kind {
    let bank = clock.bank as usize;
    let state = controller.offset(navigation_controller::STATE_SLOTS).load_plain::<Address>();
    let entry = controller.offset(navigation_controller::TRANSITIONS).load_plain::<Address>();
    let state = if state.is_null() { state } else { state.offset(bank * pathing_state::BANK_SIZE as usize) };
    let entry = if entry.is_null() { entry } else { entry.offset(bank * ENTRY_BYTES) };
    stamp::kind_of_with_ptrs(controller, f64::from_bits(clock.now), clock.bank, state, entry, clock.limit)
}

/// A ship that slept was not stamped in the last step. Its last stamp may name the bank read now, and X4's refresh
/// would pass it over; stamped in every step it would name the other one (and be of the last step at least).
#[inline]
fn slept(controller: Address, clock: &Clock) {
    let bank = controller.offset(navigation_controller::REFRESHED_BANK);
    let time = controller.offset(navigation_controller::proposed::REFRESH_TIME).load_plain::<f64>();
    if bank.load_plain::<u32>() == clock.bank && time <= f64::from_bits(clock.before) {
        bank.store_plain::<u32>(clock.bank ^ 1);
    }
}

/// The two words of a plain stamp.
#[inline]
fn store(controller: Address, clock: &Clock) {
    controller.offset(navigation_controller::proposed::REFRESH_TIME).store_plain::<u64>(clock.now);
    controller.offset(navigation_controller::REFRESHED_BANK).store_plain::<u32>(clock.bank);
}

/// A list answered here.
struct Told {
    /// What the walk would return.
    walked: Walked,
    /// Its members.
    members: u32,
    /// Its hash.
    hash: u64,
    /// The players' controllers.
    players: u32,
    /// The ships that ride.
    riders: u32,
    /// Its batches, for the next one.
    spans: Spans,
    /// The pass that laid them out.
    pass: u64,
    /// Its totals.
    tally: Tally,
    /// The first record that `MADE` holds (from it on; `members`: none changed).
    from: u32,
}

/// The walk's questions about the pass's batches (frame thread, inside a guard): their order and each one's first
/// node. `last`: what the last walk knew of them.
fn batches_now(tasks: u32, last: &Spans) -> Option<Spans> {
    let mut spans = LAID_OUT.get();
    let mut next = 0;
    for b in 0..spans.n {
        let span = &mut spans.at[b];
        if span.first != next {
            return None;
        }
        next += span.count;
        let batch = Address::new(span.batch);
        if u64::from(span.count) != batch.offset(pathing_batch::proposed::MEMBER_COUNT).load_plain::<u64>() {
            return None;
        }
        if span.cursor == 0 {
            span.cursor = batch.offset(pathing_batch::RESUME_NODE).load_plain::<usize>();
        }
        if span.count == 0 {
            continue;
        }
        let sentinel = batch.offset(pathing_batch::proposed::SENTINEL).load_plain::<Address>();
        if sentinel.is_null() {
            return None;
        }
        let head = sentinel.offset(pathing_batch_node::proposed::NEXT.offset).load_plain::<usize>();
        let first = span.first;
        let is_head = |q: u32| node_of(first + q) == head;
        let hint = if b < last.n { last.at[b].lead } else { 0 };
        span.lead =
            if hint < span.count && is_head(hint) { hint } else { (0..span.count).find(|&q| is_head(q))? };
    }
    (next == tasks).then_some(spans)
}

/// Task `i`'s node.
#[inline]
fn node_of(i: u32) -> usize {
    tasks().offset(i as usize * TASK_BYTES + TASK_NODE).load_plain::<usize>()
}

/// path_parallel's tasks.
#[inline]
fn tasks() -> Address {
    crate::determinism::navigation::path_parallel::tasks_table()
}

/// The players' controllers among the ships, and the ships that ride as a highway's traffic: all `OTHERS` must be one
/// or the other (as the walk admits them).
fn players(vtable: Address) -> Option<(u32, u32)> {
    let (mut players, mut riders) = (0, 0);
    for k in 0..OTHERS.count()? {
        let (controller, rides) = controller_of(OTHERS.at.at(k), vtable)?;
        let own = controller.load_plain::<Address>();
        if !walk::admits(own, vtable) {
            return None;
        }
        players += u32::from(own != vtable);
        riders += u32::from(rides);
    }
    Some((players, riders))
}

/// The controller of task `i` that follows its path, read again, and whether the ship rides.
fn controller_of(i: u32, vtable: Address) -> Option<(Address, bool)> {
    let agent = tasks().offset(i as usize * TASK_BYTES).load_plain::<Address>();
    let object = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
    if object.is_null() {
        return None;
    }
    let first = object.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    let (controller, rides) = walk::path_of(first, vtable, |at| at.load_plain());
    (!controller.is_null()).then_some((controller, rides))
}

/// The walk's hash over the records `at` gives.
fn hash_of(spans: &Spans, at: impl Fn(u32) -> (u64, usize)) -> u64 {
    let mut hash = walk::WALK_SEED;
    let mut k = 0;
    for span in &spans.at[..spans.n] {
        hash = walk::walk_step(hash, u64::from(span.count));
        for _ in 0..span.count {
            let (key, node) = at(k);
            hash = walk::walk_member(hash, key ^ u64::from(node == span.cursor));
            k += 1;
        }
    }
    hash
}

/// The records from the first changed one on put together in `MADE`: the last walk's where the key stage found them
/// the same, else what it read. Returns that first one. `spans`: all batches; `laid`: the pass's by job (`jobs`), a
/// batch that is not in it is as it was.
fn put_together(spans: &Spans, laid: &Spans, jobs: Option<&Jobs>, last: &Spans, generation: u32) -> u32 {
    let job = |b: usize| match jobs {
        None => Some(b),
        Some(jobs) => jobs.places[..laid.n].iter().position(|&place| usize::from(place) == b),
    };
    let ids = crate::determinism::navigation::path_parallel::ids_table();
    let classes = crate::determinism::navigation::path_parallel::classes_table();
    let mut from = None;
    let mut k = 0;
    for (b, span) in spans.at[..spans.n].iter().enumerate() {
        let tasks_of = job(b).map(|j| laid.at[j]);
        for p in 0..span.count {
            let i = tasks_of.map_or(0, |laid| laid.task(p));
            let link = if tasks_of.is_some() { LINK.at(i as usize) } else { 0 };
            let new = link == NEW;
            let was = match &tasks_of {
                None => last.at[b].first + p,
                Some(_) if new => u32::MAX,
                Some(_) if link == MOVED => FRESH.at(i as usize).object as u32,
                Some(laid) => last.at[b].record(i - laid.first),
            };
            if from.is_none() && was != k {
                from = Some(k);
            }
            if from.is_some() {
                let record = if new {
                    let fresh = FRESH.at(i as usize);
                    let admitted = fresh.admitted != 0;
                    let task = tasks().offset(i as usize * TASK_BYTES);
                    Member {
                        node: Address::new(node_of(i)),
                        agent: task.load_plain::<Address>(),
                        object: Address::new(fresh.object),
                        controller: Address::new(fresh.controller),
                        runtime: fresh.runtime,
                        saved: if admitted { ids.offset(i as usize * 8).load_plain::<u64>() } else { 0 },
                        admitted: u16::from(admitted),
                        klass: if admitted {
                            classes.offset(i as usize * 4).load_plain::<u32>() as u16
                        } else {
                            KEY_NONE as u16
                        },
                        generation,
                        ..Member::ZERO
                    }
                } else {
                    walk::TABLES.seq.at(was as usize)
                };
                MADE.set_at(k as usize, record);
            }
            k += 1;
        }
    }
    from.unwrap_or(k)
}

/// The walk's answer from the key stage's (frame thread, the pass laid out); None: it does not cover this step.
/// Nothing is written but `MADE`.
fn told(vtable: Address, generation: u32) -> Option<Told> {
    let visited = LAID.swap(0, AcqRel).checked_sub(1)?;
    let jobs = third::jobs();
    let jobs = jobs.as_ref();
    let last = LAST.get();
    let seen = last.of_pass(jobs, LAID_OUT.get().n);
    let laid = batches_now(visited, &seen)?;
    let (players, riders) = players(vtable)?;
    let spans = jobs.map_or(laid, |jobs| last.with(jobs, &laid));
    let members = spans.ships();
    let whole = walk::STATE.walk.valid.is_set();
    if jobs.is_some() && (!whole || last.n == 0) {
        return None; // the batches left out are not known
    }
    // X4MP_V3_REGISTER: a ship nobody visited is as it was (one carried over by X4MP_V3_CARRY is in `MATCHED`)
    let matched = MATCHED.load(Relaxed) + v3_register::unasked();
    let as_it_was = whole
        && matched == visited
        && members == walk::STATE.walk.members.get()
        && laid.n == seen.n
        && spans.n == last.n
        && spans.at[..spans.n]
            .iter()
            .zip(&last.at)
            .all(|(x, y)| (x.first, x.count, x.lead) == (y.first, y.count, y.lead));
    let mut tally = TALLY.get();
    let (from, hash) = if as_it_was {
        let cursors = spans.at[..spans.n].iter().zip(&last.at).all(|(x, y)| x.cursor == y.cursor);
        let of = |k: u32| {
            let e = place(&walk::TABLES.seq, k as usize);
            (
                e.offset(offset_of!(Member, saved)).load_plain::<u64>(),
                e.offset(offset_of!(Member, node)).load_plain::<usize>(),
            )
        };
        (members, if cursors { walk::STATE.walk.hash.get() } else { hash_of(&spans, of) })
    } else {
        let from = put_together(&spans, &laid, jobs, &last, generation);
        let at = |k: u32| {
            let table = if k < from { &walk::TABLES.seq } else { &MADE };
            table.at(k as usize)
        };
        tally = Tally { skipped: 0, unmapped: 0, created: 0 };
        for k in 0..members {
            let e = at(k);
            tally.skipped += u64::from(e.admitted == 0);
            tally.unmapped += u64::from(e.admitted != 0 && e.saved == 0);
            tally.created += u64::from(e.admitted != 0 && e.saved != 0 && u32::from(e.klass) == KEY_CREATED);
        }
        let hash = hash_of(&spans, |k| {
            let e = at(k);
            (e.saved, e.node.value())
        });
        COUNTERS.fresh.fetch_add(u64::from(visited.saturating_sub(matched)), Relaxed);
        (from, hash)
    };
    let walked =
        Walked { skipped: tally.skipped, unmapped: tally.unmapped, created: tally.created, same: as_it_was };
    Some(Told { walked, members, hash, players, riders, spans, pass: PASS.get(), tally, from })
}

/// path_determinism's walk asks here first (frame thread, its identity generation read): the answer, or None and the
/// walk runs. In verify `walk` runs all the same and both are compared.
pub(crate) fn answer(
    manager: Address,
    vtable: Address,
    generation: u32,
    walk: impl FnOnce() -> Option<Walked>,
) -> Option<Walked> {
    if super::mode() == 0 {
        return walk();
    }
    let state = &walk::STATE.walk;
    let verify = super::mode() == VERIFY;
    let laid = LAID.load(Acquire) != 0;
    let told = if laid && state.manager.get() == manager {
        guard::catch(Filter::Any, || told(vtable, generation)).ok().flatten()
    } else {
        None
    };
    let clock = CLOCK.get();
    let Some(told) = told else {
        COUNTERS.walked.fetch_add(1, Relaxed);
        LAST.set(Spans::NONE);
        STAMPED.set(false);
        return walk();
    };
    let c = &COUNTERS;
    c.lists.fetch_add(1, Relaxed);
    c.same.fetch_add(u64::from(told.walked.same), Relaxed);
    if verify {
        let truth = walk();
        // "not the same" where the walk says "the same" only costs the list a rebuild: after a step that walked,
        // `LAST` knows nothing. The other way round would keep an old list.
        let says = |t: &Walked| {
            (t.skipped, t.unmapped, t.created)
                == (told.walked.skipped, told.walked.unmapped, told.walked.created)
                && (t.same || !told.walked.same)
        };
        let careful = truth.as_ref().is_some_and(|t| t.same && !told.walked.same);
        c.careful.fetch_add(u64::from(careful), Relaxed);
        let right = truth.as_ref().is_some_and(says)
            && (state.members.get(), state.hash.get(), state.players.get(), state.riders.get())
                == (told.members, told.hash, told.players, told.riders)
            && (told.from..told.members).all(|k| {
                let (x, y) = (MADE.at(k as usize), walk::TABLES.seq.at(k as usize));
                Member { generation: 0, sealed_miss: 0, ..x } == Member { generation: 0, sealed_miss: 0, ..y }
            });
        c.wrong[0].fetch_add(u64::from(!right), Relaxed);
        LAST.set(if right { told.spans } else { Spans::NONE });
        LAST_PASS.set(told.pass);
        TALLY.set(told.tally);
        STAMPED.set(clock.ready);
        return truth;
    }
    if told.from < told.members {
        let (from, to) = (told.from as usize, told.members as usize);
        walk::TABLES.seq.with_mut(|seq| MADE.with_mut(|made| seq[from..to].copy_from_slice(&made[from..to])));
    }
    state.members.set(told.members);
    state.valid.set(true);
    state.manager.set(manager);
    state.hash.set(told.hash);
    state.players.set(told.players);
    state.riders.set(told.riders);
    LAST.set(told.spans);
    LAST_PASS.set(told.pass);
    TALLY.set(told.tally);
    STAMPED.set(clock.ready);
    Some(told.walked)
}

/// The plain stamps' result (path_stamp's pass over the list).
pub(crate) struct Stamps {
    /// The order hash.
    pub order: u64,
    /// The stamp hash.
    pub stamp: u64,
    /// The controllers stamped without X4.
    pub plain: u64,
    /// The controllers left to X4's refresh, in the list's order (`late`).
    pub late: u32,
}

/// Player controllers stamped by the frame thread, the events sorted into the list's order. None: not covered (never
/// with batches left out: the pass over the list would stamp their ships too, and some may be gone; what is not
/// stamped here X4 refreshes when it is asked for).
fn gather(clock: &Clock, count: u32, stores: bool) -> Option<(u64, usize)> {
    let some = third::on().then_some(FEW);
    if some.is_none() && ODD.load(Relaxed) != 0 {
        return None;
    }
    let mut plain = PLAIN.load(Relaxed);
    let ids = crate::determinism::navigation::path_parallel::ids_table();
    let classes = crate::determinism::navigation::path_parallel::classes_table();
    let vtable = image::address(navigation_controller::global::VTABLE.rva);
    for k in 0..OTHERS.count().or(some)? {
        let i = OTHERS.at.at(k);
        let (controller, _) = controller_of(i, vtable)?;
        match kind(controller, clock) {
            Kind::Plain => {
                if stores {
                    store(controller, clock);
                }
                plain += 1;
            }
            Kind::Event => {
                let object = controller.offset(navigation_controller::OWNER).load_plain::<Address>();
                EVENTS.put(Item::of(
                    ids.offset(i as usize * 8).load_plain::<u64>(),
                    classes.offset(i as usize * 4).load_plain::<u32>(),
                    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>(),
                    controller,
                ));
            }
            Kind::Current | Kind::Stale if some.is_some() => {}
            Kind::Current | Kind::Stale => return None,
        }
    }
    let events = EVENTS.count().or(some)?;
    if some.is_none() && (plain + v3_register::unstamped()) as usize + events != count as usize {
        return None;
    }
    EVENTS.at.with_mut(|at| {
        at[..events].sort_unstable_by(|x, y| (x.klass.value(), x.id).cmp(&(y.klass.value(), y.id)));
    });
    Some((u64::from(plain), events))
}

/// path_stamp asks for its pass over the list of `count` controllers at `now` and `bank` (frame thread): the stamps
/// the key stage made, or None and the pass runs (a controller stamped here already is current to it).
pub(crate) fn stamped(now: u64, bank: u32, count: u32) -> Option<Stamps> {
    if !STAMPED.get() {
        return None;
    }
    let clock = CLOCK.get();
    if (clock.now, clock.bank) != (now, bank) {
        STAMPED.set(false);
        COUNTERS.unstamped.fetch_add(1, Relaxed);
        // with batches left out never the pass over the list (`gather`)
        return third::on().then_some(Stamps { order: 0, stamp: 0, plain: 0, late: 0 });
    }
    let stores = super::mode() == ON;
    if !stores {
        return None; // verify: the pass runs, `compare` follows
    }
    STAMPED.set(false);
    let gathered = guard::catch(Filter::Any, || gather(&clock, count, true)).ok().flatten();
    let gathered = gathered.or_else(|| third::on().then_some((0, 0)));
    let Some((plain, events)) = gathered else {
        COUNTERS.unstamped.fetch_add(1, Relaxed);
        return None;
    };
    for k in 0..events {
        stamp::TABLES.late.set_at(k, EVENTS.at.at(k).controller);
    }
    let (order, stamp) = hashes(now, count);
    COUNTERS.stamps.fetch_add(1, Relaxed);
    COUNTERS.stamped.fetch_add(plain, Relaxed);
    Some(Stamps { order, stamp, plain, late: events as u32 })
}

/// The two hashes of a list whose every controller is refreshed at `now` from the step's bank.
fn hashes(now: u64, count: u32) -> (u64, u64) {
    let version = walk::STATE.order.rebuilds.get();
    let (known, mut order) = ORDER.get();
    let fresh = known != version;
    if fresh {
        order = walk::FNV_BASIS;
    }
    let mut stamp = walk::FNV_BASIS;
    walk::TABLES.items.with_mut(|items| {
        for item in &items[..count as usize] {
            if item.is_local() {
                continue;
            }
            if fresh {
                order = walk::mix(order, item.id);
            }
            stamp = walk::mix(walk::mix(walk::mix(stamp, item.id), now), 0);
        }
    });
    if fresh {
        ORDER.set((version, order));
    }
    (order, stamp)
}

/// Verify, after path_stamp's own pass: `order` and `stamp` its hashes, `plain` and `late` its counts.
pub(crate) fn compare(now: u64, order: u64, stamp: u64, plain: u64, late: u32) {
    if !STAMPED.get() || super::mode() != VERIFY {
        return;
    }
    STAMPED.set(false);
    let count = walk::STATE.order.count.get();
    let events = EVENTS.n.load(Relaxed) as usize;
    let odd = ODD.load(Relaxed) != 0 || events > FEW;
    if odd {
        COUNTERS.unstamped.fetch_add(1, Relaxed);
        return;
    }
    // the players' are stamped by now: only the ships' own are compared
    let players = u64::from(OTHERS.n.load(Relaxed));
    let own = u64::from(PLAIN.load(Relaxed));
    let right = own + events as u64 + players == u64::from(count)
        && plain >= own
        && plain <= own + players
        && late as usize >= events
        && EVENTS.at.with_mut(|at| {
            at[..events].iter().all(|e| (0..late as usize).any(|k| stamp::TABLES.late.at(k) == e.controller))
        })
        && hashes(now, count) == (order, stamp);
    COUNTERS.stamps.fetch_add(1, Relaxed);
    COUNTERS.wrong[1].fetch_add(u64::from(!right), Relaxed);
}

/// The BACKGROUND row's fields: what ran on the pass's threads instead of the frame thread.
pub(crate) fn helped_fields(row: &mut Row<'_>) {
    if super::mode() != 0 {
        row.uint("far", super::mode());
        row.u64("far_helped", COUNTERS.helped[0].load(Relaxed));
        row.u64("far_helped_ns", COUNTERS.helped[1].load(Relaxed));
        row.u64("far_left_sum", super::COUNTERS.left.load(Relaxed));
    }
}

/// The status row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    let c = &COUNTERS;
    row.u64("far_lists", c.lists.load(Relaxed));
    row.u64("far_lists_same", c.same.load(Relaxed));
    row.u64("far_lists_walked", c.walked.load(Relaxed));
    row.u64("far_lists_new", c.fresh.load(Relaxed));
    row.u64("far_stamps", c.stamps.load(Relaxed));
    row.u64("far_stamped", c.stamped.load(Relaxed));
    row.u64("far_unstamped", c.unstamped.load(Relaxed));
    row.u64("far_maps", c.maps.load(Relaxed));
    if super::mode() == VERIFY {
        row.u64("far_lists_wrong", c.wrong[0].load(Relaxed));
        row.u64("far_stamps_wrong", c.wrong[1].load(Relaxed));
        row.u64("far_maps_wrong", c.wrong[2].load(Relaxed));
        row.u64("far_lists_careful", c.careful.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use core::mem::offset_of;

    use x4::Address;

    use super::{BATCHES, Clock, FRESH, Jobs, LINK, Linker, MOVED, Member, Span, Spans, Task, place};
    use crate::determinism::navigation::path_parallel::List;

    /// Two of four batches in the pass: they find their own last spans, and all four are whole again after it.
    #[test]
    fn batches_left_out_keep_their_place_in_the_list() {
        let mut last = Spans { n: 4, ..Spans::NONE };
        let mut first = 0;
        for (b, count) in [3, 5, 0, 4].into_iter().enumerate() {
            last.at[b] = Span { batch: 0x100 + b, first, count, lead: count / 2, cursor: b };
            first += count;
        }
        let mut jobs = Jobs { places: [0; BATCHES], far: [false; BATCHES] };
        jobs.places[..2].copy_from_slice(&[1, 3]);
        let seen = last.of_pass(Some(&jobs), 2);
        assert!((seen.n, seen.at[0], seen.at[1]) == (2, last.at[1], last.at[3]));
        // a ship came into batch 1: every batch behind it moves on
        let mut laid = seen;
        laid.at[0] = Span { first: 0, count: 6, ..seen.at[0] };
        laid.at[1].first = 6;
        let all = last.with(&jobs, &laid);
        assert_eq!((all.n, all.ships()), (4, 13));
        let firsts = [0, 1, 2, 3].map(|b| (all.at[b].batch, all.at[b].first, all.at[b].count));
        assert_eq!(firsts, [(0x100, 0, 3), (0x101, 3, 6), (0x102, 9, 0), (0x103, 9, 4)]);
        assert!((all.at[0], last.of_pass(None, 2).n) == (last.at[0], 4));
    }

    /// One ship came into the first of two batches: every other one is found with its last record, at its place or not;
    /// one with another node, one without a key and one that was in another batch are not.
    #[test]
    fn a_ship_nobody_looks_at_takes_its_record_along() {
        let base = super::SHIPS as u32 - 64; // nobody else's tasks
        let of = |k: usize| Member {
            node: Address::new(0x100 + k),
            agent: Address::new(0x200 + k),
            saved: 0x300 + k as u64,
            admitted: 1,
            klass: 2,
            ..Member::ZERO
        };
        let mut records: [Member; 7] = core::array::from_fn(of);
        records[6].saved = 0;
        let mut last = Spans { n: 2, ..Spans::NONE };
        last.at[0] = Span { batch: 1, first: 0, count: 3, lead: 1, cursor: 0 };
        last.at[1] = Span { batch: 2, first: 3, count: 4, lead: 2, cursor: 0 };
        let mut firsts = [0; BATCHES];
        firsts[..2].copy_from_slice(&[base, base + 4]);
        let mut links = Linker {
            last,
            firsts,
            seq: Address::new(records.as_ptr() as usize),
            vtable: 0,
            clock: Clock { now: 0, bank: 0, ready: false, limit: 0.0, before: 0 },
            stores: false,
            slept: false,
            matched: 0,
            plain: 0,
            odd: 0,
            asked: 0,
            start: 0,
        };
        let task = |batch: u16, k: usize| Task {
            agent: 0x200 + k,
            node: 0x100 + k,
            list: List { head: 0, size: 0 },
            next: 0,
            batch,
            cheap: 0,
            mapped: 0,
        };
        // the new ship is the first batch's second task: the ships behind it moved on, the other batch's did not
        for (i, batch, was) in [(0, 0, 0), (2, 0, 1), (3, 0, 2), (4, 1, 3), (6, 1, 5), (7, 1, 6)] {
            let record = last.at[usize::from(batch)].record(was - last.at[usize::from(batch)].first);
            let kept = links.kept(base + i, &task(batch, record as usize), was).expect("known");
            let same = batch == 1 || i == 0;
            let key = 0x300 + u64::from(record);
            assert_eq!((kept.key, kept.klass, kept.record, kept.same), (key, 2, record, same));
            links.carries(base + i, &kept);
            assert_eq!(LINK.at((base + i) as usize), if same { 0 } else { MOVED });
            let moved = place(&FRESH, (base + i) as usize).offset(offset_of!(super::Fresh, object));
            assert!(same || moved.load_plain::<usize>() == record as usize);
        }
        assert_eq!(links.matched, 4);
        assert_eq!(last.at[1].record(1), 6);
        assert!(links.kept(base + 5, &task(1, 6), 4).is_none()); // its key is gone
        assert!(links.kept(base + 2, &task(0, 5), 1).is_none()); // another node
        assert!(links.kept(base + 2, &task(0, 2), 4).is_none()); // from the other batch
    }

    /// Records and tasks of a batch whose pass starts in the middle of its list: each the other's inverse.
    #[test]
    fn a_span_maps_tasks_to_records_and_back() {
        for (count, lead) in [(1, 0), (5, 0), (5, 2), (5, 4)] {
            let laid = Span { first: 7, count, lead, ..Span::NONE };
            let walked = Span { first: 100, count, lead, ..Span::NONE };
            for p in 0..count {
                let q = laid.task(p) - 7;
                assert!(q < count);
                assert_eq!(walked.record(q), 100 + p);
            }
            assert_eq!(laid.task(0) - 7, lead);
        }
    }
}
