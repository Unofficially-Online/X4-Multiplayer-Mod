//! Phase 1b (`SimStore[2]`) and Phase 2 (`own_weapons`, `own_bullets`, `own_positional`, `own_flight`).
//! Double-buffered SoA world state with deterministic parallel worker shards and ordered commit barrier.
//! Switch `X4MP_SIM_STORE`: 0 = off (default), 1 = verify, 2 = serial replace, 3 = parallel replace.

pub(crate) mod bank;
pub(crate) mod combat;
pub(crate) mod commit;
pub(crate) mod live_bridge;
pub(crate) mod movement;
pub(crate) mod rng;
pub(crate) mod simd;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, os};

use bank::{
    BulletInit, EntityInit, FLAG_ALIVE, FLAG_DIRTY, FLAG_TARGETABLE, IDENTITY_QUAT, NO_SLOT, RidMap,
    WeaponInit, WorldState,
};
use combat::{WeaponEvalIn, eval_weapon, step_bullets_shard, step_weapons_shard, swept_segment_sphere};
use commit::{CmdBuf, CommitStats, SimCmd, SimCmdKind, apply_damage, commit_shards, sort_commands};
use movement::{EntityMotionIn, integrate_entity, parent_displacement, step_movement_shard};

/// Environment variable selecting the SimStore mode (0 off, 1 verify, 2 serial, 3 parallel).
pub(crate) const SWITCH: &CStr = c"X4MP_SIM_STORE";
/// Default fixed step duration (60 Hz = 1/60 s).
pub(crate) const DEFAULT_DT: f32 = 1.0 / 60.0;
/// Runtime static entity bank capacity.
pub(crate) const RUNTIME_ENTITIES: usize = 4096;
/// Runtime static weapon bank capacity.
pub(crate) const RUNTIME_WEAPONS: usize = 4096;
/// Runtime static bullet pool capacity.
pub(crate) const RUNTIME_BULLETS: usize = 4096;
/// Fixed shard width for `perf/background::Source` partitioning.
pub(crate) const SHARD_WIDTH: usize = 64;
/// Alias exported for `perf/background::Source { width, freeze, run, apply, serial }`.
pub(crate) const WORK_WIDTH: usize = SHARD_WIDTH;

/// Maximum command-emitting shards across weapons and bullets (`64 + 64 = 128`).
const MAX_CMD_SHARDS: usize = (RUNTIME_WEAPONS + RUNTIME_BULLETS) / SHARD_WIDTH;
/// Flat runtime command pool capacity (`128 * 64 = 8192` commands).
const RUNTIME_CMD_CAP: usize = MAX_CMD_SHARDS * SHARD_WIDTH;
/// Unread sentinel for `MODE`.
const UNREAD: u32 = u32::MAX;

/// Mode value: SimStore disabled (default).
pub(crate) const MODE_OFF: u32 = 0;
/// Mode value: parallel verify (shadow check without mutating live world).
pub(crate) const MODE_VERIFY: u32 = 1;
/// Mode value: serial replace (runs all shards on the frame thread in `apply`).
pub(crate) const MODE_SERIAL: u32 = 2;
/// Mode value: parallel replace (dispatches shards across `perf/background` workers).
pub(crate) const MODE_PARALLEL: u32 = 3;

/// Cached `X4MP_SIM_STORE` mode (`UNREAD` until first query).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Pending step descriptor sealed in `freeze` and consumed in `apply`.
static PENDING: Cell<Option<PendingBatch>> = Cell::new(None);
/// Active step delta time in seconds, configured on the frame thread.
static STEP_DT: Cell<f32> = Cell::new(DEFAULT_DT);

/// Cumulative steps processed by `apply`.
static STAT_STEPS: AtomicU64 = AtomicU64::new(0);
/// Cumulative shots spawned at commit.
static STAT_SHOTS: AtomicU64 = AtomicU64::new(0);
/// Cumulative bullet hits applied at commit.
static STAT_HITS: AtomicU64 = AtomicU64::new(0);
/// Cumulative entity kills applied at commit.
static STAT_KILLS: AtomicU64 = AtomicU64::new(0);
/// Cumulative commands merged at commit.
static STAT_CMDS: AtomicU64 = AtomicU64::new(0);
/// Cumulative dropped commands due to capacity limits.
static STAT_DROPPED: AtomicU64 = AtomicU64::new(0);
/// Cumulative nanoseconds spent in `freeze`.
static STAT_FREEZE_NS: AtomicU64 = AtomicU64::new(0);
/// Cumulative nanoseconds spent in `apply`.
static STAT_APPLY_NS: AtomicU64 = AtomicU64::new(0);
/// Cumulative background span nanoseconds reported to `apply`.
static STAT_SPAN_NS: AtomicU64 = AtomicU64::new(0);
/// Cumulative background worker CPU nanoseconds reported to `apply`.
static STAT_CPU_NS: AtomicU64 = AtomicU64::new(0);
/// Cumulative verification mismatches observed in mode 1.
static STAT_VERIFY_MISMATCHES: AtomicU64 = AtomicU64::new(0);

/// Sealed work layout for one `perf/background` generation.
#[derive(Clone, Copy)]
struct PendingBatch {
    /// Simulation tick being stepped.
    tick: u64,
    /// Captured `X4MP_SIM_STORE` mode for this step.
    mode: u32,
    /// Frozen read bank index (`0` or `1`).
    read_idx: usize,
    /// Active entity count at freeze.
    entity_count: usize,
    /// Active weapon count at freeze.
    weapon_count: usize,
    /// Active bullet count at freeze.
    bullet_count: usize,
    /// End of movement segment (multiple of `SHARD_WIDTH`).
    move_end: usize,
    /// End of weapon segment (multiple of `SHARD_WIDTH`).
    weapon_end: usize,
    /// Total work items across movement, weapon, and bullet segments.
    total: usize,
    /// Step delta time in seconds.
    dt: f32,
}

