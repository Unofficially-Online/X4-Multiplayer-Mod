//! CCD / P-core thread isolation and 2 MB large-page planner (Section 6 #3).
//! Switch `X4MP_CORE_ISOLATION`: `0` off, `1` plan-only / log, `2` active (default; strictly bounded inside `GetProcessAffinityMask`).
//! Pure `#![no_std]`, `#![forbid(unsafe_code)]` core; fields `aff*` in the perf status row.

pub mod large_pages;
pub mod topology;

#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

pub use large_pages::{LARGE_PAGE_BYTES, LargePageBudget, RegionAlloc, RegionRequest, SMALL_PAGE_BYTES};
pub use topology::{CoreInfo, CpuTopology, MAX_LOGICAL_CPUS, PlacementPlan, TopologyKind};

/// Environment switch for core isolation and large-page planning: 0 off, 1 plan-only, 2 active (default).
const CORE_ISOLATION: &CStr = c"X4MP_CORE_ISOLATION";
/// Environment switch for unified helper-pool controls (bit 4 widens affinity masks on `<= 8` logical CPUs).
const HELPER_POOL: &CStr = c"X4MP_HELPER_POOL";
/// Bit 4 of `X4MP_HELPER_POOL`: wide few-core placement when `process_mask.count_ones() <= 8`.
const HELPER_POOL_AFFINITY_FEW: u32 = 4;
/// Unread sentinel for cached switch state.
const UNREAD: u32 = u32::MAX;
/// Maximum distinct group-0 L3 cache masks captured from the host OS: a rented server may name one for each processor,
/// and a processor of a group left out would count as one of the first.
const MAX_L3_GROUPS: usize = MAX_LOGICAL_CPUS;

/// Cached `X4MP_CORE_ISOLATION` mode (0 off, 1 plan-only, 2 active, or `UNREAD`).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Nobody set the switch: the mode is our default.
static BY_ITSELF: AtomicBool = AtomicBool::new(false);
/// True while planned thread affinities are actively applied.
static APPLIED: AtomicBool = AtomicBool::new(false);
/// Detected topology archetype encoded via `TopologyKind::as_u32`.
static KIND: AtomicU32 = AtomicU32::new(0);
/// Active or planned `MoveWorker` affinity mask.
static MOVE_MASK: AtomicU64 = AtomicU64::new(0);
/// Active or planned simulation workers affinity mask.
static SIM_MASK: AtomicU64 = AtomicU64::new(0);
/// Active or planned Presentation / UI thread affinity mask.
static PRES_MASK: AtomicU64 = AtomicU64::new(0);
/// Active or planned background housekeeping affinity mask.
static BG_MASK: AtomicU64 = AtomicU64::new(0);
/// Large-page regions requested (`aff_lp_requested`).
static LP_REQUESTED: AtomicU64 = AtomicU64::new(0);
/// Large-page regions granted (`aff_lp_granted`).
static LP_GRANTED: AtomicU64 = AtomicU64::new(0);
/// Large-page regions fallen back to 4 KB pages (`aff_lp_fallback`).
static LP_FALLBACK: AtomicU64 = AtomicU64::new(0);
/// Total 2 MB large-page bytes granted (`aff_lp_bytes`).
static LP_BYTES: AtomicU64 = AtomicU64::new(0);
/// Successful simulation-lane thread affinity pins (`aff_pinned_sim`).
static PINNED_SIM: AtomicU64 = AtomicU64::new(0);
/// Successful simulation-worker (`PATH_PARALLEL` helper) affinity pins (`aff_wrk`).
static PINNED_WORKERS: AtomicU64 = AtomicU64::new(0);
/// Successful presentation-lane thread affinity pins (`aff_pinned_pres`).
static PINNED_PRES: AtomicU64 = AtomicU64::new(0);
/// Successful background-pool thread affinity pins (`aff_bg`).
static PINNED_BG: AtomicU64 = AtomicU64::new(0);

/// Decode a one-digit switch setting from length `k` and first byte `first`; invalid text fails closed to 0.
fn mode_of(k: u32, first: u8, max: u8, unset: u32) -> u32 {
    let digit = first.wrapping_sub(b'0');
    match k {
        0 => unset,
        1 if digit <= max => u32::from(digit),
        _ => 0,
    }
}

