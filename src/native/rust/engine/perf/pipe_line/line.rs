//! One helper thread that takes parts of the presentation out of step N and runs them beside step N + 1.
//!
//! How a station uses it (MoveWorker): in the part's own VBI slot `hand(run, argument)`; false: not in this step, the
//! station runs the part there itself, as X4 does. A part handed over starts when slot 10 has returned (`after_picture`)
//! and is over at the first of these: a DOOR of the station's (`join(Why::Door)` ahead of every X4 function that reads
//! or changes what the part works on), X4's drain of dead components, the teardown, the next `hand`, an extra picture.
//! So the simulation finds exactly what it finds in X4's own order, however fast the helper is: a part that has not
//! ended is waited for, one that has not started runs at the door. Only the picture sees the part's work a step later.
//!
//! What the part may read: its argument, its own things (behind the doors), the time of the step that handed it over
//! (X4's per-thread block goes along). NOT X4's global game time: the next step moves it while the part runs.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::thread::{self, Handle, WAIT_FOREVER, WAIT_SIGNALLED, WAIT_TIMED_OUT};
use x4::{Address, Global, Row, gate, guard, os, tls};

use super::fences;
use crate::presentation::ui::replay::ui_replay::ui_thread::Context;
use crate::presentation::ui::ui_frames::c_api::extra_read;

/// A part's work.
pub(crate) type Run = fn(Address);

/// Who ended a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub(crate) enum Why {
    /// A function of the simulation that touches what the part works on.
    Door = 0,
    /// X4 frees its dead components.
    Drain = 1,
    /// The world goes away.
    Teardown = 2,
    /// The next step's part.
    Next = 3,
    /// A picture between two steps.
    Picture = 4,
    /// The gate stops.
    Stop = 5,
}

/// The number of `Why`.
const WHYS: usize = 6;

/// A part handed over.
#[derive(Clone, Copy)]
struct Part {
    /// Its work.
    run: Run,
    /// What it works on.
    argument: Address,
    /// The handing thread's X4 block: time, view, random word; none without X4 (the tests).
    context: Option<Context>,
}

/// How long a waiting thread sleeps before it looks at the part's number again, milliseconds.
const LATE_MS: u32 = 1;
/// Nothing is out.
const IDLE: u32 = 0;
/// Handed over, slot 10 has not returned.
const HANDED: u32 = 1;
/// Running, or over and not joined.
const OUT: u32 = 2;
/// Where the part is.
static STATE: AtomicU32 = AtomicU32::new(IDLE);
/// The part; written while IDLE, read by whoever moves HANDED to OUT and by the helper after its wake.
static PART: Global<Option<Part>> = Global::new(None);
/// The helper has a part to take.
static READY: AtomicBool = AtomicBool::new(false);
/// The helper is to end.
static STOP: AtomicBool = AtomicBool::new(false);

/// The helper and its events.
#[derive(Clone, Copy)]
struct Helper {
    /// The thread.
    thread: Handle,
    /// A part, or the end.
    wake: Handle,
    /// The part is over; stays set until the next one starts, so that any number of threads may wait.
    over: Handle,
}

/// Made at the first `hand`.
static HELPER: Global<Option<Helper>> = Global::new(None);
/// The thread a part runs on now, 0 none: the helper, or whoever ran it at a door.
static RUNS_ON: AtomicU32 = AtomicU32::new(0);
/// Not tried in this session.
const UNTRIED: u32 = 0;
/// Fences and helper are there.
const ARMED: u32 = 1;
/// They are not: every part stays in its slot.
const REFUSED: u32 = 2;
/// The line itself.
static LINE: AtomicU32 = AtomicU32::new(UNTRIED);