/// Cell-backed SoA entity bank allowing safe concurrent disjoint worker writes without `unsafe`.
struct RuntimeEntityBank<const N: usize> {
    /// Active entity count.
    count: Cell<usize>,
    /// Authoritative runtime IDs.
    rid: Cell<[u64; N]>,
    /// Parent entity dense indices (`NO_SLOT` for roots).
    parent_idx: Cell<[u32; N]>,
    /// Containing sector IDs.
    sector_id: Cell<[u32; N]>,
    /// Per-entity `FLAG_*` bitmasks.
    flags: Cell<[u32; N]>,
    /// World-space positions `[x, y, z]`.
    pos: Cell<[[f64; 3]; N]>,
    /// World-space linear velocities `[vx, vy, vz]`.
    vel: Cell<[[f32; 3]; N]>,
    /// World-space linear accelerations `[ax, ay, az]`.
    accel: Cell<[[f32; 3]; N]>,
    /// Unit orientation quaternions `[x, y, z, w]`.
    rot: Cell<[[f32; 4]; N]>,
    /// Angular velocities `[wx, wy, wz]`.
    ang_vel: Cell<[[f32; 3]; N]>,
    /// Collision bounding radii.
    radius: Cell<[f32; N]>,
    /// Current hull points.
    hull: Cell<[f32; N]>,
    /// Maximum hull points.
    max_hull: Cell<[f32; N]>,
    /// Current shield points.
    shield: Cell<[f32; N]>,
    /// Maximum shield points.
    max_shield: Cell<[f32; N]>,
    /// Shield regeneration rates in points/s.
    shield_regen: Cell<[f32; N]>,
}

impl<const N: usize> RuntimeEntityBank<N> {
    /// Const-initialize an empty cell-backed entity bank in static BSS.
    const fn new() -> Self {
        Self {
            count: Cell::new(0),
            rid: Cell::new([0; N]),
            parent_idx: Cell::new([NO_SLOT; N]),
            sector_id: Cell::new([0; N]),
            flags: Cell::new([0; N]),
            pos: Cell::new([[0.0; 3]; N]),
            vel: Cell::new([[0.0; 3]; N]),
            accel: Cell::new([[0.0; 3]; N]),
            rot: Cell::new([IDENTITY_QUAT; N]),
            ang_vel: Cell::new([[0.0; 3]; N]),
            radius: Cell::new([0.0; N]),
            hull: Cell::new([0.0; N]),
            max_hull: Cell::new([0.0; N]),
            shield: Cell::new([0.0; N]),
            max_shield: Cell::new([0.0; N]),
            shield_regen: Cell::new([0.0; N]),
        }
    }

    /// Return `true` if slot `idx` is in bounds and alive.
    #[inline]
    fn is_alive(&self, idx: usize, count: usize) -> bool {
        idx < count && (self.flags.at(idx) & FLAG_ALIVE) != 0
    }

    /// Append one entity on the frame thread, returning its dense slot index.
    fn push(&self, desc: EntityInit) -> Option<u32> {
        let i = self.count.get();
        if i >= N {
            return None;
        }
        self.rid.set_at(i, desc.rid);
        self.parent_idx.set_at(i, desc.parent_idx);
        self.sector_id.set_at(i, desc.sector_id);
        self.flags.set_at(i, desc.flags);
        self.pos.set_at(i, desc.pos);
        self.vel.set_at(i, desc.vel);
        self.accel.set_at(i, desc.accel);
        self.rot.set_at(i, desc.rot);
        self.ang_vel.set_at(i, desc.ang_vel);
        self.radius.set_at(i, desc.radius);
        self.hull.set_at(i, desc.hull);
        self.max_hull.set_at(i, desc.max_hull);
        self.shield.set_at(i, desc.shield);
        self.max_shield.set_at(i, desc.max_shield);
        self.shield_regen.set_at(i, desc.shield_regen);
        self.count.set(i + 1);
        Some(i as u32)
    }

    /// Copy all fields of slot `i` from `src` into `self` at index `i`.
    #[inline]
    fn copy_slot_from(&self, src: &Self, i: usize) {
        self.rid.set_at(i, src.rid.at(i));
        self.parent_idx.set_at(i, src.parent_idx.at(i));
        self.sector_id.set_at(i, src.sector_id.at(i));
        self.flags.set_at(i, src.flags.at(i));
        self.pos.set_at(i, src.pos.at(i));
        self.vel.set_at(i, src.vel.at(i));
        self.accel.set_at(i, src.accel.at(i));
        self.rot.set_at(i, src.rot.at(i));
        self.ang_vel.set_at(i, src.ang_vel.at(i));
        self.radius.set_at(i, src.radius.at(i));
        self.hull.set_at(i, src.hull.at(i));
        self.max_hull.set_at(i, src.max_hull.at(i));
        self.shield.set_at(i, src.shield.at(i));
        self.max_shield.set_at(i, src.max_shield.at(i));
        self.shield_regen.set_at(i, src.shield_regen.at(i));
    }

    /// Reset active entity count on the frame thread.
    fn clear(&self) {
        self.count.set(0);
    }
}

