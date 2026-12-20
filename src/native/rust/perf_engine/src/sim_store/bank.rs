//! Double-buffered SoA world state (`WorldState`) and O(1) open-addressed `RidMap` directory.
//! `Bank[read_idx]` is strictly immutable during parallel worker phases; `Bank[write_idx]` receives disjoint outputs.

use x4::lockstep;

/// Sentinel index indicating no parent, no target, or an empty directory slot.
pub(crate) const NO_SLOT: u32 = u32::MAX;

/// Entity flag: object is alive and active in simulation.
pub(crate) const FLAG_ALIVE: u32 = 1 << 0;
/// Entity flag: object is controlled by a player.
pub(crate) const FLAG_PLAYER: u32 = 1 << 1;
/// Entity flag: object is a ship.
pub(crate) const FLAG_SHIP: u32 = 1 << 2;
/// Entity flag: object can be acquired by weapons as a target.
pub(crate) const FLAG_TARGETABLE: u32 = 1 << 3;
/// Entity flag: pose or combat state changed in the latest step.
pub(crate) const FLAG_DIRTY: u32 = 1 << 4;
/// Entity flag: object crossed a sector/zone boundary during movement.
pub(crate) const FLAG_ZONE_CROSSED: u32 = 1 << 5;

/// Identity unit quaternion `[x, y, z, w]`.
pub(crate) const IDENTITY_QUAT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// Open-addressed `rid -> dense_idx` directory with `2 * N` slots (power-of-two when `N` is power-of-two).
#[derive(Clone, Copy)]
pub(crate) struct RidMap<const N: usize> {
    /// Stored runtime IDs (`0` denotes an empty slot).
    keys: [[u64; 2]; N],
    /// Stored dense indices (`NO_SLOT` denotes an empty slot).
    slots: [[u32; 2]; N],
    /// Number of occupied entries.
    len: usize,
}

impl<const N: usize> RidMap<N> {
    /// Create an empty `RidMap` with all slots cleared.
    pub(crate) const fn new() -> Self {
        Self { keys: [[0; 2]; N], slots: [[NO_SLOT; 2]; N], len: 0 }
    }

    /// Total number of hash slots (`2 * N`).
    #[inline]
    pub(crate) const fn capacity(&self) -> usize {
        N * 2
    }

    /// Number of occupied `rid -> dense_idx` entries.
    #[inline]
    pub(crate) const fn len(&self) -> usize {
        self.len
    }

    /// Remove all entries from the directory.
    pub(crate) fn clear(&mut self) {
        for pair in &mut self.keys {
            *pair = [0; 2];
        }
        for pair in &mut self.slots {
            *pair = [NO_SLOT; 2];
        }
        self.len = 0;
    }

    /// Map a hash slot index into `(bucket, lane)` coordinates.
    #[inline]
    const fn coords(pos: usize) -> (usize, usize) {
        (pos >> 1, pos & 1)
    }

    /// Compute the ideal starting slot for `rid`.
    #[inline]
    const fn hash_slot(&self, rid: u64) -> usize {
        let cap = self.capacity();
        let h = lockstep::mix(rid) as usize;
        if cap.is_power_of_two() { h & (cap - 1) } else { h % cap }
    }

    /// Advance a slot index by one step modulo `capacity()`.
    #[inline]
    const fn next_slot(&self, pos: usize) -> usize {
        let cap = self.capacity();
        let next = pos + 1;
        if cap.is_power_of_two() {
            next & (cap - 1)
        } else if next == cap {
            0
        } else {
            next
        }
    }

    /// Cyclic distance from `from` to `to` modulo `capacity()`.
    #[inline]
    const fn cyclic_dist(&self, from: usize, to: usize) -> usize {
        let cap = self.capacity();
        if to >= from { to - from } else { cap - from + to }
    }

