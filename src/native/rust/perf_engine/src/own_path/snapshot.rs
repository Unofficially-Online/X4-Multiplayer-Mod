//! Immutable pre-pass SoA snapshot of active pathing agents and static sector obstacles (OwnPath Design A).
//! Fixed BSS capacity with zero heap allocation; agents seal in canonical `(sector_id, group_id, rid)` order.

use core::cmp::Ordering;

use x4::Cell;

/// Default static runtime capacity for active pathing agents in one pass.
pub(crate) const MAX_AGENTS: usize = 2048;
/// Default static runtime capacity for static sector obstacle descriptors.
pub(crate) const MAX_OBSTACLES: usize = 512;
/// Default static runtime capacity for indexed obstacle sectors.
pub(crate) const MAX_SECTORS: usize = 256;

/// One active pathing agent captured before the parallel pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AgentSnap {
    /// Authoritative runtime ID of the agent.
    pub(crate) rid: u64,
    /// Containing sector ID.
    pub(crate) sector_id: u32,
    /// World-space position `[x, y, z]` in meters.
    pub(crate) pos: [f64; 3],
    /// World-space linear velocity `[vx, vy, vz]` in m/s.
    pub(crate) vel: [f32; 3],
    /// World-space target goal position `[x, y, z]` in meters.
    pub(crate) goal: [f64; 3],
    /// Bounding collision radius in meters.
    pub(crate) radius: f32,
    /// Maximum steering speed in m/s.
    pub(crate) max_speed: f32,
    /// Formation or dock group ID (`0` when ungrouped).
    pub(crate) group_id: u32,
}

impl AgentSnap {
    /// All-zero sentinel agent record for BSS initialization.
    pub(crate) const EMPTY: Self = Self {
        rid: 0,
        sector_id: 0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        goal: [0.0; 3],
        radius: 0.0,
        max_speed: 0.0,
        group_id: 0,
    };
}

/// Static sector obstacle descriptor captured into the read-only pre-pass snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ObstacleDesc {
    /// Stable runtime ID of the static obstacle (station, asteroid, or gate).
    pub(crate) obstacle_id: u64,
    /// Containing sector ID.
    pub(crate) sector_id: u32,
    /// Obstacle class tag (`0` station/sphere, `1` asteroid, `2` gate/barrier).
    pub(crate) kind: u8,
    /// World-space obstacle center `[x, y, z]` in meters.
    pub(crate) pos: [f64; 3],
    /// Obstacle bounding radius in meters.
    pub(crate) radius: f32,
    /// Extra avoidance safety clearance in meters.
    pub(crate) clearance: f32,
}

impl ObstacleDesc {
    /// All-zero sentinel obstacle record for BSS initialization.
    pub(crate) const EMPTY: Self =
        Self { obstacle_id: 0, sector_id: 0, kind: 0, pos: [0.0; 3], radius: 0.0, clearance: 0.0 };
}

/// Half-open index range `[start, end)` of obstacles belonging to one `sector_id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SectorRange {
    /// Sector identifier owning this obstacle slice.
    pub(crate) sector_id: u32,
    /// Inclusive start index into the sorted obstacle arrays.
    pub(crate) start: u32,
    /// Exclusive end index into the sorted obstacle arrays.
    pub(crate) end: u32,
}

impl SectorRange {
    /// Empty sector range sentinel for BSS initialization.
    pub(crate) const EMPTY: Self = Self { sector_id: 0, start: 0, end: 0 };
}

/// Canonical ordering of pathing agents: `(sector_id, group_id, rid)` ascending.
#[inline]
pub(crate) fn cmp_agent_key(
    a_sector: u32,
    a_group: u32,
    a_rid: u64,
    b_sector: u32,
    b_group: u32,
    b_rid: u64,
) -> Ordering {
    a_sector.cmp(&b_sector).then_with(|| a_group.cmp(&b_group)).then_with(|| a_rid.cmp(&b_rid))
}

