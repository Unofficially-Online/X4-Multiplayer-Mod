//! The shared background stage (X4MP_BACKGROUND): one generation per admitted step. Freeze after the path join,
//! before Move. Join at the pinned pre-swap call, after Move and the director. No time, worker count or
//! ready bit selects a simulation result. A missing boundary invalidates the session. On the port line its one
//! source is the picture packet (perf/picture); the perf line's path-lag and radar kinds are not carried, their
//! places in the stable order stay empty. Armed at path_parallel's install, health in its site check.
mod boundary;
pub(crate) mod parked_picture;
mod pool;
pub(crate) mod sound_entry;
mod stats;
mod tests;
pub(crate) mod window;
mod x4_needs;

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use x4::{Cell, gate, os};

use super::{picture, switches};
pub(super) use stats::{fields, frame_fields, stage_fields};

/// Stable order for both freeze and publication. Only the computation can run out of order.
const KINDS: usize = 5;

/// Owner contract. Only run crosses to a helper. All arrays must outlive the join.
#[derive(Clone, Copy)]
struct Source {
    /// The owner's fixed partition, independent of the helper count.
    width: usize,
    /// Seal the input and return the number of records, including any short last chunk.
    freeze: fn(u64) -> usize,
    /// Read frozen records and write only the corresponding output range.
    run: fn(usize, usize),
    /// Publish in canonical record order on the frame thread, including an empty result.
    apply: fn(u64, u64, u64),
    /// Coupled operations such as contacts must follow every kind's publication.
    serial: Option<fn(u64)>,
}

/// Pathing, radar, far director searches, near movement and a completed picture packet.
/// Only the picture packet is carried on the port line; absence never redirects an existing path.
const SOURCES: [Option<Source>; KINDS] = [
    None,
    None,
    None,
    None,
    Some(Source {
        width: 32,
        freeze: picture::freeze,
        run: picture::run,
        apply: picture::apply,
        serial: None,
    }),
];

/// Frozen for exactly one batch. No frame callbacks cross to the worker.
#[derive(Clone, Copy)]
struct Job {
    /// Number of records in each full chunk.
    width: usize,
    /// Only the operation over sealed data.
    run: fn(usize, usize),
    /// Sealed length, independent of subsequent simulation changes.
    items: usize,
}

impl Job {
    /// Number of disjoint output ranges, including a final partial range.
    fn chunks(self) -> usize {
        self.items.div_ceil(self.width)
    }
}

/// Copyable descriptors only. Storage belongs to each source.
#[derive(Clone, Copy)]
struct Batch {
    /// Tick whose inputs the result describes.
    tick: u64,
    /// Indexed by stable source order.
    jobs: [Option<Job>; KINDS],
}

impl Batch {
    /// No generation in flight.
    const EMPTY: Self = Self { tick: 0, jobs: [None; KINDS] };

    /// Finish every capture before the first worker can see any of them.
    fn freeze(tick: u64, sources: [Option<Source>; KINDS]) -> Self {
        let jobs =
            sources.map(|entry| entry.map(|s| Job { width: s.width, run: s.run, items: (s.freeze)(tick) }));
        Self { tick, jobs }
    }

    /// No OS calls for a completely empty batch.
    fn has_work(self) -> bool {
        self.jobs.iter().flatten().any(|job| job.items != 0)
    }

    /// Total disjoint chunks across all kinds in this batch (caps how many pool workers need waking).
    fn total_chunks(self) -> usize {
        self.jobs.iter().flatten().map(|job| job.chunks()).sum()
    }

    /// Check every result before the first live write. Never apply just the kinds that finished early.
    fn complete(&self, tick: u64, costs: &[pool::Cost; KINDS]) -> bool {
        tick == self.tick
            && self.jobs.iter().zip(costs).all(|(job, cost)| job.map_or(0, Job::chunks) as u64 == cost.chunks)
    }