    /// Look up the dense index for `rid` in O(1) expected time.
    pub(crate) fn get(&self, rid: u64) -> Option<u32> {
        if rid == 0 || self.capacity() == 0 {
            return None;
        }
        let mut pos = self.hash_slot(rid);
        for _ in 0..self.capacity() {
            let (b, l) = Self::coords(pos);
            let k = self.keys[b][l];
            if k == rid {
                return Some(self.slots[b][l]);
            }
            if k == 0 {
                return None;
            }
            pos = self.next_slot(pos);
        }
        None
    }

    /// Insert or update `rid -> dense_idx`; returns `false` if `rid == 0` or the table is full.
    pub(crate) fn insert(&mut self, rid: u64, dense_idx: u32) -> bool {
        if rid == 0 || self.capacity() == 0 {
            return false;
        }
        let mut pos = self.hash_slot(rid);
        for _ in 0..self.capacity() {
            let (b, l) = Self::coords(pos);
            let k = self.keys[b][l];
            if k == rid {
                self.slots[b][l] = dense_idx;
                return true;
            }
            if k == 0 {
                self.keys[b][l] = rid;
                self.slots[b][l] = dense_idx;
                self.len += 1;
                return true;
            }
            pos = self.next_slot(pos);
        }
        false
    }

    /// Remove `rid` using backward-shift deletion (tombstone-free) and return its previous dense index.
    pub(crate) fn remove(&mut self, rid: u64) -> Option<u32> {
        if rid == 0 || self.capacity() == 0 {
            return None;
        }
        let mut pos = self.hash_slot(rid);
        let mut found = None;
        for _ in 0..self.capacity() {
            let (b, l) = Self::coords(pos);
            let k = self.keys[b][l];
            if k == rid {
                found = Some(pos);
                break;
            }
            if k == 0 {
                return None;
            }
            pos = self.next_slot(pos);
        }
        let mut hole = found?;
        let (hb, hl) = Self::coords(hole);
        let removed = self.slots[hb][hl];
        let mut probe = self.next_slot(hole);
        for _ in 0..self.capacity() {
            let (pb, pl) = Self::coords(probe);
            let pk = self.keys[pb][pl];
            if pk == 0 {
                break;
            }
            let ideal = self.hash_slot(pk);
            if self.cyclic_dist(ideal, hole) < self.cyclic_dist(ideal, probe) {
                let (dst_b, dst_l) = Self::coords(hole);
                self.keys[dst_b][dst_l] = pk;
                self.slots[dst_b][dst_l] = self.slots[pb][pl];
                hole = probe;
            }
            probe = self.next_slot(probe);
        }
        let (eb, el) = Self::coords(hole);
        self.keys[eb][el] = 0;
        self.slots[eb][el] = NO_SLOT;
        self.len -= 1;
        Some(removed)
    }

    /// Rebuild the directory from the first `count` entries of `rids`.
    pub(crate) fn rebuild(&mut self, rids: &[u64], count: usize) {
        self.clear();
        let limit = count.min(rids.len());
        for (i, &rid) in rids[..limit].iter().enumerate() {
            if rid != 0 {
                let _ = self.insert(rid, i as u32);
            }
        }
    }
}

