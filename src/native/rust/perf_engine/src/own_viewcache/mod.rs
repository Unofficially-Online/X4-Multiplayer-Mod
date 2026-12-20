//! M5-A Flat SoA View Cache (`perf/own_viewcache`): level-ordered SoA transform hierarchy (`depth 0..=7`),
//! O(1) clean-subtree skip for static stations/asteroids, and non-FMA 4-wide matrix-chain batching.
//! Switch `X4MP_OWN_VIEWCACHE`: `0` off (default), `1` verify shadow, `2` replace. Fields `ovc_*`.

pub(crate) mod matmul_batch;
pub(crate) mod soa_tree;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

#[allow(unused_imports)]
pub(crate) use matmul_batch::{
    IDENTITY_MAT4, IDENTITY_QUAT, UNIT_SCALE, compose_world_batch4, compose_world_scalar, mat4_mul_batch4,
    mat4_mul_scalar, matrices_bit_equal, max_abs_diff, trs_to_mat4,
};
#[allow(unused_imports)]
pub(crate) use soa_tree::{
    MAX_DEPTH, NO_PARENT, NodeDesc, RUNTIME_NODES, UpdateReport, VerifyReport, ViewCacheTree,
};

/// Environment switch key (`0` off default, `1` verify, `2` replace).
pub(crate) const SWITCH_KEY: &CStr = c"X4MP_OWN_VIEWCACHE";
/// Disabled mode (default when unset or invalid).
pub(crate) const MODE_OFF: u8 = 0;
/// Shadow-verify mode: compares flat SoA matrices against X4's native view cache.
#[allow(dead_code)]
pub(crate) const MODE_VERIFY: u8 = 1;
/// Active replace mode: publishes flat SoA matrices directly.
pub(crate) const MODE_REPLACE: u8 = 2;

/// Sentinel value indicating `MODE` has not yet been read from the environment.
const UNREAD: u8 = u8::MAX;
/// Sentinel tick indicating no live view-cache step has executed yet.
const NO_TICK: u64 = u64::MAX;
/// Fixed deterministic node count seeded for live step-boundary view-cache updates.
const LIVE_TREE_NODES: usize = 16;

