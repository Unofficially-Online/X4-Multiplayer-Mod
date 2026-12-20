//! Phase 3b (`perf/traffic_par`, Traffic Mode 4): double-buffered static BSS mass-traffic lanes & pods
//! stepped in disjoint `(sector_id, lane_id)` worker slices with a RID-sorted `MoveWorker` join commit.
//! Switch `X4MP_TRAFFIC_PAR`: `0` = off (default), `1` = verify dry-run, `2` = Mode 4 parallel replace.

pub(crate) mod lanes;
pub(crate) mod step;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, os};

use lanes::{LaneDesc, MAX_LANES, MAX_PODS, POD_DIRTY, PodState, RuntimeLaneBuf};
use step::{
    TrafficCmd, TrafficCmdKind, lane_point, lane_vel, runtime_buf_digest, sort_cmds, step_runtime_lane_slice,
};

/// Environment variable selecting Traffic Mode 4 (`0` off, `1` verify, `2` parallel replace).
pub(crate) const SWITCH: &CStr = c"X4MP_TRAFFIC_PAR";
/// Mode value: Traffic Mode 4 disabled (default).
pub(crate) const MODE_OFF: u8 = 0;
/// Mode value: shadow/dry-run verification without flipping the live double-buffer.
pub(crate) const MODE_VERIFY: u8 = 1;
/// Mode value: active Mode 4 double-buffered parallel lane stepping.
pub(crate) const MODE_REPLACE: u8 = 2;
/// Default fixed step duration (60 Hz = 1/60 s).
pub(crate) const DEFAULT_DT: f32 = 1.0 / 60.0;
/// Fixed lane chunk width for `perf/background::Source` partitioning.
pub(crate) const WORK_WIDTH: usize = 16;

/// Maximum disjoint lane shards (`MAX_LANES / WORK_WIDTH = 32`).
const MAX_SHARDS: usize = MAX_LANES / WORK_WIDTH;
/// Per-shard private command queue capacity during parallel lane stepping.
const SHARD_CMD_CAP: usize = 64;
/// Total flat command pool capacity (`MAX_SHARDS * SHARD_CMD_CAP = 2048`).
const CMD_POOL_CAP: usize = MAX_SHARDS * SHARD_CMD_CAP;
/// Unread sentinel stored in `State::mode_raw` before reading the environment variable.
const UNREAD: u8 = u8::MAX;

/// Sealed batch descriptor frozen before workers step disjoint lane slices.
#[derive(Clone, Copy)]
struct PendingPass {
    /// Simulation tick being stepped.
    tick: u64,
    /// Active switch mode captured at freeze.
    mode: u8,
    /// Immutable read buffer index (`0` or `1`).
    read_idx: usize,
    /// Sealed lane count at freeze.
    lane_count: usize,
    /// Fixed step duration in seconds.
    dt: f32,
}

