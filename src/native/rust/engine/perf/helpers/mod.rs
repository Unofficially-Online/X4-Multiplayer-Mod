//! Unified core-aware helper budget, spin limits, and inline-take controls (`X4MP_HELPER_POOL`).
//!
//! `X4MP_HELPER_POOL` is a bitmask (unset or `0` preserves exact 0.29.1 behavior):
//! - bit `1` (`BUDGET`): process-affinity-aware worker budget and live `IN_FLIGHT` borrow caps (live A/B).
//! - bit `2` (`SPINS`): spin limits (`0` on `<= 8` CPUs, `<= 256` on `>= 9`; no ahead-spin on `<= 8`) (A/B).
//! - bit `4` (`AFFINITY_FEW`): wider affinity masks when `logical <= 8` (fixed at start, `affinity_pages`).
//! - bit `8` (`INLINE_TAKE`): main thread takes unclaimed work inline (`background/pool`, `ui_thread`) (A/B).
//! - bit `16` (`SHARED_POOL`): Phase 2 shared worker pool (fixed at start, reserved).
//! - bit `32` (`OVERLAP_GATE`): Phase 2 self-checking overlap gate (live A/B, reserved).
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Row, perf_hooks};

use super::{ab, switches};

/// Bit 1: affinity-aware budget and dynamic `IN_FLIGHT` borrow caps.
pub(crate) const BUDGET: u32 = 1;
/// Bit 2: spin limits (`0` on `<= 8` logical CPUs, `<= 256` on `>= 9`).
pub(crate) const SPINS: u32 = 2;
/// Bit 4: wider affinity masks when `logical <= 8` (fixed at start).
pub(crate) const AFFINITY_FEW: u32 = 4;
/// Bit 8: main thread takes unclaimed work inline.
pub(crate) const INLINE_TAKE: u32 = 8;
/// Bit 16: Phase 2 shared pool (fixed at start, reserved).
#[allow(dead_code)]
pub(crate) const SHARED_POOL: u32 = 16;
/// Bit 32: Phase 2 self-checking overlap gate (reserved).
#[allow(dead_code)]
pub(crate) const OVERLAP_GATE: u32 = 32;

/// Default `x4::ahead` spin count when bit 2 is off.
const AHEAD_DEFAULT_SPINS: u32 = 20_000;
/// Maximum `JobThreadManager` helpers allowed by the automatic budget.
const MAX_SIM_FORK: u32 = 10;
/// Sentinel for an unread cached switch or budget.
const UNREAD: u32 = u32::MAX;

/// Cached `X4MP_HELPER_POOL` bitmask (`UNREAD` before first query).
static MASK: AtomicU32 = AtomicU32::new(UNREAD);
/// Live count of active non-fork helpers (background pool, UI helper, animation helper, Gravidar overlap).
static IN_FLIGHT: AtomicU32 = AtomicU32::new(0);
/// Cached `Budget` fields once initialized (`0` = uninitialized).
static CACHED_LOGICAL: AtomicU32 = AtomicU32::new(0);
/// Cached fast physical core count.
static CACHED_FAST: AtomicU32 = AtomicU32::new(0);
/// Cached background pool worker count.
static CACHED_BG: AtomicU32 = AtomicU32::new(0);
/// Cached shared/async pool worker count (`0` on `<= 3` logical CPUs).
static CACHED_POOL: AtomicU32 = AtomicU32::new(0);
/// Cached octree prebuild worker count.
static CACHED_OCTREE: AtomicU32 = AtomicU32::new(0);
/// Cached maximum concurrent `JobThreadManager` helpers.
static CACHED_CAP: AtomicU32 = AtomicU32::new(0);
/// Cached spin-loop bound.
static CACHED_SPIN: AtomicU32 = AtomicU32::new(0);

