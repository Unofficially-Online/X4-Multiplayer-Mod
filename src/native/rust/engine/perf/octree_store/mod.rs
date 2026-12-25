//! X4's navigation octrees (what a ship finds its way around a station or another big ship with), each shape worked out
//! once, and ahead of time on cores of their own. X4 has one thread for them, which works out every object anew: after
//! the load of a busy save that is a minute of work, and the step that needs the last of them stands still for the rest.
//! An octree depends on nothing but what X4 collected of the object: the box, the meshes and their places. So the same
//! input gives the same octree, byte for byte, whoever works it out and when; at which step an object's octree is seen
//! is decided elsewhere (determinism/navigation/nav_octree) and does not change here.
//! `X4MP_OCTREE_STORE`: 0 X4's own way, 1 work them out beside X4 and compare, 2 X4 gets a copy; unset: 2 while
//! sector loading is on, else 0. `X4MP_OCTREE_HELPERS`: how many threads (unset: a quarter of the cores, 1 to 4).
mod shapes;
mod sleep;
#[cfg(test)]
mod tests;
mod tree;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::thread::{self, Handle};
use x4::{Address, Cell, Row, float, net, perf_hooks};

pub(crate) use shapes::Ticket;
use shapes::{Asked, Key, Shapes};
use tree::{Tree, X4Side};

/// The module's switch.
const SWITCH: &CStr = c"X4MP_OCTREE_STORE";
/// How many threads work ahead.
const HELPERS: &CStr = c"X4MP_OCTREE_HELPERS";

/// `perf_hooks::satt_mode` while sector loading is on.
const LOADING_ACTIVE: u32 = 2;

/// X4's own way.
const OFF: u32 = 0;
/// Worked out beside X4 and compared; X4 uses its own.
const COMPARE: u32 = 1;
/// X4 gets a copy.
const ON: u32 = 2;
/// The switch has not been read.
const UNREAD: u32 = u32::MAX;

/// Threads at most.
const HELPERS_MAX: u32 = 8;
/// A helper's stack: X4's builder keeps a few hundred bytes there, its reader of packed meshes some thousand.
const STACK: usize = 1 << 20;
/// Below normal (`THREAD_PRIORITY_BELOW_NORMAL`): the step and the picture come first.
const PRIORITY: i32 = -1;
/// Milliseconds a waiting thread sleeps at most before it looks again.
const LOOK_AGAIN: u32 = 20;

/// OFF, COMPARE, ON or UNREAD.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Every shape of the session.
static SHAPES: Shapes = Shapes::new();
/// Counts the shapes nobody has begun.
static WORK: Cell<Option<Handle>> = Cell::new(None);
/// Set whenever a shape is finished.
static DONE: Cell<Option<Handle>> = Cell::new(None);
/// Between `clear` and `end`: shapes are kept, and the threads stay.
static OPEN: AtomicBool = AtomicBool::new(false);
/// Threads there are.
static RUNNING: AtomicU32 = AtomicU32::new(0);

/// Objects offered.
static OFFERED: AtomicU64 = AtomicU64::new(0);
/// Offered objects of a shape that was there.
static KNOWN: AtomicU64 = AtomicU64::new(0);
/// Shapes the helpers worked out.
static AHEAD: AtomicU64 = AtomicU64::new(0);
/// Shapes X4's own calls worked out.
static HERE: AtomicU64 = AtomicU64::new(0);
/// Octrees X4 got as a copy.
static COPIED: AtomicU64 = AtomicU64::new(0);
/// Times X4 waited for a helper that was at the shape.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Octrees compared with X4's.
static COMPARED: AtomicU64 = AtomicU64::new(0);
/// Of these, the ones that were not the same. More than 0: a bug.
static APART: AtomicU64 = AtomicU64::new(0);
/// Shapes that could not be read, kept or worked out: X4 did them.
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// Read the switch once.
fn mode() -> u32 {
    let known = MODE.load(Acquire);
    if known != UNREAD {
        return known;
    }
    let read = match number(SWITCH) {
        Some(value) if value <= ON => value,
        Some(_) => OFF,
        // Sector loading itself is asked, not its variable: with nothing set it is on, and so is this module.
        None if perf_hooks::satt_mode() == LOADING_ACTIVE => ON,
        None => OFF,
    };
    MODE.store(read, Release);
    read
}

