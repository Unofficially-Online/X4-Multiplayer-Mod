//! X4's particle step on a helper, beside the rest of the frame (`X4MP_PARTICLES_BESIDE`: 0 off, the default; 1 X4's
//! place with the counters; 2 the helper).
//!
//! X4 moves its particles (0xf64930, the ForkParticle library) once a step on the MoveWorker, at the end of the world's
//! update. Behind it come the view cache, the menus and the sound, and only the picture (slot 10) looks at a particle
//! again. So the step goes to one of X4's job threads at X4's own call and is waited for where a picture begins. The
//! same step with the same time, seen by the same picture: nothing is later and nothing is left out. Each PC may do it
//! or not: nothing of the simulation reads a particle, and the library's random word is its own (`pfx_draws` stays 0).
//!
//! Who else touches X4's list of effects, read to the end in X4 9.00, and what closes each road while the step is out:
//! - A new effect (0xf6c590) goes into the list WITHOUT a lock, from two calls in one function (0x7586ae, 0x7586d6).
//!   Both calls are ours: whoever comes, on whatever thread, first sees the step done (a step nobody has begun runs
//!   there and then) and adds the effect under the manager's own lock. A new effect has no emitter before its first
//!   picture, so no step moves it earlier.
//! - An effect let go (0x758730) gets a mark. Only the step takes it out and frees it, under the lock it holds from its
//!   first line to its last. It may see the mark one step earlier than in X4's order; nobody draws such an effect.
//! - An effect that fades out (0xd79ad0) has four words of its emitters written without a lock. The step reads none of
//!   them, and frees none of the effects this walk still finds.
//! - The picture (0xf6b8c0) holds the same lock, and comes behind the join. The library's callbacks run inside those two
//!   or while files load, under the locks they always had.
//! - The first step of the program loads files (0xf64430): it stays at X4's place.
//!
//! The step takes the game's time, the asset manager's lock and the queue of changed meshes, each for a moment and none
//! while it waits. A job thread that has not begun when the picture comes is not waited for: the work is taken back.
use core::ffi::{CStr, c_void};
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{job_thread_manager, pathing_batch_job, thread_state};
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{self, Site, Stub};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, guard, image, os, thread, tls};

use super::ab::{self, Change};
use super::switches;
use crate::presentation::render::render_rng::picture_is_ours;
use crate::presentation::ui::replay::ui_replay::ui_thread::Context;
use crate::presentation::ui::ui_frames::c_api::extra_read;

/// The switch.
const SWITCH: &CStr = c"X4MP_PARTICLES_BESIDE";
/// X4's particle step.
const STEP: u32 = 0xf6_4930;
/// X4's making of one effect, which puts it into the list.
const MAKE: u32 = 0xf6_c590;
/// Manager: its lock, held by the step and by the picture.
const LOCK: usize = 0x8;
/// Manager: the library is in use; 0: the step does nothing.
const IN_USE: usize = 0x158;
/// Manager: the first step of the program has loaded its files.
const LOADED: usize = 0x170;
/// Turns of the wait before the thread gives its slice away.
const SPINS: u32 = 1024;

/// X4's step: the manager.
type Step = extern "C" fn(usize);
/// X4's making: the effect's memory, its name, two more names, its place; the effect.
type Make = extern "C" fn(usize, usize, usize, usize, usize) -> usize;
/// Same queue ABI as the path pass: QueueJob copies its payload.
type Queue = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u32, u32) -> i32;

// ---- The switch ----

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's place, counted.
const COUNTED: u32 = 1;
/// The helper.
const HELPER: u32 = 2;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// What this step does: 0 X4's place and no counter, or one of the two above.
static NOW: AtomicU32 = AtomicU32::new(0);

/// The switch's value of an environment text: unset is off.
const fn mode_of(text: &[u8]) -> u32 {
    match text {
        b"1" => COUNTED,
        b"2" => HELPER,
        _ => 0,
    }
}

/// What a step does with the switch at `mode` and the comparison in one game at `live`: the off half keeps the clock.
const fn now_of(mode: u32, live: bool) -> u32 {
    match (mode, live) {
        (HELPER, false) => COUNTED,
        _ => mode,
    }
}

/// The switch, read once.
fn mode() -> u32 {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0u8; 4];
    let used = switches::setting(SWITCH, &mut text) as usize;
    let read = mode_of(text.get(..used).unwrap_or(&[]));
    MODE.store(read, Relaxed);
    read
}

/// The status row has something to say.
pub(crate) fn requested() -> bool {
    mode() != 0
}

