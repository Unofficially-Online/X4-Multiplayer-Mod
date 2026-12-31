//! The list of one scene level: filled by the drawing thread where X4 asks a child to queue itself, run before X4 goes
//! on behind the loops, on the drawing thread and X4's job threads. A child is one item: its whole tree is one thread's.
//! A job that starts late finds the door closed; nobody waits for a thread that has not come.
use core::ffi::c_void;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{component, job_thread_manager, pathing_batch_job, thread_state, universe};
use x4::{Address, Cell, Row, guard, image, os, thread, tls};

use super::sites::{self, Draw};
use super::{HELPERS, helped, on};
use crate::perf::pres_hooks::{self, PresBinding};
use crate::presentation::render::render_rng::on_slot_thread;
use crate::presentation::ui::replay::ui_replay::ui_thread::Context;

/// X4's QueueJob: it copies the payload.
type Queue = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u32, u32) -> i32;

/// Children of one level at most; more are asked at once, as X4 does.
const CAP: usize = 4096;
/// Below this a list is not worth a wake.
const FEW: u32 = 6;
/// Helpers at most.
const SEATS: usize = 4;
/// Parents followed from the camera's object and from the player.
const DEPTH: usize = 12;
/// Sentinel when a participant slot is not running a list item.
const NO_ITEM: u32 = u32::MAX;

/// One child X4 asked to queue itself.
#[derive(Clone, Copy)]
struct Item {
    /// The child.
    child: usize,
    /// X4's view.
    view: usize,
    /// "With its children".
    flag: usize,
    /// X4's detail factor.
    factor: f32,
    /// X4's scale.
    scale: f32,
    /// X4's instance data (none in these loops).
    extra: usize,
    /// The vtable offset X4 called.
    slot: u32,
}

/// The list; the drawing thread writes it before it opens.
static ITEMS: Cell<[Item; CAP]> =
    Cell::new([Item { child: 0, view: 0, flag: 0, factor: 0.0, scale: 0.0, extra: 0, slot: 0 }; CAP]);
/// Its length.
static COUNT: Cell<u32> = Cell::new(0);
/// The length of the open list, for the helpers.
static OPENED: AtomicU32 = AtomicU32::new(0);
/// The camera's object, the player and their parents: they change the view's own words, the drawing thread asks them.
static PINS: Cell<[usize; 2 * DEPTH]> = Cell::new([0; 2 * DEPTH]);
/// A list runs: the functions of `sites::HELD` take turns.
static OPEN: AtomicBool = AtomicBool::new(false);
/// The drawing thread runs a list alone.
static BY_ONE: AtomicBool = AtomicBool::new(false);
/// The thread that runs a list (0: none runs).
static DRAWER: AtomicU32 = AtomicU32::new(0);
/// The helpers' threads.
static THREADS: [AtomicU32; SEATS] = [const { AtomicU32::new(0) }; SEATS];
/// Current walk-item index per participant: slot 0 is the drawing thread, 1..=SEATS are helpers.
static RUNNING_ITEM: [AtomicU32; SEATS + 1] = [const { AtomicU32::new(NO_ITEM) }; SEATS + 1];
/// The drawing thread's X4 block.
static CONTEXT: Cell<Option<Context>> = Cell::new(None);
/// The drawing thread's view of a later player (none: player 1's).
static BINDING: Cell<Option<PresBinding>> = Cell::new(None);
/// Grows with every list.
static GENERATION: AtomicU32 = AtomicU32::new(0);
/// The door and the claims.
static DOOR: Door = Door::new();

/// Lists run with helpers.
static LISTS: AtomicU64 = AtomicU64::new(0);
/// Lists the drawing thread ran alone.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Children listed.
static LISTED: AtomicU64 = AtomicU64::new(0);
/// Of those, helpers did.
static HELPED: AtomicU64 = AtomicU64::new(0);
/// Children asked at once: the camera's or the player's.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// Children asked at once: a class the reading does not cover, or a full list.
static UNKNOWN: AtomicU64 = AtomicU64::new(0);
/// Lists found by the next level's first child: X4 left the loops another way.
static STRAY: AtomicU64 = AtomicU64::new(0);
/// Children never asked: the list was still there at the next step. Must stay 0.
static LOST: AtomicU64 = AtomicU64::new(0);
/// Jobs X4 refused, or threads without an X4 block.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// The lists' time on the drawing thread, nanoseconds.
static RUN_NS: AtomicU64 = AtomicU64::new(0);
/// All items' time on all threads, waits for a turn included.
static WORK_NS: AtomicU64 = AtomicU64::new(0);
/// The longest item of each list, added up: a list cannot be shorter.
static LONGEST_NS: AtomicU64 = AtomicU64::new(0);
/// The drawing thread out of work, waiting for helpers.
static TAIL_NS: AtomicU64 = AtomicU64::new(0);
/// The longest item of the open list.
static LONGEST: AtomicU64 = AtomicU64::new(0);

