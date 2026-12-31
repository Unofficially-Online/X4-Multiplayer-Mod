//! The batch: the ships the galaxy's walk listed, shared between the frame thread and X4's job threads.
use core::ffi::c_void;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::c::Opaque;
use x4::data::{component, job_thread_manager, pathing_batch_job, ship, thread_state, universe};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, os, stack, thread, tls};

use super::{bullets, events, later, owned, sites, stations};
use crate::determinism::physics::body_pose::dock_leaving;
use crate::determinism::random::move_rng::c_api::world_identity_key;
use crate::diagnostics::crash_note::note_aside;
use crate::perf::sector_owner::{local::stays_in_walk, walked};
use crate::perf::{pipe_path, pose_guard, walk_root::Move};
use crate::players::slots::pilot_slots;

/// Same queue ABI as the path pass: QueueJob copies its payload.
type Queue = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u32, u32) -> i32;

/// Ships of one walk; more run at once in the walk (counted).
pub(super) const CAP: usize = 4096;
/// Helpers at most.
pub(super) const HELPERS: u32 = 7;
/// Participants at most: the frame thread and the helpers.
pub(super) const SLOTS: usize = HELPERS as usize + 1;
/// The random word of one ship in one walk ("FMOVSHIP").
const DOMAIN: u64 = 0x464d_4f56_5348_4950;
/// Seed ordinals of `DOMAIN`: a ship's Move, the calls it listed, a bullet, the event queues at the walk's end.
const MOVES: u64 = 0;
/// See `MOVES`.
const CALLS: u64 = 1;
/// See `MOVES`.
const BULLET: u64 = 2;
/// See `MOVES`.
const EVENTS: u64 = 3;
/// A player and its ancestors: room or cockpit, ship, and the dock and ships that ship is docked in.
const PIN_DEPTH: usize = 12;
/// Player slots.
const PLAYERS: usize = 8;
/// Every player's chain.
const PINS: usize = PIN_DEPTH * PLAYERS;

/// Whose Move an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// Ship::Move.
    Ship,
    /// A station's or a building storage's (`stations`).
    Station,
}

/// One listed ship (or station).
#[derive(Clone, Copy)]
struct Ship {
    /// The component.
    object: usize,
    /// Its portable ID (never 0: a ship without one moves in the walk).
    id: u64,
    /// Which Move.
    what: What,
}

/// Ships, written by the frame thread before their batch opens.
struct List {
    /// They.
    ships: Cell<[Ship; CAP]>,
    /// How many.
    count: Cell<u32>,
}

/// The common walk's, and those of the owned sector whose Move runs in the middle of it (`owned`).
static LISTS: [List; 2] = [const {
    List { ships: Cell::new([Ship { object: 0, id: 0, what: What::Ship }; CAP]), count: Cell::new(0) }
}; 2];

/// The list of the ships that are listed or moved now.
fn now() -> &'static List {
    &LISTS[usize::from(owned::sector() != 0)]
}

/// A number of the common batches, and the same of the owned sectors' (`owned`), which only this PC has.
pub(super) struct Both([AtomicU64; 2]);

impl Both {
    /// Nothing counted.
    pub(super) const fn new() -> Self {
        Self([const { AtomicU64::new(0) }; 2])
    }

    /// `n` more, for the ships that are listed or moved now.
    pub(super) fn add(&self, n: u64) {
        self.0[usize::from(owned::sector() != 0)].fetch_add(n, Relaxed);
    }

    /// The common batches'.
    pub(super) fn common(&self) -> u64 {
        self.0[0].load(Relaxed)
    }

    /// The owned sectors'.
    pub(super) fn own(&self) -> u64 {
        self.0[1].load(Relaxed)
    }
}