    /// Publish all independent results before the serial coupling phase.
    fn apply(self, sources: [Option<Source>; KINDS], launch: u64, costs: &[pool::Cost; KINDS]) {
        for (source, cost) in sources.into_iter().zip(costs) {
            if let Some(s) = source {
                (s.apply)(self.tick, cost.end.saturating_sub(launch), cost.cpu);
            }
        }
        for serial in sources.iter().flatten().filter_map(|s| s.serial) {
            serial(self.tick);
        }
    }
}

/// Pending phase and clocks are frame-thread only. The workers have a separate immutable copy.
#[derive(Clone, Copy)]
struct Pending {
    /// The complete set of sources sealed together.
    batch: Batch,
    /// Start of worker wall time.
    launch: u64,
    /// Freeze plus submission, in ns.
    freeze: u64,
    /// Existing joint path and radar wait in this step, in ns.
    parked: u64,
}

/// Set only for the explicit opt-in or a scheduled phase plan.
static ARMED: AtomicBool = AtomicBool::new(false);
/// Changed only between generations.
static ON: AtomicBool = AtomicBool::new(false);
/// Sticky failure checked by the existing path site check.
static FAULT: AtomicBool = AtomicBool::new(false);
/// Refused at the arm (the stage stays off; not a fault).
static REFUSED: AtomicBool = AtomicBool::new(false);
/// MoveWorker pinned once to the simulation lane when X4MP_CORE_ISOLATION=2.
static SIM_PINNED: AtomicBool = AtomicBool::new(false);

/// Query host topology and pin MoveWorker once to the simulation CCD/P-core lane (no-op when isolation is off).
pub(crate) fn pin_sim_once() {
    if !SIM_PINNED.swap(true, Ordering::AcqRel) {
        let _ = x4::perf_hooks::init_from_host();
        let _ = x4::perf_hooks::pin_sim_thread();
    }
}
/// Detect duplicate launches as well as missed swaps.
static LAST: AtomicU64 = AtomicU64::new(0);
/// Frame-thread storage until publication or shutdown.
static PENDING: Cell<Option<Pending>> = Cell::new(None);

/// Default min(7, CPUs / 2 - 1), at least one (7 on 16+ CPUs as measured 15 Dec; 3 on 8; 1 on 4 or fewer);
/// X4MP_BACKGROUND_WORKERS=1..8 overrides (it changes only the number of consumers).
fn workers() -> usize {
    let mut value = [0; 4];
    if switches::setting(c"X4MP_BACKGROUND_WORKERS", &mut value) == 1 && (b'1'..=b'8').contains(&value[0]) {
        return (value[0] - b'0') as usize;
    }
    if crate::perf::helpers::budget_configured() {
        return (crate::perf::helpers::budget().background_workers as usize).clamp(1, pool::LIMIT);
    }
    default_workers(os::processors() as usize)
}

/// The default worker count for a PC with `cpus` logical CPUs.
pub(super) fn default_workers(cpus: usize) -> usize {
    (cpus / 2).saturating_sub(1).clamp(1, 7.min(pool::LIMIT))
}

/// Asked for: the swap call is reserved before frames are admitted.
pub(crate) fn requested() -> bool {
    selected()
}

/// Parse `X4MP_BACKGROUND`: unset or `'1'` enables the stage on experimental; `'0'` disables it; invalid text fails closed.
pub(super) fn parse_selected(len: u32, first: u8) -> bool {
    matches!((len, first), (0, _) | (1, b'1'))
}

/// OFF by default on stable (opt-in via `X4MP_BACKGROUND=1`; enabled by default on experimental builds).
fn selected() -> bool {
    let mut value = [0; 4];
    parse_selected(switches::setting(c"X4MP_BACKGROUND", &mut value), value[0])
}