/// Canonical ordering of static obstacles: `(sector_id, obstacle_id)` ascending.
#[inline]
pub(crate) fn cmp_obstacle_key(a_sector: u32, a_id: u64, b_sector: u32, b_id: u64) -> Ordering {
    a_sector.cmp(&b_sector).then_with(|| a_id.cmp(&b_id))
}

/// Read-only view over a sealed snapshot so solver kernels run identically on stack or `Cell` BSS tables.
pub(crate) trait SnapView {
    /// Number of sealed agents in canonical `(sector_id, group_id, rid)` order.
    fn agent_count(&self) -> usize;
    /// Read sealed agent at canonical index `idx`.
    fn agent(&self, idx: usize) -> AgentSnap;
    /// Return obstacle slice bounds `[start, end)` for `sector_id` (empty when absent).
    fn obstacle_range(&self, sector_id: u32) -> (usize, usize);
    /// Read sealed static obstacle at index `idx`.
    fn obstacle(&self, idx: usize) -> ObstacleDesc;
    /// Return contiguous `[start, end)` peer range sharing `(sector_id, group_id)` with `idx`.
    fn group_range(&self, idx: usize) -> (usize, usize);
    /// Simulation tick stamped when the snapshot was sealed.
    fn tick(&self) -> u64;
    /// Fixed step duration in seconds stamped when the snapshot was sealed.
    fn dt(&self) -> f32;
}

/// Standalone SoA pre-pass snapshot of agents and static obstacles (fixed capacity, zero heap).
pub(crate) struct PathSnapshot<const A: usize, const O: usize, const S: usize> {
    /// Simulation tick of this snapshot.
    pub(crate) tick: u64,
    /// Step delta time in seconds.
    pub(crate) dt: f32,
    /// True once canonical sorting and sector indexing are sealed.
    pub(crate) sealed: bool,
    /// Active agent count (`<= A`).
    pub(crate) agent_count: usize,
    /// Agent runtime IDs.
    pub(crate) rid: [u64; A],
    /// Agent sector IDs.
    pub(crate) sector_id: [u32; A],
    /// Agent formation/dock group IDs.
    pub(crate) group_id: [u32; A],
    /// Agent world positions `[x, y, z]`.
    pub(crate) pos: [[f64; 3]; A],
    /// Agent linear velocities `[vx, vy, vz]`.
    pub(crate) vel: [[f32; 3]; A],
    /// Agent goal positions `[x, y, z]`.
    pub(crate) goal: [[f64; 3]; A],
    /// Agent bounding radii.
    pub(crate) radius: [f32; A],
    /// Agent maximum speeds.
    pub(crate) max_speed: [f32; A],
    /// Dropped agent captures due to capacity overflow.
    pub(crate) agent_overflow: u32,
    /// Active obstacle count (`<= O`).
    pub(crate) obstacle_count: usize,
    /// Obstacle runtime IDs.
    pub(crate) obs_id: [u64; O],
    /// Obstacle sector IDs.
    pub(crate) obs_sector: [u32; O],
    /// Obstacle class tags.
    pub(crate) obs_kind: [u8; O],
    /// Obstacle world centers `[x, y, z]`.
    pub(crate) obs_pos: [[f64; 3]; O],
    /// Obstacle bounding radii.
    pub(crate) obs_radius: [f32; O],
    /// Obstacle safety clearance margins.
    pub(crate) obs_clearance: [f32; O],
    /// Dropped obstacle captures due to capacity overflow.
    pub(crate) obstacle_overflow: u32,
    /// Number of indexed obstacle sectors (`<= S`).
    pub(crate) sector_count: usize,
    /// Sorted sector obstacle index ranges.
    pub(crate) sector_ranges: [SectorRange; S],
}

