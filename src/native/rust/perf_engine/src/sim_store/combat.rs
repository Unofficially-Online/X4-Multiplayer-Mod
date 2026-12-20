//! Phase 2a parallel combat kernels (`own_weapons` and `own_bullets`).
//! Shards read strictly from frozen `Bank[N-1]`, update disjoint output slices, and emit `SimCmd`s for commit.

use x4::math;

use super::bank::{BulletPool, EntityBank, FLAG_ALIVE, FLAG_TARGETABLE, NO_SLOT, WeaponBank};
use super::commit::{CmdBuf, SimCmd, SimCmdKind};
use super::rng;

/// Small deterministic directional spread amplitude (radians) applied to fired shots.
const WEAPON_SPREAD: f32 = 0.002;
/// Small deterministic cooldown jitter fraction applied per shot.
const COOLDOWN_JITTER: f32 = 0.02;
/// Minimum non-degenerate distance or vector length threshold.
const EPS_F64: f64 = 1.0e-12;
/// Linear-case quadratic coefficient threshold in the lead solver.
const LINEAR_EPS_F64: f64 = 1.0e-9;

/// Rotate local 3D vector `v` by unit quaternion `q = [x, y, z, w]`.
#[inline]
pub(crate) fn rotate_vec3(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [qx, qy, qz, qw] = q;
    let [vx, vy, vz] = v;
    let tx = 2.0 * (qy * vz - qz * vy);
    let ty = 2.0 * (qz * vx - qx * vz);
    let tz = 2.0 * (qx * vy - qy * vx);
    [
        vx + qw * tx + (qy * tz - qz * ty),
        vy + qw * ty + (qz * tx - qx * tz),
        vz + qw * tz + (qx * ty - qy * tx),
    ]
}