/// Cell-backed SoA weapon bank for safe concurrent disjoint shard updates.
struct RuntimeWeaponBank<const W: usize> {
    /// Active weapon count.
    count: Cell<usize>,
    /// Weapon runtime IDs.
    weapon_rid: Cell<[u64; W]>,
    /// Owning entity dense indices.
    owner_idx: Cell<[u32; W]>,
    /// Target entity dense indices (`NO_SLOT` when none).
    target_idx: Cell<[u32; W]>,
    /// Owner-local mount offsets.
    local_offset: Cell<[[f32; 3]; W]>,
    /// World-space aim directions.
    aim_dir: Cell<[[f32; 3]; W]>,
    /// Remaining fire cooldowns.
    cooldown: Cell<[f32; W]>,
    /// Base fire intervals.
    fire_interval: Cell<[f32; W]>,
    /// Projectile muzzle speeds.
    proj_speed: Cell<[f32; W]>,
    /// Maximum weapon ranges.
    range: Cell<[f32; W]>,
    /// Projectile damage values.
    damage: Cell<[f32; W]>,
}

impl<const W: usize> RuntimeWeaponBank<W> {
    /// Const-initialize an empty cell-backed weapon bank in static BSS.
    const fn new() -> Self {
        Self {
            count: Cell::new(0),
            weapon_rid: Cell::new([0; W]),
            owner_idx: Cell::new([NO_SLOT; W]),
            target_idx: Cell::new([NO_SLOT; W]),
            local_offset: Cell::new([[0.0; 3]; W]),
            aim_dir: Cell::new([[0.0, 0.0, 1.0]; W]),
            cooldown: Cell::new([0.0; W]),
            fire_interval: Cell::new([0.0; W]),
            proj_speed: Cell::new([0.0; W]),
            range: Cell::new([0.0; W]),
            damage: Cell::new([0.0; W]),
        }
    }

    /// Append one weapon on the frame thread, returning its dense index.
    fn push(&self, desc: WeaponInit) -> Option<u32> {
        let i = self.count.get();
        if i >= W {
            return None;
        }
        self.weapon_rid.set_at(i, desc.weapon_rid);
        self.owner_idx.set_at(i, desc.owner_idx);
        self.target_idx.set_at(i, desc.target_idx);
        self.local_offset.set_at(i, desc.local_offset);
        self.aim_dir.set_at(i, desc.aim_dir);
        self.cooldown.set_at(i, desc.cooldown);
        self.fire_interval.set_at(i, desc.fire_interval);
        self.proj_speed.set_at(i, desc.proj_speed);
        self.range.set_at(i, desc.range);
        self.damage.set_at(i, desc.damage);
        self.count.set(i + 1);
        Some(i as u32)
    }

    /// Reset active weapon count on the frame thread.
    fn clear(&self) {
        self.count.set(0);
    }
}

/// Cell-backed SoA bullet pool for safe concurrent disjoint shard updates.
struct RuntimeBulletPool<const B: usize> {
    /// Active bullet slot count.
    count: Cell<usize>,
    /// Deterministic projectile IDs.
    bullet_rid: Cell<[u64; B]>,
    /// Shooter entity runtime IDs.
    shooter_rid: Cell<[u64; B]>,
    /// Containing sector IDs.
    sector_id: Cell<[u32; B]>,
    /// World-space positions.
    pos: Cell<[[f64; 3]; B]>,
    /// World-space velocities.
    vel: Cell<[[f32; 3]; B]>,
    /// Projectile impact damage values.
    damage: Cell<[f32; B]>,
    /// Remaining projectile lifetimes.
    ttl: Cell<[f32; B]>,
    /// Active flags (`1` active, `0` inactive).
    active: Cell<[u8; B]>,
}

impl<const B: usize> RuntimeBulletPool<B> {
    /// Const-initialize an empty cell-backed bullet pool in static BSS.
    const fn new() -> Self {
        Self {
            count: Cell::new(0),
            bullet_rid: Cell::new([0; B]),
            shooter_rid: Cell::new([0; B]),
            sector_id: Cell::new([0; B]),
            pos: Cell::new([[0.0; 3]; B]),
            vel: Cell::new([[0.0; 3]; B]),
            damage: Cell::new([0.0; B]),
            ttl: Cell::new([0.0; B]),
            active: Cell::new([0; B]),
        }
    }

    /// Append one active bullet on the frame thread, returning its dense index.
    fn push(&self, desc: BulletInit) -> Option<u32> {
        let i = self.count.get();
        if i >= B {
            return None;
        }
        self.bullet_rid.set_at(i, desc.bullet_rid);
        self.shooter_rid.set_at(i, desc.shooter_rid);
        self.sector_id.set_at(i, desc.sector_id);
        self.pos.set_at(i, desc.pos);
        self.vel.set_at(i, desc.vel);
        self.damage.set_at(i, desc.damage);
        self.ttl.set_at(i, desc.ttl);
        self.active.set_at(i, 1);
        self.count.set(i + 1);
        Some(i as u32)
    }

    /// Swap two bullet slots in-place on the frame thread.
    #[inline]
    fn swap_slots(&self, a: usize, b: usize) {
        let br = self.bullet_rid.at(a);
        self.bullet_rid.set_at(a, self.bullet_rid.at(b));
        self.bullet_rid.set_at(b, br);

        let sr = self.shooter_rid.at(a);
        self.shooter_rid.set_at(a, self.shooter_rid.at(b));
        self.shooter_rid.set_at(b, sr);

        let sc = self.sector_id.at(a);
        self.sector_id.set_at(a, self.sector_id.at(b));
        self.sector_id.set_at(b, sc);

        let p = self.pos.at(a);
        self.pos.set_at(a, self.pos.at(b));
        self.pos.set_at(b, p);

        let v = self.vel.at(a);
        self.vel.set_at(a, self.vel.at(b));
        self.vel.set_at(b, v);

        let d = self.damage.at(a);
        self.damage.set_at(a, self.damage.at(b));
        self.damage.set_at(b, d);

        let t = self.ttl.at(a);
        self.ttl.set_at(a, self.ttl.at(b));
        self.ttl.set_at(b, t);

        let act = self.active.at(a);
        self.active.set_at(a, self.active.at(b));
        self.active.set_at(b, act);
    }

