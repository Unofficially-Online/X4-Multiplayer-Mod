//! An earlier join for the real render call. Positional effects can retire during Move even
//! when the previous view bank stays put. Finish the callback before returning to Move.
//! The value-only camera/HUD pass still uses the normal post-wait generation.
use core::sync::atomic::{AtomicU64, Ordering};

use x4::{Cell, Row, gate, os};

use super::events_lock as events;
use super::{early, picture_read, stats};
use crate::presentation::render::render_display;

/// Reason bit: `picture::wait::enabled()` was false (`X4MP_PICTURE` not 3 or 4).
pub(crate) const SHUT_IN_DISABLED: u64 = 1 << 7;
/// Reason bit: gate inactive, `boot_phase != 3`, or not on frame thread.
pub(crate) const SHUT_IN_GATE: u64 = 1 << 8;
/// Reason bit: `tick <= 1` or picture stage unhealthy.
pub(crate) const SHUT_IN_HEALTH: u64 = 1 << 9;
/// Reason bit: `window_owns_picture` returned false (ring off or window not installed).
pub(crate) const SHUT_IN_OWNER: u64 = 1 << 10;
/// Reason bit: tick already claimed (`LAST == tick`, e.g. duplicate or path-wait collision).
pub(crate) const SHUT_IN_DUP: u64 = 1 << 11;
/// Reason bit: no published bank or `early::freeze` returned `None` (e.g. Client 2 `pres_hooks` not ready).
pub(crate) const SHUT_IN_FREEZE: u64 = 1 << 12;
/// Reason bit: `events::ready_picture()` (event lock or `pose_guard`) refused.
pub(crate) const SHUT_IN_EVENTS: u64 = 1 << 13;

/// True when the presentation window (rather than the synchronous path wait) owns this step's `GameRender`.
/// Enables `X4MP_PICTURE_WINDOW` alongside `render_display::ring_on()` both with extra frames on (`ring_defers`)
/// and at locked 60 Hz (`fps == 0`).
pub(super) fn window_owns_picture(ring_defers: bool, window_installed: bool, ring_on: bool) -> bool {
    ring_defers || (window_installed && ring_on)
}

/// The parked experimental placement. Never run GameRender again in the ordinary batch.
pub(super) const MODE: u32 = 3;
/// The same placement with our display scopes around the call, the HUD boxes projected on the
/// frame thread, and X4's event posts and deliveries serialized while the job runs.
pub(super) const SCOPED: u32 = 4;

/// The job's call (the submitting thread owns these cells except inside the single joined job).
static INPUT: Cell<Option<early::Call>> = Cell::new(None);
/// The job's receipt.
static OUTPUT: Cell<Option<early::Done>> = Cell::new(None);
/// The last tick claimed.
static LAST: AtomicU64 = AtomicU64::new(0);
/// Jobs run.
static PASSES: AtomicU64 = AtomicU64::new(0);
/// Their wall time, ns.
static WALL: AtomicU64 = AtomicU64::new(0);
/// Their helper CPU time, ns.
static CPU: AtomicU64 = AtomicU64::new(0);
/// Jobs without a CPU reading.
static CPU_MISSED: AtomicU64 = AtomicU64::new(0);
/// Steps without a job (no published bank, no call, no event lock, no receipt).
static MISSES: AtomicU64 = AtomicU64::new(0);
/// Second passes through the same step.
static REPEATS: AtomicU64 = AtomicU64::new(0);
/// Failed fences (the stage stops).
static FAULTS: AtomicU64 = AtomicU64::new(0);
/// Steps left to slot 10 because the ring is on with extra frames (no window in the path wait).
static DEFERRED: AtomicU64 = AtomicU64::new(0);
/// Steps whose picture the presentation window takes instead of the path wait.
static WINDOWED: AtomicU64 = AtomicU64::new(0);

/// Avoid probing the pool or the radar owner in all other modes.
pub fn enabled() -> bool {
    matches!(super::MODE.load(Ordering::Acquire), MODE | SCOPED)
}

/// The mode that keeps the ordinary slot's display work.
fn scoped() -> bool {
    super::MODE.load(Ordering::Acquire) == SCOPED
}

/// Never replace an outstanding receipt on a second pass through the same step.
fn claim(last: &AtomicU64, tick: u64) -> bool {
    tick > 1 && last.swap(tick, Ordering::Relaxed) != tick
}

/// Only the claimed ordinal can enter the engine.
fn run(first: usize, end: usize) {
    if first == 0 && end == 1 {
        let run = if scoped() { early::run_scoped } else { early::run };
        OUTPUT.set(INPUT.get().and_then(run));
    }
}