// ---- X4's three calls ----

/// One call of X4's, ours while the switch is not 0.
struct Call {
    /// The call.
    fact: Fact,
    /// Our patch of it.
    site: Site,
    /// The jump to our function; kept across sessions.
    stub: Cell<Option<Stub<4096>>>,
}

impl Call {
    /// The call at `rva` of the function at `target`.
    const fn new(rva: u32, target: u32) -> Self {
        Self {
            fact: Fact::new(rva, &[], None, target, SiteKind::Call, 0),
            site: Site::new(),
            stub: Cell::new(None),
        }
    }

    /// Everything but the write: `hook` can be reached from the call.
    fn aim(&'static self, hook: Code) -> bool {
        if !image::mapped(self.fact.rva) || !image::mapped(self.fact.target) {
            return false;
        }
        self.site.aim_call(&self.fact, OWNER, None);
        let near = || Stub::near(&self.fact, hook, |code| self.site.reaches(code));
        let Some(stub) = self.stub.get().or_else(near) else { return false };
        self.stub.set(Some(stub));
        self.site.aim_call(&self.fact, OWNER, Some(stub.code()));
        self.site.reaches(stub.code())
    }

    /// X4's call back.
    fn restore(&self) -> bool {
        !self.site.installed() || self.site.restore()
    }
}

/// Who holds the calls, in the list of patches.
const OWNER: &CStr = c"particles_beside";
/// The step's one call, in the universe's frame update.
static STEP_CALL: Call = Call::new(0x9f_e593, STEP);
/// The making's two calls, both in one function.
static MAKE_CALLS: [Call; 2] = [Call::new(0x75_86ae, MAKE), Call::new(0x75_86d6, MAKE)];
/// Not tried in this session.
const UNTRIED: u32 = 0;
/// The three calls are ours.
const ARMED: u32 = 1;
/// They are not: X4 does what it does.
const REFUSED: u32 = 2;
/// The calls.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);

/// `run` while X4's other threads stand still: a making's call lies across two blocks and is two writes. False when they
/// could not be held.
fn held(run: impl FnOnce() -> bool) -> bool {
    patch::freeze().is_some_and(|frozen| {
        let done = run();
        frozen.thaw();
        done
    })
}

/// X4's calls back; false when one is not ours any more. X4's threads are held.
fn put_back() -> bool {
    // every one is tried
    MAKE_CALLS.iter().fold(STEP_CALL.restore(), |ok, call| call.restore() & ok)
}

/// The three calls are ours, or none (frame thread, between two steps); tried once a session.
fn armed() -> bool {
    if STATE.load(Relaxed) == UNTRIED {
        let make = Code::of(make as Make);
        let aimed = STEP_CALL.aim(Code::of(place as Step)) && MAKE_CALLS.iter().all(|call| call.aim(make));
        // the makings first: no step goes out while one of them is X4's
        let write = || {
            let ok = MAKE_CALLS.iter().all(|call| call.site.install()) && STEP_CALL.site.install();
            ok || {
                let _ = put_back();
                false
            }
        };
        STATE.store(if aimed && held(write) { ARMED } else { REFUSED }, Relaxed);
    }
    STATE.load(Relaxed) == ARMED
}

// ---- The step that is out ----

/// A step's work, taken by exactly one thread: the turn's number, and below it `OUT`, `TAKEN` or `DONE`.
struct Baton(AtomicU64);

/// Nobody has it yet.
const OUT: u64 = 1;
/// A thread does it.
const TAKEN: u64 = 2;
/// It is done.
const DONE: u64 = 3;

impl Baton {
    /// The next turn's work is out: its number (frame thread; the turn before is done).
    fn hand(&self) -> u64 {
        let turn = (self.0.load(Relaxed) >> 2) + 1;
        self.0.store(turn << 2 | OUT, Release);
        turn
    }

    /// The turn that is out or being done.
    fn open(&self) -> Option<u64> {
        let word = self.0.load(Acquire);
        matches!(word & 3, OUT | TAKEN).then_some(word >> 2)
    }

    /// The caller does turn `turn`'s work; false: another thread has it, or it is an old turn.
    fn take(&self, turn: u64) -> bool {
        self.0.compare_exchange(turn << 2 | OUT, turn << 2 | TAKEN, AcqRel, Acquire).is_ok()
    }

    /// The one who took it is done.
    fn done(&self, turn: u64) {
        self.0.store(turn << 2 | DONE, Release);
    }