    /// Restore max-heap invariant by `bullet_rid` on `0..end` starting at `root`.
    fn sift_down(&self, mut root: usize, end: usize) {
        loop {
            let left = root * 2 + 1;
            if left >= end {
                break;
            }
            let mut largest = root;
            if self.bullet_rid.at(largest) < self.bullet_rid.at(left) {
                largest = left;
            }
            let right = left + 1;
            if right < end && self.bullet_rid.at(largest) < self.bullet_rid.at(right) {
                largest = right;
            }
            if largest == root {
                break;
            }
            self.swap_slots(root, largest);
            root = largest;
        }
    }

    /// Compact inactive bullets and guarantee ascending `bullet_rid` order on the frame thread.
    fn compact(&self) -> usize {
        let old = self.count.get().min(B);
        let mut write = 0;
        let mut sorted = true;
        let mut prev_rid = 0u64;
        for read in 0..old {
            if self.active.at(read) == 0 {
                continue;
            }
            let rid = self.bullet_rid.at(read);
            if write > 0 && rid < prev_rid {
                sorted = false;
            }
            prev_rid = rid;
            if write != read {
                self.bullet_rid.set_at(write, rid);
                self.shooter_rid.set_at(write, self.shooter_rid.at(read));
                self.sector_id.set_at(write, self.sector_id.at(read));
                self.pos.set_at(write, self.pos.at(read));
                self.vel.set_at(write, self.vel.at(read));
                self.damage.set_at(write, self.damage.at(read));
                self.ttl.set_at(write, self.ttl.at(read));
                self.active.set_at(write, 1);
            }
            write += 1;
        }
        for i in write..old {
            self.active.set_at(i, 0);
            self.bullet_rid.set_at(i, 0);
        }
        if !sorted && write > 1 {
            for start in (0..write / 2).rev() {
                self.sift_down(start, write);
            }
            for end in (1..write).rev() {
                self.swap_slots(0, end);
                self.sift_down(0, end);
            }
        }
        self.count.set(write);
        old - write
    }

    /// Reset active bullet count on the frame thread.
    fn clear(&self) {
        self.count.set(0);
    }
}

/// Static runtime SimStore world backing `perf/background` hooks.
struct RuntimeWorld {
    /// Double-buffered entity banks (`banks[read_idx]` frozen, `banks[read_idx ^ 1]` destination).
    banks: [RuntimeEntityBank<RUNTIME_ENTITIES>; 2],
    /// Currently frozen read bank index (`0` or `1`).
    read_idx: Cell<usize>,
    /// Weapon SoA bank.
    weapons: RuntimeWeaponBank<RUNTIME_WEAPONS>,
    /// Active bullet SoA pool.
    bullets: RuntimeBulletPool<RUNTIME_BULLETS>,
    /// Frame-thread `rid -> dense_idx` directory.
    rid_map: Cell<[RidMap<RUNTIME_ENTITIES>; 1]>,
    /// Next sequential deterministic bullet ID assigned at commit.
    next_bullet_rid: Cell<u64>,
}

impl RuntimeWorld {
    /// Const-initialize the static runtime world.
    const fn new() -> Self {
        Self {
            banks: [RuntimeEntityBank::new(), RuntimeEntityBank::new()],
            read_idx: Cell::new(0),
            weapons: RuntimeWeaponBank::new(),
            bullets: RuntimeBulletPool::new(),
            rid_map: Cell::new([RidMap::new()]),
            next_bullet_rid: Cell::new(1),
        }
    }

    /// Clear all entities, weapons, bullets, and directory entries on the frame thread.
    fn clear(&self) {
        self.banks[0].clear();
        self.banks[1].clear();
        self.read_idx.set(0);
        self.weapons.clear();
        self.bullets.clear();
        self.rid_map.with_mut(|m| m[0].clear());
        self.next_bullet_rid.set(1);
    }
}

/// Process-wide static runtime SimStore (~2.1 MiB BSS).
static RUNTIME: RuntimeWorld = RuntimeWorld::new();
/// Flat per-shard command storage (`shard * SHARD_WIDTH .. (shard + 1) * SHARD_WIDTH`).
static CMD_POOL: Cell<[SimCmd; RUNTIME_CMD_CAP]> = Cell::new([SimCmd::EMPTY; RUNTIME_CMD_CAP]);
/// Number of commands written by each runtime command shard.
static CMD_LEN: [Cell<u32>; MAX_CMD_SHARDS] = [const { Cell::new(0) }; MAX_CMD_SHARDS];
/// Number of overflow commands dropped by each runtime command shard.
static CMD_DROPPED: [Cell<u32>; MAX_CMD_SHARDS] = [const { Cell::new(0) }; MAX_CMD_SHARDS];

/// Parse `X4MP_SIM_STORE` from length `k` and first byte `first` (`0..=3`, default `0`).
pub(crate) const fn mode_of(k: u32, first: u8) -> u32 {
    let digit = first.wrapping_sub(b'0');
    match k {
        1 if digit <= MODE_PARALLEL as u8 => digit as u32,
        _ => MODE_OFF,
    }
}

