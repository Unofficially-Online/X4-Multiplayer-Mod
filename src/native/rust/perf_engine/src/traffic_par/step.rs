//! Parallel lane-group stepping and deterministic RID-sorted spawn/despawn/event commit queue
//! for Traffic Mode 4 (`perf/traffic_par`). Zero shared locks and zero allocation during worker step.

use core::cmp::Ordering;

use x4::lockstep;

use super::lanes::{
    DoubleLaneTable, LANE_ACTIVE, LANE_LOOPING, LaneBuf, LaneDesc, MAX_WORKERS, POD_ALIVE, POD_DIRTY,
    POD_LOOPING, PodState, RuntimeLaneBuf, partition_lane_groups,
};

/// Domain tag for deterministic per-lane mass-traffic spawn RNG draws.
const TRAFFIC_RNG_DOMAIN: u64 = 0x5452_4146_4649_4334;
/// Domain tag for canonical mass-traffic double-buffer digests.
const TRAFFIC_DIGEST_DOMAIN: u64 = 0x5452_4146_4449_4734;
/// Minimum safe headway distance between pods on the same lane in meters.
const MIN_HEADWAY_M: f64 = 25.0;
/// Maximum new pods queued per lane per step to prevent burst flooding.
const MAX_SPAWNS_PER_LANE_STEP: u32 = 2;
/// Sentinel RID placed on spawn commands so despawns and events commit before new spawns per lane.
pub(crate) const SPAWN_SORT_RID: u64 = u64::MAX;

/// Action kind carried in a per-worker traffic commit queue entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TrafficCmdKind {
    /// Unused sentinel command slot.
    None,
    /// Despawn a pod that reached the end of a non-looping lane.
    DespawnPod {
        /// Runtime ID of the departing pod.
        rid: u64,
    },
    /// Record a deterministic wrap event for a looping pod crossing `lane.length`.
    LoopWrap {
        /// Runtime ID of the wrapped pod.
        rid: u64,
    },
    /// Spawn a replacement pod onto `(sector_id, lane_id)` during `MoveWorker` join commit.
    SpawnPod {
        /// Initial arc distance along the lane in meters.
        initial_s: f64,
        /// Initial forward cruise speed in m/s.
        speed: f32,
        /// Initial pod flags (`POD_ALIVE | ...`).
        flags: u32,
    },
}

/// One queued spawn, despawn, or lane event emitted by a worker during parallel lane stepping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrafficCmd {
    /// Containing sector ID (primary sort key).
    pub(crate) sector_id: u32,
    /// Owning lane ID (secondary sort key).
    pub(crate) lane_id: u32,
    /// Authoritative pod RID, or `SPAWN_SORT_RID` for new spawns (tertiary sort key).
    pub(crate) rid: u64,
    /// Per-lane monotonic emission ordinal within the step (tie-breaker).
    pub(crate) local_seq: u32,
    /// Payload describing the spawn, despawn, or wrap event.
    pub(crate) kind: TrafficCmdKind,
}

impl TrafficCmd {
    /// Empty command sentinel for static BSS array initialization.
    pub(crate) const EMPTY: Self =
        Self { sector_id: 0, lane_id: 0, rid: 0, local_seq: 0, kind: TrafficCmdKind::None };
}

/// Private lock-free commit queue owned by one worker slice during parallel lane stepping.
#[derive(Clone, Copy)]
pub(crate) struct WorkerCommitQueue<const CAP: usize> {
    /// Fixed command backing array.
    cmds: [TrafficCmd; CAP],
    /// Number of commands written in this step.
    len: usize,
    /// Number of commands dropped due to capacity overflow.
    dropped: u32,
}

impl<const CAP: usize> WorkerCommitQueue<CAP> {
    /// Const-initialize an empty worker commit queue.
    pub(crate) const fn new() -> Self {
        Self { cmds: [TrafficCmd::EMPTY; CAP], len: 0, dropped: 0 }
    }

    /// Clear queued command count and overflow counter before a new step.
    pub(crate) fn clear(&mut self) {
        self.len = 0;
        self.dropped = 0;
    }

    /// Append one command into this worker's private buffer; returns `false` on overflow.
    #[inline]
    pub(crate) fn push(&mut self, cmd: TrafficCmd) -> bool {
        if self.len >= CAP {
            self.dropped = self.dropped.saturating_add(1);
            return false;
        }
        self.cmds[self.len] = cmd;
        self.len += 1;
        true
    }

    /// Read the populated slice of queued commands.
    #[inline]
    pub(crate) fn as_slice(&self) -> &[TrafficCmd] {
        &self.cmds[..self.len]
    }

