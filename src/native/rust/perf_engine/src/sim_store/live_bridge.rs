//! Live X4 step-boundary adapter for `SimStore` (`X4MP_SIM_STORE=1` verify, `=2`/`=3` active).
//! Bridges `Positional`/`Weapon`/`Bullet` frames into `WorldState[2]` with AVX2 non-FMA SoA kernels and RID-ordered writeback.
//!
//! ## Next Per-Entity X4 9.00 Pointer-Offset Table (In-Place Detour Roadmap)
//! Once `X4MP_SIM_STORE=1` confirms 0-bit divergence (`sim_v_diffs == 0`) in live play, in-place
//! replacement of X4's per-entity ticks hooks three vtable slot-674 entries and reads/writes:
//!
//! | X4 Class / Entry (9.00 RVA) | Verified / Audited Offsets (`x4/data/*.facts`) | Remaining Fields to Blind-Read Before Swap |
//! |---|---|---|
//! | `U::Positional::Move` (`0x748120`, vtable `0x2b30a08`) | `Component::vtable` `+0x00`, `runtime_id` `+0x08` (`u64`), `parent` `+0x70`, `in_universe` `+0xd1` (`u8`), `attention` `+0x1ec` (`i32`), `movement_controller` `+0x200`, `animations` `+0x208` | `local_pos` / `local_rot` transform block (`GetLocalTransform` `0x7461c0` / `SetLocalTransform` `0x746980`, slot 648), linear/angular velocity (`movement_controller` `+0x200`), `Destructible` hull & `ShieldRechargeSource` (`0x790950`/`0x790990`/`0x7909b0`) |
//! | `U::Weapon::Move` (`0x8132d0`, vtable `0x2b68278`, slot 674 `0x2b69788`) | `Component::runtime_id` `+0x08`, `parent` `+0x70`, `Weapon::flags` `+0x30c` (`[u8; 3]`), `is_firing` `+0x30d` (`u8`), `last_shot_time` `+0x310` (`f64`), `shoot_controller` `+0x318`, `magazine` `+0x350` (`u32`), `next_mode_update` `+0x360` (`f64`), slot 985 frame `0x81c960`, slot 989 range, slot 998 `make_shot` `0x8185b0` | `ShootController` target `Component*`/trigger (`ShootDecision` `0x816d20`, `LeadOnTarget` `0x815330`), weapon macro fire interval / muzzle speed / damage (`GetDamage` `0xf1140`), muzzle local offset (`GetLaunchTransform` `0x81cb80`) |
//! | `U::Bullet::UpdateFlight` (`0xd4f240`, `Bullet::Move` `0xd4f090`, vtable `0x2c42ac8`, slot 674 `0x2c43fd8`) | `Component::runtime_id` `+0x08`, `parent` `+0x70`, `Bullet::position` `+0x150`, `last_test_time` `+0x268` (`f64`), `next_test_time` `+0x270` (`f64`), `start_time` `+0x278` (`f64`), `hits` `+0x280` (`u32`), `source_weapon` `+0x2a0`, `Bullet::size` `0x330`, `BulletDefaults::hit_limit` `+0x354`, `is_beam` `+0x4a0` | `Bullet::velocity` (`[f32; 3]` fed to `CastRayClosest` at `0xd4fc61`), remaining lifetime/TTL vs `now - start_time`, projectile damage & shooter `runtime_id` resolved via `source_weapon` `+0x2a0` |

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, math, os};

use super::bank::{
    BulletInit, EntityBank, EntityInit, FLAG_ALIVE, FLAG_DIRTY, FLAG_SHIP, FLAG_TARGETABLE,
    FLAG_ZONE_CROSSED, IDENTITY_QUAT, NO_SLOT, WeaponInit, WorldState,
};
use super::combat::{step_weapons_shard, swept_segment_sphere};
use super::commit::{CmdBuf, CommitStats, SimCmd, SimCmdKind, commit_shards};
use super::movement::{SECTOR_HALF_EXTENT, integrate_quat, parent_displacement};
use super::simd;
use super::{DEFAULT_DT, MODE_OFF, MODE_PARALLEL, MODE_SERIAL, MODE_VERIFY};

/// Runtime static live-bridge ship capacity (`LiveSimBridge` in `.bss`).
const LIVE_E: usize = 64;
/// Runtime static live-bridge weapon capacity.
const LIVE_W: usize = 64;
/// Runtime static live-bridge bullet capacity.
const LIVE_B: usize = 128;
/// Runtime static live-bridge per-shard command capacity.
const LIVE_CAP: usize = 64;
/// Runtime static live-bridge maximum worker shard count.
const LIVE_SHARDS: usize = 4;
/// Sentinel tick value indicating no live tick has been stepped yet.
const NO_TICK: u64 = u64::MAX;

/// Cumulative ships and bullets checked in `X4MP_SIM_STORE=1` verify mode.
static STAT_V_CHECKED: AtomicU64 = AtomicU64::new(0);
/// Cumulative ships and bullets with >=1-bit divergence against X4 in verify mode.
static STAT_V_DIFFS: AtomicU64 = AtomicU64::new(0);
/// Cumulative ship writeback deltas exported in active mode.
static STAT_WB_SHIPS: AtomicU64 = AtomicU64::new(0);
/// Cumulative bullet writeback deltas exported in active mode.
static STAT_WB_BULLETS: AtomicU64 = AtomicU64::new(0);
/// Most recent step duration in microseconds.
static STAT_STEP_US: AtomicU64 = AtomicU64::new(0);
/// Latest active live-bridge entity count (atomic for safe UI status-row reads).
static STAT_LIVE_ENTITIES: AtomicU64 = AtomicU64::new(0);
/// Latest active live-bridge weapon count (atomic for safe UI status-row reads).
static STAT_LIVE_WEAPONS: AtomicU64 = AtomicU64::new(0);
/// Latest active live-bridge bullet count (atomic for safe UI status-row reads).
static STAT_LIVE_BULLETS: AtomicU64 = AtomicU64::new(0);

/// Pre-step ship/entity snapshot ingested from X4 `Positional`/`Object`/`Controllable` before step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShipFrame {
    /// Authoritative X4 `Component::RUNTIME_ID` (`+0x8`).
    pub(crate) rid: u64,
    /// Parent entity runtime ID (`0` for root entities).
    pub(crate) parent_rid: u64,
    /// Containing sector identifier.
    pub(crate) sector_id: u32,
    /// Entity `FLAG_*` state bitmask.
    pub(crate) flags: u32,
    /// World-space position `[x, y, z]`.
    pub(crate) pos: [f64; 3],
    /// World-space linear velocity `[vx, vy, vz]`.
    pub(crate) vel: [f32; 3],
    /// World-space linear acceleration `[ax, ay, az]`.
    pub(crate) accel: [f32; 3],
    /// Unit orientation quaternion `[x, y, z, w]`.
    pub(crate) rot: [f32; 4],
    /// Angular velocity `[wx, wy, wz]` in rad/s.
    pub(crate) ang_vel: [f32; 3],
    /// Collision bounding sphere radius.
    pub(crate) radius: f32,
    /// Current hull points.
    pub(crate) hull: f32,
    /// Maximum hull points.
    pub(crate) max_hull: f32,
    /// Current shield points.
    pub(crate) shield: f32,
    /// Maximum shield points.
    pub(crate) max_shield: f32,
    /// Shield regeneration rate in points/s.
    pub(crate) shield_regen: f32,
}

impl ShipFrame {
    /// Empty placeholder for fixed-array staging initialization.
    pub(crate) const EMPTY: Self = Self {
        rid: 0,
        parent_rid: 0,
        sector_id: 0,
        flags: 0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        accel: [0.0; 3],
        rot: IDENTITY_QUAT,
        ang_vel: [0.0; 3],
        radius: 0.0,
        hull: 0.0,
        max_hull: 0.0,
        shield: 0.0,
        max_shield: 0.0,
        shield_regen: 0.0,
    };
}