/// The frame thread is in the galaxy's walk and lists ships.
static COLLECT: AtomicBool = AtomicBool::new(false);
/// A batch runs.
static OPEN: AtomicBool = AtomicBool::new(false);
/// The thread in each participant slot (0: free).
static THREADS: [AtomicU32; SLOTS] = [const { AtomicU32::new(0) }; SLOTS];
/// The item each participant runs (u32::MAX: none).
static ITEM: [AtomicU32; SLOTS] = [const { AtomicU32::new(u32::MAX) }; SLOTS];
/// The players and their ancestors in this walk.
static PINNED: Cell<[usize; PINS]> = Cell::new([0; PINS]);
/// The step's walk number: the tick of the last walk and its number inside that tick.
static ROUND: Cell<(u64, u64)> = Cell::new((0, 0));
/// The frame thread's words for the batch.
static CONTEXT: Cell<Context> = Cell::new(Context { now: 0, previous: 0, view: 0 });
/// Grows with every batch (a late job of an old one finds its door closed).
static GENERATION: AtomicU32 = AtomicU32::new(0);
/// The door and the claims.
static WORK: Work = Work::new();
/// Which items have finished.
static ORDER: Order<CAP> = Order::new();

/// Walks that ran a batch.
static WALKS: AtomicU64 = AtomicU64::new(0);
/// Ships run by the frame thread in batches.
static OWNER: Both = Both::new();
/// Ships run by helpers.
static WORKER: Both = Both::new();
/// Time the helpers spent on them (their waits for an earlier ship's turn included), all helpers added up.
static WORKER_NS: Both = Both::new();
/// Ships kept in the walk: a player is aboard.
static KEPT: Both = Both::new();
/// Ships kept in the walk: just out of a dock (`list`).
static LEAVING: Both = Both::new();
/// Ships kept in the walk: no portable ID.
static NO_ID: Both = Both::new();
/// Ships kept in the walk: the list was full.
static OVER: Both = Both::new();
/// Jobs queued.
static QUEUED: Both = Both::new();
/// Jobs or batches refused.
static REFUSED: Both = Both::new();
/// Batches run ship by ship in X4's way: the event sites were not ours.
static SERIAL: Both = Both::new();
/// Calls that waited for earlier ships, and for how long in all.
static WAITS: Both = Both::new();
/// Calls out of order: reached inside the event lock before their turn.
static NESTED: Both = Both::new();
/// The waits' time.
static WAIT_NS: Both = Both::new();
/// Time of the galaxy's walk without the listed ships.
static WALK_NS: AtomicU64 = AtomicU64::new(0);
/// Time from the opening of the batch to the last participant's leave.
static BATCH_NS: Both = Both::new();
/// Of that, the frame thread out of work and waiting.
static TAIL_NS: Both = Both::new();
/// Time of the listing inside the walk (one walk of `later::TIMED_EVERY`, times that number).
static LIST_NS: AtomicU64 = AtomicU64::new(0);
/// Time of the listed calls after the batch.
static LATER_NS: Both = Both::new();
/// Time of the event queues after them.
static EVENT_NS: Both = Both::new();

/// The upper half names the open batch, the lower half counts the helpers inside.
struct Work {
    /// Batch and helpers.
    live: AtomicU64,
    /// The next unclaimed item.
    next: AtomicU32,
}

impl Work {
    /// Closed.
    const fn new() -> Self {
        Self { live: AtomicU64::new(0), next: AtomicU32::new(0) }
    }

    /// Frame thread: publish the list.
    fn open(&self, generation: u32) {
        self.next.store(0, Relaxed);
        self.live.store(u64::from(generation) << 32, Release);
    }

    /// A helper's entry; false when its batch has closed.
    fn enter(&self, generation: u32) -> bool {
        let mut word = self.live.load(Acquire);
        while generation != 0 && word >> 32 == u64::from(generation) {
            match self.live.compare_exchange_weak(word, word + 1, AcqRel, Acquire) {
                Ok(_) => return true,
                Err(next) => word = next,
            }
        }
        false
    }

    /// The next item.
    fn take(&self, count: u32) -> Option<usize> {
        let index = self.next.fetch_add(1, Relaxed);
        (index < count).then_some(index as usize)
    }

    /// The helper has left the list.
    fn leave(&self) {
        self.live.fetch_sub(1, Release);
    }

