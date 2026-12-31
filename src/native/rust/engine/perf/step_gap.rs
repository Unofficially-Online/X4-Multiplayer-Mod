//! The time between two steps in three parts (`X4MP_STEP_GAP=1`, default `0`; it only measures).
//!
//! `back`: from the MoveWorker's end of a step to the start of the next one on the window thread, without the hold for
//! the clock and the other clients: X4's window thread getting round, and the gate's work (`sum_pre_us`). `own`: what
//! the gate does before it lets X4's frame run. `head`: from there until the MoveWorker begins, the head of X4's frame
//! (`X4::FrameTick`, 9.00 `0xfa2d70`, 634655 `0xfa2e90`), split by its three graphics calls before
//! `ReleaseSemaphore`:
//! - `flush`: `VideoBase::FlushDynamicMeshUploads` (9.00 `0x1034530` @ `0xfa33b3`, 634655 `0x1034650` @
//!   `0xfa34d3`),
//! - `reset`: `RenderFrameData_Reset` (9.00 `0xf46e20` @ `0xfa33d0`, 634655 `0xf46f40` @ `0xfa34f0`),
//! - `destroy`: `VideoBase::ProcessDestroyQueue` (9.00 `0x104cef0` @ `0xfa33ea`, 634655 `0x104d010` @
//!   `0xfa350a`).
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Cell, Row, image, os};

use super::switches;

/// X4's `VideoBase::FlushDynamicMeshUploads` (9.00 `0x1034530`, 634655 `0x1034650`).
const FLUSH: u32 = 0x103_4530;
/// Its call in `X4::FrameTick`'s normal path (9.00 `0xfa33b3`, 634655 `0xfa34d3`).
static FLUSH_CALL: Fact = Fact::new(0xfa_33b3, &[], None, FLUSH, SiteKind::Call, 0);
/// `VideoBase::FlushDynamicMeshUploads`: no arguments.
type FlushFn = extern "C" fn();

/// X4's `RenderFrameData_Reset` (9.00 `0xf46e20`, 634655 `0xf46f40`).
const RESET: u32 = 0xf4_6e20;
/// Its call in `X4::FrameTick`'s normal path (9.00 `0xfa33d0`, 634655 `0xfa34f0`).
static RESET_CALL: Fact = Fact::new(0xfa_33d0, &[], None, RESET, SiteKind::Call, 0);
/// `RenderFrameData_Reset`: one render-list half.
type ResetFn = extern "C" fn(usize);

/// X4's `VideoBase::ProcessDestroyQueue` (9.00 `0x104cef0`, 634655 `0x104d010`).
const DESTROY: u32 = 0x104_cef0;
/// Its call in `X4::FrameTick`'s normal path (9.00 `0xfa33ea`, 634655 `0xfa350a`).
static DESTROY_CALL: Fact = Fact::new(0xfa_33ea, &[], None, DESTROY, SiteKind::Call, 0);
/// `VideoBase::ProcessDestroyQueue`: the video asset thread object.
type DestroyFn = extern "C" fn(usize);

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch's value.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Not tried in this session.
const UNTRIED: u32 = 0;
/// All three calls in `FrameTick` are ours.
const ARMED: u32 = 1;
/// Refused: X4's calls are untouched.
const REFUSED: u32 = 2;
/// State of the three `FrameTick` head counters.
static HEAD_STATE: AtomicU32 = AtomicU32::new(UNTRIED);

/// Patch site for `FLUSH_CALL`.
static FLUSH_SITE: Site = Site::new();
/// Jump stub for `flush_wrap` (kept across sessions).
static FLUSH_STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Patch site for `RESET_CALL`.
static RESET_SITE: Site = Site::new();
/// Jump stub for `reset_wrap` (kept across sessions).
static RESET_STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Patch site for `DESTROY_CALL`.
static DESTROY_SITE: Site = Site::new();
/// Jump stub for `destroy_wrap` (kept across sessions).
static DESTROY_STUB: Cell<Option<Stub<4096>>> = Cell::new(None);

/// When the MoveWorker ended its last step, nanoseconds; 0: taken.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// When the window thread began the step, nanoseconds; 0: taken.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// When X4's frame was called for it, nanoseconds; 0: taken.
static CALLED: AtomicU64 = AtomicU64::new(0);
/// Steps with all marks.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// The first part, nanoseconds.
static BACK_NS: AtomicU64 = AtomicU64::new(0);
/// The second part, nanoseconds.
static OWN_NS: AtomicU64 = AtomicU64::new(0);
/// The third part, nanoseconds.
static HEAD_NS: AtomicU64 = AtomicU64::new(0);
/// The longest third part, nanoseconds.
static HEAD_MOST_NS: AtomicU64 = AtomicU64::new(0);
/// Timed calls to `FlushDynamicMeshUploads` inside `head`.
static FLUSH_CALLS: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static FLUSH_NS: AtomicU64 = AtomicU64::new(0);
/// Timed calls to `RenderFrameData_Reset` inside `head`.
static RESET_CALLS: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static RESET_NS: AtomicU64 = AtomicU64::new(0);
/// Timed calls to `ProcessDestroyQueue` inside `head`.
static DESTROY_CALLS: AtomicU64 = AtomicU64::new(0);
/// Their time, nanoseconds.
static DESTROY_NS: AtomicU64 = AtomicU64::new(0);