/// Total helpers requested across gated fork-join calls (`hp_ask`).
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Total helpers granted across gated fork-join calls (`hp_got`).
static GIVEN: AtomicU64 = AtomicU64::new(0);
/// Calls that asked for `> 0` helpers and received `0` (`hp_zero`).
static ZERO_GIVEN: AtomicU64 = AtomicU64::new(0);
/// Background batches where the main thread drained at least one chunk inline (`hp_taken_bg`).
static TAKEN_BG: AtomicU64 = AtomicU64::new(0);
/// Background chunks drained inline by the main thread (`hp_bg_chunks`).
static BG_CHUNKS: AtomicU64 = AtomicU64::new(0);
/// UI moves claimed and executed inline by the main thread before the helper started (`hp_taken_ui`).
static TAKEN_UI: AtomicU64 = AtomicU64::new(0);
/// Non-zero when bit 8 (`INLINE_TAKE`) was refused because `X4MP_PIPE_HUD=2` is active (`hp_take_refused`).
static TAKE_REFUSED: AtomicU32 = AtomicU32::new(0);
/// Main thread wait inside `background/pool::join` in nanoseconds (`hp_wait_bg_ns`).
static WAIT_BG_NS: AtomicU64 = AtomicU64::new(0);
/// Main thread wait inside `ui_thread::worker::wait` in nanoseconds (`hp_wait_ui_ns`).
static WAIT_UI_NS: AtomicU64 = AtomicU64::new(0);
/// Main thread tail wait inside `bank_writer::join` in nanoseconds (`hp_wait_bw_ns`).
static WAIT_BW_NS: AtomicU64 = AtomicU64::new(0);
/// Main thread tail wait inside `fight_guns::pool::join` in nanoseconds (`hp_wait_fg_ns`).
static WAIT_FG_NS: AtomicU64 = AtomicU64::new(0);
/// Main thread tail wait inside `fight_move::batch::join` in nanoseconds (`hp_wait_fm_ns`).
static WAIT_FM_NS: AtomicU64 = AtomicU64::new(0);
/// Drawing thread tail wait inside `pipe_walk::list` in nanoseconds (`hp_wait_plw_ns`).
static WAIT_PLW_NS: AtomicU64 = AtomicU64::new(0);

/// Process-affinity-aware helper budget for one host process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Budget {
    /// Logical processors allowed by `GetProcessAffinityMask`.
    pub logical: u32,
    /// Fastest physical core count within the process affinity mask.
    pub fast: u32,
    /// Persistent workers for `perf/background/pool`.
    pub background_workers: u32,
    /// Async helper thread budget (`0` on `<= 3` logical CPUs: never queue jobs when `0`).
    pub pool_threads: u32,
    /// Background workers for `perf/octree_store`.
    pub octree_workers: u32,
    /// Maximum concurrent `JobThreadManager` helpers across fork-join stages.
    pub sim_fork_cap: u32,
    /// Spin iterations before yielding (`0` on `<= 8` logical CPUs, `256` on `>= 9`).
    pub spin_limit: u32,
}

impl Budget {
    /// Compute the unified budget purely from process-masked topology and optional `sim_lane` core count.
    pub(crate) fn from_topology(logical: u32, physical: u32, fast: u32, sim_lane: u32) -> Self {
        let logical = logical.max(1);
        let fast_eff = if fast != 0 {
            fast
        } else if physical != 0 {
            physical
        } else if logical > 8 {
            logical / 2
        } else {
            logical
        };
        let pool_threads = match logical {
            0..=3 => 0,
            4 => 1,
            5..=8 => 2,
            9..=12 => 3,
            n => (n / 2).saturating_sub(1).clamp(4, 7),
        };
        let background_workers = pool_threads.max(1);
        let octree_workers = (logical / 4).clamp(1, 8);
        let raw_cap = fast_eff.saturating_sub(1).min(logical.saturating_sub(2)).min(MAX_SIM_FORK);
        let sim_fork_cap = if sim_lane != 0 {
            let capped = raw_cap.min(sim_lane);
            if logical > 8 { capped.max(1) } else { capped }
        } else {
            raw_cap
        };
        let spin_limit = if logical <= 8 { 0 } else { 256 };
        Self {
            logical,
            fast: fast_eff,
            background_workers,
            pool_threads,
            octree_workers,
            sim_fork_cap,
            spin_limit,
        }
    }
}