/// The number the environment has under `name`.
fn number(name: &CStr) -> Option<u32> {
    let mut text = [0u8; 16];
    let length = net::environment_variable(name, &mut text) as usize;
    core::str::from_utf8(text.get(..length)?).ok()?.trim().parse().ok()
}

/// Whether the module does anything in this session.
pub(crate) fn requested() -> bool {
    mode() != OFF
}

/// Start the threads unless there are some; false: there are none, and X4 works out all shapes itself.
fn helpers() -> bool {
    if RUNNING.load(Relaxed) != 0 {
        return true;
    }
    if WORK.get().is_none() {
        WORK.set(thread::semaphore_create(0, i32::MAX));
        DONE.set(thread::event_create(true, false));
    }
    if WORK.get().is_none() || DONE.get().is_none() {
        return false;
    }
    let count = number(HELPERS).unwrap_or(thread::logical_processor_count() / 4).clamp(1, HELPERS_MAX);
    for _ in 0..count {
        RUNNING.fetch_add(1, Relaxed); // before it runs: it counts itself out
        match thread::start(STACK, helper, Address::NULL, thread::STACK_RESERVATION) {
            Some(helper) => {
                helper.set_priority(PRIORITY);
                helper.close();
            }
            None => {
                RUNNING.fetch_sub(1, Relaxed);
            }
        }
    }
    RUNNING.load(Relaxed) != 0
}

/// A helper: the oldest shape nobody has begun, again and again until the session ends. It reads no object of X4's
/// world. It rounds as the thread X4 has for octrees does, whatever the frame thread does.
extern "system" fn helper(_: Address) -> u32 {
    float::set_mxcsr(float::CSR_DEFAULT);
    if let Some(work) = WORK.get() {
        loop {
            work.wait(thread::WAIT_FOREVER);
            if !OPEN.load(Acquire) {
                break;
            }
            if let Some((ticket, key)) = SHAPES.begin_next() {
                finish(ticket, tree::work_out(&X4Side::of_x4(), &key), &AHEAD);
                key.free();
            }
        }
    }
    RUNNING.fetch_sub(1, Relaxed);
    0
}

/// The shape of `ticket` is `made`, or could not be made.
fn finish(ticket: Ticket, made: Option<Tree>, counter: &AtomicU64) {
    let counter = if made.is_some() { counter } else { &REFUSED };
    counter.fetch_add(1, Relaxed);
    SHAPES.finish(ticket, made);
    if let Some(done) = DONE.get() {
        done.set();
    }
}

/// The frame thread has collected an object's parts: work its octree out before X4 comes to it.
pub(crate) fn offer(parts: usize, count: u32, bounds: usize, flag: u32) {
    if mode() == OFF || !OPEN.load(Acquire) {
        return;
    }
    sleep::install();
    if !helpers() {
        return;
    }
    let Some(key) = Key::read(parts, count, bounds, flag) else {
        REFUSED.fetch_add(1, Relaxed);
        return;
    };
    OFFERED.fetch_add(1, Relaxed);
    match SHAPES.ask(key) {
        Asked::New => {
            if let Some(work) = WORK.get() {
                work.release(1);
            }
        }
        Asked::Known => {
            KNOWN.fetch_add(1, Relaxed);
        }
        Asked::Full => {
            REFUSED.fetch_add(1, Relaxed);
        }
    }
}

/// The ticket of the shape an object's collected parts have; 0: not here.
pub(crate) fn ticket(parts: usize, count: u32, bounds: usize, flag: u32) -> u64 {
    if mode() == OFF {
        return 0;
    }
    let Some(key) = Key::read(parts, count, bounds, flag) else {
        return 0;
    };
    let found = SHAPES.find(&key);
    key.free();
    found.map_or(0, |ticket| ticket.0)
}