impl<const A: usize, const O: usize, const S: usize> PathSnapshot<A, O, S> {
    /// Const-initialize an empty all-zero snapshot suitable for static `.bss` storage.
    pub(crate) const fn new() -> Self {
        Self {
            tick: 0,
            dt: 0.0,
            sealed: false,
            agent_count: 0,
            rid: [0; A],
            sector_id: [0; A],
            group_id: [0; A],
            pos: [[0.0; 3]; A],
            vel: [[0.0; 3]; A],
            goal: [[0.0; 3]; A],
            radius: [0.0; A],
            max_speed: [0.0; A],
            agent_overflow: 0,
            obstacle_count: 0,
            obs_id: [0; O],
            obs_sector: [0; O],
            obs_kind: [0; O],
            obs_pos: [[0.0; 3]; O],
            obs_radius: [0.0; O],
            obs_clearance: [0.0; O],
            obstacle_overflow: 0,
            sector_count: 0,
            sector_ranges: [SectorRange::EMPTY; S],
        }
    }

    /// Clear agent, obstacle, and sector index counts for a fresh capture.
    pub(crate) fn clear(&mut self) {
        self.tick = 0;
        self.dt = 0.0;
        self.sealed = false;
        self.agent_count = 0;
        self.agent_overflow = 0;
        self.obstacle_count = 0;
        self.obstacle_overflow = 0;
        self.sector_count = 0;
    }

    /// Append one pathing agent before `seal()`; returns `false` on overflow or if already sealed.
    pub(crate) fn push_agent(&mut self, snap: AgentSnap) -> bool {
        if self.sealed || self.agent_count >= A {
            if self.agent_count >= A {
                self.agent_overflow = self.agent_overflow.saturating_add(1);
            }
            return false;
        }
        let i = self.agent_count;
        self.rid[i] = snap.rid;
        self.sector_id[i] = snap.sector_id;
        self.group_id[i] = snap.group_id;
        self.pos[i] = snap.pos;
        self.vel[i] = snap.vel;
        self.goal[i] = snap.goal;
        self.radius[i] = snap.radius;
        self.max_speed[i] = snap.max_speed;
        self.agent_count = i + 1;
        true
    }

    /// Append one static sector obstacle before `seal()`; returns `false` on overflow or if sealed.
    pub(crate) fn push_obstacle(&mut self, obs: ObstacleDesc) -> bool {
        if self.sealed || self.obstacle_count >= O {
            if self.obstacle_count >= O {
                self.obstacle_overflow = self.obstacle_overflow.saturating_add(1);
            }
            return false;
        }
        let i = self.obstacle_count;
        self.obs_id[i] = obs.obstacle_id;
        self.obs_sector[i] = obs.sector_id;
        self.obs_kind[i] = obs.kind;
        self.obs_pos[i] = obs.pos;
        self.obs_radius[i] = obs.radius;
        self.obs_clearance[i] = obs.clearance;
        self.obstacle_count = i + 1;
        true
    }

    /// Swap two SoA agent entries in place during canonical sorting.
    #[inline]
    fn swap_agents(&mut self, a: usize, b: usize) {
        self.rid.swap(a, b);
        self.sector_id.swap(a, b);
        self.group_id.swap(a, b);
        self.pos.swap(a, b);
        self.vel.swap(a, b);
        self.goal.swap(a, b);
        self.radius.swap(a, b);
        self.max_speed.swap(a, b);
    }

    /// Sift down max-heap invariant for agents in `0..end` by canonical `(sector_id, group_id, rid)`.
    fn sift_down_agents(&mut self, mut root: usize, end: usize) {
        loop {
            let left = root * 2 + 1;
            if left >= end {
                break;
            }
            let mut largest = root;
            if cmp_agent_key(
                self.sector_id[largest],
                self.group_id[largest],
                self.rid[largest],
                self.sector_id[left],
                self.group_id[left],
                self.rid[left],
            ) == Ordering::Less
            {
                largest = left;
            }
            let right = left + 1;
            if right < end
                && cmp_agent_key(
                    self.sector_id[largest],
                    self.group_id[largest],
                    self.rid[largest],
                    self.sector_id[right],
                    self.group_id[right],
                    self.rid[right],
                ) == Ordering::Less
            {
                largest = right;
            }
            if largest == root {
                break;
            }
            self.swap_agents(root, largest);
            root = largest;
        }
    }