    /// Return the overflow drop count for this worker queue.
    #[inline]
    pub(crate) fn dropped(&self) -> u32 {
        self.dropped
    }
}

/// Aggregate counters returned when `MoveWorker` drains and commits all worker queues at join.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CommitStats {
    /// Pods spawned during this join commit.
    pub(crate) spawned: u32,
    /// Pods despawned during this join commit.
    pub(crate) despawned: u32,
    /// Loop-wrap transit events recorded during this join commit.
    pub(crate) events: u32,
    /// Total commands processed across all workers.
    pub(crate) cmds: u32,
    /// Commands dropped due to worker queue or pod table overflow.
    pub(crate) dropped: u32,
    /// Active pod population remaining after re-indexing.
    pub(crate) active_pods: u32,
    /// Bit-exact 64-bit digest over the published `LaneBuf`.
    pub(crate) digest: u64,
}

/// Canonical total order for traffic commit commands: `(sector_id, lane_id, rid, local_seq)`.
#[inline]
pub(crate) fn cmp_cmd(a: &TrafficCmd, b: &TrafficCmd) -> Ordering {
    a.sector_id
        .cmp(&b.sector_id)
        .then_with(|| a.lane_id.cmp(&b.lane_id))
        .then_with(|| a.rid.cmp(&b.rid))
        .then_with(|| a.local_seq.cmp(&b.local_seq))
}

/// Sift down max-heap invariant on `cmds[0..end]` by canonical `cmp_cmd`.
fn sift_down_cmds(cmds: &mut [TrafficCmd], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if cmp_cmd(&cmds[largest], &cmds[left]) == Ordering::Less {
            largest = left;
        }
        let right = left + 1;
        if right < end && cmp_cmd(&cmds[largest], &cmds[right]) == Ordering::Less {
            largest = right;
        }
        if largest == root {
            break;
        }
        cmds.swap(root, largest);
        root = largest;
    }
}

/// Sort `cmds` in place into canonical `(sector_id, lane_id, rid, local_seq)` order using heapsort.
pub(crate) fn sort_cmds(cmds: &mut [TrafficCmd]) {
    let n = cmds.len();
    if n <= 1 {
        return;
    }
    let mut sorted = true;
    for i in 1..n {
        if cmp_cmd(&cmds[i], &cmds[i - 1]) == Ordering::Less {
            sorted = false;
            break;
        }
    }
    if sorted {
        return;
    }
    for start in (0..n / 2).rev() {
        sift_down_cmds(cmds, start, n);
    }
    for end in (1..n).rev() {
        cmds.swap(0, end);
        sift_down_cmds(cmds, 0, end);
    }
}

/// Deterministically convert a 64-bit seed word into a unit float in `[0.0, 1.0)`.
#[inline]
fn unit_f64_from_seed(word: u64) -> f64 {
    // Top 53 bits map uniformly to IEEE-754 f64 in [0.0, 1.0).
    let mantissa = word >> 11;
    (mantissa as f64) * (1.0 / 9_007_199_254_740_992.0)
}

/// Compute world-space `[x, y, z]` along `lane` at arc distance `s` using non-FMA IEEE-754 math.
#[inline]
pub(crate) fn lane_point(lane: &LaneDesc, s: f64) -> [f64; 3] {
    [
        lane.start_pos[0] + lane.dir[0] * s,
        lane.start_pos[1] + lane.dir[1] * s,
        lane.start_pos[2] + lane.dir[2] * s,
    ]
}

/// Compute world-space `[vx, vy, vz]` along `lane` at scalar forward speed `speed`.
#[inline]
pub(crate) fn lane_vel(lane: &LaneDesc, speed: f32) -> [f32; 3] {
    let s64 = f64::from(speed);
    [(lane.dir[0] * s64) as f32, (lane.dir[1] * s64) as f32, (lane.dir[2] * s64) as f32]
}