    /// Turn `turn` is over (a later one can only be out when it is).
    fn is_over(&self, turn: u64) -> bool {
        let word = self.0.load(Acquire);
        word >> 2 != turn || word & 3 == DONE
    }
}

/// The work.
static BATON: Baton = Baton(AtomicU64::new(0));
/// X4's manager, from its own call; 0: not met yet.
static MANAGER: AtomicUsize = AtomicUsize::new(0);
/// The frame thread's X4 words when the step went out: the time, the view, the random word. Published by the baton.
static WORDS: Cell<Option<Context>> = Cell::new(None);
/// X4's place has been passed and no picture has begun: a making counts as one in the window.
static WINDOW: AtomicBool = AtomicBool::new(false);

/// The calling thread's X4 block; None before X4 has set the thread up.
fn block() -> Option<Address> {
    let at = tls::x4_block();
    (!at.is_null() && at.offset(thread_state::INITIALIZED).load_plain::<u8>() != 0).then_some(at)
}

/// X4's own step on this thread; a random word drawn is counted.
fn step(manager: usize) {
    let word = || block().map(|at| at.offset(thread_state::RNG_STATE).load_plain::<u64>());
    let before = word();
    if let Some(run) = image::address(STEP).as_c_fn::<Step>() {
        run(manager);
    }
    if word() != before {
        count(&COUNTERS.draws);
    }
}

/// The turn's work as it went out, on the thread that took it, whose own words come back behind it.
fn work(turn: u64) {
    guard::finally(
        || {
            let (Some(at), Some(words)) = (block(), WORDS.get()) else { return };
            let own = Context::read(at);
            words.write(at);
            guard::finally(|| step(MANAGER.load(Relaxed)), || own.write(at));
        },
        || BATON.done(turn),
    );
}

/// A job thread. The job may be an old one: its turn is over then.
extern "C" fn helper(token: *mut c_void) {
    let turn = token as usize as u64;
    // a thread X4 has not set up leaves the work to the others
    if block().is_none() || !BATON.take(turn) {
        return;
    }
    let start = os::now_ns();
    work(turn);
    since(&COUNTERS.helped_ns, start);
    count(&COUNTERS.helped);
}

/// The step that is out is done when this returns, by its helper or here; false: none was. Any thread but the one that
/// does it (the step makes no effect and draws no picture, so it never asks).
fn finish() -> bool {
    let Some(turn) = BATON.open() else { return false };
    if block().is_some() && BATON.take(turn) {
        count(&COUNTERS.back);
        work(turn);
        return true;
    }
    if !BATON.is_over(turn) {
        let start = os::now_ns();
        let mut spins = 0;
        while !BATON.is_over(turn) {
            if spins < SPINS {
                core::hint::spin_loop();
                spins += 1;
            } else {
                thread::switch_to_thread();
                spins = 0;
            }
        }
        count(&COUNTERS.waited);
        since(&COUNTERS.waited_ns, start);
    }
    true
}

/// `run(token)` on one of X4's job threads (the path pass's thunk and payload); false: X4 did not take it.
fn queue(run: extern "C" fn(*mut c_void), token: usize) -> bool {
    let manager = image::load_value::<usize>(&job_thread_manager::global::INSTANCE) as *mut c_void;
    if manager.is_null() {
        return false;
    }
    let thunk = pathing_batch_job::proposed::function::RUN.entry().as_c().cast::<c_void>();
    let take = job_thread_manager::proposed::function::QUEUE_JOB.as_c_fn::<Queue>();
    let mut payload = [0usize; job_thread_manager::proposed::PAYLOAD_BYTES as usize / size_of::<usize>()];
    payload[0] = token;
    payload[1] = run as *const () as usize;
    take(manager, thunk, payload.as_mut_ptr().cast(), 1, 0) >= 0
}

/// This step may go out: an ordinary step of a running game, whose picture begins with ours, and not the first one of the
/// program.
fn ordinary(manager: Address) -> bool {
    let set = |field| manager.offset(field).load_plain::<u8>() != 0;
    gate::active()
        && gate::boot_phase() == 3
        && !gate::loading()
        && gate::tick() != 0
        && extra_read() == 0
        && picture_is_ours()
        && set(IN_USE)
        && set(LOADED)
}

/// Frame thread: this step's work goes out; false: X4 took no job, nothing is out.
fn hand() -> bool {
    let Some(at) = block() else { return false };
    WORDS.set(Some(Context::read(at)));
    let turn = BATON.hand();
    if queue(helper, turn as usize) {
        count(&COUNTERS.handed);
        return true;
    }
    if BATON.take(turn) {
        BATON.done(turn); // nobody has begun: the caller does it at X4's place
        return false;
    }
    let _ = finish(); // a thread that makes an effect was quicker, and does it
    true
}