/// Return the cached `X4MP_SIM_STORE` mode, reading the environment variable on first call.
pub(crate) fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let k = super::switches::setting(SWITCH, &mut text);
            let parsed = mode_of(k, text[0]);
            MODE.store(parsed, Release);
            parsed
        }
        m => m,
    }
}

/// Return `true` when `X4MP_SIM_STORE` is enabled in any non-zero mode (1, 2, or 3).
pub(crate) fn active() -> bool {
    mode() != MODE_OFF
}

/// Override the SimStore mode between steps (clamped to `0..=3`).
pub(crate) fn set_mode(value: u32) {
    MODE.store(value.min(MODE_PARALLEL), Release);
}

/// Set the step duration in seconds used by runtime `freeze`/`run`/`apply` passes.
pub(crate) fn set_step_dt(dt: f32) {
    if dt > 0.0 && dt.is_finite() {
        STEP_DT.set(dt);
    }
}

/// Spawn an entity into the static runtime store on the frame thread.
pub(crate) fn spawn_runtime_entity(desc: EntityInit) -> Option<u32> {
    let read_i = RUNTIME.read_idx.get();
    let write_i = read_i ^ 1;
    let idx = RUNTIME.banks[read_i].push(desc)?;
    let _ = RUNTIME.banks[write_i].push(desc)?;
    RUNTIME.rid_map.with_mut(|m| {
        let _ = m[0].insert(desc.rid, idx);
    });
    Some(idx)
}

/// Add a weapon into the static runtime store on the frame thread.
pub(crate) fn add_runtime_weapon(desc: WeaponInit) -> Option<u32> {
    RUNTIME.weapons.push(desc)
}

/// Round `count` up to the next multiple of `SHARD_WIDTH`.
#[inline]
const fn pad_shard(count: usize) -> usize {
    count.div_ceil(SHARD_WIDTH) * SHARD_WIDTH
}

/// Push one command into runtime command shard `shard_idx`'s disjoint `CMD_POOL` slice.
#[inline]
fn push_runtime_cmd(shard_idx: usize, cmd: SimCmd) {
    if shard_idx >= MAX_CMD_SHARDS {
        return;
    }
    let used = CMD_LEN[shard_idx].get() as usize;
    if used >= SHARD_WIDTH {
        CMD_DROPPED[shard_idx].set(CMD_DROPPED[shard_idx].get().saturating_add(1));
        return;
    }
    CMD_POOL.set_at(shard_idx * SHARD_WIDTH + used, cmd);
    CMD_LEN[shard_idx].set((used + 1) as u32);
}

/// Execute one runtime movement shard `[first..end)` from `Bank[read_idx]` into `Bank[write_idx]`.
fn run_runtime_movement(batch: PendingBatch, first: usize, end: usize) {
    let prev = &RUNTIME.banks[batch.read_idx];
    let next = &RUNTIME.banks[batch.read_idx ^ 1];
    let limit = end.min(batch.entity_count);
    for i in first..limit {
        next.copy_slot_from(prev, i);
        let p_idx = prev.parent_idx.at(i);
        let parent_delta = if p_idx != NO_SLOT && prev.is_alive(p_idx as usize, batch.entity_count) {
            let p = p_idx as usize;
            parent_displacement(prev.vel.at(p), prev.accel.at(p), batch.dt)
        } else {
            [0.0; 3]
        };
        let out = integrate_entity(
            EntityMotionIn {
                flags: prev.flags.at(i),
                pos: prev.pos.at(i),
                vel: prev.vel.at(i),
                accel: prev.accel.at(i),
                rot: prev.rot.at(i),
                ang_vel: prev.ang_vel.at(i),
                shield: prev.shield.at(i),
                max_shield: prev.max_shield.at(i),
                shield_regen: prev.shield_regen.at(i),
                parent_delta,
            },
            batch.dt,
        );
        next.flags.set_at(i, out.flags);
        next.pos.set_at(i, out.pos);
        next.vel.set_at(i, out.vel);
        next.rot.set_at(i, out.rot);
        next.shield.set_at(i, out.shield);
    }
}

/// Execute one runtime weapon shard `[start..end)` reading frozen `Bank[read_idx]`.
fn run_runtime_weapons(batch: PendingBatch, start: usize, end: usize, shard_idx: usize) {
    let prev = &RUNTIME.banks[batch.read_idx];
    let weapons = &RUNTIME.weapons;
    let limit = end.min(batch.weapon_count);
    for w in start..limit {
        let owner_u32 = weapons.owner_idx.at(w);
        let owner = owner_u32 as usize;
        if owner_u32 == NO_SLOT || !prev.is_alive(owner, batch.entity_count) {
            continue;
        }
        let target_u32 = weapons.target_idx.at(w);
        let target = target_u32 as usize;
        if target_u32 == NO_SLOT
            || !prev.is_alive(target, batch.entity_count)
            || (prev.flags.at(target) & FLAG_TARGETABLE) == 0
            || prev.sector_id.at(target) != prev.sector_id.at(owner)
        {
            weapons.cooldown.set_at(w, (weapons.cooldown.at(w) - batch.dt).max(0.0));
            continue;
        }
        let out = eval_weapon(
            WeaponEvalIn {
                weapon_rid: weapons.weapon_rid.at(w),
                owner_rid: prev.rid.at(owner),
                sector_id: prev.sector_id.at(owner),
                owner_pos: prev.pos.at(owner),
                owner_rot: prev.rot.at(owner),
                target_pos: prev.pos.at(target),
                target_vel: prev.vel.at(target),
                local_offset: weapons.local_offset.at(w),
                aim_dir: weapons.aim_dir.at(w),
                cooldown: weapons.cooldown.at(w),
                fire_interval: weapons.fire_interval.at(w),
                proj_speed: weapons.proj_speed.at(w),
                range: weapons.range.at(w),
                damage: weapons.damage.at(w),
            },
            batch.tick,
            batch.dt,
        );
        weapons.aim_dir.set_at(w, out.aim_dir);
        weapons.cooldown.set_at(w, out.cooldown);
        if let Some(cmd) = out.fire_cmd {
            push_runtime_cmd(shard_idx, cmd);
        }
    }
}