/// Parts that ran on the helper.
static PARTS: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static PART_NS: AtomicU64 = AtomicU64::new(0);
/// Parts a door found before their start: they ran there.
static INLINE: AtomicU64 = AtomicU64::new(0);
/// Steps the line did not take a part.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// From a part's start to its join, nanoseconds: the room it had.
static ROOM_NS: AtomicU64 = AtomicU64::new(0);
/// Joins that waited.
static WAITS: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// Joins by `Why`.
static JOINS: [AtomicU64; WHYS] = [const { AtomicU64::new(0) }; WHYS];
/// The part itself came to a door: it asks for something it may not (must stay 0).
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Joins that found the helper's thread gone (must stay 0; the process is dying).
static LOST: AtomicU64 = AtomicU64::new(0);
/// When the part started.
static STARTED: AtomicU64 = AtomicU64::new(0);
/// The number of the part handed over last.
static HANDED_NO: AtomicU64 = AtomicU64::new(0);
/// The number of the part that ended last.
static OVER_NO: AtomicU64 = AtomicU64::new(0);

/// Only an ordinary step of a running game.
fn ordinary() -> bool {
    gate::active() && gate::boot_phase() == 3 && !gate::loading() && gate::tick() != 0 && extra_read() == 0
}

/// The fences are ours and the helper waits; tried once a session.
fn armed() -> bool {
    if LINE.load(Acquire) == UNTRIED {
        let ok = open(serve) && fences::install();
        if !ok {
            close();
        }
        LINE.store(if ok { ARMED } else { REFUSED }, Release);
    }
    LINE.load(Acquire) == ARMED
}

/// MoveWorker, in the part's own slot: it runs after this step's slot 10. False: run it here and now.
pub(crate) fn hand(run: Run, argument: Address) -> bool {
    join(Why::Next);
    let block = tls::x4_block();
    if !ordinary() || block.is_null() || !crate::perf::helpers::allow_queue() || !armed() {
        KEPT.fetch_add(1, Relaxed);
        return false;
    }
    put(Part { run, argument, context: Some(Context::read(block)) })
}

/// The part is handed over; IDLE before.
fn put(part: Part) -> bool {
    if HELPER.get().is_none_or(|helper| !helper.over.reset()) {
        return false;
    }
    PART.set(Some(part));
    HANDED_NO.fetch_add(1, Relaxed);
    STATE.store(HANDED, Release);
    true
}

/// Slot 10 begins: a picture between two steps finds the part of the last step over.
pub(crate) fn before_picture() {
    if STATE.load(Acquire) == OUT {
        join(Why::Picture);
    }
}

/// Slot 10 has returned: the part starts.
pub(crate) fn after_picture() {
    if STATE.load(Relaxed) != HANDED {
        return;
    }
    let Some(helper) = HELPER.get() else { return };
    if take() {
        READY.store(true, Release);
        if !helper.wake.set() && READY.swap(false, AcqRel) {
            run_here(helper);
        }
    }
}

/// HANDED to OUT, by one thread only: that one runs the part or wakes the helper.
fn take() -> bool {
    let taken = STATE.compare_exchange(HANDED, OUT, AcqRel, Acquire).is_ok();
    if taken {
        STARTED.store(os::now_ns(), Relaxed);
    }
    taken
}

/// The part's work with its step's time, on whichever thread. X4's work comes to its own doors (the animation asks for
/// every body it moves): `runs_here` lets it through.
fn run_part() {
    RUNS_ON.store(os::thread_id(), Relaxed);
    run_in_context();
    RUNS_ON.store(0, Relaxed);
}

/// `run_part` without the mark.
fn run_in_context() {
    let Some(part) = PART.get() else { return };
    let Some(context) = part.context else { return (part.run)(part.argument) };
    let block = tls::x4_block();
    let old = Context::read(block);
    context.write(block);
    guard::finally(|| (part.run)(part.argument), || old.write(block));
}

/// The part has ended: every waiting thread goes on.
fn over(helper: Helper) -> bool {
    OVER_NO.store(HANDED_NO.load(Relaxed), Release);
    helper.over.set()
}

/// The part on the calling thread.
fn run_here(helper: Helper) {
    INLINE.fetch_add(1, Relaxed);
    run_part();
    over(helper);
}