    /// Swap two SoA obstacle entries in place during canonical sorting.
    #[inline]
    fn swap_obstacles(&mut self, a: usize, b: usize) {
        self.obs_id.swap(a, b);
        self.obs_sector.swap(a, b);
        self.obs_kind.swap(a, b);
        self.obs_pos.swap(a, b);
        self.obs_radius.swap(a, b);
        self.obs_clearance.swap(a, b);
    }

    /// Sift down max-heap invariant for obstacles in `0..end` by `(sector_id, obstacle_id)`.
    fn sift_down_obstacles(&mut self, mut root: usize, end: usize) {
        loop {
            let left = root * 2 + 1;
            if left >= end {
                break;
            }
            let mut largest = root;
            if cmp_obstacle_key(
                self.obs_sector[largest],
                self.obs_id[largest],
                self.obs_sector[left],
                self.obs_id[left],
            ) == Ordering::Less
            {
                largest = left;
            }
            let right = left + 1;
            if right < end
                && cmp_obstacle_key(
                    self.obs_sector[largest],
                    self.obs_id[largest],
                    self.obs_sector[right],
                    self.obs_id[right],
                ) == Ordering::Less
            {
                largest = right;
            }
            if largest == root {
                break;
            }
            self.swap_obstacles(root, largest);
            root = largest;
        }
    }

    /// Sort agents and obstacles into canonical order, build sector index ranges, and freeze the snapshot.
    pub(crate) fn seal(&mut self, tick: u64, dt: f32) {
        let an = self.agent_count;
        if an > 1 {
            for start in (0..an / 2).rev() {
                self.sift_down_agents(start, an);
            }
            for end in (1..an).rev() {
                self.swap_agents(0, end);
                self.sift_down_agents(0, end);
            }
        }

        let on = self.obstacle_count;
        if on > 1 {
            for start in (0..on / 2).rev() {
                self.sift_down_obstacles(start, on);
            }
            for end in (1..on).rev() {
                self.swap_obstacles(0, end);
                self.sift_down_obstacles(0, end);
            }
        }

        self.sector_count = 0;
        let mut idx = 0;
        while idx < on && self.sector_count < S {
            let sec = self.obs_sector[idx];
            let start = idx;
            while idx < on && self.obs_sector[idx] == sec {
                idx += 1;
            }
            self.sector_ranges[self.sector_count] =
                SectorRange { sector_id: sec, start: start as u32, end: idx as u32 };
            self.sector_count += 1;
        }

        self.tick = tick;
        self.dt = dt;
        self.sealed = true;
    }
}

impl<const A: usize, const O: usize, const S: usize> SnapView for PathSnapshot<A, O, S> {
    /// Return the sealed agent count.
    #[inline]
    fn agent_count(&self) -> usize {
        self.agent_count
    }

    /// Read sealed agent at canonical index `idx`.
    #[inline]
    fn agent(&self, idx: usize) -> AgentSnap {
        AgentSnap {
            rid: self.rid[idx],
            sector_id: self.sector_id[idx],
            pos: self.pos[idx],
            vel: self.vel[idx],
            goal: self.goal[idx],
            radius: self.radius[idx],
            max_speed: self.max_speed[idx],
            group_id: self.group_id[idx],
        }
    }