/// The upper half names the open list, the lower half counts the helpers inside.
struct Door {
    /// List and helpers.
    live: AtomicU64,
    /// The next unclaimed item.
    next: AtomicU32,
}

impl Door {
    /// Closed.
    const fn new() -> Self {
        Self { live: AtomicU64::new(0), next: AtomicU32::new(0) }
    }

    /// The drawing thread publishes list `generation`.
    fn open(&self, generation: u32) {
        self.next.store(0, Relaxed);
        self.live.store(u64::from(generation) << 32, Release);
    }

    /// A helper goes in; false when its list has closed.
    fn enter(&self, generation: u32) -> bool {
        let mut word = self.live.load(Acquire);
        while generation != 0 && word >> 32 == u64::from(generation) {
            match self.live.compare_exchange_weak(word, word + 1, AcqRel, Acquire) {
                Ok(_) => return true,
                Err(now) => word = now,
            }
        }
        false
    }

    /// It has left.
    fn leave(&self) {
        self.live.fetch_sub(1, Release);
    }

    /// The next item.
    fn take(&self, count: u32) -> Option<usize> {
        let i = self.next.fetch_add(1, Relaxed);
        (i < count).then_some(i as usize)
    }

    /// Nobody goes in any more; then wait for those inside.
    fn close(&self) {
        self.live.fetch_and(u64::from(u32::MAX), AcqRel);
        while self.live.load(Acquire) != 0 {
            thread::switch_to_thread();
        }
    }
}

/// A list runs.
#[inline]
pub(super) fn is_open() -> bool {
    OPEN.load(Acquire)
}

/// The drawing thread runs a list alone.
#[inline]
pub(super) fn is_alone() -> bool {
    BY_ONE.load(Relaxed)
}

/// The calling thread runs items of the list. Only such a thread waits for a turn: the main thread's UI may hold a lock
/// of X4's that an item needs, so it goes its way as it always did.
pub(super) fn takes_part() -> bool {
    let me = os::thread_id();
    DRAWER.load(Relaxed) == me || THREADS.iter().any(|seat| seat.load(Relaxed) == me)
}

/// The walk-item index the calling thread is running, if it takes part in the current list.
pub(super) fn current_item() -> Option<u32> {
    let me = os::thread_id();
    let slot = if DRAWER.load(Relaxed) == me {
        0
    } else {
        THREADS.iter().position(|seat| seat.load(Relaxed) == me)? + 1
    };
    let item = RUNNING_ITEM[slot].load(Relaxed);
    (item != NO_ITEM).then_some(item)
}

/// The list's length; it is empty from now on.
fn cut() -> u32 {
    let count = COUNT.get();
    COUNT.set(0);
    count
}

/// The calling thread draws a part of slot 10's picture for the drawing thread.
pub(crate) fn helping() -> bool {
    is_open() && {
        let me = os::thread_id();
        THREADS.iter().any(|seat| seat.load(Relaxed) == me)
    }
}

/// `at` and its parents.
fn chain(at: usize, out: &mut [usize]) {
    let mut at = at;
    for entry in out {
        *entry = at;
        if at != 0 {
            at = Address::new(at).offset(component::PARENT.offset).read::<usize>().unwrap_or(0);
        }
    }
}

/// The camera's object (the view's third word), the player and their parents.
fn pins(view: usize) -> [usize; 2 * DEPTH] {
    let mut out = [0; 2 * DEPTH];
    let (camera, player) = out.split_at_mut(DEPTH);
    chain(Address::new(view).offset(2 * size_of::<usize>()).read::<usize>().unwrap_or(0), camera);
    let world = image::load_global(&universe::global::INSTANCE);
    if !world.is_null() {
        chain(world.offset(universe::PLAYER.offset).read::<usize>().unwrap_or(0), player);
    }
    out
}