/// Advance one pod along `lane` using frozen `prev_pods` for headway check; returns updated state and event.
pub(crate) fn advance_pod_on_lane(
    lane: &LaneDesc,
    pod: PodState,
    prev_pods: impl Fn(usize) -> PodState,
    pod_start: usize,
    pod_count: usize,
    self_offset: usize,
    dt: f32,
) -> (PodState, Option<TrafficCmdKind>) {
    if (pod.flags & POD_ALIVE) == 0 || lane.length <= 0.0 || dt <= 0.0 {
        return (pod, None);
    }

    let limit = if lane.speed_limit.is_finite() && lane.speed_limit > 0.0 {
        f64::from(lane.speed_limit)
    } else {
        0.0
    };
    let mut target_speed =
        if pod.speed.is_finite() && pod.speed > 0.0 { f64::from(pod.speed).min(limit) } else { limit };

    // Deterministic headway check against the nearest pod ahead on the same lane (read-only on `prev`).
    let mut min_gap = f64::INFINITY;
    let mut ahead_speed = limit;
    for k in 0..pod_count {
        if k == self_offset {
            continue;
        }
        let other = prev_pods(pod_start + k);
        if (other.flags & POD_ALIVE) == 0 {
            continue;
        }
        let gap = other.dist_s - pod.dist_s;
        if gap > 0.0 && gap < min_gap {
            min_gap = gap;
            ahead_speed = f64::from(other.speed).min(limit);
        }
    }
    if min_gap < MIN_HEADWAY_M {
        let ratio = (min_gap / MIN_HEADWAY_M).clamp(0.1, 1.0);
        let safe_speed = ahead_speed * ratio;
        if safe_speed < target_speed {
            target_speed = safe_speed;
        }
    }

    let eff_speed = target_speed as f32;
    let dt64 = f64::from(dt);
    let mut next_s = pod.dist_s + f64::from(eff_speed) * dt64;
    let looping = ((lane.flags & LANE_LOOPING) != 0) || ((pod.flags & POD_LOOPING) != 0);

    if next_s >= lane.length {
        if looping {
            next_s -= lane.length;
            if next_s >= lane.length {
                next_s = 0.0;
            }
            let updated = PodState {
                rid: pod.rid,
                sector_id: pod.sector_id,
                lane_id: pod.lane_id,
                dist_s: next_s,
                speed: eff_speed,
                pos: lane_point(lane, next_s),
                vel: lane_vel(lane, eff_speed),
                flags: pod.flags | POD_DIRTY,
            };
            return (updated, Some(TrafficCmdKind::LoopWrap { rid: pod.rid }));
        }
        let despawned = PodState {
            rid: pod.rid,
            sector_id: pod.sector_id,
            lane_id: pod.lane_id,
            dist_s: lane.length,
            speed: 0.0,
            pos: lane.end_pos,
            vel: [0.0; 3],
            flags: (pod.flags & !POD_ALIVE) | POD_DIRTY,
        };
        return (despawned, Some(TrafficCmdKind::DespawnPod { rid: pod.rid }));
    }

    let updated = PodState {
        rid: pod.rid,
        sector_id: pod.sector_id,
        lane_id: pod.lane_id,
        dist_s: next_s,
        speed: eff_speed,
        pos: lane_point(lane, next_s),
        vel: lane_vel(lane, eff_speed),
        flags: pod.flags | POD_DIRTY,
    };
    (updated, None)
}

/// Build deterministic spawn commands for a lane whose active population is below `target_pods`.
#[inline]
pub(crate) fn build_spawn_cmd(lane: &LaneDesc, tick: u64, ordinal: u32) -> TrafficCmd {
    let lane_key = (u64::from(lane.sector_id) << 32) | u64::from(lane.lane_id);
    let seed = lockstep::seed(TRAFFIC_RNG_DOMAIN, tick, lane_key, 0, u64::from(ordinal), 0);
    let u_speed = unit_f64_from_seed(seed);
    let u_offset = unit_f64_from_seed(lockstep::mix(seed ^ 1));
    let speed = (f64::from(lane.speed_limit) * (0.85 + 0.15 * u_speed)) as f32;
    let max_entry = (lane.length * 0.05).min(MIN_HEADWAY_M * 0.5);
    let initial_s = max_entry * u_offset;
    let flags = POD_ALIVE | if (lane.flags & LANE_LOOPING) != 0 { POD_LOOPING } else { 0 };
    TrafficCmd {
        sector_id: lane.sector_id,
        lane_id: lane.lane_id,
        rid: SPAWN_SORT_RID,
        local_seq: ordinal,
        kind: TrafficCmdKind::SpawnPod { initial_s, speed, flags },
    }
}