/// Execute one runtime bullet shard `[start..end)` reading frozen `Bank[read_idx]`.
fn run_runtime_bullets(batch: PendingBatch, start: usize, end: usize, shard_idx: usize) {
    let prev = &RUNTIME.banks[batch.read_idx];
    let bullets = &RUNTIME.bullets;
    let limit = end.min(batch.bullet_count);
    let dt64 = f64::from(batch.dt);
    let entities = batch.entity_count;

    for b in start..limit {
        if bullets.active.at(b) == 0 {
            continue;
        }
        let p0 = bullets.pos.at(b);
        let vel = bullets.vel.at(b);
        let dp = [f64::from(vel[0]) * dt64, f64::from(vel[1]) * dt64, f64::from(vel[2]) * dt64];
        let sector = bullets.sector_id.at(b);
        let shooter_rid = bullets.shooter_rid.at(b);
        let bullet_rid = bullets.bullet_rid.at(b);

        let mut best_t = f64::INFINITY;
        let mut best_rid = u64::MAX;
        let mut best_idx = NO_SLOT;

        for j in 0..entities {
            if (prev.flags.at(j) & FLAG_ALIVE) == 0 || prev.sector_id.at(j) != sector {
                continue;
            }
            let target_rid = prev.rid.at(j);
            if target_rid == shooter_rid {
                continue;
            }
            if let Some(t) = swept_segment_sphere(p0, dp, prev.pos.at(j), prev.radius.at(j))
                && (t < best_t || (t == best_t && target_rid < best_rid))
            {
                best_t = t;
                best_rid = target_rid;
                best_idx = j as u32;
            }
        }

        if best_idx != NO_SLOT {
            bullets.pos.set_at(b, [p0[0] + dp[0] * best_t, p0[1] + dp[1] * best_t, p0[2] + dp[2] * best_t]);
            bullets.ttl.set_at(b, 0.0);
            bullets.active.set_at(b, 0);
            push_runtime_cmd(
                shard_idx,
                SimCmd {
                    source_rid: bullet_rid,
                    local_seq: 0,
                    kind: SimCmdKind::BulletHit {
                        bullet_idx: b as u32,
                        bullet_rid,
                        shooter_rid,
                        target_idx: best_idx,
                        target_rid: best_rid,
                        damage: bullets.damage.at(b),
                        hit_t: best_t as f32,
                    },
                },
            );
        } else {
            bullets.pos.set_at(b, [p0[0] + dp[0], p0[1] + dp[1], p0[2] + dp[2]]);
            let ttl = bullets.ttl.at(b) - batch.dt;
            bullets.ttl.set_at(b, ttl);
            if ttl <= 0.0 {
                bullets.active.set_at(b, 0);
            }
        }
    }
}

/// Dispatch one chunk `[first..end)` to its owning movement, weapon, or bullet segment.
fn run_slice(batch: PendingBatch, first: usize, end: usize) {
    if first >= end || first >= batch.total {
        return;
    }
    if first < batch.move_end {
        run_runtime_movement(batch, first, end.min(batch.move_end));
    } else if first < batch.weapon_end {
        let local_first = first - batch.move_end;
        let local_end = end.min(batch.weapon_end) - batch.move_end;
        let shard_idx = local_first / SHARD_WIDTH;
        run_runtime_weapons(batch, local_first, local_end, shard_idx);
    } else {
        let weapon_shards = (batch.weapon_end - batch.move_end) / SHARD_WIDTH;
        let local_first = first - batch.weapon_end;
        let local_end = end.min(batch.total) - batch.weapon_end;
        let shard_idx = weapon_shards + local_first / SHARD_WIDTH;
        run_runtime_bullets(batch, local_first, local_end, shard_idx);
    }
}

/// `perf/background::Source::freeze`: seal frozen `Bank[read_idx]` and return parallel item count.
pub(crate) fn freeze(tick: u64) -> usize {
    let start = os::now_ns();
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    let read_idx = RUNTIME.read_idx.get();
    let entity_count = RUNTIME.banks[read_idx].count.get().min(RUNTIME_ENTITIES);
    let weapon_count = RUNTIME.weapons.count.get().min(RUNTIME_WEAPONS);
    let bullet_count = RUNTIME.bullets.count.get().min(RUNTIME_BULLETS);
    RUNTIME.banks[read_idx ^ 1].count.set(entity_count);

    let move_end = pad_shard(entity_count);
    let weapon_end = move_end + pad_shard(weapon_count);
    let total = weapon_end + pad_shard(bullet_count);
    let cmd_shards = ((total - move_end) / SHARD_WIDTH).min(MAX_CMD_SHARDS);
    for s in 0..cmd_shards {
        CMD_LEN[s].set(0);
        CMD_DROPPED[s].set(0);
    }

    PENDING.set(Some(PendingBatch {
        tick,
        mode: m,
        read_idx,
        entity_count,
        weapon_count,
        bullet_count,
        move_end,
        weapon_end,
        total,
        dt: STEP_DT.get(),
    }));
    STAT_FREEZE_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
    if m == MODE_SERIAL { 0 } else { total }
}