/// Parse a decimal or `0x`/`0X`-prefixed bitmask; malformed text fails closed to `0`.
fn parse_mask(raw: &[u8]) -> u32 {
    if raw.is_empty() {
        return 0;
    }
    if let Some(hex) = raw.strip_prefix(b"0x").or_else(|| raw.strip_prefix(b"0X")) {
        if hex.is_empty() {
            return 0;
        }
        let mut out = 0u32;
        for &b in hex {
            let digit = match b {
                b'0'..=b'9' => u32::from(b - b'0'),
                b'a'..=b'f' => u32::from(b - b'a') + 10,
                b'A'..=b'F' => u32::from(b - b'A') + 10,
                _ => return 0,
            };
            let Some(next) = out.checked_mul(16).and_then(|v| v.checked_add(digit)) else { return 0 };
            out = next;
        }
        return out;
    }
    let mut out = 0u32;
    for &b in raw {
        if !b.is_ascii_digit() {
            return 0;
        }
        let Some(next) = out.checked_mul(10).and_then(|v| v.checked_add(u32::from(b - b'0'))) else {
            return 0;
        };
        out = next;
    }
    out
}

/// True when `X4MP_HELPER_POOL` bit 4 (`AFFINITY_FEW`) is enabled at process start.
fn few_cores_wide_enabled() -> bool {
    let mut text = [0u8; 16];
    let k = crate::switches::setting(HELPER_POOL, &mut text) as usize;
    parse_mask(text.get(..k).unwrap_or(&[])) & HELPER_POOL_AFFINITY_FEW != 0
}

/// Read and cache `X4MP_CORE_ISOLATION`: 0 off, 1 plan-only / log, 2 active (experimental default; `=0` disables).
pub fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let k = crate::switches::setting(CORE_ISOLATION, &mut text);
            let parsed = mode_of(k, text[0], 2, 2);
            BY_ITSELF.store(k == 0, Relaxed);
            MODE.store(parsed, Release);
            parsed
        }
        m => m,
    }
}

/// Left to the system unless the switch is set by hand. Intel's fast and slow cores: no PC of that kind has timed the pins yet,
/// and the system's own scheduler knows which cores are the fast ones. And a PC whose equal cores share one cache: MEASURED
/// (29 Dec, 8 cores, one X4 with the pins and one without, then the other way round), without them the path pass is 0.6 ms a
/// step shorter, for a helper held to one core waits when that core is busy. Where there are two caches the pins stay: they
/// keep the step in one of them, and nobody has timed it without.
const fn left_alone(kind: TopologyKind, by_itself: bool) -> bool {
    by_itself && matches!(kind, TopologyKind::Hybrid | TopologyKind::Homogeneous)
}

/// Publish the computed `PlacementPlan` and topology archetype for status-row reporting.
pub fn record_plan(plan: PlacementPlan, kind: TopologyKind, applied: bool) {
    KIND.store(kind.as_u32(), Relaxed);
    MOVE_MASK.store(plan.move_worker_mask, Relaxed);
    SIM_MASK.store(plan.sim_workers_mask, Relaxed);
    PRES_MASK.store(plan.presentation_mask, Relaxed);
    BG_MASK.store(plan.background_mask, Relaxed);
    APPLIED.store(applied, Release);
}

/// Publish `LargePageBudget` counters for status-row reporting.
pub fn record_large_page_budget(budget: &LargePageBudget) {
    LP_REQUESTED.store(budget.lp_requested(), Relaxed);
    LP_GRANTED.store(budget.lp_granted(), Relaxed);
    LP_FALLBACK.store(budget.lp_fallback(), Relaxed);
    LP_BYTES.store(budget.granted_large_bytes() as u64, Relaxed);
}

/// Build a fallback process affinity mask for `logical_count` CPUs when Win32 does not report one.
fn fallback_process_mask(logical_count: u32) -> u64 {
    match logical_count {
        0 => 0,
        n if n >= 64 => u64::MAX,
        n => (1u64 << n) - 1,
    }
}

/// The most threads whose pins are remembered; one more keeps its pin after the session, as all did before.
const PINNED_THREADS: usize = 64;
/// The threads pinned in this session (0: a free place): some are X4's own and live on in the start menu.
static PINNED: [AtomicU32; PINNED_THREADS] = [const { AtomicU32::new(0) }; PINNED_THREADS];
/// How many of them had all processors again at the stop (`aff_back`).
static PINNED_BACK: AtomicU64 = AtomicU64::new(0);