/// Step disjoint lane slice `[first_lane, end_lane)` reading `prev`, writing `next`, queueing to `queue`.
pub(crate) fn step_lane_slice<const L: usize, const P: usize, const Q: usize>(
    prev: &LaneBuf<L, P>,
    next: &mut LaneBuf<L, P>,
    first_lane: usize,
    end_lane: usize,
    tick: u64,
    dt: f32,
    queue: &mut WorkerCommitQueue<Q>,
) {
    let limit = end_lane.min(prev.lane_count);
    for li in first_lane..limit {
        let lane = prev.lanes[li];
        if (lane.flags & LANE_ACTIVE) == 0 || lane.length <= 0.0 {
            continue;
        }
        let start = lane.pod_start as usize;
        let count = lane.pod_count as usize;
        let mut active_after = 0u32;
        let mut local_seq = 0u32;

        for k in 0..count {
            let idx = start + k;
            let pod = prev.pods[idx];
            let (updated, event) = advance_pod_on_lane(&lane, pod, |i| prev.pods[i], start, count, k, dt);
            next.pods[idx] = updated;
            if (updated.flags & POD_ALIVE) != 0 {
                active_after += 1;
            }
            if let Some(kind) = event {
                let _ = queue.push(TrafficCmd {
                    sector_id: lane.sector_id,
                    lane_id: lane.lane_id,
                    rid: pod.rid,
                    local_seq,
                    kind,
                });
                local_seq = local_seq.wrapping_add(1);
            }
        }

        let target = u32::from(lane.target_pods);
        if active_after < target {
            let deficit = (target - active_after).min(MAX_SPAWNS_PER_LANE_STEP);
            for ord in 0..deficit {
                let cmd = build_spawn_cmd(&lane, tick, ord);
                let _ = queue.push(cmd);
            }
        }
    }
}

/// Step disjoint lane slice `[first_lane, end_lane)` on cell-backed BSS runtime buffers via `emit_cmd`.
pub(crate) fn step_runtime_lane_slice<const L: usize, const P: usize>(
    prev: &RuntimeLaneBuf<L, P>,
    next: &RuntimeLaneBuf<L, P>,
    first_lane: usize,
    end_lane: usize,
    tick: u64,
    dt: f32,
    mut emit_cmd: impl FnMut(TrafficCmd),
) {
    let limit = end_lane.min(prev.lane_count.get().min(L));
    for li in first_lane..limit {
        let lane = prev.lanes.at(li);
        if (lane.flags & LANE_ACTIVE) == 0 || lane.length <= 0.0 {
            continue;
        }
        let start = lane.pod_start as usize;
        let count = lane.pod_count as usize;
        let mut active_after = 0u32;
        let mut local_seq = 0u32;

        for k in 0..count {
            let idx = start + k;
            let pod = prev.pods.at(idx);
            let (updated, event) = advance_pod_on_lane(&lane, pod, |i| prev.pods.at(i), start, count, k, dt);
            next.pods.set_at(idx, updated);
            if (updated.flags & POD_ALIVE) != 0 {
                active_after += 1;
            }
            if let Some(kind) = event {
                emit_cmd(TrafficCmd {
                    sector_id: lane.sector_id,
                    lane_id: lane.lane_id,
                    rid: pod.rid,
                    local_seq,
                    kind,
                });
                local_seq = local_seq.wrapping_add(1);
            }
        }

        let target = u32::from(lane.target_pods);
        if active_after < target {
            let deficit = (target - active_after).min(MAX_SPAWNS_PER_LANE_STEP);
            for ord in 0..deficit {
                emit_cmd(build_spawn_cmd(&lane, tick, ord));
            }
        }
    }
}

/// Compute a bit-exact 64-bit digest across all canonical lanes and live pods in `buf`.
pub(crate) fn lane_buf_digest<const L: usize, const P: usize>(buf: &LaneBuf<L, P>) -> u64 {
    let mut h = lockstep::mix(TRAFFIC_DIGEST_DOMAIN ^ (buf.lane_count as u64));
    for li in 0..buf.lane_count {
        let l = &buf.lanes[li];
        h = lockstep::mix(h ^ ((u64::from(l.sector_id) << 32) | u64::from(l.lane_id)));
        h = lockstep::mix(h ^ ((u64::from(l.pod_start) << 32) | u64::from(l.pod_count)));
    }
    for pi in 0..buf.pod_count {
        let p = &buf.pods[pi];
        h = lockstep::mix(h ^ p.rid);
        h = lockstep::mix(h ^ ((u64::from(p.sector_id) << 32) | u64::from(p.lane_id)));
        h = lockstep::mix(h ^ p.dist_s.to_bits());
        h = lockstep::mix(h ^ ((u64::from(p.speed.to_bits()) << 32) | u64::from(p.flags)));
        h = lockstep::mix(h ^ p.pos[0].to_bits());
        h = lockstep::mix(h ^ p.pos[1].to_bits());
        h = lockstep::mix(h ^ p.pos[2].to_bits());
    }
    lockstep::mix(h ^ (buf.pod_count as u64))
}