/// X4 is about to work out the shape of `ticket`: a new octree of its own, or 0 and X4 works it out, then `give`s it.
pub(crate) fn take(ticket: Ticket) -> usize {
    if mode() != ON {
        return 0;
    }
    let Some(done) = DONE.get() else {
        return 0;
    };
    let mut waited = false;
    loop {
        done.reset();
        match SHAPES.take(ticket, |tree| tree.for_x4(&X4Side::of_x4())) {
            shapes::Taken::Copy(octree) => {
                COPIED.fetch_add(1, Relaxed);
                return octree;
            }
            shapes::Taken::Yours => return 0,
            shapes::Taken::Wait => {
                if !waited {
                    WAITED.fetch_add(1, Relaxed);
                }
                waited = true;
                done.wait(LOOK_AGAIN);
            }
        }
    }
}

/// X4 has worked out the shape of `ticket` itself: keep a copy, or compare. `octree` 0: it did not, or not from the
/// parts the ticket stands for.
pub(crate) fn give(ticket: Ticket, octree: usize) {
    if mode() != COMPARE {
        finish(ticket, Tree::of_x4(octree), &HERE);
        return;
    }
    let Some(own) = Tree::of_x4(octree) else {
        return;
    };
    let same = SHAPES.look(ticket, |tree| tree.is(&own));
    own.free();
    if let Some(same) = same {
        COMPARED.fetch_add(1, Relaxed);
        if !same {
            APART.fetch_add(1, Relaxed);
        }
    }
}

/// A new session: no shapes yet.
pub(crate) fn clear() {
    if mode() != OFF {
        SHAPES.clear();
        OPEN.store(true, Release);
    }
}

/// The session ends. A resync in a running X4 loads a new copy of this library, and the old one stays until X4 ends: so
/// the octrees are given back, and the threads go, each when it is done with the shape it is at. An X4 thread in `take`
/// finds no shape and works its octree out itself.
pub(crate) fn end() {
    if !OPEN.swap(false, Release) {
        return;
    }
    SHAPES.clear();
    if let Some(work) = WORK.get() {
        work.release(RUNNING.load(Relaxed) as i32);
    }
}

/// What determinism/navigation/nav_octree asks.
mod to_c {
    use super::Ticket;
    x4::c_api_function! { [] x4octs on() -> i32 = i32::from(super::requested()) }
    x4::c_api_function! { [] x4octs offer(parts: usize, count: u32, bounds: usize, flag: u32) = super::offer(parts, count, bounds, flag) }
    x4::c_api_function! { [] x4octs ticket(parts: usize, count: u32, bounds: usize, flag: u32) -> u64 = super::ticket(parts, count, bounds, flag) }
    x4::c_api_function! { [] x4octs take(ticket: u64) -> usize = super::take(Ticket(ticket)) }
    x4::c_api_function! { [] x4octs give(ticket: u64, octree: usize) = super::give(Ticket(ticket), octree) }
    x4::c_api_function! { [] x4octs clear() = super::clear() }
    x4::c_api_function! { [] x4octs end() = super::end() }
}

/// The module's part of the PERF_ENGINE row.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("octs", mode());
    row.uint("octs_helpers", RUNNING.load(Relaxed));
    row.uint("octs_sleep", sleep::state());
    for (name, counter) in [
        ("octs_offered", &OFFERED),
        ("octs_known", &KNOWN),
        ("octs_ahead", &AHEAD),
        ("octs_here", &HERE),
        ("octs_copied", &COPIED),
        ("octs_waited", &WAITED),
        ("octs_compared", &COMPARED),
        ("octs_apart", &APART),
        ("octs_refused", &REFUSED),
    ] {
        row.u64(name, counter.load(Relaxed));
    }
    row.u64("octs_kept_bytes", SHAPES.bytes());
}