/// Parse a decimal or `0x`/`0X`-prefixed bitmask; empty or malformed text fails closed to `0`.
pub(crate) fn parse_mask(raw: &[u8]) -> u32 {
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

/// Configured `X4MP_HELPER_POOL` bitmask, cached once (`0` when unset or invalid).
pub(crate) fn raw_mask() -> u32 {
    let cached = MASK.load(Acquire);
    if cached != UNREAD {
        return cached;
    }
    let mut text = [0u8; 16];
    let len = switches::setting(c"X4MP_HELPER_POOL", &mut text) as usize;
    let parsed = parse_mask(text.get(..len).unwrap_or(&[]));
    MASK.store(parsed, Release);
    parsed
}

/// Any bit of `X4MP_HELPER_POOL` is configured.
#[inline]
pub(crate) fn requested() -> bool {
    raw_mask() != 0
}

/// Bit 1 (`BUDGET`) is configured (fixed-at-start check for initial pool sizing).
#[inline]
pub(crate) fn budget_configured() -> bool {
    raw_mask() & BUDGET != 0
}

/// Bit 1 (`BUDGET`) is active in this step (toggleable live via `X4MP_AB_OF`).
#[inline]
pub(crate) fn budget_on() -> bool {
    budget_configured() && ab::on(ab::Change::HelperPool) && ab::on(ab::Change::HelperBudget)
}

/// Bit 2 (`SPINS`) is active in this step (toggleable live via `X4MP_AB_OF`).
#[inline]
pub(crate) fn spins_on() -> bool {
    raw_mask() & SPINS != 0 && ab::on(ab::Change::HelperPool) && ab::on(ab::Change::HelperSpins)
}

/// Bit 4 (`AFFINITY_FEW`) is configured (fixed at start).
#[inline]
pub(crate) fn affinity_few_on() -> bool {
    raw_mask() & AFFINITY_FEW != 0
}

/// Pure policy check: bit 8 (`INLINE_TAKE`) is refused together with `X4MP_PIPE_HUD=2` (`beside_slots`).
#[inline]
pub(crate) fn inline_take_allowed(mask: u32, pipe_hud_beside_slots: bool) -> bool {
    (mask & INLINE_TAKE != 0) && !pipe_hud_beside_slots
}

/// Bit 8 (`INLINE_TAKE`) is active this step (live A/B via `X4MP_AB_OF`; refused with `X4MP_PIPE_HUD=2`).
#[inline]
pub(crate) fn inline_take_on() -> bool {
    let mask = raw_mask();
    if mask & INLINE_TAKE == 0 {
        return false;
    }
    if !inline_take_allowed(mask, super::pipe_hud::beside_slots()) {
        TAKE_REFUSED.store(1, Relaxed);
        return false;
    }
    ab::on(ab::Change::HelperPool) && ab::on(ab::Change::HelperTake)
}

/// Cached process-affinity-aware budget (initialized once after `affinity_pages::init_from_host()`).
pub(crate) fn budget() -> Budget {
    let logical = CACHED_LOGICAL.load(Acquire);
    if logical != 0 {
        return Budget {
            logical,
            fast: CACHED_FAST.load(Relaxed),
            background_workers: CACHED_BG.load(Relaxed),
            pool_threads: CACHED_POOL.load(Relaxed),
            octree_workers: CACHED_OCTREE.load(Relaxed),
            sim_fork_cap: CACHED_CAP.load(Relaxed),
            spin_limit: CACHED_SPIN.load(Relaxed),
        };
    }
    let _ = perf_hooks::init_from_host();
    let topo = crate::determinism::navigation::path_parallel::detected_topology();
    let sim_lane = perf_hooks::sim_worker_core_count();
    let b = Budget::from_topology(topo.logical_cores, topo.physical_cores, topo.fast_cores, sim_lane);
    CACHED_FAST.store(b.fast, Relaxed);
    CACHED_BG.store(b.background_workers, Relaxed);
    CACHED_POOL.store(b.pool_threads, Relaxed);
    CACHED_OCTREE.store(b.octree_workers, Relaxed);
    CACHED_CAP.store(b.sim_fork_cap, Relaxed);
    CACHED_SPIN.store(b.spin_limit, Relaxed);
    CACHED_LOGICAL.store(b.logical, Release);
    b
}

/// False when bit 1 is on and the host has `<= 3` logical CPUs (`pool_threads == 0`): never queue async jobs
/// so 0-pool hosts never reach mid-operation joins (d)-(f) with a `QUEUED` job.
#[inline]
pub(crate) fn allow_queue() -> bool {
    !budget_on() || budget().pool_threads > 0
}

/// Pure helper-borrow decision: clamp `want` to free cores remaining under `cap` given `in_flight`.
#[inline]
pub(crate) fn borrow_for(want: u32, cap: u32, in_flight: u32) -> u32 {
    want.min(cap.saturating_sub(in_flight))
}

/// Ask the unified budget how many `JobThreadManager` helpers to queue for a batch wanting `want` helpers.
/// When bit 1 is off, returns `want` unchanged.
#[inline]
pub(crate) fn borrow_helpers(want: u32) -> u32 {
    if want == 0 {
        return 0;
    }
    if !budget_on() {
        return want;
    }
    ASKED.fetch_add(u64::from(want), Relaxed);
    let got = borrow_for(want, budget().sim_fork_cap, IN_FLIGHT.load(Relaxed));
    GIVEN.fetch_add(u64::from(got), Relaxed);
    if got == 0 {
        ZERO_GIVEN.fetch_add(1, Relaxed);
    }
    got
}

/// Add `count` live non-fork helpers to the `IN_FLIGHT` counter.
#[inline]
pub(crate) fn flight_add(count: u32) {
    if count != 0 {
        IN_FLIGHT.fetch_add(count, Relaxed);
    }
}

/// Remove `count` live non-fork helpers from the `IN_FLIGHT` counter (saturating at `0`).
#[inline]
pub(crate) fn flight_sub(count: u32) {
    if count == 0 {
        return;
    }
    let mut cur = IN_FLIGHT.load(Relaxed);
    loop {
        let next = cur.saturating_sub(count);
        match IN_FLIGHT.compare_exchange_weak(cur, next, Relaxed, Relaxed) {
            Ok(_) => return,
            Err(actual) => cur = actual,
        }
    }
}

/// Effective spin limit for a barrier/lock whose default spin bound is `default_limit`.
#[inline]
pub(crate) fn spin_limit(default_limit: u32) -> u32 {
    if !spins_on() { default_limit } else { budget().spin_limit.min(default_limit) }
}

/// Whether `fight_guns` bit 32 ahead-spin is allowed (`false` on `<= 8` logical CPUs when bit 2 is on).
#[inline]
pub(crate) fn allow_ahead_spin() -> bool {
    !spins_on() || budget().logical > 8
}

/// Sync per-step live controls (`x4::ahead` spin limit, 0-pool guard, bit-8/pipe_hud=2 check) at step start.
pub(crate) fn step_begin() {
    if !requested() {
        return;
    }
    if raw_mask() & INLINE_TAKE != 0 && super::pipe_hud::beside_slots() {
        TAKE_REFUSED.store(1, Relaxed);
    }
    x4::ahead::set_spin_limit(if spins_on() { budget().spin_limit } else { AHEAD_DEFAULT_SPINS });
    if !allow_queue() {
        x4::ahead::allow(0);
    }
}

/// Record that the main thread drained `chunks` chunks inline from a `background/pool` batch.
#[inline]
pub(crate) fn record_taken_bg(chunks: u64) {
    if chunks != 0 {
        TAKEN_BG.fetch_add(1, Relaxed);
        BG_CHUNKS.fetch_add(chunks, Relaxed);
    }
}

/// Record that the main thread claimed and ran a `ui_thread` job inline before the helper started.
#[inline]
pub(crate) fn record_taken_ui() {
    TAKEN_UI.fetch_add(1, Relaxed);
}

/// Record main-thread wait nanoseconds in `background/pool::join`.
#[inline]
pub(crate) fn record_wait_bg(ns: u64) {
    if ns != 0 {
        WAIT_BG_NS.fetch_add(ns, Relaxed);
    }
}

/// Record main-thread wait nanoseconds in `ui_thread::worker::wait`.
#[inline]
pub(crate) fn record_wait_ui(ns: u64) {
    if ns != 0 {
        WAIT_UI_NS.fetch_add(ns, Relaxed);
    }
}

/// Record main-thread tail wait nanoseconds in `bank_writer::join`.
#[inline]
pub(crate) fn record_wait_bw(ns: u64) {
    if ns != 0 {
        WAIT_BW_NS.fetch_add(ns, Relaxed);
    }
}

/// Record main-thread tail wait nanoseconds in `fight_guns::pool::join`.
#[inline]
pub(crate) fn record_wait_fg(ns: u64) {
    if ns != 0 {
        WAIT_FG_NS.fetch_add(ns, Relaxed);
    }
}

/// Record main-thread tail wait nanoseconds in `fight_move::batch::join`.
#[inline]
pub(crate) fn record_wait_fm(ns: u64) {
    if ns != 0 {
        WAIT_FM_NS.fetch_add(ns, Relaxed);
    }
}

/// Record drawing-thread tail wait nanoseconds in `pipe_walk::list`.
#[inline]
pub(crate) fn record_wait_plw(ns: u64) {
    if ns != 0 {
        WAIT_PLW_NS.fetch_add(ns, Relaxed);
    }
}

/// Emit `hp_*` telemetry into the `PERF_ENGINE` status row whenever `X4MP_HELPER_POOL != 0`.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    let b = budget();
    row.uint("hp_mask", raw_mask());
    row.uint("hp_cpus", b.logical);
    row.uint("hp_fast", b.fast);
    row.uint("hp_cap", b.sim_fork_cap);
    row.uint("hp_spin", if spins_on() { b.spin_limit } else { AHEAD_DEFAULT_SPINS });
    row.uint("hp_aff8", u32::from(affinity_few_on() && b.logical <= 8));
    row.u64("hp_ask", ASKED.load(Relaxed));
    row.u64("hp_got", GIVEN.load(Relaxed));
    row.u64("hp_zero", ZERO_GIVEN.load(Relaxed));
    row.u64("hp_taken_bg", TAKEN_BG.load(Relaxed));
    row.u64("hp_bg_chunks", BG_CHUNKS.load(Relaxed));
    row.u64("hp_taken_ui", TAKEN_UI.load(Relaxed));
    if TAKE_REFUSED.load(Relaxed) != 0 {
        row.text("hp_take_refused", "pipe_hud2");
    }
    row.u64("hp_wait_bg_ns", WAIT_BG_NS.load(Relaxed));
    row.u64("hp_wait_ui_ns", WAIT_UI_NS.load(Relaxed));
    row.u64("hp_wait_bw_ns", WAIT_BW_NS.load(Relaxed));
    row.u64("hp_wait_fg_ns", WAIT_FG_NS.load(Relaxed));
    row.u64("hp_wait_fm_ns", WAIT_FM_NS.load(Relaxed));
    row.u64("hp_wait_plw_ns", WAIT_PLW_NS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decimal and hex bitmasks parse cleanly; empty and malformed strings fail closed to 0.
    #[test]
    fn parse_mask_handles_decimal_hex_and_invalid() {
        assert_eq!(parse_mask(b""), 0);
        assert_eq!(parse_mask(b"0"), 0);
        assert_eq!(parse_mask(b"1"), 1);
        assert_eq!(parse_mask(b"15"), 15);
        assert_eq!(parse_mask(b"0x0f"), 15);
        assert_eq!(parse_mask(b"0X3F"), 63);
        assert_eq!(parse_mask(b"0x"), 0);
        assert_eq!(parse_mask(b"15x"), 0);
        assert_eq!(parse_mask(b"-1"), 0);
    }

    /// Process-affinity topologies size bg workers, fork caps, and spin limits without oversubscribing.
    #[test]
    fn budget_scales_across_few_and_many_cores() {
        // <= 3 logical CPUs: 0 pool threads (never queue async jobs), 0 spins.
        let b3 = Budget::from_topology(3, 3, 3, 3);
        assert_eq!((b3.pool_threads, b3.sim_fork_cap, b3.spin_limit), (0, 1, 0));

        // 4C/4T: 1 bg worker, cap 2 (or 1 when sim_lane=1), 0 spins.
        let b4 = Budget::from_topology(4, 4, 4, 4);
        assert_eq!((b4.pool_threads, b4.octree_workers, b4.sim_fork_cap, b4.spin_limit), (1, 1, 2, 0));

        // 6C/6T: 2 bg workers, cap 4, 0 spins.
        let b6 = Budget::from_topology(6, 6, 6, 5);
        assert_eq!((b6.background_workers, b6.octree_workers, b6.sim_fork_cap, b6.spin_limit), (2, 1, 4, 0));

        // 7T hidden (e.g. rented 9950X masked to 7 CPUs): 2 bg workers (not 7!), 1 octree, cap 5, 0 spins.
        let b7 = Budget::from_topology(7, 7, 7, 6);
        assert_eq!((b7.background_workers, b7.octree_workers, b7.sim_fork_cap, b7.spin_limit), (2, 1, 5, 0));

        // 4C/8T with bit 4 OFF (old sim_lane=2) vs bit 4 ON (wide sim_lane=7): never exceeds sim_lane.
        let b8_old = Budget::from_topology(8, 4, 4, 2);
        let b8_wide = Budget::from_topology(8, 4, 4, 7);
        assert_eq!(b8_old.sim_fork_cap, 2);
        assert_eq!(b8_wide.sim_fork_cap, 3);
        assert_eq!((b8_wide.background_workers, b8_wide.spin_limit), (2, 0));

        // 14T hidden: 6 bg workers, 3 octree, cap 10, 256 spins.
        let b14 = Budget::from_topology(14, 14, 14, 10);
        assert_eq!(
            (b14.background_workers, b14.octree_workers, b14.sim_fork_cap, b14.spin_limit),
            (6, 3, 10, 256)
        );

        // 8C/16T main PC: 7 bg workers, 4 octree, cap 7, 256 spins.
        let b16 = Budget::from_topology(16, 8, 8, 7);
        assert_eq!(
            (b16.background_workers, b16.octree_workers, b16.sim_fork_cap, b16.spin_limit),
            (7, 4, 7, 256)
        );
    }

    /// Live `IN_FLIGHT` subtraction throttles borrow grants cleanly down to 0 without underflow.
    #[test]
    fn borrow_for_subtracts_in_flight() {
        assert_eq!(borrow_for(6, 5, 0), 5);
        assert_eq!(borrow_for(6, 5, 1), 4);
        assert_eq!(borrow_for(6, 5, 4), 1);
        assert_eq!(borrow_for(6, 5, 5), 0);
        assert_eq!(borrow_for(6, 5, 9), 0);
        assert_eq!(borrow_for(2, 7, 1), 2);
    }

    /// Bit 8 (`INLINE_TAKE`) is refused whenever `X4MP_PIPE_HUD=2` (`beside_slots`) is active.
    #[test]
    fn inline_take_refused_with_pipe_hud_2() {
        assert!(!inline_take_allowed(INLINE_TAKE, true));
        assert!(!inline_take_allowed(BUDGET | SPINS | AFFINITY_FEW | INLINE_TAKE, true));
        assert!(inline_take_allowed(INLINE_TAKE, false));
        assert!(!inline_take_allowed(BUDGET | SPINS | AFFINITY_FEW, false));
    }

    /// Deterministic keyed-RNG + canonical-order replay test across k = 0, k = 1, and k = max workers:
    /// changing helper count changes WHO computes each item, never the final per-item output or replay order.
    #[test]
    fn keyed_batch_is_bit_identical_for_k_0_1_and_max() {
        const ITEMS: usize = 64;

        /// SplitMix64 step keyed purely on item index (mirrors per-object keyed RNG in path/guns/move).
        fn keyed_work(key: u64) -> (u64, u64) {
            let mut z = key.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            let dice = z ^ (z >> 31);
            let side_effect = dice.rotate_left(13) ^ key;
            (dice, side_effect)
        }

        /// Simulate a fork-join stage with `k` helpers (1 + `k` total participants claiming chunks in
        /// arbitrary staggered worker order) followed by canonical key-order post-join replay.
        fn run_with_helpers(k: usize) -> ([u64; ITEMS], u64) {
            let participants = 1 + k;
            let mut slots = [(0u64, 0u64); ITEMS];
            let mut next = 0usize;
            // Reverse participant sweep simulates workers finishing out of order relative to key index.
            while next < ITEMS {
                let batch_end = (next + participants).min(ITEMS);
                for idx in (next..batch_end).rev() {
                    slots[idx] = keyed_work(idx as u64);
                }
                next = batch_end;
            }
            // Canonical post-join splice / replay in strictly rising key order.
            let mut out = [0u64; ITEMS];
            let mut digest = 0xcbf2_9ce4_8422_2325u64;
            for (i, &(dice, effect)) in slots.iter().enumerate() {
                out[i] = dice;
                digest = (digest ^ effect).wrapping_mul(0x100_0000_01b3);
            }
            (out, digest)
        }

        let r0 = run_with_helpers(0);
        let r1 = run_with_helpers(1);
        let rmax = run_with_helpers(MAX_SIM_FORK as usize);
        assert_eq!(r0, r1);
        assert_eq!(r0, rmax);
    }
}
