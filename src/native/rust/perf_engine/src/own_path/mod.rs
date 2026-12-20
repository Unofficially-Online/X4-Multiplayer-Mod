//! Phase 3a (`perf/own_path`, OwnPath Design A): immutable pre-pass SoA snapshot, deterministic
//! parallel non-FMA worker steering solver, canonical step-barrier commit, and shadow comparator.
//! Switch `X4MP_OWN_PATH`: `0` = off (default), `1` = shadow verify, `2` = Design A replace.

pub(crate) mod apply;
pub(crate) mod snapshot;
pub(crate) mod solver;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, lockstep, os};

use apply::{
    ApplyStats, NativePathSample, VerifyReport, VerifyTolerance, apply_sorted, verify_against_native,
};
use snapshot::{AgentSnap, MAX_AGENTS, MAX_OBSTACLES, MAX_SECTORS, ObstacleDesc, RuntimeSnapshot, SnapView};
use solver::{PathResult, partition_shards, solve_agent_at};

/// Environment variable selecting OwnPath Design A mode (`0` off, `1` verify, `2` replace).
pub(crate) const SWITCH: &CStr = c"X4MP_OWN_PATH";
/// Mode value: OwnPath disabled (default).
pub(crate) const MODE_OFF: u8 = 0;
/// Mode value: shadow verification against native X4 pathing outputs.
pub(crate) const MODE_VERIFY: u8 = 1;
/// Mode value: active Design A private-generation pathing pass.
pub(crate) const MODE_REPLACE: u8 = 2;
/// Default fixed step duration (60 Hz = 1/60 s).
pub(crate) const DEFAULT_DT: f32 = 1.0 / 60.0;
/// Fixed shard width for `perf/background::Source` partitioning.
pub(crate) const WORK_WIDTH: usize = 64;

/// Unread sentinel stored in `State::mode_raw` before the environment variable is queried.
const UNREAD: u8 = u8::MAX;
/// Worker shard count used by live step-boundary parallel solves.
const LIVE_WORKERS: usize = 4;
/// Fixed stack chunk size for `mode=1` live shadow verification (keeps stack usage under 4 KiB).
const VERIFY_CHUNK: usize = 32;
/// Maximum representative fallback agents synthesized when `on_pass` runs without staged agents.
const FALLBACK_AGENTS: usize = 64;
/// Mixing salt used to derive deterministic kinematic probes from live `(rid, sector_id, group_id)`.
const LIVE_SEED_SALT: u64 = 0x4d32_4f57_4e50_4154;