/// X4's call of the step, at the end of the world's update.
extern "C" fn place(manager: usize) {
    let start = os::now_ns();
    if finish() {
        count(&COUNTERS.late);
    }
    MANAGER.store(manager, Release);
    WINDOW.store(true, Release);
    if NOW.load(Relaxed) != HELPER || !ordinary(Address::new(manager)) {
        step(manager);
    } else if !hand() {
        count(&COUNTERS.refused);
        step(manager);
    }
    since(&FRAME_NS[half()], start);
}

/// X4's two calls that make an effect: behind the step that is out, and under the lock of the list.
extern "C" fn make(at: usize, name: usize, second: usize, third: usize, place: usize) -> usize {
    let Some(run) = image::address(MAKE).as_c_fn::<Make>() else { return at };
    let manager = MANAGER.load(Acquire);
    if manager == 0 {
        return run(at, name, second, third, place); // no step of this program has gone out yet
    }
    if WINDOW.load(Acquire) {
        count(&COUNTERS.made[usize::from(!gate::on_frame_thread())]);
    }
    if finish() {
        count(&COUNTERS.made_met);
    }
    X4Lock::at(Address::new(manager).offset(LOCK)).with(|| run(at, name, second, third, place))
}

/// A picture begins, on whatever thread: it finds the step done. Every picture comes through here: X4's slot 10 and the
/// one between two steps by the slot's own entry (`render_rng::picture`), an early one by `render_rng::early`.
#[inline]
pub(crate) fn before_picture() {
    if WINDOW.load(Relaxed) {
        close();
    }
}

/// `before_picture` behind a step.
#[cold]
fn close() {
    WINDOW.store(false, Release);
    let start = os::now_ns();
    let _ = finish();
    since(&FRAME_NS[half()], start);
}

/// Step `tick` begins (frame thread): what it does stays for the whole step.
pub(crate) fn step_begin(tick: u64) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    if finish() {
        count(&COUNTERS.late);
    }
    NOW.store(if armed() { now_of(mode, ab::on(Change::ParticlesBeside)) } else { 0 }, Relaxed);
    if NOW.load(Relaxed) != 0 && LAST.swap(tick, Relaxed) != tick {
        count(&STEPS[half()]);
    }
}

/// X4's calls back and nothing out (the gate's stop); false when one is not ours any more.
pub(crate) fn restore() -> bool {
    NOW.store(0, Relaxed);
    let _ = finish();
    WINDOW.store(false, Relaxed);
    let ok = STATE.swap(UNTRIED, Relaxed) != ARMED || held(put_back);
    if !ok {
        STATE.store(REFUSED, Relaxed);
    }
    ok
}

// ---- The counters ----

/// Steps counted: at X4's place, on the helper.
static STEPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The frame thread's time at X4's place and at the join, nanoseconds, in the same two columns.
static FRAME_NS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// The last step counted: a step can begin twice.
static LAST: AtomicU64 = AtomicU64::new(0);

/// What was done.
struct Counters {
    /// Given to a job thread.
    handed: AtomicU64,
    /// Done by one.
    helped: AtomicU64,
    /// Its time, nanoseconds.
    helped_ns: AtomicU64,
    /// Taken back: no job thread had begun.
    back: AtomicU64,
    /// Waited for.
    waited: AtomicU64,
    /// That time.
    waited_ns: AtomicU64,
    /// Not given: X4 took no job.
    refused: AtomicU64,
    /// Found out by the next step: its own picture did not wait for it (must stay 0).
    late: AtomicU64,
    /// Steps that drew the thread's random word (must stay 0).
    draws: AtomicU64,
    /// Effects made between X4's place and the picture: on the frame's thread, on others.
    made: [AtomicU64; 2],
    /// Those that found the step out.
    made_met: AtomicU64,
}

/// The one record.
static COUNTERS: Counters = Counters {
    handed: AtomicU64::new(0),
    helped: AtomicU64::new(0),
    helped_ns: AtomicU64::new(0),
    back: AtomicU64::new(0),
    waited: AtomicU64::new(0),
    waited_ns: AtomicU64::new(0),
    refused: AtomicU64::new(0),
    late: AtomicU64::new(0),
    draws: AtomicU64::new(0),
    made: [const { AtomicU64::new(0) }; 2],
    made_met: AtomicU64::new(0),
};