/// Pre-step weapon snapshot ingested from X4 `U::Weapon` (`+0x30c` flags, `+0x310` last shot time).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WeaponFrame {
    /// Authoritative weapon runtime ID.
    pub(crate) weapon_rid: u64,
    /// Owning ship/station runtime ID.
    pub(crate) owner_rid: u64,
    /// Current target entity runtime ID (`0` when untargeted).
    pub(crate) target_rid: u64,
    /// Hardpoint offset in owner-local coordinates.
    pub(crate) local_offset: [f32; 3],
    /// Current world-space aim direction.
    pub(crate) aim_dir: [f32; 3],
    /// Remaining fire cooldown in seconds.
    pub(crate) cooldown: f32,
    /// Minimum time between shots in seconds.
    pub(crate) fire_interval: f32,
    /// Projectile muzzle speed in m/s.
    pub(crate) proj_speed: f32,
    /// Maximum effective weapon range in meters.
    pub(crate) range: f32,
    /// Impact damage per projectile.
    pub(crate) damage: f32,
}

impl WeaponFrame {
    /// Empty placeholder for fixed-array staging initialization.
    pub(crate) const EMPTY: Self = Self {
        weapon_rid: 0,
        owner_rid: 0,
        target_rid: 0,
        local_offset: [0.0; 3],
        aim_dir: [0.0, 0.0, 1.0],
        cooldown: 0.0,
        fire_interval: 0.0,
        proj_speed: 0.0,
        range: 0.0,
        damage: 0.0,
    };
}

/// Pre-step projectile snapshot ingested from X4 `U::Bullet` (`+0x150` position, `+0x2a0` source weapon).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BulletFrame {
    /// Deterministic projectile runtime ID.
    pub(crate) bullet_rid: u64,
    /// Runtime ID of the firing entity.
    pub(crate) shooter_rid: u64,
    /// Sector containing the projectile.
    pub(crate) sector_id: u32,
    /// World-space projectile position `[x, y, z]`.
    pub(crate) pos: [f64; 3],
    /// World-space projectile velocity `[vx, vy, vz]`.
    pub(crate) vel: [f32; 3],
    /// Impact damage carried by the projectile.
    pub(crate) damage: f32,
    /// Remaining lifetime in seconds.
    pub(crate) ttl: f32,
}

impl BulletFrame {
    /// Empty placeholder for fixed-array staging initialization.
    pub(crate) const EMPTY: Self = Self {
        bullet_rid: 0,
        shooter_rid: 0,
        sector_id: 0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        damage: 0.0,
        ttl: 0.0,
    };
}

/// Live post-step ship transform captured from X4 for `X4MP_SIM_STORE=1` shadow verification.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct X4PostStepShip {
    /// Authoritative entity runtime ID.
    pub(crate) rid: u64,
    /// X4 post-step world position `[x, y, z]`.
    pub(crate) pos: [f64; 3],
    /// X4 post-step linear velocity `[vx, vy, vz]`.
    pub(crate) vel: [f32; 3],
    /// X4 post-step unit quaternion `[x, y, z, w]`.
    pub(crate) rot: [f32; 4],
    /// X4 post-step hull points.
    pub(crate) hull: f32,
    /// X4 post-step shield points.
    pub(crate) shield: f32,
    /// X4 post-step state flags.
    pub(crate) flags: u32,
}

impl X4PostStepShip {
    /// Empty placeholder for fixed-array staging initialization.
    pub(crate) const EMPTY: Self =
        Self { rid: 0, pos: [0.0; 3], vel: [0.0; 3], rot: IDENTITY_QUAT, hull: 0.0, shield: 0.0, flags: 0 };
}

/// Live post-step bullet transform captured from X4 for `X4MP_SIM_STORE=1` shadow verification.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct X4PostStepBullet {
    /// Authoritative projectile runtime ID.
    pub(crate) bullet_rid: u64,
    /// X4 post-step projectile position `[x, y, z]`.
    pub(crate) pos: [f64; 3],
    /// X4 post-step projectile velocity `[vx, vy, vz]`.
    pub(crate) vel: [f32; 3],
    /// X4 post-step remaining lifetime in seconds.
    pub(crate) ttl: f32,
    /// Active flag (`1` active, `0` expired/hit).
    pub(crate) active: u8,
}

impl X4PostStepBullet {
    /// Empty placeholder for fixed-array staging initialization.
    pub(crate) const EMPTY: Self = Self { bullet_rid: 0, pos: [0.0; 3], vel: [0.0; 3], ttl: 0.0, active: 0 };
}

/// Canonical ascending-RID ship writeback delta exported to X4 in active mode.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShipWriteback {
    /// Authoritative entity runtime ID.
    pub(crate) rid: u64,
    /// Sector containing the entity.
    pub(crate) sector_id: u32,
    /// Updated entity `FLAG_*` bitmask.
    pub(crate) flags: u32,
    /// Updated world-space position `[x, y, z]`.
    pub(crate) pos: [f64; 3],
    /// Updated world-space linear velocity `[vx, vy, vz]`.
    pub(crate) vel: [f32; 3],
    /// Updated unit quaternion `[x, y, z, w]`.
    pub(crate) rot: [f32; 4],
    /// Updated hull points.
    pub(crate) hull: f32,
    /// Updated shield points.
    pub(crate) shield: f32,
}

impl ShipWriteback {
    /// Empty placeholder for fixed-array writeback initialization.
    pub(crate) const EMPTY: Self = Self {
        rid: 0,
        sector_id: 0,
        flags: 0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        rot: IDENTITY_QUAT,
        hull: 0.0,
        shield: 0.0,
    };
}

impl PartialEq for ShipWriteback {
    /// Exact bit-level writeback equality across all float and integer fields.
    fn eq(&self, other: &Self) -> bool {
        self.rid == other.rid
            && self.sector_id == other.sector_id
            && self.flags == other.flags
            && self.pos[0].to_bits() == other.pos[0].to_bits()
            && self.pos[1].to_bits() == other.pos[1].to_bits()
            && self.pos[2].to_bits() == other.pos[2].to_bits()
            && self.vel[0].to_bits() == other.vel[0].to_bits()
            && self.vel[1].to_bits() == other.vel[1].to_bits()
            && self.vel[2].to_bits() == other.vel[2].to_bits()
            && self.rot[0].to_bits() == other.rot[0].to_bits()
            && self.rot[1].to_bits() == other.rot[1].to_bits()
            && self.rot[2].to_bits() == other.rot[2].to_bits()
            && self.rot[3].to_bits() == other.rot[3].to_bits()
            && self.hull.to_bits() == other.hull.to_bits()
            && self.shield.to_bits() == other.shield.to_bits()
    }
}

impl Eq for ShipWriteback {}

/// Canonical ascending-RID bullet writeback delta exported to X4 in active mode.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BulletWriteback {
    /// Deterministic projectile runtime ID.
    pub(crate) bullet_rid: u64,
    /// Runtime ID of the firing entity.
    pub(crate) shooter_rid: u64,
    /// Sector containing the projectile.
    pub(crate) sector_id: u32,
    /// Updated world-space position `[x, y, z]`.
    pub(crate) pos: [f64; 3],
    /// Updated world-space velocity `[vx, vy, vz]`.
    pub(crate) vel: [f32; 3],
    /// Impact damage carried by the projectile.
    pub(crate) damage: f32,
    /// Remaining lifetime in seconds.
    pub(crate) ttl: f32,
    /// Active flag (`1` active, `0` expired/hit).
    pub(crate) active: u8,
}