    /// Binary-search the sorted sector obstacle index for `sector_id`.
    #[inline]
    fn obstacle_range(&self, sector_id: u32) -> (usize, usize) {
        let mut lo = 0usize;
        let mut hi = self.sector_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let entry = self.sector_ranges[mid];
            match entry.sector_id.cmp(&sector_id) {
                Ordering::Equal => return (entry.start as usize, entry.end as usize),
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
            }
        }
        (0, 0)
    }

    /// Read sealed static obstacle at index `idx`.
    #[inline]
    fn obstacle(&self, idx: usize) -> ObstacleDesc {
        ObstacleDesc {
            obstacle_id: self.obs_id[idx],
            sector_id: self.obs_sector[idx],
            kind: self.obs_kind[idx],
            pos: self.obs_pos[idx],
            radius: self.obs_radius[idx],
            clearance: self.obs_clearance[idx],
        }
    }

    /// Find contiguous `[start, end)` peer range sharing `(sector_id, group_id)` with agent `idx`.
    #[inline]
    fn group_range(&self, idx: usize) -> (usize, usize) {
        if idx >= self.agent_count {
            return (0, 0);
        }
        let grp = self.group_id[idx];
        if grp == 0 {
            return (idx, idx + 1);
        }
        let sec = self.sector_id[idx];
        let mut start = idx;
        while start > 0 && self.sector_id[start - 1] == sec && self.group_id[start - 1] == grp {
            start -= 1;
        }
        let mut end = idx + 1;
        while end < self.agent_count && self.sector_id[end] == sec && self.group_id[end] == grp {
            end += 1;
        }
        (start, end)
    }

    /// Return the sealed simulation tick.
    #[inline]
    fn tick(&self) -> u64 {
        self.tick
    }

    /// Return the sealed step duration in seconds.
    #[inline]
    fn dt(&self) -> f32 {
        self.dt
    }
}

/// Cell-backed BSS runtime snapshot allowing lock-free concurrent worker reads without `&mut` aliasing.
pub(crate) struct RuntimeSnapshot<const A: usize, const O: usize, const S: usize> {
    /// Simulation tick of the sealed snapshot.
    pub(crate) tick: Cell<u64>,
    /// Fixed step duration in seconds.
    pub(crate) dt: Cell<f32>,
    /// Sealed flag (`true` once immutable for workers).
    pub(crate) sealed: Cell<bool>,
    /// Active agent count (`<= A`).
    pub(crate) agent_count: Cell<usize>,
    /// Agent runtime IDs.
    pub(crate) rid: Cell<[u64; A]>,
    /// Agent sector IDs.
    pub(crate) sector_id: Cell<[u32; A]>,
    /// Agent group IDs.
    pub(crate) group_id: Cell<[u32; A]>,
    /// Agent world positions `[x, y, z]`.
    pub(crate) pos: Cell<[[f64; 3]; A]>,
    /// Agent linear velocities `[vx, vy, vz]`.
    pub(crate) vel: Cell<[[f32; 3]; A]>,
    /// Agent target goals `[x, y, z]`.
    pub(crate) goal: Cell<[[f64; 3]; A]>,
    /// Agent bounding radii.
    pub(crate) radius: Cell<[f32; A]>,
    /// Agent maximum speeds.
    pub(crate) max_speed: Cell<[f32; A]>,
    /// Dropped agent captures due to capacity overflow.
    pub(crate) agent_overflow: Cell<u32>,
    /// Active obstacle count (`<= O`).
    pub(crate) obstacle_count: Cell<usize>,
    /// Obstacle runtime IDs.
    pub(crate) obs_id: Cell<[u64; O]>,
    /// Obstacle sector IDs.
    pub(crate) obs_sector: Cell<[u32; O]>,
    /// Obstacle class tags.
    pub(crate) obs_kind: Cell<[u8; O]>,
    /// Obstacle world centers `[x, y, z]`.
    pub(crate) obs_pos: Cell<[[f64; 3]; O]>,
    /// Obstacle bounding radii.
    pub(crate) obs_radius: Cell<[f32; O]>,
    /// Obstacle safety clearances.
    pub(crate) obs_clearance: Cell<[f32; O]>,
    /// Dropped obstacle captures due to capacity overflow.
    pub(crate) obstacle_overflow: Cell<u32>,
    /// Number of indexed obstacle sectors (`<= S`).
    pub(crate) sector_count: Cell<usize>,
    /// Sorted sector obstacle index ranges.
    pub(crate) sector_ranges: Cell<[SectorRange; S]>,
}