/// Initialization descriptor for spawning an entity into an `EntityBank`.
#[derive(Clone, Copy)]
pub(crate) struct EntityInit {
    /// Authoritative runtime ID.
    pub(crate) rid: u64,
    /// Dense index of parent entity, or `NO_SLOT`.
    pub(crate) parent_idx: u32,
    /// Containing sector ID.
    pub(crate) sector_id: u32,
    /// Bitmask of `FLAG_*` state flags.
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
    /// Collision bounding radius.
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

/// Structure-of-Arrays entity state for one double-buffer bank.
#[derive(Clone, Copy)]
pub(crate) struct EntityBank<const N: usize> {
    /// Active entity count (`0..=N`).
    pub(crate) count: usize,
    /// Authoritative runtime IDs.
    pub(crate) rid: [u64; N],
    /// Parent entity dense index (`NO_SLOT` for root objects).
    pub(crate) parent_idx: [u32; N],
    /// Containing sector IDs.
    pub(crate) sector_id: [u32; N],
    /// Per-entity `FLAG_*` bitmasks.
    pub(crate) flags: [u32; N],
    /// World-space positions `[x, y, z]`.
    pub(crate) pos: [[f64; 3]; N],
    /// World-space linear velocities `[vx, vy, vz]`.
    pub(crate) vel: [[f32; 3]; N],
    /// World-space linear accelerations `[ax, ay, az]`.
    pub(crate) accel: [[f32; 3]; N],
    /// Unit orientation quaternions `[x, y, z, w]`.
    pub(crate) rot: [[f32; 4]; N],
    /// Angular velocities `[wx, wy, wz]` in rad/s.
    pub(crate) ang_vel: [[f32; 3]; N],
    /// Bounding sphere radii for collision checks.
    pub(crate) radius: [f32; N],
    /// Current hull points.
    pub(crate) hull: [f32; N],
    /// Maximum hull points.
    pub(crate) max_hull: [f32; N],
    /// Current shield points.
    pub(crate) shield: [f32; N],
    /// Maximum shield points.
    pub(crate) max_shield: [f32; N],
    /// Shield regeneration rates in points/s.
    pub(crate) shield_regen: [f32; N],
}

impl<const N: usize> EntityBank<N> {
    /// Create an empty `EntityBank` with identity rotations and `NO_SLOT` parents.
    pub(crate) const fn new() -> Self {
        Self {
            count: 0,
            rid: [0; N],
            parent_idx: [NO_SLOT; N],
            sector_id: [0; N],
            flags: [0; N],
            pos: [[0.0; 3]; N],
            vel: [[0.0; 3]; N],
            accel: [[0.0; 3]; N],
            rot: [IDENTITY_QUAT; N],
            ang_vel: [[0.0; 3]; N],
            radius: [0.0; N],
            hull: [0.0; N],
            max_hull: [0.0; N],
            shield: [0.0; N],
            max_shield: [0.0; N],
            shield_regen: [0.0; N],
        }
    }

    /// Reset active count and clear all occupied slots.
    pub(crate) fn clear(&mut self) {
        let limit = self.count.min(N);
        for i in 0..limit {
            self.rid[i] = 0;
            self.parent_idx[i] = NO_SLOT;
            self.sector_id[i] = 0;
            self.flags[i] = 0;
            self.pos[i] = [0.0; 3];
            self.vel[i] = [0.0; 3];
            self.accel[i] = [0.0; 3];
            self.rot[i] = IDENTITY_QUAT;
            self.ang_vel[i] = [0.0; 3];
            self.radius[i] = 0.0;
            self.hull[i] = 0.0;
            self.max_hull[i] = 0.0;
            self.shield[i] = 0.0;
            self.max_shield[i] = 0.0;
            self.shield_regen[i] = 0.0;
        }
        self.count = 0;
    }

    /// Return `true` when slot `idx` is in bounds and marked `FLAG_ALIVE`.
    #[inline]
    pub(crate) fn is_alive(&self, idx: usize) -> bool {
        idx < self.count && (self.flags[idx] & FLAG_ALIVE) != 0
    }

    /// Append a new entity described by `desc`, returning its dense index if capacity allows.
    pub(crate) fn push(&mut self, desc: EntityInit) -> Option<u32> {
        if self.count >= N {
            return None;
        }
        let i = self.count;
        self.rid[i] = desc.rid;
        self.parent_idx[i] = desc.parent_idx;
        self.sector_id[i] = desc.sector_id;
        self.flags[i] = desc.flags;
        self.pos[i] = desc.pos;
        self.vel[i] = desc.vel;
        self.accel[i] = desc.accel;
        self.rot[i] = desc.rot;
        self.ang_vel[i] = desc.ang_vel;
        self.radius[i] = desc.radius;
        self.hull[i] = desc.hull;
        self.max_hull[i] = desc.max_hull;
        self.shield[i] = desc.shield;
        self.max_shield[i] = desc.max_shield;
        self.shield_regen[i] = desc.shield_regen;
        self.count = i + 1;
        Some(i as u32)
    }

