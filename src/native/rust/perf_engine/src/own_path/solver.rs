//! Deterministic parallel worker steering and waypoint solver (OwnPath Design A).
//! Uses strictly non-FMA IEEE-754 `f32`/`f64` math so outputs are bit-identical across 1/2/4/8 workers.

use x4::{lockstep, math};

use super::snapshot::{AgentSnap, SnapView};

/// Result flag: agent has reached its target goal within arrival radius.
pub(crate) const FLAG_ARRIVED: u32 = 1 << 0;
/// Result flag: steering vector deflected around one or more static obstacles.
pub(crate) const FLAG_AVOIDED_OBSTACLE: u32 = 1 << 1;
/// Result flag: steering vector included formation/group peer separation.
pub(crate) const FLAG_GROUP_SEPARATED: u32 = 1 << 2;
/// Result flag: output slot populated by a worker during the current pass.
pub(crate) const FLAG_VALID: u32 = 1 << 3;

/// Maximum static worker shard count supported by `partition_shards`.
pub(crate) const MAX_WORKERS: usize = 8;
/// Lookahead time horizon in seconds for obstacle avoidance ray projection.
const LOOKAHEAD_SEC: f64 = 2.0;
/// Obstacle repulsion steering gain applied per normalized penetration depth.
const OBSTACLE_GAIN: f64 = 1.75;
/// Group peer separation steering gain applied within combined safety radii.
const GROUP_SEP_GAIN: f64 = 1.15;
/// Maximum acceleration multiplier relative to `max_speed` per second.
const ACCEL_RATE_MULT: f64 = 2.5;
/// Braking horizon in seconds for smooth arrival deceleration.
const BRAKE_HORIZON_SEC: f64 = 1.5;
/// Small epsilon squared for safe vector normalization.
const EPS_SQ: f64 = 1.0e-18;
/// Domain tag mixing per-agent path result digests.
const DIGEST_DOMAIN: u64 = 0x4f57_4e50_4154_4831;

/// Half-open canonical agent index slice `[start, end)` assigned to one worker shard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShardRange {
    /// Inclusive starting agent index.
    pub(crate) start: usize,
    /// Exclusive ending agent index.
    pub(crate) end: usize,
}

impl ShardRange {
    /// Empty shard sentinel for fixed-size shard arrays.
    pub(crate) const EMPTY: Self = Self { start: 0, end: 0 };
}

/// Private per-agent steering and waypoint output written by a single worker to slot `i`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PathResult {
    /// Authoritative runtime ID of the agent.
    pub(crate) rid: u64,
    /// Containing sector ID.
    pub(crate) sector_id: u32,
    /// Formation or dock group ID.
    pub(crate) group_id: u32,
    /// Updated world-space position after one steering step `[x, y, z]`.
    pub(crate) next_pos: [f64; 3],
    /// Computed steering velocity `[vx, vy, vz]` in m/s.
    pub(crate) steer_vel: [f32; 3],
    /// Computed obstacle-free lookahead waypoint `[x, y, z]`.
    pub(crate) waypoint: [f64; 3],
    /// Result bitmask (`FLAG_*`).
    pub(crate) flags: u32,
    /// Closest avoided obstacle runtime ID (`0` when clear).
    pub(crate) avoided_obstacle: u64,
    /// Bit-exact digest over all fields of this result.
    pub(crate) digest: u64,
}

impl PathResult {
    /// All-zero sentinel result for BSS initialization.
    pub(crate) const EMPTY: Self = Self {
        rid: 0,
        sector_id: 0,
        group_id: 0,
        next_pos: [0.0; 3],
        steer_vel: [0.0; 3],
        waypoint: [0.0; 3],
        flags: 0,
        avoided_obstacle: 0,
        digest: 0,
    };
}