/// This step's column: 1 with the helper.
fn half() -> usize {
    usize::from(NOW.load(Relaxed) == HELPER)
}

/// One more.
fn count(counter: &AtomicU64) {
    counter.fetch_add(1, Relaxed);
}

/// The time since `start` goes into `counter`.
fn since(counter: &AtomicU64, start: u64) {
    counter.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// `name=one/other` of two numbers.
fn both(row: &mut Row<'_>, name: &str, numbers: &[AtomicU64; 2]) {
    row.u64(name, numbers[0].load(Relaxed)).append_text("/").append_u64(numbers[1].load(Relaxed));
}

/// The status row's fields: `pfx_state` 1 the calls are ours, 2 refused.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("pfx", mode()).uint("pfx_state", STATE.load(Relaxed));
    both(row, "pfx_steps", &STEPS);
    both(row, "pfx_ns", &FRAME_NS);
    for (name, counter) in [
        ("pfx_handed", &COUNTERS.handed),
        ("pfx_helped", &COUNTERS.helped),
        ("pfx_helped_ns", &COUNTERS.helped_ns),
        ("pfx_back", &COUNTERS.back),
        ("pfx_waited", &COUNTERS.waited),
        ("pfx_waited_ns", &COUNTERS.waited_ns),
        ("pfx_refused", &COUNTERS.refused),
        ("pfx_late", &COUNTERS.late),
        ("pfx_draws", &COUNTERS.draws),
    ] {
        row.u64(name, counter.load(Relaxed));
    }
    both(row, "pfx_made", &COUNTERS.made);
    row.u64("pfx_made_met", COUNTERS.made_met.load(Relaxed));
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::sync::Arc;

    use super::*;

    /// Unset, 0 and anything unknown are off; only 2 has an off half, which keeps the clock.
    #[test]
    fn the_switch_picks_what_a_step_does() {
        assert_eq!(
            [mode_of(b""), mode_of(b"0"), mode_of(b"1"), mode_of(b"2"), mode_of(b"22")],
            [0, 0, COUNTED, HELPER, 0]
        );
        assert_eq!([now_of(0, true), now_of(0, false)], [0, 0]);
        assert_eq!([now_of(1, true), now_of(1, false)], [COUNTED, COUNTED]);
        assert_eq!([now_of(2, true), now_of(2, false)], [HELPER, COUNTED]);
    }

    /// A turn's work is done once, by whoever takes it first; an old turn takes nothing and counts as over.
    #[test]
    fn one_thread_takes_a_turn() {
        let baton = Baton(AtomicU64::new(0));
        assert_eq!(baton.open(), None);
        let first = baton.hand();
        assert_eq!(baton.open(), Some(first));
        assert!(baton.take(first) && !baton.take(first) && !baton.is_over(first));
        assert_eq!(baton.open(), Some(first));
        baton.done(first);
        assert!(baton.is_over(first) && baton.open().is_none());
        let second = baton.hand();
        assert!(second == first + 1 && !baton.take(first) && baton.is_over(first));
        assert!(!baton.is_over(second) && baton.take(second));
    }

    /// A helper, a third thread that makes effects and the frame thread, many turns: every turn's work is done exactly
    /// once, and nobody who asked goes on before it is.
    #[test]
    fn whoever_comes_first_does_it_once() {
        const TURNS: u64 = 20_000;
        let shared = Arc::new((Baton(AtomicU64::new(0)), AtomicU64::new(0), AtomicBool::new(false)));
        let ask = |baton: &Baton, done: &AtomicU64| {
            let Some(turn) = baton.open() else { return };
            if baton.take(turn) {
                done.fetch_add(1, Relaxed);
                baton.done(turn);
            }
            while !baton.is_over(turn) {
                std::thread::yield_now();
            }
            assert!(done.load(Relaxed) >= turn);
        };
        let others = [0, 1].map(|_| {
            let there = Arc::clone(&shared);
            std::thread::spawn(move || {
                let (baton, done, stop) = &*there;
                while !stop.load(Relaxed) {
                    ask(baton, done);
                }
            })
        });
        let (baton, done, stop) = &*shared;
        for n in 1..=TURNS {
            assert_eq!(baton.hand(), n);
            for _ in 0..n % 97 {
                core::hint::spin_loop();
            }
            ask(baton, done);
            assert_eq!(done.load(Relaxed), n);
        }
        stop.store(true, Relaxed);
        for other in others {
            other.join().unwrap();
        }
    }
}