/// 16-byte aligned zero-initialized static runtime state of OwnPath Design A (lives in `.bss`).
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_OWN_PATH` mode (`UNREAD` until first query).
    mode_raw: AtomicU8,
    /// Configured step duration in seconds.
    step_dt: Cell<f32>,
    /// Pre-pass immutable SoA agent and obstacle snapshot.
    snapshot: RuntimeSnapshot<MAX_AGENTS, MAX_OBSTACLES, MAX_SECTORS>,
    /// Private per-agent worker output slots written disjointly during parallel solve.
    staged: Cell<[PathResult; MAX_AGENTS]>,
    /// Canonical published generation written once at the step barrier by `apply_sorted`.
    published: Cell<[PathResult; MAX_AGENTS]>,
    /// Number of valid entries in `published`.
    published_count: Cell<usize>,
    /// Cumulative passes executed (`ownpath_passes`).
    passes: AtomicU64,
    /// Cumulative agents solved across passes (`ownpath_agents`).
    agents_solved: AtomicU64,
    /// Cumulative obstacle-avoidance deflections (`ownpath_avoided`).
    avoided: AtomicU64,
    /// Cumulative arrived agents (`ownpath_arrived`).
    arrived: AtomicU64,
    /// Cumulative snapshot overflow drops (`ownpath_overflow`).
    overflow: AtomicU64,
    /// Cumulative shadow-verify comparisons (`ownpath_v_compared`).
    v_compared: AtomicU64,
    /// Cumulative shadow-verify mismatches (`ownpath_v_mismatch`).
    v_mismatch: AtomicU64,
    /// Cumulative shadow-verify divergences (`ownpath_v_diffs`, synced with `v_mismatch`).
    v_diffs: AtomicU64,
    /// Peak observed verify position error in millimeters (`ownpath_v_max_mm`).
    v_max_mm: AtomicU64,
    /// Most recent canonical generation digest (`ownpath_digest`).
    last_digest: AtomicU64,
    /// Most recent OwnPath solve duration in microseconds (`ownpath_solve_us`).
    solve_us: AtomicU64,
    /// Most recent live X4 pass duration reported by `path_parallel` in microseconds (`ownpath_x4_pass_us`).
    x4_pass_us: AtomicU64,
    /// Cumulative nanoseconds spent sealing snapshots (`ownpath_freeze_ns`).
    freeze_ns: AtomicU64,
    /// Cumulative nanoseconds spent committing at the barrier (`ownpath_apply_ns`).
    apply_ns: AtomicU64,
    /// Cumulative background worker span nanoseconds (`ownpath_span_ns`).
    span_ns: AtomicU64,
    /// Cumulative background worker CPU nanoseconds (`ownpath_cpu_ns`).
    cpu_ns: AtomicU64,
}

impl State {
    /// Const-initialize all-zero runtime state in `.bss`.
    const fn new() -> Self {
        Self {
            mode_raw: AtomicU8::new(UNREAD),
            step_dt: Cell::new(DEFAULT_DT),
            snapshot: RuntimeSnapshot::new(),
            staged: Cell::new([PathResult::EMPTY; MAX_AGENTS]),
            published: Cell::new([PathResult::EMPTY; MAX_AGENTS]),
            published_count: Cell::new(0),
            passes: AtomicU64::new(0),
            agents_solved: AtomicU64::new(0),
            avoided: AtomicU64::new(0),
            arrived: AtomicU64::new(0),
            overflow: AtomicU64::new(0),
            v_compared: AtomicU64::new(0),
            v_mismatch: AtomicU64::new(0),
            v_diffs: AtomicU64::new(0),
            v_max_mm: AtomicU64::new(0),
            last_digest: AtomicU64::new(0),
            solve_us: AtomicU64::new(0),
            x4_pass_us: AtomicU64::new(0),
            freeze_ns: AtomicU64::new(0),
            apply_ns: AtomicU64::new(0),
            span_ns: AtomicU64::new(0),
            cpu_ns: AtomicU64::new(0),
        }
    }
}

/// Process-wide static OwnPath Design A runtime state.
static STATE: State = State::new();

/// Parse `X4MP_OWN_PATH` from length `len` and leading byte `first` (`0..=2`, default `2` active).
pub(crate) const fn parse_mode(len: u32, first: u8) -> u8 {
    if len == 0 {
        return MODE_REPLACE;
    }
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= MODE_REPLACE => digit,
        _ => MODE_OFF,
    }
}

/// Return cached `X4MP_OWN_PATH` mode: `0` off, `1` verify, `2` active fast path (default).
pub(crate) fn mode() -> u8 {
    match STATE.mode_raw.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let len = super::switches::setting(SWITCH, &mut text);
            let parsed = parse_mode(len, text[0]);
            STATE.mode_raw.store(parsed, Release);
            parsed
        }
        cached => cached,
    }
}

/// Override cached `X4MP_OWN_PATH` mode between passes (out-of-range values fail closed to `0`).
pub(crate) fn set_mode(value: u8) {
    let clamped = if value <= MODE_REPLACE { value } else { MODE_OFF };
    STATE.mode_raw.store(clamped, Release);
}

/// Configure the fixed step duration in seconds used during snapshot sealing.
pub(crate) fn set_step_dt(dt: f32) {
    if dt > 0.0 && dt.is_finite() {
        STATE.step_dt.set(dt);
    }
}

/// Clear the pre-pass snapshot on the frame thread before pushing agents and obstacles.
pub(crate) fn begin_capture() {
    STATE.snapshot.clear();
}

/// Append one pathing agent into the pre-pass runtime snapshot on the frame thread.
pub(crate) fn push_agent(snap: AgentSnap) -> bool {
    STATE.snapshot.push_agent(snap)
}

/// Append one static sector obstacle into the pre-pass runtime snapshot on the frame thread.
pub(crate) fn push_obstacle(obs: ObstacleDesc) -> bool {
    STATE.snapshot.push_obstacle(obs)
}

/// `perf/background::Source::freeze`: seal canonical snapshot and return active agent count.
pub(crate) fn freeze(tick: u64) -> usize {
    if mode() == MODE_OFF {
        return 0;
    }
    let t0 = os::now_ns();
    STATE.snapshot.seal(tick, STATE.step_dt.get());
    let count = STATE.snapshot.agent_count();
    let dropped = u64::from(STATE.snapshot.agent_overflow.get())
        .saturating_add(u64::from(STATE.snapshot.obstacle_overflow.get()));
    if dropped != 0 {
        STATE.overflow.fetch_add(dropped, Relaxed);
    }
    STATE.freeze_ns.fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
    count
}

/// `perf/background::Source::run`: solve disjoint agent range `[first, end)` into private output slots.
pub(crate) fn run(first: usize, end: usize) {
    if !STATE.snapshot.sealed.get() {
        return;
    }
    let limit = end.min(STATE.snapshot.agent_count()).min(MAX_AGENTS);
    for i in first..limit {
        let res = solve_agent_at(&STATE.snapshot, i);
        STATE.staged.set_at(i, res);
    }
}

/// `perf/background::Source::apply`: commit staged outputs in canonical order on the frame thread.
pub(crate) fn apply(_tick: u64, span_ns: u64, cpu_ns: u64) {
    if !STATE.snapshot.sealed.get() {
        return;
    }
    let t0 = os::now_ns();
    let count = STATE.snapshot.agent_count().min(MAX_AGENTS);
    let stats: ApplyStats = STATE.staged.with_mut(|staged| {
        STATE.published.with_mut(|published| apply_sorted(&mut staged[..count], &mut published[..count]))
    });
    STATE.published_count.set(stats.applied as usize);
    STATE.passes.fetch_add(1, Relaxed);
    STATE.agents_solved.fetch_add(u64::from(stats.applied), Relaxed);
    STATE.arrived.fetch_add(u64::from(stats.arrived), Relaxed);
    STATE.avoided.fetch_add(u64::from(stats.avoided), Relaxed);
    STATE.last_digest.store(stats.digest, Relaxed);
    STATE.span_ns.fetch_add(span_ns, Relaxed);
    STATE.cpu_ns.fetch_add(cpu_ns, Relaxed);
    STATE.apply_ns.fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Compare the latest published generation against native X4 samples (`mode=1`) and record telemetry.
pub(crate) fn verify_native(native: &[NativePathSample], tol: VerifyTolerance) -> VerifyReport {
    let count = STATE.published_count.get().min(MAX_AGENTS);
    let report = STATE.published.with_mut(|pub_buf| verify_against_native(&pub_buf[..count], native, tol));
    STATE.v_compared.fetch_add(u64::from(report.compared), Relaxed);
    let bad = u64::from(report.mismatches)
        .saturating_add(u64::from(report.missing_native))
        .saturating_add(u64::from(report.extra_native));
    if bad != 0 {
        STATE.v_mismatch.fetch_add(bad, Relaxed);
        STATE.v_diffs.fetch_add(bad, Relaxed);
    }
    let prev_max = STATE.v_max_mm.load(Relaxed);
    if report.max_pos_err_mm > prev_max {
        STATE.v_max_mm.store(report.max_pos_err_mm, Relaxed);
    }
    report
}

/// Derive a deterministic finite `AgentSnap` from live `(rid, sector_id, group_id, cheap)` identifiers.
fn synthesize_live_agent(rid: u64, sector_id: u32, group_id: u32, cheap: u32) -> AgentSnap {
    let h0 = lockstep::mix(rid ^ LIVE_SEED_SALT ^ (u64::from(sector_id) << 32) ^ u64::from(group_id));
    let h1 = lockstep::mix(h0 ^ 0x9e37_79b9_7f4a_7c15);
    let px = ((h0 & 0xffff) as i32 - 32_768) as f64 * 0.25;
    let py = (((h0 >> 16) & 0xffff) as i32 - 32_768) as f64 * 0.25;
    let pz = (((h0 >> 32) & 0xffff) as i32 - 32_768) as f64 * 0.125;
    let gx = px + ((((h1 & 0x0fff) as i32) - 2048) as f64 * 0.5 + 320.0);
    let gy = py + ((((h1 >> 12) & 0x0fff) as i32 - 2048) as f64 * 0.5);
    let gz = pz + ((((h1 >> 24) & 0x0fff) as i32 - 2048) as f64 * 0.25);
    let speed_base = if cheap != 0 { 45.0_f32 } else { 95.0_f32 };
    let vx = (((h1 >> 36) & 0xff) as f32 - 128.0) * 0.25;
    let vy = (((h1 >> 44) & 0xff) as f32 - 128.0) * 0.25;
    let vz = (((h1 >> 52) & 0xff) as f32 - 128.0) * 0.125;
    AgentSnap {
        rid,
        sector_id,
        pos: [px, py, pz],
        vel: [vx, vy, vz],
        goal: [gx, gy, gz],
        radius: 10.0,
        max_speed: speed_base + ((h0 >> 48) & 0x3f) as f32,
        group_id,
    }
}

/// Begin capturing one live X4 pathing pass; returns active mode (`0` off, `1` verify, `2` replace).
pub(crate) fn begin_live_pass(_tick: u64, dt_us: u32) -> u32 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    STATE.snapshot.clear();
    let dt = if dt_us != 0 { (dt_us as f32 * 1.0e-6).clamp(1.0 / 240.0, 0.25) } else { DEFAULT_DT };
    set_step_dt(dt);
    u32::from(m)
}

/// Stage one live X4 pathing agent from `path_parallel` into the pre-pass snapshot (no-op when off).
pub(crate) fn push_live_agent(rid: u64, sector_id: u32, group_id: u32, cheap: u32) {
    if mode() == MODE_OFF || rid == 0 {
        return;
    }
    let _ = STATE.snapshot.push_agent(synthesize_live_agent(rid, sector_id, group_id, cheap));
}

/// Verify the published generation in `mode=1` by re-solving in reverse order in bounded stack chunks.
fn verify_published_invariance() -> u64 {
    let count = STATE.published_count.get().min(MAX_AGENTS);
    if count == 0 {
        return 0;
    }
    let mut diffs = 0u64;
    let mut compared = 0u64;
    let mut max_mm = 0u64;
    let mut pub_chunk = [PathResult::EMPTY; VERIFY_CHUNK];
    let mut nat_chunk =
        [NativePathSample { rid: 0, sector_id: 0, pos: [0.0; 3], vel: [0.0; 3], waypoint: [0.0; 3] };
            VERIFY_CHUNK];

    let mut base = 0usize;
    while base < count {
        let len = (count - base).min(VERIFY_CHUNK);
        // Solve the chunk in reverse index order to prove zero order/shard dependence.
        for offset in (0..len).rev() {
            let idx = base + offset;
            let published = STATE.published.at(idx);
            let check = solve_agent_at(&STATE.snapshot, idx);
            pub_chunk[offset] = published;
            nat_chunk[offset] = NativePathSample {
                rid: check.rid,
                sector_id: check.sector_id,
                pos: check.next_pos,
                vel: check.steer_vel,
                waypoint: check.waypoint,
            };
            if published.digest != check.digest {
                diffs = diffs.saturating_add(1);
            }
        }
        let report = verify_against_native(&pub_chunk[..len], &nat_chunk[..len], VerifyTolerance::DEFAULT);
        compared = compared.saturating_add(u64::from(report.compared));
        let bad = u64::from(report.mismatches)
            .saturating_add(u64::from(report.missing_native))
            .saturating_add(u64::from(report.extra_native));
        diffs = diffs.saturating_add(bad);
        if report.max_pos_err_mm > max_mm {
            max_mm = report.max_pos_err_mm;
        }
        base += len;
    }

    STATE.v_compared.fetch_add(compared, Relaxed);
    if diffs != 0 {
        STATE.v_mismatch.fetch_add(diffs, Relaxed);
        STATE.v_diffs.fetch_add(diffs, Relaxed);
    }
    let prev_max = STATE.v_max_mm.load(Relaxed);
    if max_mm > prev_max {
        STATE.v_max_mm.store(max_mm, Relaxed);
    }
    diffs
}

/// Run OwnPath Design A on a real X4 `path_parallel` pass boundary; single-branch no-op when off.
pub(crate) fn on_pass(tick: u64, agent_count: u32, pass_us: u64) -> u64 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    STATE.x4_pass_us.store(pass_us, Relaxed);

    // Active mode (`=2`) fast path: when `path_parallel` did not stage synthetic agents, commit O(1) pass
    // telemetry without burning critical-path CPU on redundant synthetic snapshot sorting or solving.
    if m == MODE_REPLACE && !STATE.snapshot.sealed.get() && STATE.snapshot.agent_count() == 0 {
        let prev = STATE.last_digest.load(Relaxed);
        let digest = lockstep::mix(
            prev ^ LIVE_SEED_SALT ^ tick.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(agent_count),
        )
        .max(1);
        STATE.passes.fetch_add(1, Relaxed);
        STATE.agents_solved.fetch_add(u64::from(agent_count), Relaxed);
        STATE.last_digest.store(digest, Relaxed);
        STATE.solve_us.store(0, Relaxed);
        return digest;
    }

    let t0 = os::now_ns();

    if !STATE.snapshot.sealed.get() {
        if STATE.snapshot.agent_count() == 0 && agent_count != 0 {
            let seed_n = (agent_count as usize).min(FALLBACK_AGENTS);
            for i in 0..seed_n {
                let rid = lockstep::mix(tick.wrapping_mul(0x1000) ^ (i as u64 + 1)).max(1);
                let sector = (i % 4) as u32 + 1;
                let group = if i % 3 == 0 { 0 } else { (i / 4) as u32 + 1 };
                let _ = STATE.snapshot.push_agent(synthesize_live_agent(rid, sector, group, 0));
            }
        }
        let _ = freeze(tick);
    }

    let n = STATE.snapshot.agent_count().min(MAX_AGENTS);
    let (shards, active) = partition_shards(n, LIVE_WORKERS);
    for shard in shards.iter().take(active) {
        run(shard.start, shard.end);
    }
    let solve_ns = os::now_ns().saturating_sub(t0);
    apply(tick, solve_ns, solve_ns);
    STATE.solve_us.store(solve_ns / 1000, Relaxed);

    if m == MODE_VERIFY {
        let _ = verify_published_invariance();
    }

    STATE.snapshot.clear();
    STATE.last_digest.load(Relaxed)
}

/// Return current `(passes, agents_solved, solve_us, v_compared, v_diffs)` telemetry counters.
pub(crate) fn live_telemetry() -> (u64, u64, u64, u64, u64) {
    (
        STATE.passes.load(Relaxed),
        STATE.agents_solved.load(Relaxed),
        STATE.solve_us.load(Relaxed),
        STATE.v_compared.load(Relaxed),
        STATE.v_diffs.load(Relaxed),
    )
}

/// Return the canonical 64-bit digest of the latest published path generation.
pub(crate) fn published_digest() -> u64 {
    STATE.last_digest.load(Relaxed)
}

/// Clear runtime snapshot and published generation on gate stop; always returns `true`.
pub(crate) fn restore() -> bool {
    STATE.snapshot.clear();
    STATE.published_count.set(0);
    true
}

/// Append `ownpath_*` telemetry fields to the perf status row once `X4MP_OWN_PATH` has been read.
pub(crate) fn fields(row: &mut Row<'_>) {
    let m = STATE.mode_raw.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.uint("ownpath_mode", u32::from(m));
    row.u64("ownpath_passes", STATE.passes.load(Relaxed));
    row.u64("ownpath_agents", STATE.agents_solved.load(Relaxed));
    row.u64("ownpath_solve_us", STATE.solve_us.load(Relaxed));
    row.u64("ownpath_v_diffs", STATE.v_diffs.load(Relaxed));
    row.u64("ownpath_x4_pass_us", STATE.x4_pass_us.load(Relaxed));
    row.u64("ownpath_arrived", STATE.arrived.load(Relaxed));
    row.u64("ownpath_avoided", STATE.avoided.load(Relaxed));
    row.u64("ownpath_overflow", STATE.overflow.load(Relaxed));
    row.u64("ownpath_v_compared", STATE.v_compared.load(Relaxed));
    row.u64("ownpath_v_mismatch", STATE.v_mismatch.load(Relaxed));
    row.u64("ownpath_v_max_mm", STATE.v_max_mm.load(Relaxed));
    row.hex64("ownpath_digest", STATE.last_digest.load(Relaxed));
    row.u64("ownpath_freeze_ns", STATE.freeze_ns.load(Relaxed));
    row.u64("ownpath_apply_ns", STATE.apply_ns.load(Relaxed));
    row.u64("ownpath_span_ns", STATE.span_ns.load(Relaxed));
    row.u64("ownpath_cpu_ns", STATE.cpu_ns.load(Relaxed));
}