/// At path_parallel's install: self-checks, the swap call and the pool; a refusal leaves the stage off and X4 as
/// before (bg=refused). A fault after the arm stops the session through path_parallel's site check.
pub(crate) fn arm() {
    FAULT.store(false, Ordering::Release);
    REFUSED.store(false, Ordering::Relaxed);
    LAST.store(0, Ordering::Relaxed);
    let _ = x4::perf_hooks::init_from_host();
    if !requested()
        || (crate::perf::helpers::budget_configured() && crate::perf::helpers::budget().pool_threads == 0)
    {
        return;
    }
    if !checks() || !boundary::install() || !pool::start(workers()) {
        REFUSED.store(true, Ordering::Relaxed);
        boundary::restore();
        return;
    }
    window::install(); // X4MP_PICTURE_WINDOW: a refusal leaves the stage as before (win_refused)
    ARMED.store(true, Ordering::Release);
    phase(selected());
}

/// The pure self-checks (the default worker table; the picture's receipts, packets and phase mapping), before
/// anything is installed.
fn checks() -> bool {
    tests::workers_table()
        && picture::selftest()
        && window::selftest()
        && crate::presentation::ui::replay::ui_replay::ui_thread::selftest()
}

/// The installed swap call is still ours (path_parallel's site check); true while it is not installed.
pub(crate) fn owned() -> bool {
    (!boundary::installed() || boundary::owned()) && window::owned()
}

/// The presentation window's publish call is ours (perf/picture/wait.rs: the path wait leaves the picture to it).
pub(crate) fn window_installed() -> bool {
    window::installed()
}

/// The window's row fields (perf/picture's row).
pub(crate) fn window_fields(row: &mut x4::Row<'_>) {
    window::fields(row);
}

/// Refused at this session's arm.
pub(crate) fn refused() -> bool {
    REFUSED.load(Ordering::Relaxed)
}

/// A planned off interval still drains the preceding generation using the common transport.
pub(crate) fn armed() -> bool {
    ARMED.load(Ordering::Acquire)
}

/// An explicitly planned control interval must use the original scan.
pub(crate) fn active() -> bool {
    ON.load(Ordering::Acquire)
}

/// Change only at the phase boundary. The tick of submission always owns its apply.
pub(crate) fn phase(on: bool) -> bool {
    if !ARMED.load(Ordering::Acquire) || !healthy() || PENDING.get().is_some() {
        return false;
    }
    ON.store(on, Ordering::Release);
    stats::mode(on, pool::size());
    true
}

/// The probe's phase plan (test only; gate.path_parallel_status('phase', 0 | 4)): 0 = this stage and the picture
/// off, 4 = both on. Refused before the arm, with a job in flight or after a fault.
pub(crate) fn plan(mode: u32) -> bool {
    let on = match mode {
        0 => false,
        4 => true,
        _ => return false,
    };
    if !phase(on) {
        return false;
    }
    super::picture::plan(on);
    true
}

/// Do not fall back to a different simulation after a transport failure.
fn fail() {
    FAULT.store(true, Ordering::Release);
    ON.store(false, Ordering::Release);
}

/// Included in path_parallel's site check (a refused arm is not a fault).
pub(crate) fn healthy() -> bool {
    !FAULT.load(Ordering::Acquire)
}

/// Default 60 Hz step duration in microseconds passed to M3/M5/M6 step-boundary hooks.
const DEFAULT_STEP_DT_US: u32 = 16_667;