/// Normalize a 3D `f32` vector, returning `[0.0, 0.0, 1.0]` when degenerate.
#[inline]
fn normalize_f32(v: [f32; 3]) -> [f32; 3] {
    let len_sq = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len_sq <= 1.0e-18 || !len_sq.is_finite() {
        return [0.0, 0.0, 1.0];
    }
    let inv = 1.0 / math::sqrtf(len_sq);
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

/// Exact analytic quadratic intercept solver returning `Some((lead_pos, intercept_time))` for earliest `t >= 0`.
pub(crate) fn solve_lead_point(
    shooter_pos: [f64; 3],
    target_pos: [f64; 3],
    target_vel: [f32; 3],
    proj_speed: f32,
) -> Option<([f64; 3], f32)> {
    let s = f64::from(proj_speed);
    if s <= 0.0 || !s.is_finite() {
        return None;
    }
    let rx = target_pos[0] - shooter_pos[0];
    let ry = target_pos[1] - shooter_pos[1];
    let rz = target_pos[2] - shooter_pos[2];
    let vx = f64::from(target_vel[0]);
    let vy = f64::from(target_vel[1]);
    let vz = f64::from(target_vel[2]);

    let c = rx * rx + ry * ry + rz * rz;
    if c <= EPS_F64 {
        return Some((target_pos, 0.0));
    }

    let a = (vx * vx + vy * vy + vz * vz) - s * s;
    let b = 2.0 * (rx * vx + ry * vy + rz * vz);

    let t = if math::fabs(a) <= LINEAR_EPS_F64 {
        if b >= -EPS_F64 {
            return None;
        }
        let root = -c / b;
        if root < 0.0 || !root.is_finite() {
            return None;
        }
        root
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 || !disc.is_finite() {
            return None;
        }
        let sqrt_disc = math::sqrt(disc);
        let denom = 2.0 * a;
        let t0 = (-b - sqrt_disc) / denom;
        let t1 = (-b + sqrt_disc) / denom;
        match (t0 >= 0.0 && t0.is_finite(), t1 >= 0.0 && t1.is_finite()) {
            (true, true) => t0.min(t1),
            (true, false) => t0,
            (false, true) => t1,
            (false, false) => return None,
        }
    };

    let lead = [target_pos[0] + vx * t, target_pos[1] + vy * t, target_pos[2] + vz * t];
    Some((lead, t as f32))
}

/// Swept segment `p0 + dp * t` (`t in [0, 1]`) vs sphere `(center, radius)`; returns earliest `t` on hit.
pub(crate) fn swept_segment_sphere(p0: [f64; 3], dp: [f64; 3], center: [f64; 3], radius: f32) -> Option<f64> {
    let r = f64::from(radius);
    if r <= 0.0 || !r.is_finite() {
        return None;
    }
    let mx = p0[0] - center[0];
    let my = p0[1] - center[1];
    let mz = p0[2] - center[2];
    let c = (mx * mx + my * my + mz * mz) - r * r;
    if c <= 0.0 {
        return Some(0.0);
    }
    let a = dp[0] * dp[0] + dp[1] * dp[1] + dp[2] * dp[2];
    if a <= 1.0e-18 {
        return None;
    }
    let b = mx * dp[0] + my * dp[1] + mz * dp[2];
    if b > 0.0 {
        return None;
    }
    let disc = b * b - a * c;
    if disc < 0.0 {
        return None;
    }
    let t = (-b - math::sqrt(disc)) / a;
    (0.0..=1.0).contains(&t).then_some(t)
}

/// Pure input snapshot for evaluating a single weapon against frozen `Bank[N-1]` owner/target state.
#[derive(Clone, Copy)]
pub(crate) struct WeaponEvalIn {
    /// Weapon runtime ID used as RNG and command key.
    pub(crate) weapon_rid: u64,
    /// Owner entity runtime ID.
    pub(crate) owner_rid: u64,
    /// Owner sector ID.
    pub(crate) sector_id: u32,
    /// Owner world-space position.
    pub(crate) owner_pos: [f64; 3],
    /// Owner unit orientation quaternion.
    pub(crate) owner_rot: [f32; 4],
    /// Target world-space position.
    pub(crate) target_pos: [f64; 3],
    /// Target world-space velocity.
    pub(crate) target_vel: [f32; 3],
    /// Weapon local mount offset on owner.
    pub(crate) local_offset: [f32; 3],
    /// Current stored aim direction.
    pub(crate) aim_dir: [f32; 3],
    /// Current remaining cooldown in seconds.
    pub(crate) cooldown: f32,
    /// Base fire interval in seconds.
    pub(crate) fire_interval: f32,
    /// Projectile muzzle speed in m/s.
    pub(crate) proj_speed: f32,
    /// Weapon maximum range in meters.
    pub(crate) range: f32,
    /// Projectile impact damage.
    pub(crate) damage: f32,
}

/// Pure output from evaluating one weapon for one step.
#[derive(Clone, Copy)]
pub(crate) struct WeaponEvalOut {
    /// Updated world-space unit aim direction.
    pub(crate) aim_dir: [f32; 3],
    /// Updated remaining cooldown in seconds.
    pub(crate) cooldown: f32,
    /// Optional `FireBullet` command emitted when the weapon fires.
    pub(crate) fire_cmd: Option<SimCmd>,
}

/// Evaluate one weapon's lead aim, cooldown update, and deterministic fire decision.
pub(crate) fn eval_weapon(input: WeaponEvalIn, tick: u64, dt: f32) -> WeaponEvalOut {
    let cd = (input.cooldown - dt).max(0.0);
    let offset = rotate_vec3(input.owner_rot, input.local_offset);
    let launch_pos = [
        input.owner_pos[0] + f64::from(offset[0]),
        input.owner_pos[1] + f64::from(offset[1]),
        input.owner_pos[2] + f64::from(offset[2]),
    ];

    let Some((lead, _t)) = solve_lead_point(launch_pos, input.target_pos, input.target_vel, input.proj_speed)
    else {
        return WeaponEvalOut { aim_dir: input.aim_dir, cooldown: cd, fire_cmd: None };
    };

    let dx = lead[0] - launch_pos[0];
    let dy = lead[1] - launch_pos[1];
    let dz = lead[2] - launch_pos[2];
    let dist_sq = dx * dx + dy * dy + dz * dz;
    let max_range = f64::from(input.range);
    if dist_sq <= EPS_F64 || dist_sq > max_range * max_range {
        return WeaponEvalOut { aim_dir: input.aim_dir, cooldown: cd, fire_cmd: None };
    }

    let inv_dist = 1.0 / math::sqrt(dist_sq);
    let aim_dir = [(dx * inv_dist) as f32, (dy * inv_dist) as f32, (dz * inv_dist) as f32];
    if cd > 0.0 || input.proj_speed <= 0.0 {
        return WeaponEvalOut { aim_dir, cooldown: cd, fire_cmd: None };
    }

    let sx = rng::draw_signed_f32(tick, input.weapon_rid, rng::STREAM_WEAPON_SPREAD, 0);
    let sy = rng::draw_signed_f32(tick, input.weapon_rid, rng::STREAM_WEAPON_SPREAD, 1);
    let sz = rng::draw_signed_f32(tick, input.weapon_rid, rng::STREAM_WEAPON_SPREAD, 2);
    let fire_dir = normalize_f32([
        aim_dir[0] + sx * WEAPON_SPREAD,
        aim_dir[1] + sy * WEAPON_SPREAD,
        aim_dir[2] + sz * WEAPON_SPREAD,
    ]);
    let vel =
        [fire_dir[0] * input.proj_speed, fire_dir[1] * input.proj_speed, fire_dir[2] * input.proj_speed];
    let ttl = (input.range / input.proj_speed).max(dt);
    let jitter = rng::draw_unit_f32(tick, input.weapon_rid, rng::STREAM_WEAPON_JITTER, 0);
    let next_cd = (input.fire_interval * (1.0 + COOLDOWN_JITTER * jitter)).max(0.0);

    let cmd = SimCmd {
        source_rid: input.weapon_rid,
        local_seq: 0,
        kind: SimCmdKind::FireBullet {
            shooter_rid: input.owner_rid,
            sector_id: input.sector_id,
            pos: launch_pos,
            vel,
            damage: input.damage,
            ttl,
        },
    };
    WeaponEvalOut { aim_dir, cooldown: next_cd, fire_cmd: Some(cmd) }
}

/// Step weapons in `start..end`, reading frozen `Bank[N-1]` and emitting `FireBullet` commands into `cmd_buf`.
pub(crate) fn step_weapons_shard<const E: usize, const W: usize, const CAP: usize>(
    prev: &EntityBank<E>,
    weapons: &mut WeaponBank<W>,
    start: usize,
    end: usize,
    tick: u64,
    dt: f32,
    cmd_buf: &mut CmdBuf<CAP>,
) {
    let limit = end.min(weapons.count);
    for w in start..limit {
        let owner_u32 = weapons.owner_idx[w];
        let owner = owner_u32 as usize;
        if owner_u32 == NO_SLOT || !prev.is_alive(owner) {
            continue;
        }
        let target_u32 = weapons.target_idx[w];
        let target = target_u32 as usize;
        if target_u32 == NO_SLOT
            || !prev.is_alive(target)
            || (prev.flags[target] & FLAG_TARGETABLE) == 0
            || prev.sector_id[target] != prev.sector_id[owner]
        {
            weapons.cooldown[w] = (weapons.cooldown[w] - dt).max(0.0);
            continue;
        }
        let out = eval_weapon(
            WeaponEvalIn {
                weapon_rid: weapons.weapon_rid[w],
                owner_rid: prev.rid[owner],
                sector_id: prev.sector_id[owner],
                owner_pos: prev.pos[owner],
                owner_rot: prev.rot[owner],
                target_pos: prev.pos[target],
                target_vel: prev.vel[target],
                local_offset: weapons.local_offset[w],
                aim_dir: weapons.aim_dir[w],
                cooldown: weapons.cooldown[w],
                fire_interval: weapons.fire_interval[w],
                proj_speed: weapons.proj_speed[w],
                range: weapons.range[w],
                damage: weapons.damage[w],
            },
            tick,
            dt,
        );
        weapons.aim_dir[w] = out.aim_dir;
        weapons.cooldown[w] = out.cooldown;
        if let Some(cmd) = out.fire_cmd {
            let _ = cmd_buf.push(cmd);
        }
    }
}

/// Step bullets in `start..end`, testing swept collisions against frozen `Bank[N-1]` and emitting `BulletHit`s.
pub(crate) fn step_bullets_shard<const E: usize, const B: usize, const CAP: usize>(
    prev: &EntityBank<E>,
    bullets: &mut BulletPool<B>,
    start: usize,
    end: usize,
    dt: f32,
    cmd_buf: &mut CmdBuf<CAP>,
) {
    let limit = end.min(bullets.count);
    let dt64 = f64::from(dt);
    let entity_count = prev.count;

    for b in start..limit {
        if bullets.active[b] == 0 {
            continue;
        }
        let p0 = bullets.pos[b];
        let vel = bullets.vel[b];
        let dp = [f64::from(vel[0]) * dt64, f64::from(vel[1]) * dt64, f64::from(vel[2]) * dt64];
        let sector = bullets.sector_id[b];
        let shooter_rid = bullets.shooter_rid[b];
        let bullet_rid = bullets.bullet_rid[b];

        let mut best_t = f64::INFINITY;
        let mut best_rid = u64::MAX;
        let mut best_idx = NO_SLOT;

        for j in 0..entity_count {
            if (prev.flags[j] & FLAG_ALIVE) == 0 || prev.sector_id[j] != sector {
                continue;
            }
            let target_rid = prev.rid[j];
            if target_rid == shooter_rid {
                continue;
            }
            if let Some(t) = swept_segment_sphere(p0, dp, prev.pos[j], prev.radius[j])
                && (t < best_t || (t == best_t && target_rid < best_rid))
            {
                best_t = t;
                best_rid = target_rid;
                best_idx = j as u32;
            }
        }

        if best_idx != NO_SLOT {
            bullets.pos[b] = [p0[0] + dp[0] * best_t, p0[1] + dp[1] * best_t, p0[2] + dp[2] * best_t];
            bullets.ttl[b] = 0.0;
            bullets.active[b] = 0;
            let _ = cmd_buf.push(SimCmd {
                source_rid: bullet_rid,
                local_seq: 0,
                kind: SimCmdKind::BulletHit {
                    bullet_idx: b as u32,
                    bullet_rid,
                    shooter_rid,
                    target_idx: best_idx,
                    target_rid: best_rid,
                    damage: bullets.damage[b],
                    hit_t: best_t as f32,
                },
            });
        } else {
            bullets.pos[b] = [p0[0] + dp[0], p0[1] + dp[1], p0[2] + dp[2]];
            let ttl = bullets.ttl[b] - dt;
            bullets.ttl[b] = ttl;
            if ttl <= 0.0 {
                bullets.active[b] = 0;
            }
        }
    }
}