/// Compute a bit-exact 64-bit digest across a cell-backed `RuntimeLaneBuf` on `MoveWorker`.
pub(crate) fn runtime_buf_digest<const L: usize, const P: usize>(buf: &RuntimeLaneBuf<L, P>) -> u64 {
    let ln = buf.lane_count.get().min(L);
    let pn = buf.pod_count.get().min(P);
    let mut h = lockstep::mix(TRAFFIC_DIGEST_DOMAIN ^ (ln as u64));
    for li in 0..ln {
        let l = buf.lanes.at(li);
        h = lockstep::mix(h ^ ((u64::from(l.sector_id) << 32) | u64::from(l.lane_id)));
        h = lockstep::mix(h ^ ((u64::from(l.pod_start) << 32) | u64::from(l.pod_count)));
    }
    for pi in 0..pn {
        let p = buf.pods.at(pi);
        h = lockstep::mix(h ^ p.rid);
        h = lockstep::mix(h ^ ((u64::from(p.sector_id) << 32) | u64::from(p.lane_id)));
        h = lockstep::mix(h ^ p.dist_s.to_bits());
        h = lockstep::mix(h ^ ((u64::from(p.speed.to_bits()) << 32) | u64::from(p.flags)));
        h = lockstep::mix(h ^ p.pos[0].to_bits());
        h = lockstep::mix(h ^ p.pos[1].to_bits());
        h = lockstep::mix(h ^ p.pos[2].to_bits());
    }
    lockstep::mix(h ^ (pn as u64))
}

/// Drain all worker queues on `MoveWorker`, sort canonically, apply spawns/despawns/events, and flip.
pub(crate) fn drain_commit_queues<const L: usize, const P: usize, const Q: usize>(
    table: &mut DoubleLaneTable<L, P>,
    queues: &[WorkerCommitQueue<Q>],
    scratch: &mut [TrafficCmd],
    commit_live: bool,
) -> CommitStats {
    let mut stats = CommitStats::default();
    let mut total = 0usize;
    for q in queues {
        stats.dropped = stats.dropped.saturating_add(q.dropped());
        for &cmd in q.as_slice() {
            if total < scratch.len() {
                scratch[total] = cmd;
                total += 1;
            } else {
                stats.dropped = stats.dropped.saturating_add(1);
            }
        }
    }
    sort_cmds(&mut scratch[..total]);
    stats.cmds = total as u32;

    let write_idx = table.read_idx ^ 1;
    let next = &mut table.bufs[write_idx];
    for &cmd in &scratch[..total] {
        match cmd.kind {
            TrafficCmdKind::None => {}
            TrafficCmdKind::DespawnPod { .. } => {
                stats.despawned = stats.despawned.saturating_add(1);
            }
            TrafficCmdKind::LoopWrap { .. } => {
                stats.events = stats.events.saturating_add(1);
            }
            TrafficCmdKind::SpawnPod { initial_s, speed, flags } => {
                let Some(lane_idx) = next.find_lane(cmd.sector_id, cmd.lane_id) else {
                    stats.dropped = stats.dropped.saturating_add(1);
                    continue;
                };
                let lane = next.lanes[lane_idx];
                let rid = table.next_rid;
                table.next_rid = rid.wrapping_add(1).max(1);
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
                    stats.spawned = stats.spawned.saturating_add(1);
                } else {
                    stats.dropped = stats.dropped.saturating_add(1);
                }
            }
        }
    }

    next.reindex_canonical();
    stats.active_pods = next.pod_count as u32;
    stats.digest = lane_buf_digest(next);
    if commit_live {
        table.flip();
        table.tick = table.tick.wrapping_add(1);
    }
    stats
}

/// Step a standalone `DoubleLaneTable` across `workers` shards (forward or reversed order) and commit.
pub(crate) fn step_table_sharded<const L: usize, const P: usize, const Q: usize>(
    table: &mut DoubleLaneTable<L, P>,
    dt: f32,
    workers: usize,
    reverse: bool,
    scratch: &mut [TrafficCmd],
) -> CommitStats {
    let tick = table.tick;
    table.prepare_write_buf();
    let lane_count = table.read_buf().lane_count;
    let (slices, active) = partition_lane_groups(lane_count, workers);
    let mut queues = [WorkerCommitQueue::<Q>::new(); MAX_WORKERS];

    {
        let (prev, next) = table.split_read_write();
        for idx in 0..active {
            let w = if reverse { active - 1 - idx } else { idx };
            let slice = slices[w];
            step_lane_slice(prev, next, slice.first_lane, slice.end_lane, tick, dt, &mut queues[w]);
        }
    }

    drain_commit_queues(table, &queues[..active], scratch, true)
}
