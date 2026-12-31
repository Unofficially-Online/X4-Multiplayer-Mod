//! One parallel part of a step: jobs 0..count shared by the frame thread and X4's job threads, joined before the call
//! returns (a late helper is waited for; nothing depends on who did which job). Helpers run with the frame thread's
//! time, view and random word; their own go back after. The same queue and thunk as the bank writer's jobs.
use core::ffi::c_void;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{job_thread_manager, pathing_batch_job, thread_state};
use x4::{Cell, gate, guard, image, os, thread, tls};

use crate::perf::pose_guard;

/// Runs jobs first..end as participant k (0 = the frame thread).
pub(super) type Body = fn(k: usize, first: usize, end: usize);
/// X4's QueueJob(manager, thunk, payload, priority, flags).
type Queue = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u32, u32) -> i32;

/// Jobs a claim takes.
const CHUNK: u32 = 4;
/// A helper called ahead waits this long for the jobs, then goes back to X4 (ns).
const PATIENCE: u64 = 2_000_000;
/// Pause rounds in the join before a yield.
const JOIN_SPINS: u32 = 1024;
/// X4's thread words a helper takes over from the frame thread.
const WORDS: [usize; 4] = [
    thread_state::GAME_TIME,
    thread_state::PREVIOUS_TIME,
    thread_state::RNG_STATE,
    thread_state::VIEW_SELECTOR,
];

/// An atomic on its own cache line.
#[repr(align(64))]
struct Line<T>(T);

/// Open generation (upper 32 bits) and admitted helpers (lower 32 bits).
static LIVE: Line<AtomicU64> = Line(AtomicU64::new(0));
/// Next job.
static NEXT: Line<AtomicU32> = Line(AtomicU32::new(0));
/// Next participant number.
static PARTICIPANTS: Line<AtomicU32> = Line(AtomicU32::new(0));
/// Pass counter.
static GENERATION: AtomicU32 = AtomicU32::new(0);
/// The pass whose jobs are out.
static OUT: Line<AtomicU32> = Line(AtomicU32::new(0));
/// Frame thread: the pass whose helpers were called ahead of its jobs (0 none), and when.
static AHEAD: Cell<(u32, u64)> = Cell::new((0, 0));
/// Passes with helpers called ahead.
pub(super) static CALLED: AtomicU64 = AtomicU64::new(0);
/// Jobs of the open pass.
static COUNT: Cell<u32> = Cell::new(0);
/// What a job is.
static BODY: Cell<Option<Body>> = Cell::new(None);
/// The frame thread's WORDS.
static CONTEXT: Cell<[u64; 4]> = Cell::new([0; 4]);
/// Jobs done by helpers.
pub(super) static HELPED: AtomicU64 = AtomicU64::new(0);
/// Helpers that found work.
pub(super) static HELPERS: AtomicU64 = AtomicU64::new(0);
/// Frame thread: time it took to wake the helpers, and to wait for the last one (ns).
pub(super) static WAITS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Queue refusals.
pub(super) static REFUSED: AtomicU64 = AtomicU64::new(0);

/// A helper of an old pass reads nothing.
fn enter(generation: u32) -> bool {
    let mut word = LIVE.0.load(Acquire);
    while generation != 0 && word >> 32 == u64::from(generation) {
        match LIVE.0.compare_exchange_weak(word, word + 1, AcqRel, Acquire) {
            Ok(_) => return true,
            Err(now) => word = now,
        }
    }
    false
}

/// A helper called ahead: the jobs of its pass are out (false: the pass is over, or they did not come).
fn out(generation: u32) -> bool {
    let (mut rounds, mut until) = (0u32, 0);
    while OUT.0.load(Acquire) != generation {
        if LIVE.0.load(Relaxed) >> 32 != u64::from(generation) {
            return false;
        }
        core::hint::spin_loop();
        rounds = rounds.wrapping_add(1);
        if rounds & 255 == 0 {
            let now = os::now_ns();
            if until == 0 {
                until = now + PATIENCE;
            } else if now > until {
                return false;
            }
        }
    }
    true
}

/// Take jobs until none is left.
fn drain(k: usize) -> u64 {
    let (count, Some(body)) = (COUNT.get(), BODY.get()) else { return 0 };
    let mut done = 0;
    loop {
        let first = NEXT.0.fetch_add(CHUNK, Relaxed);
        if first >= count {
            return done;
        }
        let end = first.saturating_add(CHUNK).min(count);
        body(k, first as usize, end as usize);
        done += u64::from(end - first);
    }
}

/// This thread's four words.
fn words() -> [u64; 4] {
    let block = tls::x4_block();
    [
        block.offset(WORDS[0]).load_plain(),
        block.offset(WORDS[1]).load_plain(),
        block.offset(WORDS[2]).load_plain(),
        u64::from(block.offset(WORDS[3]).load_plain::<u32>()),
    ]
}

/// Set this thread's four words.
fn set_words(w: [u64; 4]) {
    let block = tls::x4_block();
    block.offset(WORDS[0]).store_plain(w[0]);
    block.offset(WORDS[1]).store_plain(w[1]);
    block.offset(WORDS[2]).store_plain(w[2]);
    block.offset(WORDS[3]).store_plain(w[3] as u32);
}