/// Called between the normal release and wait. The supplied transport must join before
/// returning CPU time and missed samples. A transport failure must stop the stage.
pub fn prepare(dispatch: impl FnOnce(fn(usize, usize)) -> Option<(u64, u64)>) -> bool {
    if !enabled() || !gate::active() || gate::boot_phase() != 3 || !gate::on_frame_thread() {
        return true;
    }
    let tick = gate::tick();
    if tick <= 1 || !stats::healthy() {
        return true;
    }
    // Defer to the presentation window (or slot 10) when the ring defers due to extra frames, OR when
    // X4MP_PICTURE_WINDOW is installed alongside render_display::ring_on() (including locked 60 Hz with fps == 0).
    let win_installed = crate::perf::background::window_installed();
    if window_owns_picture(render_display::ring_defers(), win_installed, render_display::ring_on()) {
        let counter = if win_installed { &WINDOWED } else { &DEFERRED };
        counter.fetch_add(1, Ordering::Relaxed);
        return true;
    }
    if !claim(&LAST, tick) {
        REPEATS.fetch_add(1, Ordering::Relaxed);
        return true;
    }
    let Some(call) =
        picture_read::published_for(super::with_frames()).and_then(|bank| early::freeze(tick, bank))
    else {
        MISSES.fetch_add(1, Ordering::Relaxed);
        return true;
    };
    let guarded = scoped();
    if guarded && !events::ready_picture() {
        MISSES.fetch_add(1, Ordering::Relaxed);
        return true;
    }
    if !guarded && !crate::perf::camera_guard::ensure() {
        MISSES.fetch_add(1, Ordering::Relaxed);
        return true;
    }
    INPUT.set(Some(call));
    OUTPUT.set(None);
    let start = os::now_ns();
    events::arm_picture(guarded);
    if !guarded {
        crate::perf::camera_guard::open(crate::perf::camera_guard::User::PictureWindow, true);
    }
    let dispatched = dispatch(run);
    if !guarded {
        crate::perf::camera_guard::open(crate::perf::camera_guard::User::PictureWindow, false);
    }
    events::arm_picture(false);
    let Some((cpu, missed)) = dispatched else {
        // Do not touch either cell after a failed fence.
        FAULTS.fetch_add(1, Ordering::Relaxed);
        return false;
    };
    WALL.fetch_add(os::now_ns().saturating_sub(start), Ordering::Relaxed);
    PASSES.fetch_add(1, Ordering::Relaxed);
    CPU.fetch_add(cpu, Ordering::Relaxed);
    CPU_MISSED.fetch_add(missed, Ordering::Relaxed);
    INPUT.set(None);
    if let Some(done) = OUTPUT.get() {
        OUTPUT.set(None);
        early::join(done);
    } else {
        MISSES.fetch_add(1, Ordering::Relaxed);
    }
    true
}

/// The dispatch clock sits inside the joint wait. It is not additional step time.
pub(super) fn fields(row: &mut Row<'_>) {
    if !enabled() && PASSES.load(Ordering::Relaxed) == 0 {
        return;
    }
    row.u64("park_n", PASSES.load(Ordering::Relaxed));
    row.u64("park_ns", WALL.load(Ordering::Relaxed));
    row.u64("park_cpu_ns", CPU.load(Ordering::Relaxed));
    row.u64("park_miss", MISSES.load(Ordering::Relaxed));
    for (key, value) in [
        ("park_cpu_missed", CPU_MISSED.load(Ordering::Relaxed)),
        ("park_dup", REPEATS.load(Ordering::Relaxed)),
        ("park_fault", FAULTS.load(Ordering::Relaxed)),
        ("park_frames", u64::from(super::with_frames())),
        ("park_ring_defer", DEFERRED.load(Ordering::Relaxed)),
        ("park_windowed", WINDOWED.load(Ordering::Relaxed)),
    ] {
        if value != 0 {
            row.u64(key, value);
        }
    }
    crate::perf::background::window_fields(row);
}