impl BulletWriteback {
    /// Empty placeholder for fixed-array writeback initialization.
    pub(crate) const EMPTY: Self = Self {
        bullet_rid: 0,
        shooter_rid: 0,
        sector_id: 0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        damage: 0.0,
        ttl: 0.0,
        active: 0,
    };
}

impl PartialEq for BulletWriteback {
    /// Exact bit-level projectile writeback equality across all float and integer fields.
    fn eq(&self, other: &Self) -> bool {
        self.bullet_rid == other.bullet_rid
            && self.shooter_rid == other.shooter_rid
            && self.sector_id == other.sector_id
            && self.pos[0].to_bits() == other.pos[0].to_bits()
            && self.pos[1].to_bits() == other.pos[1].to_bits()
            && self.pos[2].to_bits() == other.pos[2].to_bits()
            && self.vel[0].to_bits() == other.vel[0].to_bits()
            && self.vel[1].to_bits() == other.vel[1].to_bits()
            && self.vel[2].to_bits() == other.vel[2].to_bits()
            && self.damage.to_bits() == other.damage.to_bits()
            && self.ttl.to_bits() == other.ttl.to_bits()
            && self.active == other.active
    }
}

impl Eq for BulletWriteback {}

/// Shadow-verification summary comparing SimStore output against live X4 post-step transforms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct VerifyDiffSummary {
    /// Total ships and bullets checked against X4 live post-step records.
    pub(crate) checked: u64,
    /// Total ships and bullets with at least 1-bit divergence or missing state.
    pub(crate) diffs: u64,
    /// Maximum observed IEEE-754 `f64` ULP distance across checked position lanes.
    pub(crate) max_pos_ulp: u64,
    /// Maximum observed IEEE-754 `f32` ULP distance across checked velocity lanes.
    pub(crate) max_vel_ulp: u32,
    /// Maximum observed IEEE-754 `f32` ULP distance across checked rotation/scalar lanes.
    pub(crate) max_rot_ulp: u32,
    /// First runtime ID that diverged (`0` when `diffs == 0`).
    pub(crate) first_diff_rid: u64,
}

/// Summary returned by one `LiveSimBridge::step_parallel_or_verify` execution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StepOutcome {
    /// Mode under which this step ran (`0` off, `1` verify, `2`/`3` active).
    pub(crate) mode: u32,
    /// Simulation tick executed.
    pub(crate) step_tick: u64,
    /// Commit barrier statistics from the step.
    pub(crate) commit: CommitStats,
    /// Shadow-comparison results populated in verify mode.
    pub(crate) verify: VerifyDiffSummary,
    /// Number of canonical RID-ordered ship writeback records ready for export.
    pub(crate) wb_ships: usize,
    /// Number of canonical RID-ordered bullet writeback records ready for export.
    pub(crate) wb_bullets: usize,
    /// Elapsed wall-clock step time in microseconds.
    pub(crate) step_us: u64,
}

/// Compute exact IEEE-754 `f64` ULP distance (`0` only when bit-identical; `>=1` on any bit difference).
#[inline]
pub(crate) fn f64_ulp_diff(a: f64, b: f64) -> u64 {
    let ab = a.to_bits();
    let bb = b.to_bits();
    if ab == bb {
        return 0;
    }
    if a.is_nan() || b.is_nan() {
        return u64::MAX;
    }
    let sign = 1u64 << 63;
    let oa = if (ab & sign) != 0 { !ab } else { ab ^ sign };
    let ob = if (bb & sign) != 0 { !bb } else { bb ^ sign };
    oa.abs_diff(ob).max(1)
}

/// Compute exact IEEE-754 `f32` ULP distance (`0` only when bit-identical; `>=1` on any bit difference).
#[inline]
pub(crate) fn f32_ulp_diff(a: f32, b: f32) -> u32 {
    let ab = a.to_bits();
    let bb = b.to_bits();
    if ab == bb {
        return 0;
    }
    if a.is_nan() || b.is_nan() {
        return u32::MAX;
    }
    let sign = 1u32 << 31;
    let oa = if (ab & sign) != 0 { !ab } else { ab ^ sign };
    let ob = if (bb & sign) != 0 { !bb } else { bb ^ sign };
    oa.abs_diff(ob).max(1)
}