    /// Copy every SoA field for slot `src` in `src_bank` into slot `dst` of `self`.
    #[inline]
    pub(crate) fn copy_slot_from(&mut self, dst: usize, src_bank: &Self, src: usize) {
        self.rid[dst] = src_bank.rid[src];
        self.parent_idx[dst] = src_bank.parent_idx[src];
        self.sector_id[dst] = src_bank.sector_id[src];
        self.flags[dst] = src_bank.flags[src];
        self.pos[dst] = src_bank.pos[src];
        self.vel[dst] = src_bank.vel[src];
        self.accel[dst] = src_bank.accel[src];
        self.rot[dst] = src_bank.rot[src];
        self.ang_vel[dst] = src_bank.ang_vel[src];
        self.radius[dst] = src_bank.radius[src];
        self.hull[dst] = src_bank.hull[src];
        self.max_hull[dst] = src_bank.max_hull[src];
        self.shield[dst] = src_bank.shield[src];
        self.max_shield[dst] = src_bank.max_shield[src];
        self.shield_regen[dst] = src_bank.shield_regen[src];
    }
}

/// Initialization descriptor for adding a weapon to `WeaponBank`.
#[derive(Clone, Copy)]
pub(crate) struct WeaponInit {
    /// Authoritative weapon runtime ID.
    pub(crate) weapon_rid: u64,
    /// Dense index of owning entity.
    pub(crate) owner_idx: u32,
    /// Dense index of target entity (`NO_SLOT` when untargeted).
    pub(crate) target_idx: u32,
    /// Mount offset in owner-local coordinates.
    pub(crate) local_offset: [f32; 3],
    /// Initial unit aim direction.
    pub(crate) aim_dir: [f32; 3],
    /// Initial remaining cooldown in seconds.
    pub(crate) cooldown: f32,
    /// Minimum time between shots in seconds.
    pub(crate) fire_interval: f32,
    /// Projectile muzzle speed in m/s.
    pub(crate) proj_speed: f32,
    /// Maximum effective engagement range in meters.
    pub(crate) range: f32,
    /// Damage per fired projectile.
    pub(crate) damage: f32,
}

/// Structure-of-Arrays weapon state bank.
#[derive(Clone, Copy)]
pub(crate) struct WeaponBank<const W: usize> {
    /// Active weapon count (`0..=W`).
    pub(crate) count: usize,
    /// Authoritative weapon runtime IDs.
    pub(crate) weapon_rid: [u64; W],
    /// Dense index of owning ship/station in `EntityBank`.
    pub(crate) owner_idx: [u32; W],
    /// Dense index of current target in `EntityBank` (`NO_SLOT` when none).
    pub(crate) target_idx: [u32; W],
    /// Hardpoint offset in owner-local coordinates.
    pub(crate) local_offset: [[f32; 3]; W],
    /// Latest computed unit aim direction in world space.
    pub(crate) aim_dir: [[f32; 3]; W],
    /// Remaining cooldown before next shot in seconds.
    pub(crate) cooldown: [f32; W],
    /// Base time between shots in seconds.
    pub(crate) fire_interval: [f32; W],
    /// Projectile speed in m/s.
    pub(crate) proj_speed: [f32; W],
    /// Maximum weapon range in meters.
    pub(crate) range: [f32; W],
    /// Damage per projectile.
    pub(crate) damage: [f32; W],
}

impl<const W: usize> WeaponBank<W> {
    /// Create an empty `WeaponBank`.
    pub(crate) const fn new() -> Self {
        Self {
            count: 0,
            weapon_rid: [0; W],
            owner_idx: [NO_SLOT; W],
            target_idx: [NO_SLOT; W],
            local_offset: [[0.0; 3]; W],
            aim_dir: [[0.0, 0.0, 1.0]; W],
            cooldown: [0.0; W],
            fire_interval: [0.0; W],
            proj_speed: [0.0; W],
            range: [0.0; W],
            damage: [0.0; W],
        }
    }