    /// No further helper.
    fn close(&self) {
        self.live.fetch_and(u64::from(u32::MAX), AcqRel);
    }

    /// Every helper has left.
    fn joined(&self) -> bool {
        self.live.load(Acquire) == 0
    }
}

/// Which items have finished, and a low mark below which all have. Items are claimed in order, so the lowest
/// unfinished one is running and never waits here: a chain of waits always ends.
struct Order<const N: usize> {
    /// The batch that finished each item (stamps: nothing to clear between batches).
    done: [AtomicU32; N],
    /// Every item below has finished.
    low: AtomicU32,
    /// The open batch.
    generation: AtomicU32,
    /// Its items.
    count: AtomicU32,
}

impl<const N: usize> Order<N> {
    /// Nothing open.
    const fn new() -> Self {
        Self {
            done: [const { AtomicU32::new(0) }; N],
            low: AtomicU32::new(0),
            generation: AtomicU32::new(0),
            count: AtomicU32::new(0),
        }
    }

    /// Frame thread, before the list is published.
    fn open(&self, generation: u32, count: u32) {
        self.generation.store(generation, Relaxed);
        self.count.store(count.min(N as u32), Relaxed);
        self.low.store(0, Release);
    }

    /// Item `item` has ended.
    fn finish(&self, item: usize) {
        self.done[item].store(self.generation.load(Relaxed), Release);
        self.advance();
    }

    /// Move the low mark over every finished item.
    fn advance(&self) -> u32 {
        let generation = self.generation.load(Relaxed);
        let count = self.count.load(Relaxed);
        loop {
            let low = self.low.load(Acquire);
            if low >= count || self.done[low as usize].load(Acquire) != generation {
                return low;
            }
            let _ = self.low.compare_exchange(low, low + 1, AcqRel, Acquire);
        }
    }

    /// Every item before `item` has finished.
    fn ready(&self, item: usize) -> bool {
        self.advance() as usize >= item
    }
}

/// The frame thread's words X4 reads through its per-thread block. The random word is each ship's own.
#[derive(Clone, Copy)]
struct Context {
    /// Game time.
    now: u64,
    /// The step before's.
    previous: u64,
    /// The view selector.
    view: u32,
}

impl Context {
    /// This thread's words.
    fn read(at: Address) -> Self {
        Self {
            now: at.offset(thread_state::GAME_TIME).load_plain(),
            previous: at.offset(thread_state::PREVIOUS_TIME).load_plain(),
            view: at.offset(thread_state::VIEW_SELECTOR).load_plain(),
        }
    }

    /// Make them this thread's.
    fn write(self, at: Address) {
        at.offset(thread_state::GAME_TIME).store_plain(self.now);
        at.offset(thread_state::PREVIOUS_TIME).store_plain(self.previous);
        at.offset(thread_state::VIEW_SELECTOR).store_plain(self.view);
    }
}

/// A batch runs (any thread; the first test of every hook).
#[inline]
pub(super) fn is_open() -> bool {
    OPEN.load(Relaxed)
}

/// The frame thread is in a walk that lists its ships, and not in the Move of a sector that one PC owns (but for `owned`).
#[inline]
pub(super) fn collecting() -> bool {
    COLLECT.load(Relaxed) && gate::on_frame_thread() && is_listed()
}

/// What moves now is listed: it is all PCs' work, or that of an owned sector which lists its ships (`owned`).
fn is_listed() -> bool {
    owned::is_listing() || !stays_in_walk()
}

/// The frame thread is in the galaxy's walk, which lists its ships.
pub(super) fn walks() -> bool {
    COLLECT.load(Relaxed)
}

/// This thread's participant slot, None when it takes no part.
pub(super) fn slot() -> Option<usize> {
    let id = os::thread_id();
    THREADS.iter().position(|t| t.load(Relaxed) == id)
}

/// This thread takes part in an open batch.
#[inline]
pub(crate) fn participating() -> bool {
    is_open() && slot().is_some()
}