/// Partition `agent_count` canonical agents into `workers` static-balanced disjoint shards (`1..=MAX_WORKERS`).
pub(crate) fn partition_shards(agent_count: usize, workers: usize) -> ([ShardRange; MAX_WORKERS], usize) {
    let w = workers.clamp(1, MAX_WORKERS);
    let mut shards = [ShardRange::EMPTY; MAX_WORKERS];
    if agent_count == 0 {
        return (shards, 0);
    }
    let active = w.min(agent_count);
    let base = agent_count / active;
    let rem = agent_count % active;
    let mut cursor = 0usize;
    for (i, slot) in shards.iter_mut().enumerate().take(active) {
        let len = base + usize::from(i < rem);
        *slot = ShardRange { start: cursor, end: cursor + len };
        cursor += len;
    }
    (shards, active)
}

/// Return a deterministic unit vector perpendicular to unit vector `dir` with zero RNG draws.
#[inline]
fn canonical_perp(dir: [f64; 3]) -> [f64; 3] {
    let ax = math::fabs(dir[0]);
    let ay = math::fabs(dir[1]);
    let az = math::fabs(dir[2]);
    let raw = if ax <= ay && ax <= az {
        [0.0, -dir[2], dir[1]]
    } else if ay <= az {
        [-dir[2], 0.0, dir[0]]
    } else {
        [-dir[1], dir[0], 0.0]
    };
    let len_sq = raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2];
    if len_sq <= EPS_SQ || !len_sq.is_finite() {
        return [0.0, 1.0, 0.0];
    }
    let inv = 1.0 / math::sqrt(len_sq);
    [raw[0] * inv, raw[1] * inv, raw[2] * inv]
}

/// Compute bit-exact 64-bit digest over a `PathResult`'s canonical fields.
pub(crate) fn result_digest(res: &PathResult) -> u64 {
    let mut h = lockstep::mix(DIGEST_DOMAIN ^ res.rid);
    h = lockstep::mix(h ^ ((u64::from(res.sector_id) << 32) | u64::from(res.group_id)));
    h = lockstep::mix(h ^ res.next_pos[0].to_bits());
    h = lockstep::mix(h ^ res.next_pos[1].to_bits());
    h = lockstep::mix(h ^ res.next_pos[2].to_bits());
    let v01 = (u64::from(res.steer_vel[0].to_bits()) << 32) | u64::from(res.steer_vel[1].to_bits());
    let v2f = (u64::from(res.steer_vel[2].to_bits()) << 32) | u64::from(res.flags);
    h = lockstep::mix(h ^ v01);
    h = lockstep::mix(h ^ v2f);
    h = lockstep::mix(h ^ res.waypoint[0].to_bits());
    h = lockstep::mix(h ^ res.waypoint[1].to_bits());
    h = lockstep::mix(h ^ res.waypoint[2].to_bits());
    lockstep::mix(h ^ res.avoided_obstacle)
}

