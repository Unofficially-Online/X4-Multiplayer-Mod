//! Timing and diagnostic counters for the dedicated UI helper thread (`uit_*` fields).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Row, os, thread};

use crate::perf::step_parts::{self, Part};

/// Launch time charged to the step.
static LAUNCH: AtomicU64 = AtomicU64::new(0);
/// Tail spent at the fixed rendezvous.
static WAIT: AtomicU64 = AtomicU64::new(0);
/// Elapsed worker time inside UI.
static WORK: AtomicU64 = AtomicU64::new(0);
/// Intersection of measured worker time and time away from the UI on the MoveWorker.
static OVERLAP: AtomicU64 = AtomicU64::new(0);
/// Serial and helper CPU charged in nanoseconds. Read only as long-window deltas.
static CPU: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Unavailable thread times.
static GAPS: AtomicU64 = AtomicU64::new(0);
/// Requested launches that had to stay serial.
static FALLBACK: AtomicU64 = AtomicU64::new(0);
/// UI moves joined before render preparation.
static EARLY: AtomicU64 = AtomicU64::new(0);
/// Unexpected step or return path.
static MISSED: AtomicU64 = AtomicU64::new(0);
/// Completed offloaded UI moves.
static MOVES: AtomicU64 = AtomicU64::new(0);
/// Camera-first calls, refused reorders and changed entries at cleanup.
static ORDER: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Supplemental projection calls.
static HUD_CALLS: AtomicU64 = AtomicU64::new(0);
/// Supplemental projections run on the UI helper.
static HUD_HELPER: AtomicU64 = AtomicU64::new(0);
/// Normal slot-10 projection entries covered by the helper.
static HUD_COVERED: AtomicU64 = AtomicU64::new(0);
/// Wall time of the projection in nanoseconds.
static HUD_NS: AtomicU64 = AtomicU64::new(0);
/// Wall time of the protected Lua call inside projection, nanoseconds.
static HUD_LUA_NS: AtomicU64 = AtomicU64::new(0);
/// Successful Lua calls inside projection.
static HUD_LUA_OK: AtomicU64 = AtomicU64::new(0);
/// CPU time of projections still on the mover. Worker CPU already includes its own projection.
static HUD_CPU: AtomicU64 = AtomicU64::new(0);

/// Count the normal render callback whose obligation the worker took.
pub(super) fn covered() {
    HUD_COVERED.fetch_add(1, Relaxed);
}

/// Time the mod's display pass separately from the controller Move in both arms.
pub(super) fn hud(helper: bool, run: impl FnOnce()) {
    let before = if helper { None } else { cpu() };
    let start = os::now_ns();
    run();
    HUD_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    if helper {
        HUD_HELPER.fetch_add(1, Relaxed);
    } else if let Some((a, b)) = before.zip(cpu()) {
        HUD_CPU.fetch_add(b.saturating_sub(a) * 100, Relaxed);
    } else {
        GAPS.fetch_add(1, Relaxed);
    }
    HUD_CALLS.fetch_add(1, Relaxed);
}

/// Count successful Lua calls apart from attempted projections, including those without a scene.
pub(crate) fn box_lua(call: impl FnOnce() -> i32) -> i32 {
    if !super::enabled() {
        return call();
    }
    let start = os::now_ns();
    let status = call();
    HUD_LUA_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    HUD_LUA_OK.fetch_add(u64::from(status == 0), Relaxed);
    status
}

/// Credit changed order only when both entries were acquired.
pub(super) fn ordered(applied: bool, restored: bool) {
    ORDER[usize::from(!applied)].fetch_add(1, Relaxed);
    ORDER[2].fetch_add(u64::from(!restored), Relaxed);
}

/// One measured call, beginning and ending on the same thread.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    /// Wall clock at entry.
    start: u64,
    /// Wall clock at return.
    end: u64,
}

impl Span {
    /// A unique completion for each request in the native fixture.
    pub(super) fn fixture(sequence: u64, id: u32) -> Self {
        Self { start: sequence, end: u64::from(id) }
    }
}

/// Kernel plus user time in units of 100 ns.
fn cpu() -> Option<u64> {
    thread::current().times().map(|(kernel, user)| kernel + user)
}