/// Every item before this thread's own has finished, or it has none.
pub(super) fn is_turn() -> bool {
    slot().is_none_or(|slot| {
        let item = ITEM[slot].load(Relaxed);
        item == u32::MAX || ORDER.ready(item as usize)
    })
}

/// This thread's X4 block, None before X4 has set it up.
fn block() -> Option<Address> {
    let at = tls::x4_block();
    (!at.is_null() && at.offset(thread_state::INITIALIZED).load_plain::<u8>() != 0).then_some(at)
}

/// Each player and its ancestors, PIN_DEPTH entries a player (guarded reads).
fn pins() -> [usize; PINS] {
    let parent = |at: usize| Address::new(at).offset(component::PARENT.offset).read::<usize>().unwrap_or(0);
    let world = image::load_global(&universe::global::INSTANCE);
    let first =
        if world.is_null() { 0 } else { world.offset(universe::PLAYER.offset).read::<usize>().unwrap_or(0) };
    let mut out = [0; PINS];
    for (k, chain) in (1u32..).zip(out.chunks_exact_mut(PIN_DEPTH)) {
        let mut at = if k == 1 { first } else { pilot_slots::c_api::slot_player(k).value() };
        for entry in chain {
            *entry = at;
            at = if at == 0 { 0 } else { parent(at) };
        }
    }
    out
}

/// The ship hooks' question on the frame thread, for a ship that is no fixture: true when the ship is listed for the
/// batch and the hook returns.
pub(crate) fn collect(ship: Opaque, what: What) -> bool {
    if !COLLECT.load(Relaxed) || !is_listed() {
        return false;
    }
    if owned::sector() != 0 || !later::timed() {
        return list(ship.value(), what);
    }
    let start = os::now_ns();
    let listed = list(ship.value(), what);
    LIST_NS.fetch_add(os::now_ns().saturating_sub(start) * later::TIMED_EVERY, Relaxed);
    listed
}

/// The open walk's list takes `object`, unless a player is aboard, it is leaving a dock (body_pose keeps the dock's
/// speed limit for it, on the frame thread only) or it has no portable ID.
fn list(object: usize, what: What) -> bool {
    if PINNED.get().contains(&object) {
        KEPT.add(1);
        return false;
    }
    if dock_leaving(object) {
        LEAVING.add(1);
        return false;
    }
    let runtime = Address::new(object).offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
    let id = if runtime == 0 { 0 } else { world_identity_key(runtime, &mut 0) };
    if id == 0 {
        NO_ID.add(1);
        return false;
    }
    let list = now();
    let n = list.count.get();
    if n as usize >= CAP {
        OVER.add(1);
        return false;
    }
    list.ships.set_at(n as usize, Ship { object, id, what });
    list.count.set(n + 1);
    true
}

/// The walk in place of X4's (`walk_root`): X4's own, its ships listed, then the batch.
pub(super) fn walk(galaxy: Opaque, original: Move) {
    if !super::on() || COLLECT.load(Relaxed) || !WORK.joined() {
        return original(galaxy);
    }
    let Some(at) = block() else {
        REFUSED.add(1);
        return original(galaxy);
    };
    now().count.set(0);
    bullets::open();
    PINNED.set(pins());
    let start = os::now_ns();
    COLLECT.store(true, Relaxed);
    guard::finally(|| original(galaxy), || COLLECT.store(false, Relaxed));
    WALK_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    sites::forget_turned();
    // The walk's number counts empty walks too: which ships are listed may differ between clients far apart.
    let tick = gate::tick();
    let (last, round) = ROUND.get();
    ROUND.set((tick, if last == tick { round + 1 } else { 0 }));
    let count = now().count.get();
    walked::by_all((0..count as usize).map(|i| now().ships.at(i).id));
    if count == 0 {
        return;
    }
    if !share(count, at) {
        return;
    }
    WALKS.fetch_add(1, Relaxed);
}

/// The listed ships one after another on this thread, each on its own random word.
fn move_all(count: u32) {
    for i in 0..count as usize {
        move_ship(now().ships.at(i));
    }
}