/// The part is asked for.
pub(crate) fn requested() -> bool {
    let known = MODE.load(Acquire);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 4];
    let on = switches::setting(c"X4MP_STEP_GAP", &mut text) == 1 && text[0] == b'1';
    MODE.store(u32::from(on), Release);
    on
}

/// Window thread, a step begins: arm the three `FrameTick` head counters from the first step on.
pub(crate) fn step_begin() {
    if requested() && HEAD_STATE.load(Relaxed) == UNTRIED {
        HEAD_STATE.store(if take_over() { ARMED } else { REFUSED }, Relaxed);
    }
}

/// Aim and install one `FrameTick` call site through its near jump stub; false when refused.
fn arm_call(fact: &'static Fact, site: &Site, stub_cell: &Cell<Option<Stub<4096>>>, wrapper: Code) -> bool {
    if !image::mapped(fact.rva) || !image::mapped(fact.target) {
        return false;
    }
    site.aim_call(fact, c"step_gap", None);
    let near = || Stub::near(fact, wrapper, |code| site.reaches(code));
    let Some(stub) = stub_cell.get().or_else(near) else { return false };
    stub_cell.set(Some(stub));
    site.aim_call(fact, c"step_gap", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// Install all three `FrameTick` head call sites, or roll back cleanly on any refusal.
fn take_over() -> bool {
    let ok = arm_call(&FLUSH_CALL, &FLUSH_SITE, &FLUSH_STUB, Code::of::<FlushFn>(flush_wrap))
        && arm_call(&RESET_CALL, &RESET_SITE, &RESET_STUB, Code::of::<ResetFn>(reset_wrap))
        && arm_call(&DESTROY_CALL, &DESTROY_SITE, &DESTROY_STUB, Code::of::<DestroyFn>(destroy_wrap));
    if !ok {
        let _ = restore_sites();
    }
    ok
}

/// Restore every installed `FrameTick` head call site without short-circuiting.
fn restore_sites() -> bool {
    let mut ok = true;
    for site in [&FLUSH_SITE, &RESET_SITE, &DESTROY_SITE] {
        if site.installed() {
            ok &= site.restore();
        }
    }
    ok
}

/// At the gate's stop: put back all three `FrameTick` calls and clear open marks.
pub(crate) fn restore() -> bool {
    HEAD_STATE.store(UNTRIED, Relaxed);
    ENDED.store(0, Relaxed);
    BEGUN.store(0, Relaxed);
    CALLED.store(0, Relaxed);
    restore_sites()
}

/// Run `call`, recording its count and elapsed nanoseconds when `armed` is true.
fn record_in(
    armed: bool,
    calls: &AtomicU64,
    total_ns: &AtomicU64,
    now: impl Fn() -> u64,
    call: impl FnOnce(),
) {
    if !armed {
        call();
        return;
    }
    let start = now();
    call();
    let elapsed = now().saturating_sub(start);
    calls.fetch_add(1, Relaxed);
    total_ns.fetch_add(elapsed, Relaxed);
}

/// In place of `FLUSH_CALL`: time `VideoBase::FlushDynamicMeshUploads` when inside a marked `head`.
extern "C" fn flush_wrap() {
    let Some(original) = image::address(FLUSH).as_c_fn::<FlushFn>() else { return };
    record_in(CALLED.load(Acquire) != 0, &FLUSH_CALLS, &FLUSH_NS, os::now_ns, || original());
}

/// In place of `RESET_CALL`: time `RenderFrameData_Reset` when inside a marked `head`.
extern "C" fn reset_wrap(render_data: usize) {
    let Some(original) = image::address(RESET).as_c_fn::<ResetFn>() else { return };
    record_in(CALLED.load(Acquire) != 0, &RESET_CALLS, &RESET_NS, os::now_ns, || original(render_data));
}

/// In place of `DESTROY_CALL`: time `VideoBase::ProcessDestroyQueue` when inside a marked `head`.
extern "C" fn destroy_wrap(asset_thread: usize) {
    let Some(original) = image::address(DESTROY).as_c_fn::<DestroyFn>() else { return };
    record_in(CALLED.load(Acquire) != 0, &DESTROY_CALLS, &DESTROY_NS, os::now_ns, || original(asset_thread));
}

/// MoveWorker: the step is over.
pub(crate) fn ended() {
    if requested() {
        ENDED.store(os::now_ns(), Release);
    }
}

/// Window thread: the next step begins, after `idle_us` of holding.
pub(crate) fn begun(idle_us: u64) {
    if !requested() {
        return;
    }
    let now = os::now_ns();
    let ended = ENDED.swap(0, Relaxed);
    if ended != 0 {
        BACK_NS.fetch_add(back(ended, now, idle_us), Relaxed);
        BEGUN.store(now, Release);
    }
}

/// Window thread: the gate has done its part, X4's frame is next.
pub(crate) fn called() {
    let begun = BEGUN.swap(0, Relaxed);
    if begun != 0 {
        let now = os::now_ns();
        OWN_NS.fetch_add(now.saturating_sub(begun), Relaxed);
        CALLED.store(now, Release);
    }
}

/// From a step's end to the next one's begin without the hold.
fn back(ended: u64, now: u64, idle_us: u64) -> u64 {
    now.saturating_sub(ended).saturating_sub(idle_us.saturating_mul(1000))
}

/// MoveWorker: its step begins.
pub(crate) fn entered() {
    let called = CALLED.swap(0, Relaxed);
    if called != 0 {
        let head = os::now_ns().saturating_sub(called);
        STEPS.fetch_add(1, Relaxed);
        HEAD_NS.fetch_add(head, Relaxed);
        HEAD_MOST_NS.fetch_max(head, Relaxed);
    }
}

/// The `PERF_ENGINE` row's fields (cumulative).
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("gap_head_armed", HEAD_STATE.load(Relaxed));
    for (name, value) in [
        ("gap_steps", &STEPS),
        ("gap_back_ns", &BACK_NS),
        ("gap_own_ns", &OWN_NS),
        ("gap_head_ns", &HEAD_NS),
        ("gap_head_most_ns", &HEAD_MOST_NS),
        ("gap_flush_n", &FLUSH_CALLS),
        ("gap_flush_ns", &FLUSH_NS),
        ("gap_reset_n", &RESET_CALLS),
        ("gap_reset_ns", &RESET_NS),
        ("gap_destroy_n", &DESTROY_CALLS),
        ("gap_destroy_ns", &DESTROY_NS),
    ] {
        row.u64(name, value.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use core::cell::Cell as CoreCell;

    use super::*;

    /// The hold is no part of it; a hold longer than the gap (the window thread held while the step ran) gives 0.
    #[test]
    fn the_hold_is_taken_off() {
        assert_eq!(back(1_000_000, 3_500_000, 2_000), 500_000);
        assert_eq!(back(1_000_000, 3_500_000, 9_000), 0);
        assert_eq!(back(5, 4, 0), 0);
    }

    /// Off, nothing is written down and no site is installed.
    #[test]
    fn off_nothing_is_counted() {
        assert!(!requested());
        step_begin();
        ended();
        begun(0);
        called();
        entered();
        assert!(restore());
        assert_eq!(
            (
                HEAD_STATE.load(Relaxed),
                ENDED.load(Relaxed),
                BEGUN.load(Relaxed),
                STEPS.load(Relaxed),
                FLUSH_CALLS.load(Relaxed),
                RESET_CALLS.load(Relaxed),
                DESTROY_CALLS.load(Relaxed),
            ),
            (UNTRIED, 0, 0, 0, 0, 0, 0)
        );
    }

    /// `record_in` always runs the wrapped call, and accumulates count and duration only when armed.
    #[test]
    fn record_in_counts_only_when_armed() {
        let calls = AtomicU64::new(0);
        let total = AtomicU64::new(0);
        let ran = CoreCell::new(0u32);
        let tick = CoreCell::new(0u64);
        let clock = || {
            let v = tick.get();
            tick.set(v + 250);
            v
        };

        record_in(false, &calls, &total, clock, || ran.set(ran.get() + 1));
        assert_eq!((ran.get(), calls.load(Relaxed), total.load(Relaxed)), (1, 0, 0));

        record_in(true, &calls, &total, clock, || ran.set(ran.get() + 1));
        assert_eq!((ran.get(), calls.load(Relaxed), total.load(Relaxed)), (2, 1, 250));

        // Non-monotonic clock saturates at 0 without underflow.
        let backwards = CoreCell::new(500u64);
        let back_clock = || {
            let v = backwards.get();
            backwards.set(v.saturating_sub(100));
            v
        };
        record_in(true, &calls, &total, back_clock, || ran.set(ran.get() + 1));
        assert_eq!((ran.get(), calls.load(Relaxed), total.load(Relaxed)), (3, 2, 250));
    }
}