/// `perf/background::Source::run`: execute one disjoint chunk `[first..end)` on a worker thread.
pub(crate) fn run(first: usize, end: usize) {
    if let Some(batch) = PENDING.get() {
        run_slice(batch, first, end);
    }
}

/// Resolve a runtime target dense index on the frame thread with `rid_map` fallback.
#[inline]
fn resolve_runtime_target(
    bank: &RuntimeEntityBank<RUNTIME_ENTITIES>,
    count: usize,
    target_idx: u32,
    target_rid: u64,
) -> Option<usize> {
    let idx = target_idx as usize;
    if target_idx != NO_SLOT && idx < count && bank.rid.at(idx) == target_rid {
        return Some(idx);
    }
    let mapped = RUNTIME.rid_map.with_mut(|m| m[0].get(target_rid))? as usize;
    (mapped < count && bank.rid.at(mapped) == target_rid).then_some(mapped)
}

/// `perf/background::Source::apply`: join, canonically sort commands, commit, compact, and flip banks.
pub(crate) fn apply(_tick: u64, span_ns: u64, cpu_ns: u64) {
    let Some(batch) = PENDING.get() else {
        return;
    };
    PENDING.set(None);
    let start = os::now_ns();

    if batch.mode == MODE_SERIAL {
        let mut first = 0;
        while first < batch.total {
            run_slice(batch, first, (first + SHARD_WIDTH).min(batch.total));
            first += SHARD_WIDTH;
        }
    }

    let cmd_shards = ((batch.total - batch.move_end) / SHARD_WIDTH).min(MAX_CMD_SHARDS);
    let mut dropped = 0u64;
    let total_cmds = CMD_POOL.with_mut(|pool| {
        let mut write = 0usize;
        for s in 0..cmd_shards {
            dropped += u64::from(CMD_DROPPED[s].get());
            let len = (CMD_LEN[s].get() as usize).min(SHARD_WIDTH);
            let base = s * SHARD_WIDTH;
            for k in 0..len {
                if write != base + k {
                    pool[write] = pool[base + k];
                }
                write += 1;
            }
        }
        sort_commands(&mut pool[..write]);
        write
    });

    let write_i = batch.read_idx ^ 1;
    let next_bank = &RUNTIME.banks[write_i];
    let mut shots = 0u64;
    let mut hits = 0u64;
    let mut kills = 0u64;

    if batch.mode == MODE_VERIFY {
        let mut mismatches = 0u64;
        CMD_POOL.with_mut(|pool| {
            for k in 1..total_cmds {
                if commit::cmd_less(&pool[k], &pool[k - 1]) {
                    mismatches += 1;
                }
            }
        });
        if mismatches != 0 {
            STAT_VERIFY_MISMATCHES.fetch_add(mismatches, Relaxed);
        }
    } else {
        CMD_POOL.with_mut(|pool| {
            for &cmd in &pool[..total_cmds] {
                match cmd.kind {
                    SimCmdKind::None => {}
                    SimCmdKind::FireBullet { shooter_rid, sector_id, pos, vel, damage, ttl } => {
                        let rid = RUNTIME.next_bullet_rid.get();
                        RUNTIME.next_bullet_rid.set(rid.wrapping_add(1).max(1));
                        let pushed = RUNTIME.bullets.push(BulletInit {
                            bullet_rid: rid,
                            shooter_rid,
                            sector_id,
                            pos,
                            vel,
                            damage,
                            ttl,
                        });
                        if pushed.is_some() {
                            shots += 1;
                        } else {
                            dropped += 1;
                        }
                    }
                    SimCmdKind::BulletHit { target_idx, target_rid, damage, .. } => {
                        let Some(idx) =
                            resolve_runtime_target(next_bank, batch.entity_count, target_idx, target_rid)
                        else {
                            continue;
                        };
                        if !next_bank.is_alive(idx, batch.entity_count) {
                            continue;
                        }
                        hits += 1;
                        let mut hull = next_bank.hull.at(idx);
                        let mut shield = next_bank.shield.at(idx);
                        let mut flags = next_bank.flags.at(idx);
                        let killed = apply_damage(&mut hull, &mut shield, &mut flags, damage);
                        next_bank.hull.set_at(idx, hull);
                        next_bank.shield.set_at(idx, shield);
                        next_bank.flags.set_at(idx, flags);
                        if killed {
                            kills += 1;
                        }
                    }
                    SimCmdKind::KillEntity { target_idx, target_rid, .. } => {
                        let Some(idx) =
                            resolve_runtime_target(next_bank, batch.entity_count, target_idx, target_rid)
                        else {
                            continue;
                        };
                        if next_bank.is_alive(idx, batch.entity_count) {
                            next_bank.hull.set_at(idx, 0.0);
                            next_bank.shield.set_at(idx, 0.0);
                            next_bank.flags.set_at(idx, (next_bank.flags.at(idx) & !FLAG_ALIVE) | FLAG_DIRTY);
                            kills += 1;
                        }
                    }
                }
            }
        });
        let _ = RUNTIME.bullets.compact();
        RUNTIME.read_idx.set(write_i);
    }

    STAT_STEPS.fetch_add(1, Relaxed);
    STAT_SHOTS.fetch_add(shots, Relaxed);
    STAT_HITS.fetch_add(hits, Relaxed);
    STAT_KILLS.fetch_add(kills, Relaxed);
    STAT_CMDS.fetch_add(total_cmds as u64, Relaxed);
    STAT_DROPPED.fetch_add(dropped, Relaxed);
    STAT_SPAN_NS.fetch_add(span_ns, Relaxed);
    STAT_CPU_NS.fetch_add(cpu_ns, Relaxed);
    STAT_APPLY_NS.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
}