/// The batch of the listed ships and what they put off; `at`: the frame thread's block. False: the event sites are not ours,
/// the ships moved one after another.
fn share(count: u32, at: Address) -> bool {
    if !events::open() {
        SERIAL.add(1);
        move_all(count);
        return false;
    }
    CONTEXT.set(Context::read(at));
    guard::finally(|| owned::asked_for(|| run(count)), join);
    sites::forget_turned();
    let joined = os::now_ns();
    if owned::sector() == 0 {
        super::super::fight_guns::soon();
    }
    let mut done = joined;
    on_own_words(|| {
        later::run(count as usize, |i| word(now().ships.at(i).id, CALLS));
        done = os::now_ns();
        tls::set_random_word(word(0, EVENTS));
        events::close();
    });
    LATER_NS.add(done.saturating_sub(joined));
    EVENT_NS.add(os::now_ns().saturating_sub(done));
    true
}

/// The Move of an owned sector begins: its lists are empty.
pub(super) fn own_open() {
    now().count.set(0);
    bullets::open();
}

/// The ships it listed.
pub(super) fn own_count() -> u32 {
    now().count.get()
}

/// It is over: its ships, shared between threads when `is_shared`, then its bullets.
pub(super) fn own_run(is_shared: bool) {
    let count = own_count();
    match block().filter(|_| is_shared) {
        Some(at) => {
            share(count, at);
        }
        None => move_all(count),
    }
    bullets::run();
}

/// Open the batch, call the helpers and take part. Nobody is the gate's frame thread until the frame thread's share is
/// done, so a hook decides alike on every participant.
fn run(count: u32) {
    let start = os::now_ns();
    let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1).max(1);
    later::open();
    ORDER.open(generation, count);
    WORK.open(generation);
    pose_guard::open(pose_guard::User::FightMove, true);
    OPEN.store(true, Release);
    submit(generation, count);
    let lent = gate::lend_frame_thread();
    let ships = guard::finally(|| drain(count), || gate::return_frame_thread(lent));
    OWNER.add(ships);
    let tail = os::now_ns();
    join();
    let end = os::now_ns();
    let wait = end.saturating_sub(tail);
    TAIL_NS.add(wait);
    crate::perf::helpers::record_wait_fm(wait);
    BATCH_NS.add(end.saturating_sub(start));
}

/// Close the door and wait for every helper inside, also when the frame thread's share unwinds. Twice does no harm.
fn join() {
    WORK.close();
    while !WORK.joined() {
        thread::switch_to_thread();
    }
    OPEN.store(false, Release);
    pose_guard::open(pose_guard::User::FightMove, false);
}

/// One participant's share: ships until none is left. The number run.
fn drain(count: u32) -> u64 {
    let id = os::thread_id();
    let Some(slot) = THREADS.iter().position(|t| t.compare_exchange(0, id, AcqRel, Relaxed).is_ok()) else {
        REFUSED.add(1);
        return 0;
    };
    let mut ships = 0;
    guard::finally(
        || {
            events::participant(|| {
                while let Some(i) = WORK.take(count) {
                    ITEM[slot].store(i as u32, Relaxed);
                    events::item(i);
                    let start = later::begin(slot);
                    move_ship(now().ships.at(i));
                    later::end(slot, i, start);
                    ORDER.finish(i);
                    ships += 1;
                }
            });
        },
        || {
            ITEM[slot].store(u32::MAX, Relaxed);
            THREADS[slot].store(0, Release);
        },
    );
    ships
}

/// The random word of `id` in this step's walk, for one of `DOMAIN`'s ordinals. An owned sector's Move has its own instead of
/// the walk's number: that one counts the same on every PC, and all common ships draw by it.
fn word(id: u64, ordinal: u64) -> u64 {
    let sector = owned::sector();
    if sector != 0 {
        return lockstep::seed(DOMAIN, gate::tick(), id, sector, ordinal, owned::turn());
    }
    let (tick, round) = ROUND.get();
    lockstep::seed(DOMAIN, tick, id, round, ordinal, 0)
}