/// Until the part that is out has ended. The event wakes at once; its number decides, so that a thread that is late
/// (the next part has already taken the event back) does not wait for the wrong one.
fn wait(helper: Helper) {
    let mine = HANDED_NO.load(Acquire);
    let ended = || OVER_NO.load(Acquire) >= mine;
    if ended() {
        return;
    }
    let began = os::now_ns();
    while !ended() {
        let woken = thread::wait_any(&[helper.over, helper.thread], LATE_MS);
        if woken != WAIT_SIGNALLED && woken != WAIT_TIMED_OUT && !ended() {
            LOST.fetch_add(1, Relaxed);
            break;
        }
    }
    WAITS.fetch_add(1, Relaxed);
    WAIT_NS.fetch_add(os::now_ns().saturating_sub(began), Relaxed);
}

/// The calling thread is running the part (the part's own question at a door): to wait would be to wait for itself.
pub(crate) fn runs_here() -> bool {
    RUNS_ON.load(Relaxed) == os::thread_id()
}

/// A part has started and nobody has joined it yet.
pub(crate) fn out() -> bool {
    STATE.load(Acquire) == OUT
}

/// Whatever is out is over when this returns. Any thread; costs one load when nothing is.
#[inline]
pub(crate) fn join(why: Why) {
    if STATE.load(Acquire) != IDLE {
        join_part(why);
    }
}

/// `join` with a part handed over or out.
#[cold]
fn join_part(why: Why) {
    if runs_here() {
        ASKED.fetch_add(1, Relaxed);
        return;
    }
    let Some(helper) = HELPER.get() else { return };
    let began = os::now_ns();
    if take() {
        run_here(helper);
    } else {
        wait(helper);
    }
    if STATE.compare_exchange(OUT, IDLE, AcqRel, Acquire).is_ok() {
        JOINS[why as usize].fetch_add(1, Relaxed);
        ROOM_NS.fetch_add(began.saturating_sub(STARTED.load(Relaxed)), Relaxed);
    }
}

/// The helper: one part per wake.
extern "system" fn serve(_: Address) -> u32 {
    if tls::x4_block().is_null() {
        return 1;
    }
    let _ = x4::perf_hooks::init_from_host();
    crate::perf::pipe_hud::pin_helper(); // the UI helper is idle between slot 10 and the next slot 6
    serve_parts(run_part)
}

/// Its loop, with the fixture's work in the tests.
fn serve_parts(run: impl Fn()) -> u32 {
    let Some(helper) = HELPER.get() else { return 1 };
    helper.over.set();
    loop {
        if helper.wake.wait(WAIT_FOREVER) != WAIT_SIGNALLED {
            return 1;
        }
        if !READY.swap(false, AcqRel) {
            if STOP.load(Acquire) {
                return 0;
            }
            continue;
        }
        let start = os::now_ns();
        crate::perf::helpers::flight_add(1);
        guard::finally(&run, || crate::perf::helpers::flight_sub(1));
        PARTS.fetch_add(1, Relaxed);
        PART_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
        if !over(helper) {
            return 1;
        }
    }
}

/// Make the helper; true once it waits for its first part.
fn open(entry: thread::Entry) -> bool {
    if HELPER.get().is_some() {
        return true;
    }
    let Some(wake) = thread::event_create(false, false) else { return false };
    let Some(over) = thread::event_create(true, false) else {
        wake.close();
        return false;
    };
    STOP.store(false, Release);
    let flags = thread::STACK_RESERVATION | thread::START_SUSPENDED;
    let Some(thread) = thread::start(8 * 1024 * 1024, entry, Address::NULL, flags) else {
        over.close();
        wake.close();
        return false;
    };
    HELPER.set(Some(Helper { thread, wake, over }));
    thread.resume();
    if thread::wait_any(&[over, thread], WAIT_FOREVER) == WAIT_SIGNALLED {
        return true;
    }
    close();
    false
}