/// Remember in `table` that thread `id` was pinned, once.
fn pinned_note(table: &[AtomicU32], id: u32) {
    for place in table {
        match place.compare_exchange(0, id, Release, Relaxed) {
            Ok(_) => return,
            Err(other) if other == id => return,
            Err(_) => {}
        }
    }
}

/// Each thread in `table` goes to `give` once; how many it could serve.
fn pins_back(table: &[AtomicU32], mut give: impl FnMut(u32) -> bool) -> u64 {
    let ids = table.iter().map(|place| place.swap(0, Release)).filter(|&id| id != 0);
    ids.map(|id| u64::from(give(id))).sum()
}

/// Apply an affinity mask to one lane when `current_mode >= 1`, incrementing `counter` on success.
fn pin_lane_with(current_mode: u32, mask: u64, counter: &AtomicU64, apply: impl FnOnce(u64) -> bool) -> bool {
    if current_mode == 0 || mask == 0 {
        return false;
    }
    if apply(mask) {
        counter.fetch_add(1, Relaxed);
        APPLIED.store(true, Release);
        pinned_note(&PINNED, x4::os::thread_id());
        true
    } else {
        false
    }
}

/// Combined simulation-lane mask (`MOVE_MASK | SIM_MASK`) so `MoveWorker` never loses core 0.
fn cached_sim_lane_mask() -> u64 {
    MOVE_MASK.load(Acquire) | SIM_MASK.load(Acquire)
}

/// Query host L3 and physical-core (`EfficiencyClass`) topology, compute `PlacementPlan`, and cache lane masks.
pub(crate) fn init_from_host() -> PlacementPlan {
    let current_mode = mode();
    let logical_count = x4::thread::logical_processor_count();
    let mut l3_masks = [0u64; MAX_L3_GROUPS];
    let l3_count = x4::thread::query_l3_cache_masks(&mut l3_masks);
    let mut core_records = [x4::thread::ProcessorCoreRecord::default(); MAX_LOGICAL_CPUS];
    let core_count = x4::thread::query_processor_cores(&mut core_records);
    let process_mask = x4::os::process_affinity_mask(x4::os::current_process())
        .map_or_else(|| fallback_process_mask(logical_count), |(proc_mask, _)| proc_mask as u64);
    let topo =
        CpuTopology::from_host_topology(logical_count, &l3_masks[..l3_count], &core_records[..core_count]);
    let kind = topo.classify(process_mask);
    if left_alone(kind, BY_ITSELF.load(Relaxed)) {
        MODE.store(0, Release);
        record_plan(PlacementPlan::default(), kind, false);
        return PlacementPlan::default();
    }
    let plan = if few_cores_wide_enabled() && process_mask.count_ones() <= 8 {
        topo.plan_few_cores(process_mask)
    } else {
        topo.plan(process_mask)
    };
    record_plan(plan, kind, current_mode >= 1 && plan.is_assigned());
    plan
}

/// Pin the calling thread (`MoveWorker`) to the cached simulation lane (including core 0) and set its
/// ideal processor to `MOVE_MASK` so helpers on `SIM_MASK` stay off `MoveWorker`'s primary core.
pub(crate) fn pin_sim_thread() -> bool {
    let current_mode = mode();
    if current_mode == 0 {
        return false;
    }
    let mut mask = cached_sim_lane_mask();
    if mask == 0 {
        let plan = init_from_host();
        mask = plan.sim_lane_mask();
    }
    let ok = pin_lane_with(current_mode, mask, &PINNED_SIM, x4::thread::set_current_thread_affinity);
    if ok {
        let move_mask = MOVE_MASK.load(Acquire);
        if move_mask != 0 {
            let _ = x4::thread::current().set_ideal_processor(move_mask.trailing_zeros());
        }
    }
    ok
}

/// Pin a parallel simulation helper thread (`PATH_PARALLEL` `JobThread`) strictly to `SIM_MASK`
/// (P-cores on hybrid Intel CPUs, same CCD on multi-CCD AMD, sparing `MoveWorker`'s primary core and SMT).
pub(crate) fn pin_sim_worker_thread() -> bool {
    let current_mode = mode();
    if current_mode == 0 {
        return false;
    }
    let mut mask = SIM_MASK.load(Acquire);
    if mask == 0 {
        mask = init_from_host().sim_workers_mask;
    }
    if mask == 0 {
        mask = cached_sim_lane_mask();
    }
    pin_lane_with(current_mode, mask, &PINNED_WORKERS, x4::thread::set_current_thread_affinity)
}