/// The word of the bullets with this key (`fight_guns::bullets::key`); those of one shot share it.
pub(super) fn bullet_word(key: u64) -> u64 {
    word(key, BULLET)
}

/// `body` sets random words of its own; the thread's comes back. What runs after the walk may not draw from the shared
/// word: while the players are far apart (X4MP_SPLIT_ATTENTION=2) only one client moves the ships near a player closely,
/// and `Sector::Move`'s bracket (`oos_stride`), which keeps those draws from the shared word, is closed by then.
pub(super) fn on_own_words(body: impl FnOnce()) {
    let word = tls::random_word().unwrap_or(0);
    guard::finally(body, || {
        tls::set_random_word(word);
    });
}

/// X4's Move of one ship on its own random word; the thread's word comes back.
fn move_ship(ship: Ship) {
    on_own_words(|| {
        tls::set_random_word(word(ship.id, MOVES));
        match ship.what {
            What::Ship => ship::function::MOVE.as_c_fn::<Move>()(Opaque::of_value(ship.object)),
            What::Station => stations::run(Opaque::of_value(ship.object)),
        }
    });
}

/// A job of X4's threads; it may start after its batch has closed.
extern "C" fn helper(token: *mut c_void) {
    if !WORK.enter(token as usize as u32) {
        return;
    }
    guard::finally(
        || {
            let Some(at) = block() else {
                REFUSED.add(1);
                return;
            };
            let saved = Context::read(at);
            CONTEXT.get().write(at);
            let start = os::now_ns();
            let ships = guard::finally(|| drain(now().count.get()), || saved.write(at));
            WORKER.add(ships);
            WORKER_NS.add(os::now_ns().saturating_sub(start));
        },
        || WORK.leave(),
    );
}

/// Queue the helpers on X4's job threads (the path pass's thunk and payload). A refusal leaves the ships to the others.
fn submit(generation: u32, count: u32) {
    let want = if owned::sector() == 0 {
        super::helpers().min(HELPERS).min(count.saturating_sub(1))
    } else {
        owned::helpers(count, HELPERS)
    };
    // Determinism: per-ship RNG, walk-index side-effects, and walk-order replay keep k = 0 and k = max equal.
    let helpers = crate::perf::helpers::borrow_helpers(want);
    let manager = image::load_value::<usize>(&job_thread_manager::global::INSTANCE) as *mut c_void;
    if helpers == 0 || manager.is_null() {
        return;
    }
    let thunk = pathing_batch_job::proposed::function::RUN.entry().as_c().cast::<c_void>();
    let queue = job_thread_manager::proposed::function::QUEUE_JOB.as_c_fn::<Queue>();
    let mut payload = [0usize; job_thread_manager::proposed::PAYLOAD_BYTES as usize / size_of::<usize>()];
    payload[0] = generation as usize;
    payload[1] = helper as *const () as usize;
    for _ in 0..helpers {
        if queue(manager, thunk, payload.as_mut_ptr().cast(), 1, 0) < 0 {
            REFUSED.add(1);
            break;
        }
        QUEUED.add(1);
    }
}

/// `body` in the order of the walk and under the event lock, when this thread is a participant: it waits until every
/// ship before its own has finished, however long that takes (a limit would make the clock decide). The caller holds no
/// lock an earlier ship could need: a call that waited has the lowest ship, so what it calls passes at once. The one way
/// to stand here with the event lock and a higher ship is a destructor X4 runs at once: it passes and is counted
/// (fm_nested must stay 0, no proof counts otherwise).
pub(super) fn in_order<T: Copy + Default>(body: impl FnOnce() -> T) -> T {
    if !is_open() {
        return body();
    }
    let Some(slot) = slot() else { return body() };
    let item = ITEM[slot].load(Relaxed);
    if item != u32::MAX && wait(item as usize) == Turn::Never {
        NESTED.add(1);
    }
    if !events::lock_held() {
        pipe_path::before_lock();
    }
    events::locked(body)
}

