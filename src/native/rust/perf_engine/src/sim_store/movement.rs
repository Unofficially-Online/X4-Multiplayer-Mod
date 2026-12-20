//! Phase 2b parallel positional and flight kinematics kernel (`own_positional` + `own_flight`).
//! Reads strictly from frozen `Bank[N-1]` and writes disjoint `start..end` slices into `Bank[N]`.

use x4::math;

use super::bank::{EntityBank, FLAG_ALIVE, FLAG_DIRTY, FLAG_ZONE_CROSSED, IDENTITY_QUAT, NO_SLOT};

/// Half-extent (meters) of a sector bounding cube for zone/boundary transition detection.
pub(crate) const SECTOR_HALF_EXTENT: f64 = 500_000.0;

/// Single-entity input state read from frozen `Bank[N-1]` for kinematics integration.
#[derive(Clone, Copy)]
pub(crate) struct EntityMotionIn {
    /// Current `FLAG_*` bitmask.
    pub(crate) flags: u32,
    /// World-space position `[x, y, z]`.
    pub(crate) pos: [f64; 3],
    /// Linear velocity `[vx, vy, vz]`.
    pub(crate) vel: [f32; 3],
    /// Linear acceleration `[ax, ay, az]`.
    pub(crate) accel: [f32; 3],
    /// Unit orientation quaternion `[x, y, z, w]`.
    pub(crate) rot: [f32; 4],
    /// Angular velocity `[wx, wy, wz]` in rad/s.
    pub(crate) ang_vel: [f32; 3],
    /// Current shield points.
    pub(crate) shield: f32,
    /// Maximum shield capacity.
    pub(crate) max_shield: f32,
    /// Shield regeneration rate in points/s.
    pub(crate) shield_regen: f32,
    /// Parent entity displacement during this step (`[0.0; 3]` for root entities).
    pub(crate) parent_delta: [f64; 3],
}

/// Single-entity integrated output written into `Bank[N]`.
#[derive(Clone, Copy)]
pub(crate) struct EntityMotionOut {
    /// Updated `FLAG_*` bitmask (including `FLAG_DIRTY` and `FLAG_ZONE_CROSSED`).
    pub(crate) flags: u32,
    /// Integrated world-space position.
    pub(crate) pos: [f64; 3],
    /// Integrated linear velocity.
    pub(crate) vel: [f32; 3],
    /// Integrated and renormalized unit quaternion.
    pub(crate) rot: [f32; 4],
    /// Regenerated shield points clamped to `[0, max_shield]`.
    pub(crate) shield: f32,
}

/// Integrate unit quaternion `rot` by angular velocity `ang_vel` over `dt` and renormalize.
#[inline]
pub(crate) fn integrate_quat(rot: [f32; 4], ang_vel: [f32; 3], dt: f32) -> [f32; 4] {
    let [qx, qy, qz, qw] = rot;
    let [wx, wy, wz] = ang_vel;
    let half_dt = 0.5 * dt;
    let nx = qx + half_dt * (wx * qw + wy * qz - wz * qy);
    let ny = qy + half_dt * (-wx * qz + wy * qw + wz * qx);
    let nz = qz + half_dt * (wx * qy - wy * qx + wz * qw);
    let nw = qw + half_dt * (-wx * qx - wy * qy - wz * qz);
    let len_sq = nx * nx + ny * ny + nz * nz + nw * nw;
    if len_sq <= 1.0e-18 || !len_sq.is_finite() {
        return IDENTITY_QUAT;
    }
    let inv = 1.0 / math::sqrtf(len_sq);
    [nx * inv, ny * inv, nz * inv, nw * inv]
}