/// The helper ends; nothing may be out.
fn close() {
    let Some(helper) = HELPER.get() else { return };
    STOP.store(true, Release);
    helper.wake.set();
    if helper.thread.wait(WAIT_FOREVER) != WAIT_SIGNALLED {
        return;
    }
    HELPER.set(None);
    for handle in [helper.thread, helper.over, helper.wake] {
        handle.close();
    }
}

/// The gate stops: the part ends, X4's calls are back, the helper is gone; false when a call is not ours any more.
pub(super) fn restore() -> bool {
    join(Why::Stop);
    if LINE.swap(UNTRIED, AcqRel) != ARMED {
        return true;
    }
    close();
    fences::restore()
}

/// The line was tried.
pub(super) fn used() -> bool {
    LINE.load(Relaxed) != UNTRIED
}

/// The `PERF_ENGINE` row's fields.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("pl_line", u64::from(LINE.load(Relaxed)));
    let counters = [
        ("pl_parts", &PARTS),
        ("pl_part_ns", &PART_NS),
        ("pl_inline", &INLINE),
        ("pl_kept", &KEPT),
        ("pl_room_ns", &ROOM_NS),
        ("pl_waits", &WAITS),
        ("pl_wait_ns", &WAIT_NS),
        ("pl_asked", &ASKED),
        ("pl_lost", &LOST),
        ("pl_door", &JOINS[Why::Door as usize]),
        ("pl_drain", &JOINS[Why::Drain as usize]),
        ("pl_teardown", &JOINS[Why::Teardown as usize]),
        ("pl_next", &JOINS[Why::Next as usize]),
        ("pl_picture", &JOINS[Why::Picture as usize]),
    ];
    for (name, counter) in counters {
        row.u64(name, counter.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the fixture's part has done.
    static DONE: AtomicU64 = AtomicU64::new(0);

    /// A part: adds its argument.
    fn add(argument: Address) {
        DONE.fetch_add(argument.value() as u64, Relaxed);
    }

    /// A part that comes to its own door, as X4's animation does for every body.
    fn ask(argument: Address) {
        assert!(runs_here());
        join(Why::Door);
        add(argument);
    }

    /// The helper without X4.
    extern "system" fn fixture(_: Address) -> u32 {
        serve_parts(run_part)
    }

    /// Whoever joins, wherever the part is: it has run exactly once when the join returns, and its state is idle.
    #[test]
    fn a_part_is_over_once_behind_every_join() {
        assert!(open(fixture));
        let mut sum = 0;
        for n in 1..=3000u64 {
            assert!(put(Part { run: add, argument: Address::new(n as usize), context: None }));
            sum += n;
            match n % 3 {
                0 => {}               // a door before slot 10 has ended: runs there
                1 => after_picture(), // the helper, joined at once
                _ => {
                    after_picture();
                    before_picture(); // an extra picture
                    assert_eq!(STATE.load(Acquire), IDLE);
                }
            }
            join(Why::Door);
            assert_eq!((DONE.load(Relaxed), STATE.load(Acquire)), (sum, IDLE));
        }
        assert_eq!(INLINE.load(Relaxed), 1000);
        assert_eq!(PARTS.load(Relaxed), 2000);
        assert_eq!((ASKED.load(Relaxed), LOST.load(Relaxed)), (0, 0));
        // A part that comes to its own door goes through it, on the helper and on the thread of a door alike.
        for n in 1..=200u64 {
            assert!(put(Part { run: ask, argument: Address::new(1), context: None }));
            if n % 2 == 0 {
                after_picture();
            }
            join(Why::Door);
            assert_eq!((DONE.load(Relaxed), ASKED.load(Relaxed)), (sum + n, n));
            assert_eq!((STATE.load(Acquire), runs_here()), (IDLE, false));
        }
        assert_eq!((INLINE.load(Relaxed), PARTS.load(Relaxed)), (1100, 2100));
        close();
        assert!(HELPER.get().is_none());
    }
}