/// The participants inside X4's lock of a list of numbers (`under_lock`).
static UNDER: [AtomicBool; SLOTS] = [const { AtomicBool::new(false) }; SLOTS];

/// `ask` inside X4's lock of a list of numbers: a participant that asks for its turn there does not wait for it.
pub(super) fn under_lock<R>(ask: impl FnOnce() -> R) -> R {
    let Some(slot) = slot() else { return ask() };
    let before = UNDER[slot].swap(true, Relaxed);
    let answer = ask();
    UNDER[slot].store(before, Relaxed);
    answer
}

/// Whether a participant has its ship's turn: every ship before it has finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    /// This thread moves no ship.
    NoShip,
    /// It has it.
    Had,
    /// It waited and has it now, to the end of its ship.
    Waited,
    /// It stands in the event lock, where it cannot wait for an earlier ship.
    Never,
    /// It stands in X4's lock of a list of numbers, where it cannot either.
    Locked,
}

/// The turn of the ship this thread moves, waited for.
pub(super) fn take_turn() -> Turn {
    let Some(slot) = slot() else { return Turn::NoShip };
    match ITEM[slot].load(Relaxed) {
        u32::MAX => Turn::NoShip,
        item if UNDER[slot].load(Relaxed) && !ORDER.ready(item as usize) => Turn::Locked,
        item => wait(item as usize),
    }
}

/// Wait until every ship before `item` has finished, unless this thread is inside the event lock.
fn wait(item: usize) -> Turn {
    if ORDER.ready(item) {
        return Turn::Had;
    }
    if events::lock_held() {
        return Turn::Never;
    }
    {
        let start = os::now_ns();
        let limit = crate::perf::helpers::spin_limit(64);
        let mut spins = 0u32;
        let mut is_told = false;
        while !ORDER.ready(item) {
            spins = spins.wrapping_add(1);
            if !is_told && spins.is_multiple_of(LOOK) && os::now_ns().saturating_sub(start) > LONG_NS {
                is_told = true;
                tell_long(item);
            }
            if limit == 0 || spins.is_multiple_of(limit) {
                thread::switch_to_thread();
            } else {
                thread::yield_processor();
            }
        }
        WAITS.add(1);
        WAIT_NS.add(os::now_ns().saturating_sub(start));
    }
    Turn::Waited
}

/// Rounds of a wait between two looks at the clock,
const LOOK: u32 = 4096;
/// and the wait that is told: 2 s.
const LONG_NS: u64 = 2_000_000_000;

/// Crash note SHIP_WAITS: a ship has waited so long that the ships before it may never finish. It waits on: the row only
/// says which ship, for which, in whose sector, and X4's callers.
#[cold]
fn tell_long(item: usize) {
    let mut frames = [0u32; 16];
    let count = stack::capture_rvas(1, &mut frames);
    let mut buffer = [0u8; 384];
    let mut row = Row::begin(&mut buffer);
    row.append_text("[X4LAN] NATIVE_GATE SHIP_WAITS tick=").append_u64(gate::tick());
    row.append_text(" item=").append_u64(item as u64);
    row.append_text(" for=").append_uint(ORDER.advance());
    row.append_text(" sector=").append_hex_u64(owned::sector());
    row.append_text(" frames=");
    for (i, frame) in frames.iter().take(count).enumerate() {
        row.append_text(if i == 0 { "" } else { "," }).append_hex(*frame);
    }
    row.append_text("\r\n");
    let length = row.len();
    if length < buffer.len() {
        note_aside::write(&buffer[..length]);
    }
}