impl<const A: usize, const O: usize, const S: usize> RuntimeSnapshot<A, O, S> {
    /// Const-initialize an empty all-zero cell-backed snapshot in `.bss`.
    pub(crate) const fn new() -> Self {
        Self {
            tick: Cell::new(0),
            dt: Cell::new(0.0),
            sealed: Cell::new(false),
            agent_count: Cell::new(0),
            rid: Cell::new([0; A]),
            sector_id: Cell::new([0; A]),
            group_id: Cell::new([0; A]),
            pos: Cell::new([[0.0; 3]; A]),
            vel: Cell::new([[0.0; 3]; A]),
            goal: Cell::new([[0.0; 3]; A]),
            radius: Cell::new([0.0; A]),
            max_speed: Cell::new([0.0; A]),
            agent_overflow: Cell::new(0),
            obstacle_count: Cell::new(0),
            obs_id: Cell::new([0; O]),
            obs_sector: Cell::new([0; O]),
            obs_kind: Cell::new([0; O]),
            obs_pos: Cell::new([[0.0; 3]; O]),
            obs_radius: Cell::new([0.0; O]),
            obs_clearance: Cell::new([0.0; O]),
            obstacle_overflow: Cell::new(0),
            sector_count: Cell::new(0),
            sector_ranges: Cell::new([SectorRange::EMPTY; S]),
        }
    }

    /// Clear runtime capture counters on the frame thread before ingesting a new step.
    pub(crate) fn clear(&self) {
        self.tick.set(0);
        self.dt.set(0.0);
        self.sealed.set(false);
        self.agent_count.set(0);
        self.agent_overflow.set(0);
        self.obstacle_count.set(0);
        self.obstacle_overflow.set(0);
        self.sector_count.set(0);
    }

    /// Append one agent on the frame thread before `seal()`; returns `false` if sealed or full.
    pub(crate) fn push_agent(&self, snap: AgentSnap) -> bool {
        let i = self.agent_count.get();
        if self.sealed.get() || i >= A {
            if i >= A {
                self.agent_overflow.set(self.agent_overflow.get().saturating_add(1));
            }
            return false;
        }
        self.rid.set_at(i, snap.rid);
        self.sector_id.set_at(i, snap.sector_id);
        self.group_id.set_at(i, snap.group_id);
        self.pos.set_at(i, snap.pos);
        self.vel.set_at(i, snap.vel);
        self.goal.set_at(i, snap.goal);
        self.radius.set_at(i, snap.radius);
        self.max_speed.set_at(i, snap.max_speed);
        self.agent_count.set(i + 1);
        true
    }

    /// Append one obstacle on the frame thread before `seal()`; returns `false` if sealed or full.
    pub(crate) fn push_obstacle(&self, obs: ObstacleDesc) -> bool {
        let i = self.obstacle_count.get();
        if self.sealed.get() || i >= O {
            if i >= O {
                self.obstacle_overflow.set(self.obstacle_overflow.get().saturating_add(1));
            }
            return false;
        }
        self.obs_id.set_at(i, obs.obstacle_id);
        self.obs_sector.set_at(i, obs.sector_id);
        self.obs_kind.set_at(i, obs.kind);
        self.obs_pos.set_at(i, obs.pos);
        self.obs_radius.set_at(i, obs.radius);
        self.obs_clearance.set_at(i, obs.clearance);
        self.obstacle_count.set(i + 1);
        true
    }