/// X4's call of vtable offset `slot` of the item's child.
fn ask(item: Item) {
    let table = Address::new(item.child).load_plain::<Address>();
    if let Some(run) = table.offset(item.slot as usize).load_plain::<Address>().as_c_fn::<Draw>() {
        run(item.child, item.view, item.flag, item.factor, item.scale, item.extra);
    }
}

/// One of the loops' calls: the child goes on the list, or is asked at once.
pub(super) extern "C" fn listed<const SLOT: u32>(
    child: usize,
    view: usize,
    flag: usize,
    factor: f32,
    scale: f32,
    extra: usize,
) {
    let item = Item { child, view, flag, factor, scale, extra, slot: SLOT };
    if !on() || is_open() || is_alone() || !on_slot_thread() || !take(item) {
        ask(item);
    }
}

/// The list takes `item`.
fn take(item: Item) -> bool {
    if COUNT.get() != 0 && ITEMS.at(0).view != item.view {
        STRAY.fetch_add(1, Relaxed);
        run();
    }
    let n = COUNT.get();
    if n == 0 {
        PINS.set(pins(item.view));
    }
    if PINS.get().contains(&item.child) {
        KEPT.fetch_add(1, Relaxed);
        return false;
    }
    let table = Address::new(item.child).load_plain::<Address>();
    let run = table.offset(item.slot as usize).load_plain::<usize>();
    if n as usize >= CAP || !sites::known(run) {
        UNKNOWN.fetch_add(1, Relaxed);
        return false;
    }
    ITEMS.set_at(n as usize, item);
    COUNT.set(n + 1);
    true
}

/// X4's first call behind the loops: the list runs, then X4 goes on.
pub(super) extern "C" fn behind(object: usize) -> usize {
    if COUNT.get() != 0 && !is_open() && !is_alone() && on_slot_thread() {
        run();
    }
    let table = Address::new(object).load_plain::<Address>();
    let next = table.offset(sites::BEHIND_SLOT as usize).load_plain::<Address>();
    next.as_c_fn::<extern "C" fn(usize) -> usize>().map_or(0, |run| run(object))
}

/// The drawing thread runs the list, with helpers when that is worth a wake.
fn run() {
    let count = cut();
    LISTED.fetch_add(u64::from(count), Relaxed);
    LONGEST.store(0, Relaxed);
    sites::list_begin();
    DRAWER.store(os::thread_id(), Relaxed);
    let start = os::now_ns();
    let block = tls::x4_block();
    let want = if helped() && count >= FEW && !block.is_null() {
        HELPERS.load(Relaxed).min(SEATS as u32).min(count.saturating_sub(1))
    } else {
        0
    };
    // Determinism: client-local scene walk with per-seat render RNG; k = 0 and k = max preserve simulation.
    let n_helpers = crate::perf::helpers::borrow_helpers(want);
    if n_helpers == 0 {
        ALONE.fetch_add(1, Relaxed);
        BY_ONE.store(true, Relaxed);
        for i in 0..count as usize {
            timed(0, i as u32, ITEMS.at(i));
        }
        BY_ONE.store(false, Relaxed);
    } else {
        LISTS.fetch_add(1, Relaxed);
        CONTEXT.set(Some(Context::read(block)));
        BINDING.set(pres_hooks::current());
        let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1).max(1);
        OPENED.store(count, Relaxed);
        DOOR.open(generation);
        OPEN.store(true, Release);
        guard::finally(
            || {
                submit(generation, n_helpers);
                let _ = drain(0, count);
            },
            || {
                let tail = os::now_ns();
                DOOR.close();
                OPEN.store(false, Release);
                let wait = os::now_ns().saturating_sub(tail);
                TAIL_NS.fetch_add(wait, Relaxed);
                crate::perf::helpers::record_wait_plw(wait);
            },
        );
    }
    DRAWER.store(0, Relaxed);
    RUN_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    LONGEST_NS.fetch_add(LONGEST.load(Relaxed), Relaxed);
}