/// The presentation window's input (frame thread, right after the bank swap at slot 3's end or UI exit):
/// freezes the step's call and arms the event lock + pose_guard. Returns `Err(reason_bit)` when shut.
pub(crate) fn window_input_checked() -> Result<(), u64> {
    if !enabled() {
        return Err(SHUT_IN_DISABLED);
    }
    if !gate::active() || gate::boot_phase() != 3 || !gate::on_frame_thread() {
        return Err(SHUT_IN_GATE);
    }
    let tick = gate::tick();
    if tick <= 1 || !stats::healthy() {
        return Err(SHUT_IN_HEALTH);
    }
    let win_installed = crate::perf::background::window_installed();
    if !window_owns_picture(render_display::ring_defers(), win_installed, render_display::ring_on()) {
        return Err(SHUT_IN_OWNER);
    }
    if !claim(&LAST, tick) {
        REPEATS.fetch_add(1, Ordering::Relaxed);
        return Err(SHUT_IN_DUP);
    }
    let Some(call) =
        picture_read::published_for(super::with_frames()).and_then(|bank| early::freeze(tick, bank))
    else {
        MISSES.fetch_add(1, Ordering::Relaxed);
        return Err(SHUT_IN_FREEZE);
    };
    let guarded = scoped();
    if guarded && !events::ready_picture() {
        MISSES.fetch_add(1, Ordering::Relaxed);
        return Err(SHUT_IN_EVENTS);
    }
    if !guarded && !crate::perf::camera_guard::ensure() {
        MISSES.fetch_add(1, Ordering::Relaxed);
        return Err(SHUT_IN_EVENTS);
    }
    INPUT.set(Some(call));
    OUTPUT.set(None);
    events::arm_picture(guarded);
    if !guarded {
        crate::perf::camera_guard::open(crate::perf::camera_guard::User::PictureWindow, true);
    }
    Ok(())
}

/// The window's job (the helper): the same single-ordinal run as the path wait's.
pub(crate) fn window_run(first: usize, end: usize) {
    run(first, end);
}

/// The window closed (frame thread, after join): `keep` passes the receipt to slot 10, else drops it.
/// `cost` is the join's (cpu, missed) or None after a failed fence.
pub(crate) fn window_output(keep: bool, cost: Option<(u64, u64)>, wall: u64) -> bool {
    events::arm_picture(false);
    if !scoped() {
        crate::perf::camera_guard::open(crate::perf::camera_guard::User::PictureWindow, false);
    }
    let Some((cpu, missed)) = cost else {
        FAULTS.fetch_add(1, Ordering::Relaxed);
        return false;
    };
    WALL.fetch_add(wall, Ordering::Relaxed);
    PASSES.fetch_add(1, Ordering::Relaxed);
    CPU.fetch_add(cpu, Ordering::Relaxed);
    CPU_MISSED.fetch_add(missed, Ordering::Relaxed);
    INPUT.set(None);
    let done = OUTPUT.get();
    OUTPUT.set(None);
    match done {
        Some(done) if keep => early::join(done),
        _ => {
            MISSES.fetch_add(1, Ordering::Relaxed);
        }
    }
    true
}

/// Exercise the phase mapping, window-ownership gating, and duplicate protection without touching a session.
pub(super) fn selftest() -> bool {
    let last = AtomicU64::new(0);
    [0, 1, 2, MODE, SCOPED, super::UNREAD].map(super::bucket) == [0, 1, 2, 1, 1, 0]
        && !claim(&last, 1)
        && claim(&last, 2)
        && !claim(&last, 2)
        && claim(&last, 3)
        && super::frames_switch(1, b'1')
        && super::frames_switch(0, 0)
        && !super::frames_switch(1, b'0')
        && !super::frames_switch(2, b'1')
        && !window_owns_picture(false, false, false)
        && !window_owns_picture(false, true, false)
        && window_owns_picture(false, true, true)
        && window_owns_picture(true, false, true)
        && window_owns_picture(true, true, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presentation window owns GameRender whenever `render_display::ring_switch` is ON (both unset experimental
    /// default and explicit `=1`) and the window is installed (even at locked 60 Hz `fps==0`), while refusing when `=0`.
    #[test]
    fn window_ownership_supports_locked_60hz_and_requires_ring() {
        let default_ring_on = render_display::ring_switch(0, 0);
        let explicit_on = render_display::ring_switch(1, b'1');
        let explicit_off = render_display::ring_switch(1, b'0');
        assert!(default_ring_on, "experimental default X4MP_PICTURE_RING must be ON");
        assert!(explicit_on);
        assert!(!explicit_off);
        assert!(
            window_owns_picture(false, true, default_ring_on),
            "locked 60Hz (fps==0) with unset X4MP_PICTURE_RING must give window ownership so win_open > 0"
        );
        assert!(!window_owns_picture(false, false, false));
        assert!(!window_owns_picture(false, true, explicit_off));
        assert!(!window_owns_picture(false, false, explicit_on));
        assert!(window_owns_picture(false, true, explicit_on));
        assert!(window_owns_picture(true, false, explicit_on));
        assert!(window_owns_picture(true, true, explicit_on));
        assert!(selftest());
    }
}