/// Use identical CPU clocks around both actual UI bodies.
pub(super) fn measure(helper: bool, call: impl FnOnce()) -> Span {
    let before = cpu();
    let start = os::now_ns();
    call();
    let end = os::now_ns();
    if let Some((a, b)) = before.zip(cpu()) {
        CPU[usize::from(helper)].fetch_add(b.saturating_sub(a) * 100, Relaxed);
    } else {
        GAPS.fetch_add(1, Relaxed);
    }
    Span { start, end }
}

/// Serial controls and rejected launches remain distinguishable.
pub(super) fn serial(_start: u64, fallback: bool) {
    FALLBACK.fetch_add(u64::from(fallback), Relaxed);
}

/// Do not credit wake-up latency, a late start, or work after the join began.
fn overlap(span: Span, sent: u64, join: u64) -> u64 {
    span.end.min(join).saturating_sub(span.start.max(sent))
}

/// Commit completed jobs only. The overlap is a gross duration, never a claim of a faster step.
pub(super) fn joined(span: Span, start: u64, sent: u64, join: u64, early: bool, missed: bool) {
    crate::perf::pipe_hud::moved(true, span.end.saturating_sub(span.start));
    let wait = os::now_ns().saturating_sub(join);
    let launch = sent.saturating_sub(start);
    LAUNCH.fetch_add(launch, Relaxed);
    WAIT.fetch_add(wait, Relaxed);
    step_parts::add(Part::MenusWait, wait);
    WORK.fetch_add(span.end.saturating_sub(span.start), Relaxed);
    OVERLAP.fetch_add(overlap(span, sent, join), Relaxed);
    EARLY.fetch_add(u64::from(early), Relaxed);
    MISSED.fetch_add(u64::from(missed), Relaxed);
    MOVES.fetch_add(1, Relaxed);
}

/// Record a UI move claimed and run inline by MoveWorker (`X4MP_HELPER_POOL` bit 8): 0 wait, 0 overlap.
pub(super) fn taken(span: Span, start: u64, sent: u64, early: bool, missed: bool) {
    let work = span.end.saturating_sub(span.start);
    crate::perf::pipe_hud::moved(false, work);
    LAUNCH.fetch_add(sent.saturating_sub(start), Relaxed);
    WORK.fetch_add(work, Relaxed);
    EARLY.fetch_add(u64::from(early), Relaxed);
    MISSED.fetch_add(u64::from(missed), Relaxed);
    MOVES.fetch_add(1, Relaxed);
}

/// Append compact `uit_*` fields to the status row once the UI helper is enabled or ran.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !super::enabled() && WORK.load(Relaxed) == 0 && FALLBACK.load(Relaxed) == 0 {
        return;
    }
    row.u64("uit_moves", MOVES.load(Relaxed));
    row.u64("uit_launch", LAUNCH.load(Relaxed));
    row.u64("uit_wait", WAIT.load(Relaxed));
    row.u64("uit_work", WORK.load(Relaxed));
    row.u64("uit_overlap", OVERLAP.load(Relaxed));
    row.u64("uit_serial", FALLBACK.load(Relaxed));
    row.u64("uit_early", EARLY.load(Relaxed));
    row.u64("uit_miss", MISSED.load(Relaxed));
    for (key, value) in [
        ("uit_cpu_off", CPU[0].load(Relaxed)),
        ("uit_cpu_on", CPU[1].load(Relaxed)),
        ("uit_gaps", GAPS.load(Relaxed)),
        ("uit_reorder", ORDER[0].load(Relaxed)),
        ("uit_refused", ORDER[1].load(Relaxed)),
        ("uit_changed", ORDER[2].load(Relaxed)),
        ("uit_hud", HUD_CALLS.load(Relaxed)),
        ("uit_helper", HUD_HELPER.load(Relaxed)),
        ("uit_covered", HUD_COVERED.load(Relaxed)),
        ("uit_hud_ns", HUD_NS.load(Relaxed)),
        ("uit_hud_cpu", HUD_CPU.load(Relaxed)),
        ("uit_lua", HUD_LUA_OK.load(Relaxed)),
        ("uit_lua_ns", HUD_LUA_NS.load(Relaxed)),
    ] {
        if value != 0 {
            row.u64(key, value);
        }
    }
}

/// Exercise both clipped edges, complete containment and a wake after the join.
pub(super) fn selftest() -> bool {
    let span = Span { start: 10, end: 30 };
    overlap(span, 5, 40) == 20
        && overlap(span, 15, 25) == 10
        && overlap(span, 15, 40) == 15
        && overlap(span, 0, 5) == 0
        && overlap(span, 40, 50) == 0
}