    /// Reset active weapon count and clear occupied slots.
    pub(crate) fn clear(&mut self) {
        let limit = self.count.min(W);
        for i in 0..limit {
            self.weapon_rid[i] = 0;
            self.owner_idx[i] = NO_SLOT;
            self.target_idx[i] = NO_SLOT;
            self.local_offset[i] = [0.0; 3];
            self.aim_dir[i] = [0.0, 0.0, 1.0];
            self.cooldown[i] = 0.0;
            self.fire_interval[i] = 0.0;
            self.proj_speed[i] = 0.0;
            self.range[i] = 0.0;
            self.damage[i] = 0.0;
        }
        self.count = 0;
    }

    /// Append a weapon described by `desc`, returning its dense index if capacity allows.
    pub(crate) fn push(&mut self, desc: WeaponInit) -> Option<u32> {
        if self.count >= W {
            return None;
        }
        let i = self.count;
        self.weapon_rid[i] = desc.weapon_rid;
        self.owner_idx[i] = desc.owner_idx;
        self.target_idx[i] = desc.target_idx;
        self.local_offset[i] = desc.local_offset;
        self.aim_dir[i] = desc.aim_dir;
        self.cooldown[i] = desc.cooldown;
        self.fire_interval[i] = desc.fire_interval;
        self.proj_speed[i] = desc.proj_speed;
        self.range[i] = desc.range;
        self.damage[i] = desc.damage;
        self.count = i + 1;
        Some(i as u32)
    }
}

/// Initialization descriptor for spawning a projectile in `BulletPool`.
#[derive(Clone, Copy)]
pub(crate) struct BulletInit {
    /// Deterministic projectile ID.
    pub(crate) bullet_rid: u64,
    /// Runtime ID of the firing entity.
    pub(crate) shooter_rid: u64,
    /// Sector containing the projectile.
    pub(crate) sector_id: u32,
    /// World-space starting position.
    pub(crate) pos: [f64; 3],
    /// World-space velocity vector.
    pub(crate) vel: [f32; 3],
    /// Damage on impact.
    pub(crate) damage: f32,
    /// Remaining lifetime in seconds.
    pub(crate) ttl: f32,
}

/// Structure-of-Arrays projectile pool.
#[derive(Clone, Copy)]
pub(crate) struct BulletPool<const B: usize> {
    /// Current number of slots (`0..count`) scanned by bullet shards.
    pub(crate) count: usize,
    /// Deterministic projectile IDs.
    pub(crate) bullet_rid: [u64; B],
    /// Runtime ID of each projectile's shooter.
    pub(crate) shooter_rid: [u64; B],
    /// Sector containing each projectile.
    pub(crate) sector_id: [u32; B],
    /// World-space positions `[x, y, z]`.
    pub(crate) pos: [[f64; 3]; B],
    /// World-space velocities `[vx, vy, vz]`.
    pub(crate) vel: [[f32; 3]; B],
    /// Damage carried by each projectile.
    pub(crate) damage: [f32; B],
    /// Remaining lifetime in seconds.
    pub(crate) ttl: [f32; B],
    /// Active flag (`1` = active, `0` = expired or collided).
    pub(crate) active: [u8; B],
}

impl<const B: usize> BulletPool<B> {
    /// Create an empty `BulletPool`.
    pub(crate) const fn new() -> Self {
        Self {
            count: 0,
            bullet_rid: [0; B],
            shooter_rid: [0; B],
            sector_id: [0; B],
            pos: [[0.0; 3]; B],
            vel: [[0.0; 3]; B],
            damage: [0.0; B],
            ttl: [0.0; B],
            active: [0; B],
        }
    }

    /// Clear all active projectile slots and reset count to zero.
    pub(crate) fn clear(&mut self) {
        let limit = self.count.min(B);
        for i in 0..limit {
            self.bullet_rid[i] = 0;
            self.shooter_rid[i] = 0;
            self.sector_id[i] = 0;
            self.pos[i] = [0.0; 3];
            self.vel[i] = [0.0; 3];
            self.damage[i] = 0.0;
            self.ttl[i] = 0.0;
            self.active[i] = 0;
        }
        self.count = 0;
    }