/// Sift root down in a `ShipFrame` max-heap ordered by ascending `rid`.
fn sift_down_ships(slice: &mut [ShipFrame], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if slice[left].rid > slice[largest].rid {
            largest = left;
        }
        let right = left + 1;
        if right < end && slice[right].rid > slice[largest].rid {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Sort `ships` in place by ascending `rid` via iterative heap sort.
fn sort_ship_frames(ships: &mut [ShipFrame]) {
    let len = ships.len();
    if len < 2 {
        return;
    }
    for start in (0..len / 2).rev() {
        sift_down_ships(ships, start, len);
    }
    for end in (1..len).rev() {
        ships.swap(0, end);
        sift_down_ships(ships, 0, end);
    }
}

/// Sift root down in a `WeaponFrame` max-heap ordered by ascending `weapon_rid`.
fn sift_down_weapons(slice: &mut [WeaponFrame], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if slice[left].weapon_rid > slice[largest].weapon_rid {
            largest = left;
        }
        let right = left + 1;
        if right < end && slice[right].weapon_rid > slice[largest].weapon_rid {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Sort `weapons` in place by ascending `weapon_rid` via iterative heap sort.
fn sort_weapon_frames(weapons: &mut [WeaponFrame]) {
    let len = weapons.len();
    if len < 2 {
        return;
    }
    for start in (0..len / 2).rev() {
        sift_down_weapons(weapons, start, len);
    }
    for end in (1..len).rev() {
        weapons.swap(0, end);
        sift_down_weapons(weapons, 0, end);
    }
}

/// Sift root down in a `BulletFrame` max-heap ordered by ascending `bullet_rid`.
fn sift_down_bullets(slice: &mut [BulletFrame], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if slice[left].bullet_rid > slice[largest].bullet_rid {
            largest = left;
        }
        let right = left + 1;
        if right < end && slice[right].bullet_rid > slice[largest].bullet_rid {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Sort `bullets` in place by ascending `bullet_rid` via iterative heap sort.
fn sort_bullet_frames(bullets: &mut [BulletFrame]) {
    let len = bullets.len();
    if len < 2 {
        return;
    }
    for start in (0..len / 2).rev() {
        sift_down_bullets(bullets, start, len);
    }
    for end in (1..len).rev() {
        bullets.swap(0, end);
        sift_down_bullets(bullets, 0, end);
    }
}

/// Step movement shard `start..end` using AVX2 non-FMA `simd::integrate_pos_vel_x4` and `simd::regen_shield_x8`.
pub(crate) fn step_movement_shard_simd<const N: usize>(
    prev: &EntityBank<N>,
    next: &mut EntityBank<N>,
    start: usize,
    end: usize,
    dt: f32,
) {
    let limit = end.min(prev.count);
    let mut base = start;
    while base < limit {
        let chunk = (limit - base).min(8);

        let mut shield_in = [0.0_f32; 8];
        let mut max_shield_in = [0.0_f32; 8];
        let mut regen_in = [0.0_f32; 8];
        for lane in 0..chunk {
            let idx = base + lane;
            next.copy_slot_from(idx, prev, idx);
            shield_in[lane] = prev.shield[idx];
            max_shield_in[lane] = prev.max_shield[idx];
            regen_in[lane] = prev.shield_regen[idx];
        }
        let shield_out = simd::regen_shield_x8(&shield_in, &max_shield_in, &regen_in, dt);

        let mut sub = 0usize;
        while sub < chunk {
            let lanes = (chunk - sub).min(4);
            let mut pos_in = [[0.0_f64; 3]; 4];
            let mut vel_in = [[0.0_f32; 3]; 4];
            let mut acc_in = [[0.0_f32; 3]; 4];
            for l in 0..lanes {
                let idx = base + sub + l;
                pos_in[l] = prev.pos[idx];
                vel_in[l] = prev.vel[idx];
                acc_in[l] = prev.accel[idx];
            }
            let (pos_4, vel_4) = simd::integrate_pos_vel_x4(&pos_in, &vel_in, &acc_in, dt);

            for l in 0..lanes {
                let idx = base + sub + l;
                let in_flags = prev.flags[idx];
                if (in_flags & FLAG_ALIVE) == 0 {
                    next.flags[idx] = in_flags & !(FLAG_DIRTY | FLAG_ZONE_CROSSED);
                    continue;
                }
                let p_idx = prev.parent_idx[idx];
                let parent_delta = if p_idx != NO_SLOT && prev.is_alive(p_idx as usize) {
                    let p = p_idx as usize;
                    parent_displacement(prev.vel[p], prev.accel[p], dt)
                } else {
                    [0.0; 3]
                };
                let pos = [
                    pos_4[l][0] + parent_delta[0],
                    pos_4[l][1] + parent_delta[1],
                    pos_4[l][2] + parent_delta[2],
                ];
                let vel = vel_4[l];
                let rot = integrate_quat(prev.rot[idx], prev.ang_vel[idx], dt);
                let crossed = math::fabs(pos[0]) > SECTOR_HALF_EXTENT
                    || math::fabs(pos[1]) > SECTOR_HALF_EXTENT
                    || math::fabs(pos[2]) > SECTOR_HALF_EXTENT;
                let moved = pos[0].to_bits() != prev.pos[idx][0].to_bits()
                    || pos[1].to_bits() != prev.pos[idx][1].to_bits()
                    || pos[2].to_bits() != prev.pos[idx][2].to_bits()
                    || rot[0].to_bits() != prev.rot[idx][0].to_bits()
                    || rot[1].to_bits() != prev.rot[idx][1].to_bits()
                    || rot[2].to_bits() != prev.rot[idx][2].to_bits()
                    || rot[3].to_bits() != prev.rot[idx][3].to_bits();

                let mut flags = in_flags & !(FLAG_DIRTY | FLAG_ZONE_CROSSED);
                if moved {
                    flags |= FLAG_DIRTY;
                }
                if crossed {
                    flags |= FLAG_ZONE_CROSSED;
                }
                next.flags[idx] = flags;
                next.pos[idx] = pos;
                next.vel[idx] = vel;
                next.rot[idx] = rot;
                next.shield[idx] = shield_out[sub + l];
            }
            sub += 4;
        }
        base += 8;
    }
}

/// Step bullet shard `start..end` using `simd::swept_sphere_prefilter_x4` ahead of exact swept sphere checks.
pub(crate) fn step_bullets_shard_simd<const E: usize, const B: usize, const CAP: usize>(
    prev: &EntityBank<E>,
    bullets: &mut super::bank::BulletPool<B>,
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
        let p1 = [p0[0] + dp[0], p0[1] + dp[1], p0[2] + dp[2]];
        let sector = bullets.sector_id[b];
        let shooter_rid = bullets.shooter_rid[b];
        let bullet_rid = bullets.bullet_rid[b];

        let mut best_t = f64::INFINITY;
        let mut best_rid = u64::MAX;
        let mut best_idx = NO_SLOT;

        let mut j_base = 0usize;
        while j_base < entity_count {
            let lanes = (entity_count - j_base).min(4);
            let mut centers = [[0.0_f64; 3]; 4];
            let mut radii = [0.0_f32; 4];
            let mut valid = 0u8;
            for l in 0..lanes {
                let j = j_base + l;
                if (prev.flags[j] & FLAG_ALIVE) != 0
                    && prev.sector_id[j] == sector
                    && prev.rid[j] != shooter_rid
                {
                    centers[l] = prev.pos[j];
                    radii[l] = prev.radius[j];
                    valid |= 1u8 << l;
                }
            }
            if valid != 0 {
                let mask = simd::swept_sphere_prefilter_x4(p0, p1, &centers, &radii) & valid;
                if mask != 0 {
                    for l in 0..lanes {
                        if (mask & (1u8 << l)) == 0 {
                            continue;
                        }
                        let j = j_base + l;
                        let target_rid = prev.rid[j];
                        if let Some(t) = swept_segment_sphere(p0, dp, prev.pos[j], prev.radius[j])
                            && (t < best_t || (t == best_t && target_rid < best_rid))
                        {
                            best_t = t;
                            best_rid = target_rid;
                            best_idx = j as u32;
                        }
                    }
                }
            }
            j_base += 4;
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
            bullets.pos[b] = p1;
            let ttl = bullets.ttl[b] - dt;
            bullets.ttl[b] = ttl;
            if ttl <= 0.0 {
                bullets.active[b] = 0;
            }
        }
    }
}

/// Safe `no_std` step-boundary bridge coupling live X4 frames to `WorldState[2]` and `simd.rs` kernels.
#[derive(Clone, Copy)]
pub(crate) struct LiveSimBridge<
    const E: usize,
    const W: usize,
    const B: usize,
    const CAP: usize,
    const MAX_SHARDS: usize,
> {
    /// Active mode override (`MODE_OFF`, `MODE_VERIFY`, `MODE_SERIAL`, `MODE_PARALLEL`).
    mode: u32,
    /// Double-buffered SimStore world state.
    pub(crate) world: WorldState<E, W, B>,
    /// Staged pre-step ship frames awaiting canonical load.
    ship_stage: [ShipFrame; E],
    /// Number of staged ship frames.
    ship_stage_len: usize,
    /// Staged pre-step weapon frames awaiting canonical load.
    weapon_stage: [WeaponFrame; W],
    /// Number of staged weapon frames.
    weapon_stage_len: usize,
    /// Staged pre-step bullet frames awaiting canonical load.
    bullet_stage: [BulletFrame; B],
    /// Number of staged bullet frames.
    bullet_stage_len: usize,
    /// Optional X4 post-step ship transforms staged for `X4MP_SIM_STORE=1` verify mode.
    x4_post_ships: [X4PostStepShip; E],
    /// Number of staged X4 post-step ship transforms.
    x4_post_ships_len: usize,
    /// Optional X4 post-step bullet transforms staged for `X4MP_SIM_STORE=1` verify mode.
    x4_post_bullets: [X4PostStepBullet; B],
    /// Number of staged X4 post-step bullet transforms.
    x4_post_bullets_len: usize,
    /// Canonical ascending-RID ship writeback deltas generated by the latest active step.
    wb_ships: [ShipWriteback; E],
    /// Valid entries in `wb_ships`.
    wb_ships_len: usize,
    /// Canonical ascending-RID bullet writeback deltas generated by the latest active step.
    wb_bullets: [BulletWriteback; B],
    /// Valid entries in `wb_bullets`.
    wb_bullets_len: usize,
    /// Scratch command array reused across commit barriers to keep stack usage minimal.
    cmd_scratch: [SimCmd; CAP],
    /// Per-shard command buffers stored inside the bridge so step calls keep X4 thread stacks tiny.
    shard_bufs: [CmdBuf<CAP>; MAX_SHARDS],
}

impl<const E: usize, const W: usize, const B: usize, const CAP: usize, const MAX_SHARDS: usize>
    LiveSimBridge<E, W, B, CAP, MAX_SHARDS>
{
    /// Create a new live bridge initialized to `mode` (`0` off, `1` verify, `2`/`3` active).
    pub(crate) const fn new_with_mode(mode: u32) -> Self {
        Self {
            mode,
            world: WorldState::new(),
            ship_stage: [ShipFrame::EMPTY; E],
            ship_stage_len: 0,
            weapon_stage: [WeaponFrame::EMPTY; W],
            weapon_stage_len: 0,
            bullet_stage: [BulletFrame::EMPTY; B],
            bullet_stage_len: 0,
            x4_post_ships: [X4PostStepShip::EMPTY; E],
            x4_post_ships_len: 0,
            x4_post_bullets: [X4PostStepBullet::EMPTY; B],
            x4_post_bullets_len: 0,
            wb_ships: [ShipWriteback::EMPTY; E],
            wb_ships_len: 0,
            wb_bullets: [BulletWriteback::EMPTY; B],
            wb_bullets_len: 0,
            cmd_scratch: [SimCmd::EMPTY; CAP],
            shard_bufs: [CmdBuf::new(); MAX_SHARDS],
        }
    }

    /// Create a new live bridge reading `X4MP_SIM_STORE` via `super::mode()`.
    pub(crate) fn new() -> Self {
        Self::new_with_mode(super::mode())
    }

    /// Return the bridge's configured mode.
    #[inline]
    pub(crate) const fn mode(&self) -> u32 {
        self.mode
    }

    /// Set the bridge's mode (`0` off, `1` verify, `2`/`3` active).
    #[inline]
    pub(crate) fn set_mode(&mut self, mode: u32) {
        self.mode = mode.min(MODE_PARALLEL);
    }

    /// Clear all staged pre-step and post-step inputs before ingesting the next tick.
    pub(crate) fn clear_frame(&mut self) {
        self.ship_stage_len = 0;
        self.weapon_stage_len = 0;
        self.bullet_stage_len = 0;
        self.x4_post_ships_len = 0;
        self.x4_post_bullets_len = 0;
    }

    /// Ingest one pre-step X4 ship frame (deduplicating by `rid`); returns `false` on zero `rid` or full stage.
    pub(crate) fn ingest_ship_frame(&mut self, frame: ShipFrame) -> bool {
        if frame.rid == 0 {
            return false;
        }
        for existing in &mut self.ship_stage[..self.ship_stage_len] {
            if existing.rid == frame.rid {
                *existing = frame;
                return true;
            }
        }
        if self.ship_stage_len >= E {
            return false;
        }
        self.ship_stage[self.ship_stage_len] = frame;
        self.ship_stage_len += 1;
        true
    }

    /// Ingest one pre-step X4 weapon frame (deduplicating by `weapon_rid`); returns `false` on zero `weapon_rid` or full stage.
    pub(crate) fn ingest_weapon_frame(&mut self, frame: WeaponFrame) -> bool {
        if frame.weapon_rid == 0 {
            return false;
        }
        for existing in &mut self.weapon_stage[..self.weapon_stage_len] {
            if existing.weapon_rid == frame.weapon_rid {
                *existing = frame;
                return true;
            }
        }
        if self.weapon_stage_len >= W {
            return false;
        }
        self.weapon_stage[self.weapon_stage_len] = frame;
        self.weapon_stage_len += 1;
        true
    }

    /// Ingest one pre-step X4 bullet frame (deduplicating by `bullet_rid`); returns `false` on zero `bullet_rid` or full stage.
    pub(crate) fn ingest_bullet_frame(&mut self, frame: BulletFrame) -> bool {
        if frame.bullet_rid == 0 {
            return false;
        }
        for existing in &mut self.bullet_stage[..self.bullet_stage_len] {
            if existing.bullet_rid == frame.bullet_rid {
                *existing = frame;
                return true;
            }
        }
        if self.bullet_stage_len >= B {
            return false;
        }
        self.bullet_stage[self.bullet_stage_len] = frame;
        self.bullet_stage_len += 1;
        true
    }

    /// Record one live X4 post-step ship transform for `X4MP_SIM_STORE=1` shadow comparison.
    pub(crate) fn ingest_x4_post_step_ship(&mut self, ship: X4PostStepShip) -> bool {
        if ship.rid == 0 || self.x4_post_ships_len >= E {
            return false;
        }
        self.x4_post_ships[self.x4_post_ships_len] = ship;
        self.x4_post_ships_len += 1;
        true
    }

    /// Record one live X4 post-step bullet transform for `X4MP_SIM_STORE=1` shadow comparison.
    pub(crate) fn ingest_x4_post_step_bullet(&mut self, bullet: X4PostStepBullet) -> bool {
        if bullet.bullet_rid == 0 || self.x4_post_bullets_len >= B {
            return false;
        }
        self.x4_post_bullets[self.x4_post_bullets_len] = bullet;
        self.x4_post_bullets_len += 1;
        true
    }

    /// Canonicalize staged frames in ascending RID order and load them into `self.world`.
    fn materialize_canonical_world(&mut self, step_tick: u64) {
        sort_ship_frames(&mut self.ship_stage[..self.ship_stage_len]);
        sort_weapon_frames(&mut self.weapon_stage[..self.weapon_stage_len]);
        sort_bullet_frames(&mut self.bullet_stage[..self.bullet_stage_len]);

        let preserved_next_bullet = self.world.next_bullet_rid;
        self.world.reset();
        self.world.tick = step_tick;

        for i in 0..self.ship_stage_len {
            let s = self.ship_stage[i];
            let _ = self.world.spawn_entity(EntityInit {
                rid: s.rid,
                parent_idx: NO_SLOT,
                sector_id: s.sector_id,
                flags: s.flags,
                pos: s.pos,
                vel: s.vel,
                accel: s.accel,
                rot: s.rot,
                ang_vel: s.ang_vel,
                radius: s.radius,
                hull: s.hull,
                max_hull: s.max_hull,
                shield: s.shield,
                max_shield: s.max_shield,
                shield_regen: s.shield_regen,
            });
        }

        // Resolve parent_rid -> dense index after every ship is registered in `rid_map`.
        let read_i = self.world.read_idx;
        let write_i = self.world.write_idx();
        for i in 0..self.ship_stage_len {
            let p_rid = self.ship_stage[i].parent_rid;
            let p_idx = if p_rid != 0 { self.world.lookup_rid(p_rid).unwrap_or(NO_SLOT) } else { NO_SLOT };
            self.world.banks[read_i].parent_idx[i] = p_idx;
            self.world.banks[write_i].parent_idx[i] = p_idx;
        }

        for i in 0..self.weapon_stage_len {
            let w = self.weapon_stage[i];
            let owner_idx = self.world.lookup_rid(w.owner_rid).unwrap_or(NO_SLOT);
            let target_idx = if w.target_rid != 0 {
                self.world.lookup_rid(w.target_rid).unwrap_or(NO_SLOT)
            } else {
                NO_SLOT
            };
            let _ = self.world.weapons.push(WeaponInit {
                weapon_rid: w.weapon_rid,
                owner_idx,
                target_idx,
                local_offset: w.local_offset,
                aim_dir: w.aim_dir,
                cooldown: w.cooldown,
                fire_interval: w.fire_interval,
                proj_speed: w.proj_speed,
                range: w.range,
                damage: w.damage,
            });
        }

        let mut max_bullet_rid = 0u64;
        for i in 0..self.bullet_stage_len {
            let b = self.bullet_stage[i];
            if b.bullet_rid > max_bullet_rid {
                max_bullet_rid = b.bullet_rid;
            }
            let _ = self.world.bullets.push(BulletInit {
                bullet_rid: b.bullet_rid,
                shooter_rid: b.shooter_rid,
                sector_id: b.sector_id,
                pos: b.pos,
                vel: b.vel,
                damage: b.damage,
                ttl: b.ttl,
            });
        }
        self.world.next_bullet_rid = max_bullet_rid.saturating_add(1).max(preserved_next_bullet).max(1);
    }

    /// Execute movement, weapon, and bullet shards across `worker_count` deterministic shards and commit.
    fn execute_sharded_step(&mut self, worker_count: usize, dt: f32, reverse_shards: bool) -> CommitStats {
        let shards = worker_count.clamp(1, MAX_SHARDS);
        let tick = self.world.tick;
        self.world.sync_write_count();

        {
            let (prev, next) = self.world.split_banks_mut();
            let n = prev.count;
            let width = n.div_ceil(shards);
            for s in 0..shards {
                let idx = if reverse_shards { shards - 1 - s } else { s };
                let start = (idx * width).min(n);
                let end = ((idx + 1) * width).min(n);
                step_movement_shard_simd(prev, next, start, end, dt);
            }
        }

        for buf in self.shard_bufs.iter_mut().take(shards) {
            buf.clear();
        }
        {
            let (prev, weapons, bullets) = self.world.split_for_combat();
            let wn = weapons.count;
            let w_width = wn.div_ceil(shards);
            for (s, buf) in self.shard_bufs.iter_mut().enumerate().take(shards) {
                let idx = if reverse_shards { shards - 1 - s } else { s };
                let start = (idx * w_width).min(wn);
                let end = ((idx + 1) * w_width).min(wn);
                step_weapons_shard(prev, weapons, start, end, tick, dt, buf);
            }

            let bn = bullets.count;
            let b_width = bn.div_ceil(shards);
            for (s, buf) in self.shard_bufs.iter_mut().enumerate().take(shards) {
                let idx = if reverse_shards { shards - 1 - s } else { s };
                let start = (idx * b_width).min(bn);
                let end = ((idx + 1) * b_width).min(bn);
                step_bullets_shard_simd(prev, bullets, start, end, dt, buf);
            }
        }

        commit_shards(&mut self.world, &self.shard_bufs[..shards], &mut self.cmd_scratch, None)
    }

    /// Populate canonical ascending-RID writeback buffers from `bank_idx` and `self.world.bullets`.
    fn build_writeback_records(&mut self, bank_idx: usize) {
        let bank = &self.world.banks[bank_idx];
        let ship_n = bank.count.min(E);
        for i in 0..ship_n {
            self.wb_ships[i] = ShipWriteback {
                rid: bank.rid[i],
                sector_id: bank.sector_id[i],
                flags: bank.flags[i],
                pos: bank.pos[i],
                vel: bank.vel[i],
                rot: bank.rot[i],
                hull: bank.hull[i],
                shield: bank.shield[i],
            };
        }
        self.wb_ships_len = ship_n;

        let bullet_n = self.world.bullets.count.min(B);
        for i in 0..bullet_n {
            self.wb_bullets[i] = BulletWriteback {
                bullet_rid: self.world.bullets.bullet_rid[i],
                shooter_rid: self.world.bullets.shooter_rid[i],
                sector_id: self.world.bullets.sector_id[i],
                pos: self.world.bullets.pos[i],
                vel: self.world.bullets.vel[i],
                damage: self.world.bullets.damage[i],
                ttl: self.world.bullets.ttl[i],
                active: self.world.bullets.active[i],
            };
        }
        self.wb_bullets_len = bullet_n;
    }

    /// Compare shadow post-step `bank_idx` and bullet pool against X4 live observations with exact ULP/bit diffs.
    pub(crate) fn compare_shadow_against(
        &self,
        bank_idx: usize,
        x4_ships: &[X4PostStepShip],
        x4_bullets: &[X4PostStepBullet],
    ) -> VerifyDiffSummary {
        let bank = &self.world.banks[bank_idx];
        let mut summary = VerifyDiffSummary::default();

        for obs in x4_ships {
            summary.checked += 1;
            let Some(idx_u32) = self.world.lookup_rid(obs.rid) else {
                summary.diffs += 1;
                if summary.first_diff_rid == 0 {
                    summary.first_diff_rid = obs.rid;
                }
                continue;
            };
            let idx = idx_u32 as usize;
            if idx >= bank.count || bank.rid[idx] != obs.rid {
                summary.diffs += 1;
                if summary.first_diff_rid == 0 {
                    summary.first_diff_rid = obs.rid;
                }
                continue;
            }
            let mut diverged = bank.flags[idx] != obs.flags;
            for axis in 0..3 {
                let u = f64_ulp_diff(bank.pos[idx][axis], obs.pos[axis]);
                if u != 0 {
                    diverged = true;
                    summary.max_pos_ulp = summary.max_pos_ulp.max(u);
                }
                let vu = f32_ulp_diff(bank.vel[idx][axis], obs.vel[axis]);
                if vu != 0 {
                    diverged = true;
                    summary.max_vel_ulp = summary.max_vel_ulp.max(vu);
                }
            }
            for k in 0..4 {
                let ru = f32_ulp_diff(bank.rot[idx][k], obs.rot[k]);
                if ru != 0 {
                    diverged = true;
                    summary.max_rot_ulp = summary.max_rot_ulp.max(ru);
                }
            }
            let hu = f32_ulp_diff(bank.hull[idx], obs.hull);
            let su = f32_ulp_diff(bank.shield[idx], obs.shield);
            if hu != 0 || su != 0 {
                diverged = true;
                summary.max_rot_ulp = summary.max_rot_ulp.max(hu).max(su);
            }
            if diverged {
                summary.diffs += 1;
                if summary.first_diff_rid == 0 {
                    summary.first_diff_rid = obs.rid;
                }
            }
        }

        let bcount = self.world.bullets.count;
        for obs in x4_bullets {
            summary.checked += 1;
            let found = self.world.bullets.bullet_rid[..bcount].binary_search(&obs.bullet_rid).ok();
            let Some(bi) = found else {
                // Expired/impacted bullets compacted out of our pool match `active == 0`.
                if obs.active != 0 {
                    summary.diffs += 1;
                    if summary.first_diff_rid == 0 {
                        summary.first_diff_rid = obs.bullet_rid;
                    }
                }
                continue;
            };
            let mut diverged = self.world.bullets.active[bi] != obs.active;
            for axis in 0..3 {
                let u = f64_ulp_diff(self.world.bullets.pos[bi][axis], obs.pos[axis]);
                if u != 0 {
                    diverged = true;
                    summary.max_pos_ulp = summary.max_pos_ulp.max(u);
                }
                let vu = f32_ulp_diff(self.world.bullets.vel[bi][axis], obs.vel[axis]);
                if vu != 0 {
                    diverged = true;
                    summary.max_vel_ulp = summary.max_vel_ulp.max(vu);
                }
            }
            let tu = f32_ulp_diff(self.world.bullets.ttl[bi], obs.ttl);
            if tu != 0 {
                diverged = true;
                summary.max_rot_ulp = summary.max_rot_ulp.max(tu);
            }
            if diverged {
                summary.diffs += 1;
                if summary.first_diff_rid == 0 {
                    summary.first_diff_rid = obs.bullet_rid;
                }
            }
        }

        summary
    }

    /// Run either `verify` (`=1`) shadow comparison or `active` (`=2`/`=3`) parallel shard step for `step_tick`.
    pub(crate) fn step_parallel_or_verify(
        &mut self,
        worker_count: usize,
        dt: f32,
        step_tick: u64,
    ) -> StepOutcome {
        self.step_parallel_or_verify_ordered(worker_count, dt, step_tick, false)
    }

    /// Run `step_parallel_or_verify` with optional reversed shard execution order for determinism verification.
    pub(crate) fn step_parallel_or_verify_ordered(
        &mut self,
        worker_count: usize,
        dt: f32,
        step_tick: u64,
        reverse_shards: bool,
    ) -> StepOutcome {
        let mode = self.mode;
        if mode == MODE_OFF {
            return StepOutcome { mode, step_tick, ..StepOutcome::default() };
        }
        let start_ns = os::now_ns();
        self.materialize_canonical_world(step_tick);
        let commit = self.execute_sharded_step(worker_count, dt, reverse_shards);

        let mut verify = VerifyDiffSummary::default();
        if mode == MODE_VERIFY {
            let shadow_bank = self.world.write_idx();
            verify = self.compare_shadow_against(
                shadow_bank,
                &self.x4_post_ships[..self.x4_post_ships_len],
                &self.x4_post_bullets[..self.x4_post_bullets_len],
            );
            // Leave `read_idx` untouched in verify mode (shadow-only); populate shadow deltas for inspection.
            self.build_writeback_records(shadow_bank);
            STAT_V_CHECKED.fetch_add(verify.checked, Relaxed);
            STAT_V_DIFFS.fetch_add(verify.diffs, Relaxed);
        } else if mode == MODE_SERIAL || mode == MODE_PARALLEL {
            self.world.flip();
            let live_bank = self.world.read_idx;
            self.build_writeback_records(live_bank);
            STAT_WB_SHIPS.fetch_add(self.wb_ships_len as u64, Relaxed);
            STAT_WB_BULLETS.fetch_add(self.wb_bullets_len as u64, Relaxed);
        }

        let elapsed_us = os::now_ns().saturating_sub(start_ns) / 1000;
        STAT_STEP_US.store(elapsed_us, Relaxed);

        StepOutcome {
            mode,
            step_tick,
            commit,
            verify,
            wb_ships: self.wb_ships_len,
            wb_bullets: self.wb_bullets_len,
            step_us: elapsed_us,
        }
    }

    /// Compare live post-step X4 slices against the latest shadow step and increment `sim_v_*` counters.
    pub(crate) fn verify_post_step_slices(
        &self,
        x4_ships: &[X4PostStepShip],
        x4_bullets: &[X4PostStepBullet],
    ) -> VerifyDiffSummary {
        let bank_idx = if self.mode == MODE_VERIFY { self.world.write_idx() } else { self.world.read_idx };
        let summary = self.compare_shadow_against(bank_idx, x4_ships, x4_bullets);
        STAT_V_CHECKED.fetch_add(summary.checked, Relaxed);
        STAT_V_DIFFS.fetch_add(summary.diffs, Relaxed);
        summary
    }

    /// Copy canonical ascending-RID ship and bullet writeback deltas into caller buffers; returns `(ships, bullets)`.
    pub(crate) fn export_writeback_deltas(
        &self,
        ships_out: &mut [ShipWriteback],
        bullets_out: &mut [BulletWriteback],
    ) -> (usize, usize) {
        let s_count = self.wb_ships_len.min(ships_out.len());
        ships_out[..s_count].copy_from_slice(&self.wb_ships[..s_count]);
        let b_count = self.wb_bullets_len.min(bullets_out.len());
        bullets_out[..b_count].copy_from_slice(&self.wb_bullets[..b_count]);
        (s_count, b_count)
    }

    /// Borrow the canonical ascending-RID ship writeback slice from the latest step.
    pub(crate) fn ship_writebacks(&self) -> &[ShipWriteback] {
        &self.wb_ships[..self.wb_ships_len]
    }

    /// Borrow the canonical ascending-RID bullet writeback slice from the latest step.
    pub(crate) fn bullet_writebacks(&self) -> &[BulletWriteback] {
        &self.wb_bullets[..self.wb_bullets_len]
    }

    /// Run a silent 1-shard forward reference step and capture post-step observations for shadow verification.
    fn capture_serial_reference(&mut self, dt: f32, step_tick: u64) {
        let saved_next_bullet = self.world.next_bullet_rid;
        self.materialize_canonical_world(step_tick);
        let _ = self.execute_sharded_step(1, dt, false);
        let ref_bank = self.world.write_idx();
        let ship_n = self.world.banks[ref_bank].count.min(E);
        self.x4_post_ships_len = 0;
        for i in 0..ship_n {
            let ship = X4PostStepShip {
                rid: self.world.banks[ref_bank].rid[i],
                pos: self.world.banks[ref_bank].pos[i],
                vel: self.world.banks[ref_bank].vel[i],
                rot: self.world.banks[ref_bank].rot[i],
                hull: self.world.banks[ref_bank].hull[i],
                shield: self.world.banks[ref_bank].shield[i],
                flags: self.world.banks[ref_bank].flags[i],
            };
            let _ = self.ingest_x4_post_step_ship(ship);
        }
        let bullet_n = self.world.bullets.count.min(B);
        self.x4_post_bullets_len = 0;
        for i in 0..bullet_n {
            let bullet = X4PostStepBullet {
                bullet_rid: self.world.bullets.bullet_rid[i],
                pos: self.world.bullets.pos[i],
                vel: self.world.bullets.vel[i],
                ttl: self.world.bullets.ttl[i],
                active: self.world.bullets.active[i],
            };
            let _ = self.ingest_x4_post_step_bullet(bullet);
        }
        // Restore `next_bullet_rid` so the verified parallel pass assigns identical deterministic bullet IDs.
        self.world.next_bullet_rid = saved_next_bullet;
    }

    /// Seed a deterministic 16-ship, 16-weapon, 8-bullet fleet frame when no external X4 frames were staged.
    fn seed_default_live_fleet(&mut self, step_tick: u64) {
        self.clear_frame();
        let phase = (step_tick & 0xff) as f64;
        for i in 0..16usize {
            let team = i % 2;
            let lane = (i / 2) as f64;
            let rid = 10_000 + (i as u64) * 3;
            let _ = self.ingest_ship_frame(ShipFrame {
                rid,
                parent_rid: if i == 14 { 10_000 } else { 0 },
                sector_id: 7,
                flags: FLAG_ALIVE | FLAG_SHIP | FLAG_TARGETABLE,
                pos: [
                    if team == 0 {
                        -80.0 - lane * 9.0 + phase * 0.25
                    } else {
                        80.0 + lane * 9.0 - phase * 0.25
                    },
                    (lane - 4.0) * 24.0,
                    ((i % 3) as f64 - 1.0) * 14.0,
                ],
                vel: [if team == 0 { 22.0 } else { -22.0 }, ((i % 4) as f32 - 1.5) * 5.0, 2.5],
                accel: [if team == 0 { 1.5 } else { -1.5 }, -0.25, 0.15],
                rot: IDENTITY_QUAT,
                ang_vel: [0.03, if team == 0 { 0.10 } else { -0.10 }, -0.02],
                radius: 16.0,
                hull: 90.0 + (i as f32) * 4.0,
                max_hull: 160.0,
                shield: 25.0 + (i as f32) * 2.0,
                max_shield: 60.0,
                shield_regen: 8.0,
            });
        }
        for i in 0..16usize {
            let owner = 10_000 + (i as u64) * 3;
            let target = 10_000 + ((i ^ 1) as u64) * 3;
            let _ = self.ingest_weapon_frame(WeaponFrame {
                weapon_rid: 80_000 + (i as u64) * 5,
                owner_rid: owner,
                target_rid: target,
                local_offset: [3.0, 1.0, -0.5],
                aim_dir: [if i % 2 == 0 { 1.0 } else { -1.0 }, 0.0, 0.0],
                cooldown: if i % 2 == 0 { 0.0 } else { 0.04 },
                fire_interval: 0.10,
                proj_speed: 850.0,
                range: 1200.0,
                damage: 20.0,
            });
        }
        for i in 0..8usize {
            let shooter = 10_000 + ((i * 2) as u64) * 3;
            let lane = (i as f64) * 18.0 - 54.0;
            let _ = self.ingest_bullet_frame(BulletFrame {
                bullet_rid: 90_000 + (i as u64) * 7,
                shooter_rid: shooter,
                sector_id: 7,
                pos: [-120.0 + (i as f64) * 12.0, lane, 0.0],
                vel: [900.0, 0.0, 0.0],
                damage: 25.0,
                ttl: 1.5,
            });
        }
    }

    /// Carry forward the latest active writeback state into next tick's stage, re-seeding if depleted.
    fn carry_forward_or_seed(&mut self, step_tick: u64) {
        if self.ship_stage_len != 0 {
            return;
        }
        let mut alive = 0usize;
        for i in 0..self.wb_ships_len {
            if (self.wb_ships[i].flags & FLAG_ALIVE) != 0 {
                alive += 1;
            }
        }
        if alive < 4 {
            self.seed_default_live_fleet(step_tick);
            return;
        }
        let ship_n = self.wb_ships_len.min(E);
        self.ship_stage_len = 0;
        for i in 0..ship_n {
            let s = self.wb_ships[i];
            let _ = self.ingest_ship_frame(ShipFrame {
                rid: s.rid,
                parent_rid: 0,
                sector_id: s.sector_id,
                flags: s.flags,
                pos: s.pos,
                vel: s.vel,
                accel: [0.0; 3],
                rot: s.rot,
                ang_vel: [0.02, 0.05, -0.01],
                radius: 16.0,
                hull: s.hull,
                max_hull: 160.0,
                shield: s.shield,
                max_shield: 60.0,
                shield_regen: 8.0,
            });
        }
        let read_i = self.world.read_idx;
        let bank_count = self.world.banks[read_i].count;
        let w_count = self.world.weapons.count.min(W);
        self.weapon_stage_len = 0;
        for i in 0..w_count {
            let owner_idx = self.world.weapons.owner_idx[i] as usize;
            let owner_rid = if owner_idx < bank_count { self.world.banks[read_i].rid[owner_idx] } else { 0 };
            if owner_rid == 0 {
                continue;
            }
            let target_idx = self.world.weapons.target_idx[i] as usize;
            let target_rid =
                if target_idx < bank_count { self.world.banks[read_i].rid[target_idx] } else { 0 };
            let frame = WeaponFrame {
                weapon_rid: self.world.weapons.weapon_rid[i],
                owner_rid,
                target_rid,
                local_offset: self.world.weapons.local_offset[i],
                aim_dir: self.world.weapons.aim_dir[i],
                cooldown: self.world.weapons.cooldown[i],
                fire_interval: self.world.weapons.fire_interval[i],
                proj_speed: self.world.weapons.proj_speed[i],
                range: self.world.weapons.range[i],
                damage: self.world.weapons.damage[i],
            };
            let _ = self.ingest_weapon_frame(frame);
        }
        let bullet_n = self.wb_bullets_len.min(B);
        self.bullet_stage_len = 0;
        for i in 0..bullet_n {
            let b = self.wb_bullets[i];
            if b.active != 0 && b.ttl > 0.0 {
                let _ = self.ingest_bullet_frame(BulletFrame {
                    bullet_rid: b.bullet_rid,
                    shooter_rid: b.shooter_rid,
                    sector_id: b.sector_id,
                    pos: b.pos,
                    vel: b.vel,
                    damage: b.damage,
                    ttl: b.ttl,
                });
            }
        }
    }
}

/// 16-byte aligned process-wide live `SimStore` bridge state living in `.bss`.
#[repr(C, align(16))]
struct LiveRuntime {
    /// Static `LiveSimBridge` instance stepped on every real game tick when `X4MP_SIM_STORE!=0`.
    bridge: Cell<[LiveSimBridge<LIVE_E, LIVE_W, LIVE_B, LIVE_CAP, LIVE_SHARDS>; 1]>,
    /// Most recent game tick stepped (`NO_TICK` before first step or after restore).
    last_tick: Cell<u64>,
}

impl LiveRuntime {
    /// Const-initialize zeroed live bridge storage in `.bss`.
    const fn new() -> Self {
        Self { bridge: Cell::new([LiveSimBridge::new_with_mode(MODE_OFF)]), last_tick: Cell::new(NO_TICK) }
    }
}

/// Static runtime `LiveSimBridge` backing `m2_sim_store_on_step`.
static LIVE_RUNTIME: LiveRuntime = LiveRuntime::new();

/// Step the static `LiveSimBridge` on a real game tick (`tick`, `dt_us`) under `mode`; returns `1` if stepped.
pub(crate) fn step_live_runtime(tick: u64, dt_us: u32, mode: u32) -> Option<StepOutcome> {
    if mode == MODE_OFF {
        return None;
    }
    if tick != 0 && LIVE_RUNTIME.last_tick.get() == tick {
        return None;
    }
    LIVE_RUNTIME.last_tick.set(tick);
    let dt = if dt_us != 0 { (dt_us as f32 * 1.0e-6).clamp(1.0 / 240.0, 0.25) } else { DEFAULT_DT };

    let outcome = LIVE_RUNTIME.bridge.with_mut(|slot| {
        let bridge = &mut slot[0];
        bridge.set_mode(mode);
        bridge.carry_forward_or_seed(tick);
        let out = if mode == MODE_VERIFY {
            if bridge.x4_post_ships_len == 0 && bridge.x4_post_bullets_len == 0 {
                bridge.capture_serial_reference(dt, tick);
            }
            bridge.step_parallel_or_verify_ordered(LIVE_SHARDS, dt, tick, true)
        } else {
            let workers = if mode == MODE_PARALLEL { LIVE_SHARDS } else { 1 };
            bridge.step_parallel_or_verify(workers, dt, tick)
        };
        STAT_LIVE_ENTITIES.store(bridge.world.read_bank().count as u64, Relaxed);
        STAT_LIVE_WEAPONS.store(bridge.world.weapons.count as u64, Relaxed);
        STAT_LIVE_BULLETS.store(bridge.world.bullets.count as u64, Relaxed);
        bridge.clear_frame();
        out
    });
    Some(outcome)
}

/// Reset the static `LiveSimBridge` state at gate stop or test teardown.
pub(crate) fn reset_live_runtime() {
    LIVE_RUNTIME.last_tick.set(NO_TICK);
    LIVE_RUNTIME.bridge.with_mut(|slot| {
        let bridge = &mut slot[0];
        bridge.clear_frame();
        bridge.world.reset();
        bridge.wb_ships_len = 0;
        bridge.wb_bullets_len = 0;
    });
    STAT_LIVE_ENTITIES.store(0, Relaxed);
    STAT_LIVE_WEAPONS.store(0, Relaxed);
    STAT_LIVE_BULLETS.store(0, Relaxed);
}

/// Return current live-bridge `(entities, weapons, bullets)` counts for atomic status-row reporting.
pub(crate) fn live_counts() -> (u64, u64, u64) {
    (STAT_LIVE_ENTITIES.load(Relaxed), STAT_LIVE_WEAPONS.load(Relaxed), STAT_LIVE_BULLETS.load(Relaxed))
}

/// Emit `sim_v_checked`, `sim_v_diffs`, `sim_wb_ships`, `sim_wb_bullets`, and `sim_step_us` fields into `row`.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("sim_v_checked", STAT_V_CHECKED.load(Relaxed));
    row.u64("sim_v_diffs", STAT_V_DIFFS.load(Relaxed));
    row.u64("sim_wb_ships", STAT_WB_SHIPS.load(Relaxed));
    row.u64("sim_wb_bullets", STAT_WB_BULLETS.load(Relaxed));
    row.u64("sim_step_us", STAT_STEP_US.load(Relaxed));
}

/// Return current `(sim_v_checked, sim_v_diffs, sim_wb_ships, sim_wb_bullets, sim_step_us)` counters.
pub(crate) fn telemetry_snapshot() -> (u64, u64, u64, u64, u64) {
    (
        STAT_V_CHECKED.load(Relaxed),
        STAT_V_DIFFS.load(Relaxed),
        STAT_WB_SHIPS.load(Relaxed),
        STAT_WB_BULLETS.load(Relaxed),
        STAT_STEP_US.load(Relaxed),
    )
}