/// Execute one live step-boundary tick on `LiveSimBridge` when `X4MP_SIM_STORE=1|2|3`; no-op when off.
pub(crate) fn on_step(tick: u64, dt_us: u32) -> u32 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    let Some(outcome) = live_bridge::step_live_runtime(tick, dt_us, m) else {
        return 0;
    };
    STAT_STEPS.fetch_add(1, Relaxed);
    STAT_SHOTS.fetch_add(u64::from(outcome.commit.bullets_spawned), Relaxed);
    STAT_HITS.fetch_add(u64::from(outcome.commit.hits_applied), Relaxed);
    STAT_KILLS.fetch_add(u64::from(outcome.commit.kills), Relaxed);
    STAT_CMDS.fetch_add(outcome.commit.commands as u64, Relaxed);
    STAT_DROPPED.fetch_add(u64::from(outcome.commit.dropped), Relaxed);
    if outcome.verify.diffs != 0 {
        STAT_VERIFY_MISMATCHES.fetch_add(outcome.verify.diffs, Relaxed);
    }
    1
}

/// Return total steps recorded across `apply` and live `on_step` ticks.
pub(crate) fn steps_recorded() -> u64 {
    STAT_STEPS.load(Relaxed)
}

/// Write `sim_*` status counters into `row` once `X4MP_SIM_STORE` has been read.
pub(crate) fn fields(row: &mut Row<'_>) {
    let m = MODE.load(Relaxed);
    if m == UNREAD {
        return;
    }
    let read_i = RUNTIME.read_idx.get();
    let (live_e, live_w, live_b) = live_bridge::live_counts();
    row.uint("sim_mode", m);
    row.u64("sim_steps", STAT_STEPS.load(Relaxed));
    row.u64("sim_entities", (RUNTIME.banks[read_i].count.get() as u64).max(live_e));
    row.u64("sim_weapons", (RUNTIME.weapons.count.get() as u64).max(live_w));
    row.u64("sim_bullets", (RUNTIME.bullets.count.get() as u64).max(live_b));
    row.u64("sim_shots", STAT_SHOTS.load(Relaxed));
    row.u64("sim_hits", STAT_HITS.load(Relaxed));
    row.u64("sim_kills", STAT_KILLS.load(Relaxed));
    row.u64("sim_cmds", STAT_CMDS.load(Relaxed));
    row.u64("sim_dropped", STAT_DROPPED.load(Relaxed));
    row.u64("sim_freeze_ns", STAT_FREEZE_NS.load(Relaxed));
    row.u64("sim_apply_ns", STAT_APPLY_NS.load(Relaxed));
    row.u64("sim_span_ns", STAT_SPAN_NS.load(Relaxed));
    row.u64("sim_cpu_ns", STAT_CPU_NS.load(Relaxed));
    row.u64("sim_verify_mismatches", STAT_VERIFY_MISMATCHES.load(Relaxed));
    live_bridge::fields(row);
}

/// Reset pending state and clear runtime banks on session teardown; always returns `true`.
pub(crate) fn restore() -> bool {
    PENDING.set(None);
    RUNTIME.clear();
    live_bridge::reset_live_runtime();
    true
}

/// Step a standalone `WorldState` across `shard_count` deterministic shards (forward or reversed order).
pub(crate) fn step_world_sharded<
    const E: usize,
    const W: usize,
    const B: usize,
    const CAP: usize,
    const MAX_SHARDS: usize,
>(
    world: &mut WorldState<E, W, B>,
    dt: f32,
    shard_count: usize,
    reverse: bool,
    scratch: &mut [SimCmd],
) -> CommitStats {
    let shards = shard_count.clamp(1, MAX_SHARDS);
    let tick = world.tick;
    world.sync_write_count();

    {
        let (prev, next) = world.split_banks_mut();
        let n = prev.count;
        let width = n.div_ceil(shards);
        for s in 0..shards {
            let idx = if reverse { shards - 1 - s } else { s };
            let start = (idx * width).min(n);
            let end = ((idx + 1) * width).min(n);
            step_movement_shard(prev, next, start, end, dt);
        }
    }

    let mut bufs = [CmdBuf::<CAP>::new(); MAX_SHARDS];
    {
        let (prev, weapons, bullets) = world.split_for_combat();
        let wn = weapons.count;
        let w_width = wn.div_ceil(shards);
        for (s, buf) in bufs.iter_mut().enumerate().take(shards) {
            let idx = if reverse { shards - 1 - s } else { s };
            let start = (idx * w_width).min(wn);
            let end = ((idx + 1) * w_width).min(wn);
            step_weapons_shard(prev, weapons, start, end, tick, dt, buf);
        }

        let bn = bullets.count;
        let b_width = bn.div_ceil(shards);
        for (s, buf) in bufs.iter_mut().enumerate().take(shards) {
            let idx = if reverse { shards - 1 - s } else { s };
            let start = (idx * b_width).min(bn);
            let end = ((idx + 1) * b_width).min(bn);
            step_bullets_shard(prev, bullets, start, end, dt, buf);
        }
    }

    let stats = commit_shards(world, &bufs[..shards], scratch, None);
    world.flip();
    stats
}