/// The last pre-Move point. The original parked block is measured even in the off phase.
pub(crate) fn release(parked_us: u64) {
    if !gate::active() || gate::boot_phase() != 3 || !gate::on_frame_thread() {
        return;
    }
    let tick = gate::tick();
    if tick != 0 {
        if x4::perf_hooks::m3_any_enabled() {
            let _ = x4::perf_hooks::m3_on_step(tick, DEFAULT_STEP_DT_US);
        }
        if x4::perf_hooks::m56_any_enabled() {
            let _ = x4::perf_hooks::m56_on_step(tick, DEFAULT_STEP_DT_US, parked_us);
        }
        if crate::perf::m3_bypasses::requested() {
            let _ = crate::perf::m3_bypasses::ensure_installed();
            crate::perf::m3_bypasses::on_step(tick);
        }
        if crate::perf::oos_stride::requested() {
            let _ = crate::perf::oos_stride::ensure_installed();
            crate::perf::oos_stride::on_step(tick);
        }
        if crate::perf::bubble_remerge::requested() {
            let _ = crate::perf::bubble_remerge::ensure_installed();
            crate::perf::bubble_remerge::on_step(
                tick,
                x4::perf_hooks::satt_is_split(),
                x4::perf_hooks::satt_merges_this_tick(),
            );
        }
    }
    if !ARMED.load(Ordering::Acquire) {
        return;
    }
    window::close_dropping(); // the fence: no window across the stage's next generation
    if tick == 0 || !healthy() {
        return;
    }
    pin_sim_once();
    crate::perf::own_ui::ensure_armed();
    if crate::perf::pres_hooks::requested() {
        let _ = crate::perf::pres_hooks::install();
    }
    crate::perf::m2_bypasses::ensure_installed();
    if PENDING.get().is_some() || LAST.swap(tick, Ordering::Relaxed) == tick {
        fail();
        return;
    }
    let parked = parked_us * 1000;
    if !ON.load(Ordering::Acquire) || !crate::perf::helpers::allow_queue() {
        stats::off(parked);
        return;
    }
    let start = os::now_ns();
    let batch = Batch::freeze(tick, SOURCES);
    let launch = os::now_ns();
    if batch.has_work() && !pool::submit(batch) {
        fail();
        return;
    }
    PENDING.set(Some(Pending { batch, launch, freeze: os::now_ns() - start, parked }));
}

/// At WaitAndSwapBuffers. A completion signal affects parking only, never the publication order.
pub(crate) fn finish() {
    if !gate::on_frame_thread() {
        return;
    }
    crate::perf::step_breakdown::end_move();
    if !ARMED.load(Ordering::Acquire) {
        return;
    }
    let Some(pending) = PENDING.get() else { return };
    let batch = pending.batch;
    let due = os::now_ns();
    // Determinism: value-only packets are client-local read-only chunks; inline drain matches helpers.
    if batch.has_work() && !pool::join_helping(true) {
        fail();
        return;
    }
    let joined = os::now_ns();
    let costs = if batch.has_work() { pool::costs() } else { [pool::Cost::default(); KINDS] };
    if !healthy() || !gate::active() || !batch.complete(gate::tick(), &costs) {
        fail();
        return;
    }
    batch.apply(SOURCES, pending.launch, &costs);
    PENDING.set(None);
    stats::record(pending, costs, due, joined, os::now_ns());
}

/// No callbacks on teardown. A partial launch is also drained before the owner reclaims its data; then the swap
/// call and the picture's event lock go back. False: something stays installed (the next restore tries again).
pub(crate) fn restore() -> bool {
    ARMED.store(false, Ordering::Release);
    ON.store(false, Ordering::Release);
    SIM_PINNED.store(false, Ordering::Release);
    let window = window::restore();
    if !pool::stop() {
        return false;
    }
    PENDING.set(None);
    window && boundary::restore() && picture::restore()
}

#[cfg(test)]
mod switch_tests {
    use super::*;

    /// `X4MP_BACKGROUND` defaults ON (`true`) on experimental, `'0'` disables, `'1'` enables, and garbage fails closed.
    #[test]
    fn background_switch_defaults_off_and_one_enables() {
        assert!(parse_selected(0, 0));
        assert!(parse_selected(1, b'1'));
        assert!(!parse_selected(1, b'0'));
        assert!(!parse_selected(1, b'2'));
        assert!(!parse_selected(2, b'1'));
        assert!(tests::workers_table());
    }
}