/// An X4 job thread's share.
extern "C" fn helper(token: *mut c_void) {
    if !enter(token as usize as u32) {
        return;
    }
    guard::finally(
        || {
            let block = tls::x4_block();
            if block.is_null() || block.offset(thread_state::INITIALIZED).load_plain::<u8>() == 0 {
                REFUSED.fetch_add(1, Relaxed);
                return;
            }
            if !out(token as usize as u32) {
                return;
            }
            let k = PARTICIPANTS.0.fetch_add(1, Relaxed) as usize;
            if k >= super::escape::THREADS {
                return;
            }
            let own = words();
            set_words(CONTEXT.get());
            let done = guard::finally(|| drain(k), || set_words(own));
            HELPED.fetch_add(done, Relaxed);
            HELPERS.fetch_add(u64::from(done != 0), Relaxed);
        },
        || {
            LIVE.0.fetch_sub(1, Release);
        },
    );
}

/// Queue the helpers.
fn submit(generation: u32, count: u32, helpers: u32) {
    let manager = image::load_value::<usize>(&job_thread_manager::global::INSTANCE) as *mut c_void;
    if manager.is_null() {
        REFUSED.fetch_add(1, Relaxed);
        return;
    }
    let thunk = pathing_batch_job::proposed::function::RUN.entry().as_c().cast::<c_void>();
    let queue = job_thread_manager::proposed::function::QUEUE_JOB.as_c_fn::<Queue>();
    let mut payload = [0usize; job_thread_manager::proposed::PAYLOAD_BYTES as usize / size_of::<usize>()];
    payload[0] = generation as usize;
    payload[1] = helper as *const () as usize;
    for _ in 0..helpers {
        if NEXT.0.load(Relaxed) >= count {
            return;
        }
        if queue(manager, thunk, payload.as_mut_ptr().cast(), 1, 0) < 0 {
            REFUSED.fetch_add(1, Relaxed);
            return;
        }
    }
}

/// Close the pass and wait for every admitted helper.
fn join() {
    LIVE.0.fetch_and(u64::from(u32::MAX), AcqRel);
    let limit = crate::perf::helpers::spin_limit(JOIN_SPINS);
    let mut spins = 0;
    while LIVE.0.load(Acquire) != 0 {
        if spins < limit {
            core::hint::spin_loop();
            spins += 1;
        } else {
            thread::switch_to_thread();
            spins = 0;
        }
    }
}

/// The frame thread's share, nameless: `on_frame_thread()` is false for it too, so a hook of ours inside X4's code
/// decides alike on every participant.
fn share() {
    let lent = gate::lend_frame_thread();
    guard::finally(|| drain(0), || gate::return_frame_thread(lent));
}

/// A new pass, open for helpers.
fn open() -> u32 {
    let generation = GENERATION.fetch_add(1, Relaxed).wrapping_add(1).max(1);
    PARTICIPANTS.0.store(1, Relaxed);
    LIVE.0.store(u64::from(generation) << 32, Release);
    generation
}

/// Frame thread, a little before `run`: wake its helpers now. They touch nothing until the jobs are out.
pub(super) fn soon(helpers: u32) {
    if helpers == 0 || AHEAD.get().0 != 0 || !crate::perf::helpers::allow_ahead_spin() {
        return;
    }
    // Determinism: sorted keys, per-object RNG, and serial key-order replay keep k = 0 and k = max equal.
    let helpers = crate::perf::helpers::borrow_helpers(helpers);
    if helpers == 0 {
        return;
    }
    let start = os::now_ns();
    let generation = open();
    AHEAD.set((generation, start));
    CALLED.fetch_add(1, Relaxed);
    submit(generation, u32::MAX, helpers);
    WAITS[0].fetch_add(since(start), Relaxed);
}

/// Frame thread: jobs 0..count through `body` with up to `helpers` job threads; back when all are done.
pub(super) fn run(count: u32, helpers: u32, body: Body) {
    COUNT.set(count);
    BODY.set(Some(body));
    CONTEXT.set(words());
    NEXT.0.store(0, Relaxed);
    let (ahead, called) = AHEAD.get();
    AHEAD.set((0, 0));
    // Determinism: sorted keys, per-object RNG, and serial key-order replay keep k = 0 and k = max equal.
    let helpers =
        if ahead == 0 && count > CHUNK { crate::perf::helpers::borrow_helpers(helpers) } else { helpers };
    if helpers == 0 || count <= CHUNK {
        if ahead != 0 {
            join();
        }
        share();
        return;
    }
    pose_guard::during(pose_guard::User::Weapons, || {
        let generation = if ahead == 0 { open() } else { ahead };
        OUT.0.store(generation, Release);
        guard::finally(
            || {
                let start = os::now_ns();
                if ahead == 0 || since(called) > PATIENCE {
                    submit(generation, count, helpers);
                }
                WAITS[0].fetch_add(since(start), Relaxed);
                share();
            },
            || {
                let start = os::now_ns();
                join();
                let wait = since(start);
                WAITS[1].fetch_add(wait, Relaxed);
                crate::perf::helpers::record_wait_fg(wait);
            },
        );
    });
}

/// `os::now_ns()` since `start`.
pub(super) fn since(start: u64) -> u64 {
    os::now_ns().saturating_sub(start)
}