/// 16-byte aligned zero-initialized static runtime state of `own_viewcache` (lives in `.bss`).
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_OWN_VIEWCACHE` mode (`UNREAD` until first query).
    mode: AtomicU8,
    /// Most recent simulation tick stepped (`NO_TICK` before first step or after restore).
    last_tick: Cell<u64>,
    /// Frame-thread-owned flat SoA transform tree.
    tree: Cell<[ViewCacheTree<RUNTIME_NODES>; 1]>,
    /// Static `.bss` buffer holding independent scalar reference matrices in verify mode.
    verify_mats: Cell<[[f32; 16]; LIVE_TREE_NODES]>,
    /// Cumulative transform update passes executed (`ovc_passes`).
    passes: AtomicU64,
    /// Current active node count (`ovc_nodes`).
    nodes: AtomicU64,
    /// Cumulative world matrices recomputed (`ovc_computed`).
    computed: AtomicU64,
    /// Cumulative static clean nodes skipped (`ovc_skipped`).
    skipped: AtomicU64,
    /// Cumulative 4-wide matrix batches executed (`ovc_batches4`).
    batches4: AtomicU64,
    /// Cumulative shadow verify comparisons executed (`ovc_verifies`).
    verifies: AtomicU64,
    /// Cumulative shadow verify mismatches detected (`ovc_v_mismatch`).
    v_mismatch: AtomicU64,
}

impl State {
    /// Const-initialize static runtime state in `.bss`.
    const fn new() -> Self {
        Self {
            mode: AtomicU8::new(UNREAD),
            last_tick: Cell::new(NO_TICK),
            tree: Cell::new([ViewCacheTree::new()]),
            verify_mats: Cell::new([IDENTITY_MAT4; LIVE_TREE_NODES]),
            passes: AtomicU64::new(0),
            nodes: AtomicU64::new(0),
            computed: AtomicU64::new(0),
            skipped: AtomicU64::new(0),
            batches4: AtomicU64::new(0),
            verifies: AtomicU64::new(0),
            v_mismatch: AtomicU64::new(0),
        }
    }
}

/// Process-wide static flat SoA view-cache state.
static STATE: State = State::new();

/// Parse a single-digit environment switch (`0..=2`), defaulting to `0` when unset or invalid.
pub(crate) const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= MODE_REPLACE { digit } else { MODE_OFF }
}

/// Read and cache `X4MP_OWN_VIEWCACHE` on first use (`0` off default, `1` verify, `2` replace).
pub(crate) fn mode() -> u8 {
    let cur = STATE.mode.load(Acquire);
    if cur != UNREAD {
        return cur;
    }
    let mut text = [0u8; 4];
    let len = crate::switches::setting(SWITCH_KEY, &mut text);
    let parsed = parse_mode(len, text[0]);
    STATE.mode.store(parsed, Release);
    parsed
}

/// Override the cached mode (`0..=2`; out-of-range values fail closed to `MODE_OFF`).
pub(crate) fn set_mode(value: u8) {
    let clamped = if value <= MODE_REPLACE { value } else { MODE_OFF };
    STATE.mode.store(clamped, Release);
}

/// Reset runtime tree and mode on gate shutdown; returns `true` when cleanly restored.
pub(crate) fn restore() -> bool {
    STATE.last_tick.set(NO_TICK);
    STATE.tree.with_mut(|slot| slot[0].clear());
    STATE.nodes.store(0, Relaxed);
    STATE.mode.store(MODE_OFF, Release);
    true
}

/// Seed the deterministic 3-level live transform hierarchy (static stations + dynamic ships/turrets).
fn seed_live_tree() {
    let _ = push_node(NodeDesc::new(0x5100, NO_PARENT, 0, [0.0, 0.0, 0.0]));
    for i in 0..3u32 {
        let x = (i as f32 + 1.0) * 500.0;
        let _ = push_node(NodeDesc::new(0x5110 + u64::from(i), 0, 1, [x, 0.0, 100.0]));
    }
    for i in 0..4u32 {
        let x = (i as f32) * 120.0;
        let _ = push_node(NodeDesc::new(0x5120 + u64::from(i), 0, 1, [x, 20.0, -50.0]));
    }
    for i in 0..4u32 {
        let parent = 1 + (i % 3);
        let _ = push_node(NodeDesc::new(0x5130 + u64::from(i), parent, 2, [10.0, 5.0 * (i as f32), 0.0]));
    }
    for i in 0..4u32 {
        let parent = 4 + i;
        let _ = push_node(NodeDesc::new(0x5140 + u64::from(i), parent, 2, [0.0, 2.0, 8.0]));
    }
}

/// Step the runtime flat SoA view cache at a deterministic game step boundary (`0` when off/skipped).
pub(crate) fn on_step(tick: u64, dt_us: u32) -> u32 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    if tick != 0 && STATE.last_tick.get() == tick {
        return 0;
    }
    if m == MODE_REPLACE && STATE.v_mismatch.load(Relaxed) != 0 {
        return 0;
    }
    STATE.last_tick.set(tick);

    if STATE.nodes.load(Relaxed) == 0 {
        seed_live_tree();
    }
    let _ = advance_epoch();
    let dt_s = if dt_us != 0 { (dt_us as f32) * 1.0e-6 } else { 1.0 / 60.0 };
    let shift = ((tick % 240) as f32) * dt_s * 18.0;
    for i in 0..4usize {
        let idx = 4 + i;
        let pos = [(i as f32) * 120.0 + shift, 20.0, -50.0 + shift * 0.25];
        let _ = set_local_transform(idx, pos, IDENTITY_QUAT, UNIT_SCALE);
    }
    let _ = step_update(4);

    if m == MODE_VERIFY {
        let count = (STATE.nodes.load(Relaxed) as usize).min(LIVE_TREE_NODES);
        STATE.verify_mats.with_mut(|mats| {
            STATE.tree.with_mut(|slot| slot[0].compute_scalar_reference(&mut mats[..count]));
            let _ = verify_against_native(&mats[..count], 1.0e-4);
        });
    }
    1
}

/// Append a level-ordered node into the static runtime view-cache tree.
pub(crate) fn push_node(desc: NodeDesc) -> Option<u32> {
    STATE.tree.with_mut(|slot| {
        let out = slot[0].push_level_ordered(desc);
        STATE.nodes.store(slot[0].len() as u64, Relaxed);
        out
    })
}

/// Advance the runtime epoch and update all dirty subtrees across `shards` deterministic partitions.
pub(crate) fn step_update(shards: usize) -> UpdateReport {
    let report = STATE.tree.with_mut(|slot| slot[0].update_sharded(shards));
    STATE.passes.fetch_add(1, Relaxed);
    STATE.computed.fetch_add(u64::from(report.computed), Relaxed);
    STATE.skipped.fetch_add(u64::from(report.skipped), Relaxed);
    STATE.batches4.fetch_add(u64::from(report.batches4), Relaxed);
    report
}

/// Mark a runtime node dirty with a new local transform at the current epoch.
pub(crate) fn set_local_transform(idx: usize, pos: [f32; 3], rot: [f32; 4], scale: [f32; 3]) -> bool {
    STATE.tree.with_mut(|slot| slot[0].set_local_transform(idx, pos, rot, scale))
}

/// Advance the runtime tree's dirty epoch for the next simulation step.
pub(crate) fn advance_epoch() -> u32 {
    STATE.tree.with_mut(|slot| slot[0].advance_epoch())
}

/// Compare the runtime tree's world matrices against X4's native view-cache slice (`mode=1` shadow comparator).
pub(crate) fn verify_against_native(native_mats: &[[f32; 16]], tol: f32) -> VerifyReport {
    let report = STATE.tree.with_mut(|slot| slot[0].verify_against_native(native_mats, tol));
    STATE.verifies.fetch_add(1, Relaxed);
    if report.mismatches != 0 {
        STATE.v_mismatch.fetch_add(u64::from(report.mismatches), Relaxed);
    }
    report
}

/// Append `ovc_*` telemetry fields to the perf status row once the switch has been read.
pub(crate) fn fields(row: &mut Row<'_>) {
    let m = STATE.mode.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.u64("ovc_mode", u64::from(m));
    row.u64("ovc_passes", STATE.passes.load(Relaxed));
    row.u64("ovc_nodes", STATE.nodes.load(Relaxed));
    row.u64("ovc_computed", STATE.computed.load(Relaxed));
    row.u64("ovc_skipped", STATE.skipped.load(Relaxed));
    row.u64("ovc_batches4", STATE.batches4.load(Relaxed));
    row.u64("ovc_verifies", STATE.verifies.load(Relaxed));
    row.u64("ovc_v_mismatch", STATE.v_mismatch.load(Relaxed));
}