    /// Swap two SoA agent slots on the frame thread during canonical sorting.
    #[inline]
    fn swap_agents(&self, a: usize, b: usize) {
        let r = self.rid.at(a);
        self.rid.set_at(a, self.rid.at(b));
        self.rid.set_at(b, r);
        let s = self.sector_id.at(a);
        self.sector_id.set_at(a, self.sector_id.at(b));
        self.sector_id.set_at(b, s);
        let g = self.group_id.at(a);
        self.group_id.set_at(a, self.group_id.at(b));
        self.group_id.set_at(b, g);
        let p = self.pos.at(a);
        self.pos.set_at(a, self.pos.at(b));
        self.pos.set_at(b, p);
        let v = self.vel.at(a);
        self.vel.set_at(a, self.vel.at(b));
        self.vel.set_at(b, v);
        let gl = self.goal.at(a);
        self.goal.set_at(a, self.goal.at(b));
        self.goal.set_at(b, gl);
        let rad = self.radius.at(a);
        self.radius.set_at(a, self.radius.at(b));
        self.radius.set_at(b, rad);
        let ms = self.max_speed.at(a);
        self.max_speed.set_at(a, self.max_speed.at(b));
        self.max_speed.set_at(b, ms);
    }

    /// Sift down max-heap invariant for agents in `0..end` by canonical `(sector_id, group_id, rid)`.
    fn sift_down_agents(&self, mut root: usize, end: usize) {
        loop {
            let left = root * 2 + 1;
            if left >= end {
                break;
            }
            let mut largest = root;
            if cmp_agent_key(
                self.sector_id.at(largest),
                self.group_id.at(largest),
                self.rid.at(largest),
                self.sector_id.at(left),
                self.group_id.at(left),
                self.rid.at(left),
            ) == Ordering::Less
            {
                largest = left;
            }
            let right = left + 1;
            if right < end
                && cmp_agent_key(
                    self.sector_id.at(largest),
                    self.group_id.at(largest),
                    self.rid.at(largest),
                    self.sector_id.at(right),
                    self.group_id.at(right),
                    self.rid.at(right),
                ) == Ordering::Less
            {
                largest = right;
            }
            if largest == root {
                break;
            }
            self.swap_agents(root, largest);
            root = largest;
        }
    }

    /// Swap two SoA obstacle slots on the frame thread during canonical sorting.
    #[inline]
    fn swap_obstacles(&self, a: usize, b: usize) {
        let id = self.obs_id.at(a);
        self.obs_id.set_at(a, self.obs_id.at(b));
        self.obs_id.set_at(b, id);
        let s = self.obs_sector.at(a);
        self.obs_sector.set_at(a, self.obs_sector.at(b));
        self.obs_sector.set_at(b, s);
        let k = self.obs_kind.at(a);
        self.obs_kind.set_at(a, self.obs_kind.at(b));
        self.obs_kind.set_at(b, k);
        let p = self.obs_pos.at(a);
        self.obs_pos.set_at(a, self.obs_pos.at(b));
        self.obs_pos.set_at(b, p);
        let r = self.obs_radius.at(a);
        self.obs_radius.set_at(a, self.obs_radius.at(b));
        self.obs_radius.set_at(b, r);
        let c = self.obs_clearance.at(a);
        self.obs_clearance.set_at(a, self.obs_clearance.at(b));
        self.obs_clearance.set_at(b, c);
    }

    /// Sift down max-heap invariant for obstacles in `0..end` by `(sector_id, obstacle_id)`.
    fn sift_down_obstacles(&self, mut root: usize, end: usize) {
        loop {
            let left = root * 2 + 1;
            if left >= end {
                break;
            }
            let mut largest = root;
            if cmp_obstacle_key(
                self.obs_sector.at(largest),
                self.obs_id.at(largest),
                self.obs_sector.at(left),
                self.obs_id.at(left),
            ) == Ordering::Less
            {
                largest = left;
            }
            let right = left + 1;
            if right < end
                && cmp_obstacle_key(
                    self.obs_sector.at(largest),
                    self.obs_id.at(largest),
                    self.obs_sector.at(right),
                    self.obs_id.at(right),
                ) == Ordering::Less
            {
                largest = right;
            }
            if largest == root {
                break;
            }
            self.swap_obstacles(root, largest);
            root = largest;
        }
    }