    /// Append an active projectile into the pool, returning its dense index if capacity allows.
    pub(crate) fn push(&mut self, desc: BulletInit) -> Option<u32> {
        if self.count >= B {
            return None;
        }
        let i = self.count;
        self.bullet_rid[i] = desc.bullet_rid;
        self.shooter_rid[i] = desc.shooter_rid;
        self.sector_id[i] = desc.sector_id;
        self.pos[i] = desc.pos;
        self.vel[i] = desc.vel;
        self.damage[i] = desc.damage;
        self.ttl[i] = desc.ttl;
        self.active[i] = 1;
        self.count = i + 1;
        Some(i as u32)
    }

    /// Swap two slots in-place across all SoA arrays.
    #[inline]
    fn swap_slots(&mut self, a: usize, b: usize) {
        self.bullet_rid.swap(a, b);
        self.shooter_rid.swap(a, b);
        self.sector_id.swap(a, b);
        self.pos.swap(a, b);
        self.vel.swap(a, b);
        self.damage.swap(a, b);
        self.ttl.swap(a, b);
        self.active.swap(a, b);
    }

    /// Restore max-heap property by `bullet_rid` on `0..end` starting from `root`.
    fn sift_down(&mut self, mut root: usize, end: usize) {
        loop {
            let left = root * 2 + 1;
            if left >= end {
                break;
            }
            let mut largest = root;
            if self.bullet_rid[largest] < self.bullet_rid[left] {
                largest = left;
            }
            let right = left + 1;
            if right < end && self.bullet_rid[largest] < self.bullet_rid[right] {
                largest = right;
            }
            if largest == root {
                break;
            }
            self.swap_slots(root, largest);
            root = largest;
        }
    }

