//! X4's particle step inside the wait for the paths (`X4MP_PARTICLES_EARLY=1`, default `0`).
//!
//! X4 moves its particles (0xf64930, the ForkParticle library) once a step on the MoveWorker, at the end of the world's
//! update. With serial pathing the MoveWorker stands still at the head of every step until the path pass is done; here it
//! moves the particles in that time, and X4's own place finds them done. No other thread, nothing copied.
//!
//! Why it may run there, read in X4 9.00:
//! - What the step reads is written by the drawing: a component makes its particle system in the world's update, but its
//!   emitters, its place and the mark "drawn" come from the draw (0xf6b8c0), under the manager's lock. Between the
//!   last picture and X4's place nothing else is drawn but a midstep picture, which then shows the particles half a step
//!   early instead of half a step late. The game's time is set before the MoveWorker is let go.
//! - The world's update adds systems to the manager's tree without a lock (0xf6c590) and marks those it lets go. At the
//!   head of a step the MoveWorker does neither: it waits. A new system has no emitter before its first picture, so a
//!   step passes it over; one let go is freed a step later, and nobody draws it any more.
//! - The path pass and the radar pass read no particle. X4's window thread draws the last picture beside all of the
//!   step already, on a slow graphics card beside X4's own place too.
//!
//! Nothing of the simulation: each client may do it or not. A step without such a wait (`X4MP_PIPE_PATH=2`,
//! `X4MP_PATH_EARLY`, a load) moves the particles where X4 does.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, gate, image, os, tls};

use super::{ab, switches};

/// X4's step of its particle manager.
const STEP: u32 = 0xf6_4930;
/// Its one call, in the universe's frame update.
static CALL: Fact = Fact::new(0x9f_e593, &[], None, STEP, SiteKind::Call, 0);
/// The manager's number of systems.
const SYSTEMS: usize = 0xd8;
/// The step: the manager.
type Step = extern "C" fn(usize);

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Not tried in this session.
const UNTRIED: u32 = 0;
/// X4's call is ours.
const ARMED: u32 = 1;
/// It is not: X4 does what it does.
const REFUSED: u32 = 2;
/// The call.
static STATE: AtomicU32 = AtomicU32::new(UNTRIED);
/// Our patch of it.
static SITE: Site = Site::new();
/// Its jump to `place` (kept across sessions).
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);

/// X4's manager, from its own call; 0: not met in this session.
static MANAGER: AtomicUsize = AtomicUsize::new(0);
/// This step's particles are moved.
static DONE: AtomicBool = AtomicBool::new(false);

/// Steps in the wait.
static EARLY: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static EARLY_NS: AtomicU64 = AtomicU64::new(0);
/// Steps in X4's place.
static HERE: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static HERE_NS: AtomicU64 = AtomicU64::new(0);
/// Steps in the wait whose own place never came (a load took the world's update away).
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Steps that moved the thread's simulation random word (must stay 0).
static DRAWS: AtomicU64 = AtomicU64::new(0);

/// `X4MP_PARTICLES_EARLY`'s value: `1` is on, anything else off.
fn parse(length: u32, first: u8) -> u32 {
    u32::from(length == 1 && first == b'1')
}

/// The switch, read once.
fn mode() -> u32 {
    let known = MODE.load(Acquire);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let read = parse(switches::setting(c"X4MP_PARTICLES_EARLY", &mut text), text[0]);
    MODE.store(read, Release);
    read
}

/// The part is asked for.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// Frame thread, a step begins: X4's call is ours from the first one on.
pub(crate) fn step_begin() {
    if requested() && STATE.load(Relaxed) == UNTRIED {
        STATE.store(if take_over() { ARMED } else { REFUSED }, Relaxed);
    }
}

/// X4's call goes to `place`; false: it was not X4's.
fn take_over() -> bool {
    if !image::mapped(CALL.rva) || !image::mapped(STEP) {
        return false;
    }
    SITE.aim_call(&CALL, c"particles_early", None);
    let near = || Stub::near(&CALL, Code::of::<Step>(place), |code| SITE.reaches(code));
    let Some(stub) = STUB.get().or_else(near) else { return false };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, c"particles_early", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// At the gate's stop: X4's call back; false when it is not ours any more.
pub(crate) fn restore() -> bool {
    STATE.store(UNTRIED, Relaxed);
    MANAGER.store(0, Release);
    DONE.store(false, Release);
    !SITE.installed() || SITE.restore()
}

/// X4's step on this thread, its time to `count` and `time`.
fn run(manager: usize, count: &AtomicU64, time: &AtomicU64) {
    let Some(step) = image::address(STEP).as_c_fn::<Step>() else { return };
    let (word, start) = (tls::random_word(), os::now_ns());
    step(manager);
    time.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    count.fetch_add(1, Relaxed);
    DRAWS.fetch_add(u64::from(tls::random_word() != word), Relaxed);
}

/// MoveWorker, the path pass is released and not waited for yet: the particles of this step.
pub(crate) fn in_the_wait() {
    if STATE.load(Relaxed) != ARMED {
        return;
    }
    let manager = MANAGER.load(Acquire);
    let ordinary = gate::active()
        && gate::boot_phase() == 3
        && !gate::loading()
        && gate::on_frame_thread()
        && gate::tick() != 0;
    if manager == 0 || !ordinary || !ab::on(ab::Change::ParticlesEarly) {
        return;
    }
    run(manager, &EARLY, &EARLY_NS);
    LEFT.fetch_add(u64::from(DONE.swap(true, AcqRel)), Relaxed);
}

/// In the place of X4's call.
extern "C" fn place(manager: usize) {
    MANAGER.store(manager, Release);
    if !DONE.swap(false, AcqRel) {
        run(manager, &HERE, &HERE_NS);
    }
}

/// The `PERF_ENGINE` row's fields (cumulative).
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("pte", STATE.load(Relaxed));
    for (name, value) in [
        ("pte_early", &EARLY),
        ("pte_early_ns", &EARLY_NS),
        ("pte_here", &HERE),
        ("pte_here_ns", &HERE_NS),
        ("pte_left", &LEFT),
        ("pte_draws", &DRAWS),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    let manager = Address::new(MANAGER.load(Acquire));
    let systems = if manager.is_null() { None } else { manager.offset(SYSTEMS).read::<u64>() };
    row.u64("pte_systems", systems.unwrap_or(0));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only `1` switches it on.
    #[test]
    fn the_switch_takes_one_digit() {
        assert_eq!(parse(0, 0), 0);
        assert_eq!(parse(1, b'0'), 0);
        assert_eq!(parse(1, b'1'), 1);
        assert_eq!(parse(1, b'2'), 0);
        assert_eq!(parse(2, b'1'), 0);
    }

    /// Off, nothing runs in the wait; a stop forgets the manager and a step already made.
    #[test]
    fn off_nothing_runs_and_a_stop_forgets() {
        assert!(!requested());
        step_begin();
        in_the_wait();
        assert_eq!((STATE.load(Relaxed), EARLY.load(Relaxed), HERE.load(Relaxed)), (UNTRIED, 0, 0));
        MANAGER.store(0x1000, Release);
        DONE.store(true, Release);
        assert!(restore());
        assert_eq!((MANAGER.load(Acquire), DONE.load(Acquire)), (0, false));
    }
}