/// Solve obstacle-free steering and waypoint step for canonical agent `idx` reading only frozen `view`.
pub(crate) fn solve_agent_at<V: SnapView>(view: &V, idx: usize) -> PathResult {
    let agent: AgentSnap = view.agent(idx);
    let dt = view.dt();
    let dt64 = f64::from(dt);
    let max_speed =
        if agent.max_speed.is_finite() && agent.max_speed > 0.0 { f64::from(agent.max_speed) } else { 0.0 };
    let agent_radius =
        if agent.radius.is_finite() && agent.radius > 0.0 { f64::from(agent.radius) } else { 1.0 };

    let dx = agent.goal[0] - agent.pos[0];
    let dy = agent.goal[1] - agent.pos[1];
    let dz = agent.goal[2] - agent.pos[2];
    let dist_sq = dx * dx + dy * dy + dz * dz;
    let dist = if dist_sq > 0.0 && dist_sq.is_finite() { math::sqrt(dist_sq) } else { 0.0 };
    let arrival_radius = if agent_radius > 1.0 { agent_radius } else { 1.0 };

    if dist <= arrival_radius || max_speed <= 0.0 || dt64 <= 0.0 {
        let mut res = PathResult {
            rid: agent.rid,
            sector_id: agent.sector_id,
            group_id: agent.group_id,
            next_pos: agent.pos,
            steer_vel: [0.0; 3],
            waypoint: agent.goal,
            flags: FLAG_VALID | FLAG_ARRIVED,
            avoided_obstacle: 0,
            digest: 0,
        };
        res.digest = result_digest(&res);
        return res;
    }

    let inv_dist = 1.0 / dist;
    let dir = [dx * inv_dist, dy * inv_dist, dz * inv_dist];
    let lookahead = {
        let h = max_speed * LOOKAHEAD_SEC;
        if h < dist { h } else { dist }
    };

    let mut steer = dir;
    let mut flags = FLAG_VALID;
    let mut avoided_obstacle = 0u64;
    let mut closest_obs_dist = f64::INFINITY;

    let (obs_start, obs_end) = view.obstacle_range(agent.sector_id);
    for oi in obs_start..obs_end {
        let obs = view.obstacle(oi);
        let obs_r = if obs.radius.is_finite() && obs.radius > 0.0 { f64::from(obs.radius) } else { 0.0 };
        let obs_c =
            if obs.clearance.is_finite() && obs.clearance > 0.0 { f64::from(obs.clearance) } else { 0.0 };
        let safe_r = agent_radius + obs_r + obs_c;
        if safe_r <= 0.0 {
            continue;
        }
        let ox = obs.pos[0] - agent.pos[0];
        let oy = obs.pos[1] - agent.pos[1];
        let oz = obs.pos[2] - agent.pos[2];
        let proj = ox * dir[0] + oy * dir[1] + oz * dir[2];
        if proj < -safe_r || proj > lookahead + safe_r {
            continue;
        }
        let clamped_proj = proj.clamp(0.0, lookahead);
        let lx = dir[0] * clamped_proj - ox;
        let ly = dir[1] * clamped_proj - oy;
        let lz = dir[2] * clamped_proj - oz;
        let lat_sq = lx * lx + ly * ly + lz * lz;
        let safe_sq = safe_r * safe_r;
        if lat_sq >= safe_sq {
            continue;
        }
        let lat_dist = if lat_sq > EPS_SQ { math::sqrt(lat_sq) } else { 0.0 };
        let push_dir = if lat_dist > 1.0e-6 {
            let inv = 1.0 / lat_dist;
            [lx * inv, ly * inv, lz * inv]
        } else {
            canonical_perp(dir)
        };
        let depth = (safe_r - lat_dist) / safe_r;
        let weight = OBSTACLE_GAIN * depth;
        steer[0] += push_dir[0] * weight;
        steer[1] += push_dir[1] * weight;
        steer[2] += push_dir[2] * weight;
        flags |= FLAG_AVOIDED_OBSTACLE;

        let center_dist = math::sqrt(ox * ox + oy * oy + oz * oz);
        if center_dist < closest_obs_dist
            || (center_dist == closest_obs_dist
                && (avoided_obstacle == 0 || obs.obstacle_id < avoided_obstacle))
        {
            closest_obs_dist = center_dist;
            avoided_obstacle = obs.obstacle_id;
        }
    }

    // Deterministic formation/group separation over the contiguous canonical peer slice.
    let (grp_start, grp_end) = view.group_range(idx);
    for pi in grp_start..grp_end {
        if pi == idx {
            continue;
        }
        let peer = view.agent(pi);
        let peer_r = if peer.radius.is_finite() && peer.radius > 0.0 { f64::from(peer.radius) } else { 1.0 };
        let min_sep = (agent_radius + peer_r) * 1.5;
        let rx = agent.pos[0] - peer.pos[0];
        let ry = agent.pos[1] - peer.pos[1];
        let rz = agent.pos[2] - peer.pos[2];
        let d_sq = rx * rx + ry * ry + rz * rz;
        if d_sq >= min_sep * min_sep {
            continue;
        }
        let sep_dir = if d_sq > EPS_SQ {
            let inv = 1.0 / math::sqrt(d_sq);
            [rx * inv, ry * inv, rz * inv]
        } else {
            let p = canonical_perp(dir);
            if agent.rid < peer.rid { [-p[0], -p[1], -p[2]] } else { p }
        };
        let d_val = if d_sq > EPS_SQ { math::sqrt(d_sq) } else { 0.0 };
        let weight = GROUP_SEP_GAIN * ((min_sep - d_val) / min_sep);
        steer[0] += sep_dir[0] * weight;
        steer[1] += sep_dir[1] * weight;
        steer[2] += sep_dir[2] * weight;
        flags |= FLAG_GROUP_SEPARATED;
    }

    let s_sq = steer[0] * steer[0] + steer[1] * steer[1] + steer[2] * steer[2];
    let steer_dir = if s_sq > EPS_SQ && s_sq.is_finite() {
        let inv = 1.0 / math::sqrt(s_sq);
        [steer[0] * inv, steer[1] * inv, steer[2] * inv]
    } else {
        dir
    };

    let brake_dist = max_speed * BRAKE_HORIZON_SEC;
    let target_speed = if dist < brake_dist && brake_dist > 0.0 {
        let ratio = dist / brake_dist;
        max_speed * ratio.clamp(0.15, 1.0)
    } else {
        max_speed
    };

    let desired_vx = steer_dir[0] * target_speed;
    let desired_vy = steer_dir[1] * target_speed;
    let desired_vz = steer_dir[2] * target_speed;

    let dvx = desired_vx - f64::from(agent.vel[0]);
    let dvy = desired_vy - f64::from(agent.vel[1]);
    let dvz = desired_vz - f64::from(agent.vel[2]);
    let dv_sq = dvx * dvx + dvy * dvy + dvz * dvz;
    let max_dv = max_speed * ACCEL_RATE_MULT * dt64;

    let (vx, vy, vz) = if dv_sq > max_dv * max_dv && dv_sq > EPS_SQ {
        let scale = max_dv / math::sqrt(dv_sq);
        (
            f64::from(agent.vel[0]) + dvx * scale,
            f64::from(agent.vel[1]) + dvy * scale,
            f64::from(agent.vel[2]) + dvz * scale,
        )
    } else {
        (desired_vx, desired_vy, desired_vz)
    };

    let spd_sq = vx * vx + vy * vy + vz * vz;
    let (cvx, cvy, cvz) = if spd_sq > max_speed * max_speed && spd_sq > EPS_SQ {
        let scale = max_speed / math::sqrt(spd_sq);
        (vx * scale, vy * scale, vz * scale)
    } else {
        (vx, vy, vz)
    };

    let steer_vel = [cvx as f32, cvy as f32, cvz as f32];
    let next_pos = [
        agent.pos[0] + f64::from(steer_vel[0]) * dt64,
        agent.pos[1] + f64::from(steer_vel[1]) * dt64,
        agent.pos[2] + f64::from(steer_vel[2]) * dt64,
    ];
    let wp_dist = {
        let step_ahead = max_speed * 0.5;
        if step_ahead < dist { step_ahead } else { dist }
    };
    let waypoint = [
        agent.pos[0] + steer_dir[0] * wp_dist,
        agent.pos[1] + steer_dir[1] * wp_dist,
        agent.pos[2] + steer_dir[2] * wp_dist,
    ];

    let mut res = PathResult {
        rid: agent.rid,
        sector_id: agent.sector_id,
        group_id: agent.group_id,
        next_pos,
        steer_vel,
        waypoint,
        flags,
        avoided_obstacle,
        digest: 0,
    };
    res.digest = result_digest(&res);
    res
}

/// Execute one disjoint worker shard `[start, end)` writing only into private output slice `out[start..end]`.
pub(crate) fn solve_shard<V: SnapView>(view: &V, start: usize, end: usize, out: &mut [PathResult]) {
    let limit = end.min(view.agent_count()).min(out.len());
    for (i, slot) in out.iter_mut().enumerate().take(limit).skip(start) {
        *slot = solve_agent_at(view, i);
    }
}