/// Pin the calling thread to the cached presentation lane; no-op returning `false` when isolation is off.
pub(crate) fn pin_pres_thread() -> bool {
    let current_mode = mode();
    if current_mode == 0 {
        return false;
    }
    let mut mask = PRES_MASK.load(Acquire);
    if mask == 0 {
        mask = init_from_host().presentation_mask;
    }
    pin_lane_with(current_mode, mask, &PINNED_PRES, x4::thread::set_current_thread_affinity)
}

/// Pin a background worker thread (`perf/background` pool workers `1..N`) to `BG_MASK`
/// (E-cores on hybrid Intel CPUs, secondary CCD on dual-CCD AMD) so it never preempts simulation P-cores.
pub(crate) fn pin_bg_thread() -> bool {
    let current_mode = mode();
    if current_mode == 0 {
        return false;
    }
    let mut mask = BG_MASK.load(Acquire);
    if mask == 0 {
        mask = init_from_host().background_mask;
    }
    pin_lane_with(current_mode, mask, &PINNED_BG, x4::thread::set_current_thread_affinity)
}

/// Return the number of dedicated physical simulation worker cores (`SIM_MASK.count_ones()`) when
/// `X4MP_CORE_ISOLATION` is active (`0` when isolation is disabled or unassigned).
pub(crate) fn sim_worker_core_count() -> u32 {
    if mode() == 0 {
        return 0;
    }
    let mut mask = SIM_MASK.load(Acquire);
    if mask == 0 {
        mask = init_from_host().sim_workers_mask;
    }
    mask.count_ones()
}

/// Count of successful simulation-lane thread pins recorded so far.
pub(crate) fn pinned_sim_count() -> u64 {
    PINNED_SIM.load(Relaxed)
}

/// Count of successful simulation-worker (`PATH_PARALLEL`) thread pins recorded so far.
pub(crate) fn pinned_worker_count() -> u64 {
    PINNED_WORKERS.load(Relaxed)
}

/// Count of successful presentation-lane thread pins recorded so far.
pub(crate) fn pinned_pres_count() -> u64 {
    PINNED_PRES.load(Relaxed)
}

/// Count of successful background-lane thread pins recorded so far.
pub(crate) fn pinned_bg_count() -> u64 {
    PINNED_BG.load(Relaxed)
}

/// At the gate's stop every pinned thread may use all of the process's processors again: X4's own job threads load the
/// next world, and before this they stayed on the simulation's few. A thread that has ended is skipped.
pub fn restore() -> bool {
    APPLIED.store(false, Release);
    if let Some((all, _)) = x4::os::process_affinity_mask(x4::os::current_process()) {
        PINNED_BACK
            .fetch_add(pins_back(&PINNED, |id| x4::thread::set_thread_affinity(id, all as u64)), Relaxed);
    }
    true
}

/// Append compact `aff*` telemetry fields when `X4MP_CORE_ISOLATION` is active, or that the PC was left alone.
pub fn fields(row: &mut Row<'_>) {
    let current = MODE.load(Relaxed);
    if current == UNREAD || current == 0 {
        let kind = TopologyKind::from_u32(KIND.load(Relaxed));
        if left_alone(kind, BY_ITSELF.load(Relaxed)) {
            row.u64("aff", 0);
            row.text("aff_k", kind.as_str());
        }
        return;
    }
    row.u64("aff", u64::from(current));
    row.flag("aff_on", APPLIED.load(Acquire));
    row.text("aff_k", TopologyKind::from_u32(KIND.load(Relaxed)).as_str());
    row.u64("aff_sim", PINNED_SIM.load(Relaxed));
    row.u64("aff_wrk", PINNED_WORKERS.load(Relaxed));
    row.u64("aff_pre", PINNED_PRES.load(Relaxed));
    row.u64("aff_bg", PINNED_BG.load(Relaxed));
    row.u64("aff_back", PINNED_BACK.load(Relaxed));
    row.hex_u64("aff_sm", MOVE_MASK.load(Relaxed) | SIM_MASK.load(Relaxed));
    row.hex_u64("aff_pm", PRES_MASK.load(Relaxed));
}