    /// Remove inactive bullets and ensure remaining bullets are sorted in ascending `bullet_rid` order.
    pub(crate) fn compact(&mut self) -> usize {
        let old = self.count.min(B);
        let mut write = 0;
        let mut sorted = true;
        let mut prev_rid = 0u64;
        for read in 0..old {
            if self.active[read] == 0 {
                continue;
            }
            let rid = self.bullet_rid[read];
            if write > 0 && rid < prev_rid {
                sorted = false;
            }
            prev_rid = rid;
            if write != read {
                self.bullet_rid[write] = rid;
                self.shooter_rid[write] = self.shooter_rid[read];
                self.sector_id[write] = self.sector_id[read];
                self.pos[write] = self.pos[read];
                self.vel[write] = self.vel[read];
                self.damage[write] = self.damage[read];
                self.ttl[write] = self.ttl[read];
                self.active[write] = 1;
            }
            write += 1;
        }
        for i in write..old {
            self.active[i] = 0;
            self.bullet_rid[i] = 0;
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
        self.count = write;
        old - write
    }
}

/// Authoritative double-buffered SoA world state for SimStore and deterministic parallel kernels.
#[derive(Clone, Copy)]
pub(crate) struct WorldState<const ENTITIES: usize, const WEAPONS: usize, const BULLETS: usize> {
    /// Double-buffered entity banks (`banks[read_idx]` frozen, `banks[write_idx()]` destination).
    pub(crate) banks: [EntityBank<ENTITIES>; 2],
    /// Index (`0` or `1`) of the currently frozen read bank (`Bank[N-1]`).
    pub(crate) read_idx: usize,
    /// Weapon SoA bank.
    pub(crate) weapons: WeaponBank<WEAPONS>,
    /// Active projectile SoA pool.
    pub(crate) bullets: BulletPool<BULLETS>,
    /// Open-addressed `rid -> dense_idx` directory.
    pub(crate) rid_map: RidMap<ENTITIES>,
    /// Current deterministic simulation step counter.
    pub(crate) tick: u64,
    /// Next sequential deterministic projectile ID assigned at commit.
    pub(crate) next_bullet_rid: u64,
    /// Cumulative shots fired and committed.
    pub(crate) total_shots: u64,
    /// Cumulative bullet impacts applied at commit.
    pub(crate) total_hits: u64,
    /// Cumulative entities destroyed at commit.
    pub(crate) total_kills: u64,
}

impl<const ENTITIES: usize, const WEAPONS: usize, const BULLETS: usize>
    WorldState<ENTITIES, WEAPONS, BULLETS>
{
    /// Create an empty double-buffered `WorldState` starting at tick 0.
    pub(crate) const fn new() -> Self {
        Self {
            banks: [EntityBank::new(), EntityBank::new()],
            read_idx: 0,
            weapons: WeaponBank::new(),
            bullets: BulletPool::new(),
            rid_map: RidMap::new(),
            tick: 0,
            next_bullet_rid: 1,
            total_shots: 0,
            total_hits: 0,
            total_kills: 0,
        }
    }

    /// Clear all banks, pools, directory entries, and counters.
    pub(crate) fn reset(&mut self) {
        self.banks[0].clear();
        self.banks[1].clear();
        self.read_idx = 0;
        self.weapons.clear();
        self.bullets.clear();
        self.rid_map.clear();
        self.tick = 0;
        self.next_bullet_rid = 1;
        self.total_shots = 0;
        self.total_hits = 0;
        self.total_kills = 0;
    }

    /// Index of the current write bank (`read_idx ^ 1`).
    #[inline]
    pub(crate) const fn write_idx(&self) -> usize {
        self.read_idx ^ 1
    }

    /// Shared reference to the frozen read bank (`Bank[N-1]`).
    #[inline]
    pub(crate) fn read_bank(&self) -> &EntityBank<ENTITIES> {
        &self.banks[self.read_idx]
    }

    /// Exclusive reference to the current write bank (`Bank[N]`).
    #[inline]
    pub(crate) fn write_bank_mut(&mut self) -> &mut EntityBank<ENTITIES> {
        &mut self.banks[self.read_idx ^ 1]
    }

    /// Split double-buffered entity banks into `(&Bank[N-1], &mut Bank[N])` without unsafe code.
    #[inline]
    pub(crate) fn split_banks_mut(&mut self) -> (&EntityBank<ENTITIES>, &mut EntityBank<ENTITIES>) {
        let (first, second) = self.banks.split_at_mut(1);
        if self.read_idx == 0 { (&first[0], &mut second[0]) } else { (&second[0], &mut first[0]) }
    }

    /// Borrow frozen `Bank[N-1]` alongside mutable weapon and bullet pools for combat shards.
    #[inline]
    pub(crate) fn split_for_combat(
        &mut self,
    ) -> (&EntityBank<ENTITIES>, &mut WeaponBank<WEAPONS>, &mut BulletPool<BULLETS>) {
        (&self.banks[self.read_idx], &mut self.weapons, &mut self.bullets)
    }

    /// Synchronize the write bank's entity count with the frozen read bank before stepping.
    #[inline]
    pub(crate) fn sync_write_count(&mut self) {
        let count = self.banks[self.read_idx].count;
        self.banks[self.read_idx ^ 1].count = count;
    }

    /// Spawn an entity into both banks and register its `rid` in `rid_map`.
    pub(crate) fn spawn_entity(&mut self, desc: EntityInit) -> Option<u32> {
        let read_i = self.read_idx;
        let write_i = self.write_idx();
        let idx = self.banks[read_i].push(desc)?;
        let write_idx = self.banks[write_i].push(desc)?;
        debug_assert_eq!(idx, write_idx);
        let _ = self.rid_map.insert(desc.rid, idx);
        Some(idx)
    }

    /// Look up an entity's dense index by runtime ID.
    #[inline]
    pub(crate) fn lookup_rid(&self, rid: u64) -> Option<u32> {
        self.rid_map.get(rid)
    }

    /// Publish `Bank[N]` as the new frozen read bank and advance `tick` by 1.
    #[inline]
    pub(crate) fn flip(&mut self) {
        self.read_idx ^= 1;
        self.tick = self.tick.wrapping_add(1);
    }
}