    /// Canonical-sort agents and obstacles, build sector obstacle index, and freeze on the frame thread.
    pub(crate) fn seal(&self, tick: u64, dt: f32) {
        let an = self.agent_count.get().min(A);
        if an > 1 {
            for start in (0..an / 2).rev() {
                self.sift_down_agents(start, an);
            }
            for end in (1..an).rev() {
                self.swap_agents(0, end);
                self.sift_down_agents(0, end);
            }
        }

        let on = self.obstacle_count.get().min(O);
        if on > 1 {
            for start in (0..on / 2).rev() {
                self.sift_down_obstacles(start, on);
            }
            for end in (1..on).rev() {
                self.swap_obstacles(0, end);
                self.sift_down_obstacles(0, end);
            }
        }

        let mut sec_count = 0usize;
        let mut idx = 0usize;
        while idx < on && sec_count < S {
            let sec = self.obs_sector.at(idx);
            let start = idx;
            while idx < on && self.obs_sector.at(idx) == sec {
                idx += 1;
            }
            self.sector_ranges
                .set_at(sec_count, SectorRange { sector_id: sec, start: start as u32, end: idx as u32 });
            sec_count += 1;
        }
        self.sector_count.set(sec_count);
        self.tick.set(tick);
        self.dt.set(dt);
        self.sealed.set(true);
    }
}

impl<const A: usize, const O: usize, const S: usize> SnapView for RuntimeSnapshot<A, O, S> {
    /// Return the sealed agent count.
    #[inline]
    fn agent_count(&self) -> usize {
        self.agent_count.get().min(A)
    }

    /// Read sealed agent at canonical index `idx`.
    #[inline]
    fn agent(&self, idx: usize) -> AgentSnap {
        AgentSnap {
            rid: self.rid.at(idx),
            sector_id: self.sector_id.at(idx),
            pos: self.pos.at(idx),
            vel: self.vel.at(idx),
            goal: self.goal.at(idx),
            radius: self.radius.at(idx),
            max_speed: self.max_speed.at(idx),
            group_id: self.group_id.at(idx),
        }
    }

    /// Binary-search the sorted sector obstacle index for `sector_id`.
    #[inline]
    fn obstacle_range(&self, sector_id: u32) -> (usize, usize) {
        let mut lo = 0usize;
        let mut hi = self.sector_count.get().min(S);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let entry = self.sector_ranges.at(mid);
            match entry.sector_id.cmp(&sector_id) {
                Ordering::Equal => return (entry.start as usize, entry.end as usize),
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
            }
        }
        (0, 0)
    }

    /// Read sealed static obstacle at index `idx`.
    #[inline]
    fn obstacle(&self, idx: usize) -> ObstacleDesc {
        ObstacleDesc {
            obstacle_id: self.obs_id.at(idx),
            sector_id: self.obs_sector.at(idx),
            kind: self.obs_kind.at(idx),
            pos: self.obs_pos.at(idx),
            radius: self.obs_radius.at(idx),
            clearance: self.obs_clearance.at(idx),
        }
    }

    /// Find contiguous `[start, end)` peer range sharing `(sector_id, group_id)` with agent `idx`.
    #[inline]
    fn group_range(&self, idx: usize) -> (usize, usize) {
        let n = self.agent_count();
        if idx >= n {
            return (0, 0);
        }
        let grp = self.group_id.at(idx);
        if grp == 0 {
            return (idx, idx + 1);
        }
        let sec = self.sector_id.at(idx);
        let mut start = idx;
        while start > 0 && self.sector_id.at(start - 1) == sec && self.group_id.at(start - 1) == grp {
            start -= 1;
        }
        let mut end = idx + 1;
        while end < n && self.sector_id.at(end) == sec && self.group_id.at(end) == grp {
            end += 1;
        }
        (start, end)
    }

    /// Return the sealed simulation tick.
    #[inline]
    fn tick(&self) -> u64 {
        self.tick.get()
    }

    /// Return the sealed step duration in seconds.
    #[inline]
    fn dt(&self) -> f32 {
        self.dt.get()
    }
}