/// One item and its time, publishing its walk-item index on `slot` while it runs.
fn timed(slot: usize, index: u32, item: Item) {
    let start = os::now_ns();
    RUNNING_ITEM[slot].store(index, Relaxed);
    guard::finally(|| ask(item), || RUNNING_ITEM[slot].store(NO_ITEM, Relaxed));
    let ns = os::now_ns().saturating_sub(start);
    WORK_NS.fetch_add(ns, Relaxed);
    LONGEST.fetch_max(ns, Relaxed);
}

/// Items until none is left; the number done.
fn drain(slot: usize, count: u32) -> u64 {
    let mut done = 0;
    while let Some(i) = DOOR.take(count) {
        timed(slot, i as u32, ITEMS.at(i));
        done += 1;
    }
    done
}

/// Ask X4's job threads for help.
fn submit(generation: u32, helpers: u32) {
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
            REFUSED.fetch_add(1, Relaxed);
            break;
        }
    }
}

/// A job of X4's threads.
extern "C" fn helper(token: *mut c_void) {
    if !DOOR.enter(token as usize as u32) {
        return;
    }
    guard::finally(help, || DOOR.leave());
}

/// Its share, with the drawing thread's time and view and a random word of its own.
fn help() {
    let block = tls::x4_block();
    let ready = !block.is_null() && block.offset(thread_state::INITIALIZED).load_plain::<u8>() != 0;
    let me = os::thread_id();
    let seat = THREADS.iter().position(|seat| seat.compare_exchange(0, me, AcqRel, Relaxed).is_ok());
    let (true, Some(context), Some(seat)) = (ready, CONTEXT.get(), seat) else {
        REFUSED.fetch_add(1, Relaxed);
        if let Some(seat) = seat {
            THREADS[seat].store(0, Release);
        }
        return;
    };
    let saved = Context::read(block);
    let bound = BINDING.get().is_none_or(pres_hooks::enter_helper);
    guard::finally(
        || {
            if !bound {
                REFUSED.fetch_add(1, Relaxed);
                return;
            }
            context.write(block);
            let word = tls::random_word().unwrap_or(0);
            tls::set_random_word(word ^ (seat as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            HELPED.fetch_add(drain(seat + 1, OPENED.load(Relaxed)), Relaxed);
        },
        || {
            saved.write(block);
            if bound && BINDING.get().is_some() {
                let _ = pres_hooks::exit_helper();
            }
            THREADS[seat].store(0, Release);
        },
    );
}

/// Frame thread, nothing is drawn: no list may be left.
pub(super) fn step_begin() {
    LOST.fetch_add(u64::from(cut()), Relaxed);
}

/// The counts.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, count) in [
        ("plw_lists", &LISTS),
        ("plw_alone", &ALONE),
        ("plw_listed", &LISTED),
        ("plw_helped", &HELPED),
        ("plw_kept", &KEPT),
        ("plw_unknown", &UNKNOWN),
        ("plw_stray", &STRAY),
        ("plw_lost", &LOST),
        ("plw_refused", &REFUSED),
        ("plw_run_ns", &RUN_NS),
        ("plw_work_ns", &WORK_NS),
        ("plw_longest_ns", &LONGEST_NS),
        ("plw_tail_ns", &TAIL_NS),
    ] {
        row.u64(name, count.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    /// Every item is taken once, a job of an older list or behind the closed door finds nothing.
    #[test]
    fn every_item_once_and_a_late_job_none() {
        static WORK: Door = Door::new();
        static DONE: [AtomicU32; 500] = [const { AtomicU32::new(0) }; 500];
        for generation in 1..=40 {
            WORK.open(generation);
            std::thread::scope(|scope| {
                for _ in 0..3 {
                    scope.spawn(move || {
                        assert!(!WORK.enter(generation - 1) && !WORK.enter(generation + 1));
                        if WORK.enter(generation) {
                            while let Some(i) = WORK.take(500) {
                                DONE[i].fetch_add(1, Relaxed);
                            }
                            WORK.leave();
                        }
                    });
                }
                while let Some(i) = WORK.take(500) {
                    DONE[i].fetch_add(1, Relaxed);
                }
                WORK.close();
                assert!(DONE.iter().all(|n| n.load(Relaxed) == generation));
                assert!(!WORK.enter(generation));
            });
        }
    }
}