/// 16-byte aligned zero-initialized static runtime state of Traffic Mode 4 (lives in `.bss`).
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_TRAFFIC_PAR` mode (`UNREAD` until first query).
    mode_raw: AtomicU8,
    /// Current immutable read buffer index (`0` or `1`).
    read_idx: Cell<usize>,
    /// Configured step delta time in seconds.
    step_dt: Cell<f32>,
    /// Next monotonic deterministic pod runtime ID assigned at `MoveWorker` join.
    next_rid: Cell<u64>,
    /// Sealed pass metadata in flight between `freeze` and `apply`.
    pending: Cell<Option<PendingPass>>,
    /// Double-buffered static BSS lane and pod tables (`LaneBuf[2]`).
    bufs: [RuntimeLaneBuf<MAX_LANES, MAX_PODS>; 2],
    /// Flat per-shard command storage (`shard * SHARD_CMD_CAP .. (shard + 1) * SHARD_CMD_CAP`).
    cmd_pool: Cell<[TrafficCmd; CMD_POOL_CAP]>,
    /// Per-shard command count written during worker step.
    cmd_len: [Cell<u32>; MAX_SHARDS],
    /// Per-shard overflow drop count during worker step.
    cmd_dropped: [Cell<u32>; MAX_SHARDS],
    /// Cumulative passes committed (`tpar_passes`).
    passes: AtomicU64,
    /// Cumulative pods spawned at `MoveWorker` join (`tpar_spawned`).
    spawned: AtomicU64,
    /// Cumulative pods despawned at `MoveWorker` join (`tpar_despawned`).
    despawned: AtomicU64,
    /// Cumulative loop-wrap events processed (`tpar_events`).
    events: AtomicU64,
    /// Cumulative commit commands drained (`tpar_cmds`).
    cmds: AtomicU64,
    /// Cumulative dropped commands or overflow pods (`tpar_dropped`).
    dropped: AtomicU64,
    /// Most recent canonical double-buffer digest (`tpar_digest`).
    last_digest: AtomicU64,
    /// Cumulative verify ordering mismatches (`tpar_v_mismatch`).
    v_mismatch: AtomicU64,
    /// Cumulative nanoseconds spent in `freeze` (`tpar_freeze_ns`).
    freeze_ns: AtomicU64,
    /// Cumulative nanoseconds spent in `apply` (`tpar_apply_ns`).
    apply_ns: AtomicU64,
    /// Cumulative background worker span nanoseconds (`tpar_span_ns`).
    span_ns: AtomicU64,
    /// Cumulative background worker CPU nanoseconds (`tpar_cpu_ns`).
    cpu_ns: AtomicU64,
}

impl State {
    /// Const-initialize all-zero runtime state in `.bss`.
    const fn new() -> Self {
        Self {
            mode_raw: AtomicU8::new(UNREAD),
            read_idx: Cell::new(0),
            step_dt: Cell::new(DEFAULT_DT),
            next_rid: Cell::new(1),
            pending: Cell::new(None),
            bufs: [RuntimeLaneBuf::new(), RuntimeLaneBuf::new()],
            cmd_pool: Cell::new([TrafficCmd::EMPTY; CMD_POOL_CAP]),
            cmd_len: [const { Cell::new(0) }; MAX_SHARDS],
            cmd_dropped: [const { Cell::new(0) }; MAX_SHARDS],
            passes: AtomicU64::new(0),
            spawned: AtomicU64::new(0),
            despawned: AtomicU64::new(0),
            events: AtomicU64::new(0),
            cmds: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            last_digest: AtomicU64::new(0),
            v_mismatch: AtomicU64::new(0),
            freeze_ns: AtomicU64::new(0),
            apply_ns: AtomicU64::new(0),
            span_ns: AtomicU64::new(0),
            cpu_ns: AtomicU64::new(0),
        }
    }
}

/// Process-wide static Traffic Mode 4 runtime state.
static STATE: State = State::new();

/// Parse `X4MP_TRAFFIC_PAR` from length `len` and leading byte `first` (`0..=2`, default `0` off).
pub(crate) const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= MODE_REPLACE => digit,
        _ => MODE_OFF,
    }
}

/// Return cached `X4MP_TRAFFIC_PAR` mode: `0` off (default), `1` verify, `2` Mode 4 parallel replace.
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

/// Override cached `X4MP_TRAFFIC_PAR` mode between passes (out-of-range values fail closed to `0`).
pub(crate) fn set_mode(value: u8) {
    let clamped = if value <= MODE_REPLACE { value } else { MODE_OFF };
    STATE.mode_raw.store(clamped, Release);
}

/// Configure the fixed step delta time in seconds used by runtime traffic passes.
pub(crate) fn set_step_dt(dt: f32) {
    if dt > 0.0 && dt.is_finite() {
        STATE.step_dt.set(dt);
    }
}

/// Register one mass-traffic lane into the active read buffer on `MoveWorker`.
pub(crate) fn register_lane(lane: LaneDesc) -> bool {
    let r = STATE.read_idx.get();
    STATE.bufs[r].push_lane(lane)
}

/// Seed one initial pod into the active read buffer on `MoveWorker` and advance `next_rid`.
pub(crate) fn seed_pod(pod: PodState) -> bool {
    let r = STATE.read_idx.get();
    if pod.rid >= STATE.next_rid.get() {
        STATE.next_rid.set(pod.rid.wrapping_add(1).max(1));
    }
    STATE.bufs[r].push_pod(pod)
}

/// Push one command into shard `shard_idx`'s disjoint command slice without locks.
#[inline]
fn push_shard_cmd(shard_idx: usize, cmd: TrafficCmd) {
    if shard_idx >= MAX_SHARDS {
        return;
    }
    let used = STATE.cmd_len[shard_idx].get() as usize;
    if used >= SHARD_CMD_CAP {
        STATE.cmd_dropped[shard_idx].set(STATE.cmd_dropped[shard_idx].get().saturating_add(1));
        return;
    }
    STATE.cmd_pool.set_at(shard_idx * SHARD_CMD_CAP + used, cmd);
    STATE.cmd_len[shard_idx].set((used + 1) as u32);
}

/// `perf/background::Source::freeze`: canonicalize read buffer, mirror layout to write buffer, return lane count.
pub(crate) fn freeze(tick: u64) -> usize {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    let t0 = os::now_ns();
    let r = STATE.read_idx.get();
    let w = r ^ 1;
    STATE.bufs[r].reindex_canonical();
    STATE.bufs[w].copy_layout_from(&STATE.bufs[r]);
    let lane_count = STATE.bufs[r].lane_count.get().min(MAX_LANES);
    let shards = lane_count.div_ceil(WORK_WIDTH).min(MAX_SHARDS);
    for s in 0..shards {
        STATE.cmd_len[s].set(0);
        STATE.cmd_dropped[s].set(0);
    }
    STATE.pending.set(Some(PendingPass { tick, mode: m, read_idx: r, lane_count, dt: STATE.step_dt.get() }));
    STATE.freeze_ns.fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
    lane_count
}

/// `perf/background::Source::run`: step disjoint lane range `[first, end)` on a worker thread.
pub(crate) fn run(first: usize, end: usize) {
    let Some(pass) = STATE.pending.get() else {
        return;
    };
    if first >= end || first >= pass.lane_count {
        return;
    }
    let shard_idx = (first / WORK_WIDTH).min(MAX_SHARDS - 1);
    let prev = &STATE.bufs[pass.read_idx];
    let next = &STATE.bufs[pass.read_idx ^ 1];
    step_runtime_lane_slice(prev, next, first, end.min(pass.lane_count), pass.tick, pass.dt, |cmd| {
        push_shard_cmd(shard_idx, cmd);
    });
}

/// `perf/background::Source::apply`: drain RID-sorted commit queue on `MoveWorker`, commit, and flip.
pub(crate) fn apply(_tick: u64, span_ns: u64, cpu_ns: u64) {
    let Some(pass) = STATE.pending.get() else {
        return;
    };
    STATE.pending.set(None);
    let t0 = os::now_ns();

    let shards = pass.lane_count.div_ceil(WORK_WIDTH).min(MAX_SHARDS);
    let mut dropped = 0u64;
    let total_cmds = STATE.cmd_pool.with_mut(|pool| {
        let mut write = 0usize;
        for s in 0..shards {
            dropped += u64::from(STATE.cmd_dropped[s].get());
            let len = (STATE.cmd_len[s].get() as usize).min(SHARD_CMD_CAP);
            let base = s * SHARD_CMD_CAP;
            for k in 0..len {
                if write != base + k {
                    pool[write] = pool[base + k];
                }
                write += 1;
            }
        }
        sort_cmds(&mut pool[..write]);
        write
    });

    let write_idx = pass.read_idx ^ 1;
    let next = &STATE.bufs[write_idx];
    let mut spawned = 0u64;
    let mut despawned = 0u64;
    let mut events = 0u64;

    if pass.mode == MODE_VERIFY {
        let mut bad = 0u64;
        STATE.cmd_pool.with_mut(|pool| {
            for k in 1..total_cmds {
                if step::cmp_cmd(&pool[k], &pool[k - 1]) == core::cmp::Ordering::Less {
                    bad += 1;
                }
            }
        });
        if bad != 0 {
            STATE.v_mismatch.fetch_add(bad, Relaxed);
        }
    } else {
        STATE.cmd_pool.with_mut(|pool| {
            for &cmd in &pool[..total_cmds] {
                match cmd.kind {
                    TrafficCmdKind::None => {}
                    TrafficCmdKind::DespawnPod { .. } => {
                        despawned += 1;
                    }
                    TrafficCmdKind::LoopWrap { .. } => {
                        events += 1;
                    }
                    TrafficCmdKind::SpawnPod { initial_s, speed, flags } => {
                        let Some(li) = next.find_lane(cmd.sector_id, cmd.lane_id) else {
                            dropped += 1;
                            continue;
                        };
                        let lane = next.lanes.at(li);
                        let rid = STATE.next_rid.get();
                        STATE.next_rid.set(rid.wrapping_add(1).max(1));
                        let pod = PodState {
                            rid,
                            sector_id: cmd.sector_id,
                            lane_id: cmd.lane_id,
                            dist_s: initial_s,
                            speed,
                            pos: lane_point(&lane, initial_s),
                            vel: lane_vel(&lane, speed),
                            flags: flags | POD_DIRTY,
                        };
                        if next.push_pod(pod) {
                            spawned += 1;
                        } else {
                            dropped += 1;
                        }
                    }
                }
            }
        });
        next.reindex_canonical();
        STATE.read_idx.set(write_idx);
    }

    let digest = runtime_buf_digest(&STATE.bufs[STATE.read_idx.get()]);
    STATE.last_digest.store(digest, Relaxed);
    STATE.passes.fetch_add(1, Relaxed);
    STATE.spawned.fetch_add(spawned, Relaxed);
    STATE.despawned.fetch_add(despawned, Relaxed);
    STATE.events.fetch_add(events, Relaxed);
    STATE.cmds.fetch_add(total_cmds as u64, Relaxed);
    STATE.dropped.fetch_add(dropped, Relaxed);
    STATE.span_ns.fetch_add(span_ns, Relaxed);
    STATE.cpu_ns.fetch_add(cpu_ns, Relaxed);
    STATE.apply_ns.fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Return the canonical 64-bit digest of the latest published double-buffer.
pub(crate) fn published_digest() -> u64 {
    STATE.last_digest.load(Relaxed)
}

/// Clear both double buffers and pending pass state on gate stop; always returns `true`.
pub(crate) fn restore() -> bool {
    STATE.pending.set(None);
    STATE.bufs[0].clear();
    STATE.bufs[1].clear();
    STATE.read_idx.set(0);
    STATE.next_rid.set(1);
    true
}

/// Append `tpar_*` telemetry fields to the perf status row once `X4MP_TRAFFIC_PAR` has been read.
pub(crate) fn fields(row: &mut Row<'_>) {
    let m = STATE.mode_raw.load(Relaxed);
    if m == UNREAD {
        return;
    }
    let r = STATE.read_idx.get();
    row.uint("tpar_mode", u32::from(m));
    row.u64("tpar_passes", STATE.passes.load(Relaxed));
    row.u64("tpar_lanes", STATE.bufs[r].lane_count.get() as u64);
    row.u64("tpar_pods", STATE.bufs[r].pod_count.get() as u64);
    row.u64("tpar_spawned", STATE.spawned.load(Relaxed));
    row.u64("tpar_despawned", STATE.despawned.load(Relaxed));
    row.u64("tpar_events", STATE.events.load(Relaxed));
    row.u64("tpar_cmds", STATE.cmds.load(Relaxed));
    row.u64("tpar_dropped", STATE.dropped.load(Relaxed));
    row.u64("tpar_v_mismatch", STATE.v_mismatch.load(Relaxed));
    row.hex64("tpar_digest", STATE.last_digest.load(Relaxed));
    row.u64("tpar_freeze_ns", STATE.freeze_ns.load(Relaxed));
    row.u64("tpar_apply_ns", STATE.apply_ns.load(Relaxed));
    row.u64("tpar_span_ns", STATE.span_ns.load(Relaxed));
    row.u64("tpar_cpu_ns", STATE.cpu_ns.load(Relaxed));
}