/// Compute one entity's linear/angular integration, shield regeneration, and sector-boundary flags.
pub(crate) fn integrate_entity(input: EntityMotionIn, dt: f32) -> EntityMotionOut {
    if (input.flags & FLAG_ALIVE) == 0 {
        return EntityMotionOut {
            flags: input.flags & !(FLAG_DIRTY | FLAG_ZONE_CROSSED),
            pos: input.pos,
            vel: input.vel,
            rot: input.rot,
            shield: input.shield,
        };
    }

    let dt64 = f64::from(dt);
    let half_dt2 = 0.5 * dt64 * dt64;
    let pos = [
        input.pos[0]
            + f64::from(input.vel[0]) * dt64
            + f64::from(input.accel[0]) * half_dt2
            + input.parent_delta[0],
        input.pos[1]
            + f64::from(input.vel[1]) * dt64
            + f64::from(input.accel[1]) * half_dt2
            + input.parent_delta[1],
        input.pos[2]
            + f64::from(input.vel[2]) * dt64
            + f64::from(input.accel[2]) * half_dt2
            + input.parent_delta[2],
    ];
    let vel = [
        input.vel[0] + input.accel[0] * dt,
        input.vel[1] + input.accel[1] * dt,
        input.vel[2] + input.accel[2] * dt,
    ];
    let rot = integrate_quat(input.rot, input.ang_vel, dt);
    let max_s = input.max_shield.max(0.0);
    let shield = (input.shield + input.shield_regen * dt).clamp(0.0, max_s);

    let crossed = math::fabs(pos[0]) > SECTOR_HALF_EXTENT
        || math::fabs(pos[1]) > SECTOR_HALF_EXTENT
        || math::fabs(pos[2]) > SECTOR_HALF_EXTENT;
    let moved = pos[0].to_bits() != input.pos[0].to_bits()
        || pos[1].to_bits() != input.pos[1].to_bits()
        || pos[2].to_bits() != input.pos[2].to_bits()
        || rot[0].to_bits() != input.rot[0].to_bits()
        || rot[1].to_bits() != input.rot[1].to_bits()
        || rot[2].to_bits() != input.rot[2].to_bits()
        || rot[3].to_bits() != input.rot[3].to_bits();

    let mut flags = input.flags & !(FLAG_DIRTY | FLAG_ZONE_CROSSED);
    if moved {
        flags |= FLAG_DIRTY;
    }
    if crossed {
        flags |= FLAG_ZONE_CROSSED;
    }
    EntityMotionOut { flags, pos, vel, rot, shield }
}

/// Compute parent entity displacement during `dt` from frozen `Bank[N-1]` without cross-shard write hazards.
#[inline]
pub(crate) fn parent_displacement(vel: [f32; 3], accel: [f32; 3], dt: f32) -> [f64; 3] {
    let dt64 = f64::from(dt);
    let half_dt2 = 0.5 * dt64 * dt64;
    [
        f64::from(vel[0]) * dt64 + f64::from(accel[0]) * half_dt2,
        f64::from(vel[1]) * dt64 + f64::from(accel[1]) * half_dt2,
        f64::from(vel[2]) * dt64 + f64::from(accel[2]) * half_dt2,
    ]
}

/// Integrate entities in `start..end` from frozen `prev` (`Bank[N-1]`) into disjoint `next` (`Bank[N]`).
pub(crate) fn step_movement_shard<const N: usize>(
    prev: &EntityBank<N>,
    next: &mut EntityBank<N>,
    start: usize,
    end: usize,
    dt: f32,
) {
    let limit = end.min(prev.count);
    for i in start..limit {
        next.copy_slot_from(i, prev, i);
        let p_idx = prev.parent_idx[i];
        let parent_delta = if p_idx != NO_SLOT && prev.is_alive(p_idx as usize) {
            let p = p_idx as usize;
            parent_displacement(prev.vel[p], prev.accel[p], dt)
        } else {
            [0.0; 3]
        };
        let out = integrate_entity(
            EntityMotionIn {
                flags: prev.flags[i],
                pos: prev.pos[i],
                vel: prev.vel[i],
                accel: prev.accel[i],
                rot: prev.rot[i],
                ang_vel: prev.ang_vel[i],
                shield: prev.shield[i],
                max_shield: prev.max_shield[i],
                shield_regen: prev.shield_regen[i],
                parent_delta,
            },
            dt,
        );
        next.flags[i] = out.flags;
        next.pos[i] = out.pos;
        next.vel[i] = out.vel;
        next.rot[i] = out.rot;
        next.shield[i] = out.shield;
    }
}