/// The numbers that both kinds of batches have, by their fields' names behind `fm_` and `sown_oh_`.
static NUMBERS: [(&str, &str, &Both); 17] = [
    ("fm_owner", "sown_oh_owner", &OWNER),
    ("fm_worker", "sown_oh_worker", &WORKER),
    ("fm_worker_ns", "sown_oh_worker_ns", &WORKER_NS),
    ("fm_kept", "sown_oh_kept", &KEPT),
    ("fm_leaving", "sown_oh_leaving", &LEAVING),
    ("fm_no_id", "sown_oh_no_id", &NO_ID),
    ("fm_over", "sown_oh_over", &OVER),
    ("fm_jobs", "sown_oh_jobs", &QUEUED),
    ("fm_refused", "sown_oh_refused", &REFUSED),
    ("fm_serial", "sown_oh_serial", &SERIAL),
    ("fm_waits", "sown_oh_waits", &WAITS),
    ("fm_nested", "sown_oh_nested", &NESTED),
    ("fm_wait_ns", "sown_oh_wait_ns", &WAIT_NS),
    ("fm_batch_ns", "sown_oh_batch_ns", &BATCH_NS),
    ("fm_tail_ns", "sown_oh_tail_ns", &TAIL_NS),
    ("fm_later_ns", "sown_oh_later_ns", &LATER_NS),
    ("fm_event_ns", "sown_oh_event_ns", &EVENT_NS),
];

/// Fields fm_*.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("fm_walks", WALKS.load(Relaxed));
    row.u64("fm_walk_ns", WALK_NS.load(Relaxed));
    row.u64("fm_list_ns", LIST_NS.load(Relaxed));
    for (name, _, number) in &NUMBERS {
        row.u64(name, number.common());
    }
}

/// Fields sown_oh_*.
pub(super) fn own_fields(row: &mut Row<'_>) {
    for (_, name, number) in &NUMBERS {
        row.u64(name, number.own());
    }
    later::own_fields(row);
    bullets::own_fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ship that is asked inside X4's lock of a list does not wait: an earlier ship may stand before that lock.
    #[test]
    fn inside_the_lock_of_a_list_nobody_waits() {
        THREADS[0].store(os::thread_id(), Relaxed);
        ITEM[0].store(1, Relaxed);
        ORDER.open(9, 2);
        assert_eq!(under_lock(take_turn), Turn::Locked);
        ORDER.finish(0);
        assert_eq!([under_lock(take_turn), take_turn()], [Turn::Had; 2]);
        assert!(!UNDER[0].load(Relaxed));
        ITEM[0].store(u32::MAX, Relaxed);
        THREADS[0].store(0, Relaxed);
        assert_eq!(under_lock(take_turn), Turn::NoShip);
    }

    /// A ship's Move, its listed calls, a bullet and the queues never share a word, nor do two ships or two walks.
    #[test]
    fn every_use_has_its_own_word() {
        ROUND.set((7, 0));
        let first = [word(5, MOVES), word(5, CALLS), word(5, BULLET), word(5, EVENTS), word(6, CALLS)];
        for (i, a) in first.iter().enumerate() {
            assert!(first[i + 1..].iter().all(|b| a != b));
        }
        ROUND.set((7, 1));
        assert!(!first.contains(&word(5, CALLS)));
        ROUND.set((7, 0));
        assert_eq!(first[1], word(5, CALLS));
    }

    /// A late job finds its batch closed; the list is free only when every helper has left.
    #[test]
    fn a_late_helper_stays_out() {
        let work = Work::new();
        work.open(1);
        assert!(!work.enter(0) && work.enter(1));
        assert_eq!((work.take(2), work.take(2), work.take(2)), (Some(0), Some(1), None));
        work.close();
        assert!(!work.joined() && !work.enter(1));
        work.leave();
        assert!(work.joined());
        work.open(2);
        assert!(!work.enter(1) && work.enter(2));
    }

    /// An item is ready when all before it have finished, in whatever order they did.
    #[test]
    fn an_item_waits_for_all_before_it() {
        let order: Order<8> = Order::new();
        order.open(3, 4);
        assert!(order.ready(0) && !order.ready(1));
        order.finish(2);
        order.finish(1);
        assert!(!order.ready(1) && !order.ready(3));
        order.finish(0);
        assert!(order.ready(3));
        order.finish(3);
        order.open(4, 4); // a new batch forgets the old stamps
        assert!(order.ready(0) && !order.ready(1));
    }
}
