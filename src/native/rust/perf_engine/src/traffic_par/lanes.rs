//! Immutable double-buffered mass-traffic lane and pod tables (`LaneBuf[2]`) for Traffic Mode 4.
//! Fixed static BSS storage with zero heap allocation and canonical `(sector_id, lane_id, rid)` order.

use core::cmp::Ordering;

use x4::{Cell, math};

/// Default static runtime lane table capacity.
pub(crate) const MAX_LANES: usize = 512;
/// Default static runtime mass-traffic pod capacity.
pub(crate) const MAX_PODS: usize = 4096;
/// Maximum static worker lane-group slices supported by `partition_lane_groups`.
pub(crate) const MAX_WORKERS: usize = 8;

/// Lane flag: lane is active and stepped during mass-traffic passes.
pub(crate) const LANE_ACTIVE: u16 = 1 << 0;
/// Lane flag: pods reaching `length` wrap seamlessly back to the start of the lane.
pub(crate) const LANE_LOOPING: u16 = 1 << 1;

/// Pod flag: pod slot is live and active on its lane.
pub(crate) const POD_ALIVE: u32 = 1 << 0;
/// Pod flag: pod wraps when reaching the end of its lane instead of despawning.
pub(crate) const POD_LOOPING: u32 = 1 << 1;
/// Pod flag: pod position or velocity changed during the latest step.
pub(crate) const POD_DIRTY: u32 = 1 << 2;

/// Small epsilon squared for safe lane direction normalization.
const EPS_SQ: f64 = 1.0e-18;

/// Descriptor for one mass-traffic lane and its disjoint pod slice `[pod_start, pod_start + pod_count)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LaneDesc {
    /// Containing sector ID.
    pub(crate) sector_id: u32,
    /// Stable lane ID within the sector.
    pub(crate) lane_id: u32,
    /// World-space lane start point `[x, y, z]` in meters.
    pub(crate) start_pos: [f64; 3],
    /// World-space lane end point `[x, y, z]` in meters.
    pub(crate) end_pos: [f64; 3],
    /// Precomputed lane length in meters.
    pub(crate) length: f64,
    /// Precomputed unit direction vector from `start_pos` to `end_pos`.
    pub(crate) dir: [f64; 3],
    /// Nominal pod cruise speed limit in m/s.
    pub(crate) speed_limit: f32,
    /// Desired steady-state active pod population on this lane.
    pub(crate) target_pods: u16,
    /// Lane flag bitmask (`LANE_*`).
    pub(crate) flags: u16,
    /// Inclusive start index of this lane's pods in the sorted pod array.
    pub(crate) pod_start: u32,
    /// Number of pods belonging to this lane.
    pub(crate) pod_count: u32,
}

impl LaneDesc {
    /// All-zero sentinel lane descriptor for BSS initialization.
    pub(crate) const EMPTY: Self = Self {
        sector_id: 0,
        lane_id: 0,
        start_pos: [0.0; 3],
        end_pos: [0.0; 3],
        length: 0.0,
        dir: [0.0; 3],
        speed_limit: 0.0,
        target_pods: 0,
        flags: 0,
        pod_start: 0,
        pod_count: 0,
    };

    /// Construct a lane descriptor with precomputed length and unit direction vector.
    pub(crate) fn from_endpoints(
        sector_id: u32,
        lane_id: u32,
        start_pos: [f64; 3],
        end_pos: [f64; 3],
        speed_limit: f32,
        target_pods: u16,
        flags: u16,
    ) -> Self {
        let dx = end_pos[0] - start_pos[0];
        let dy = end_pos[1] - start_pos[1];
        let dz = end_pos[2] - start_pos[2];
        let len_sq = dx * dx + dy * dy + dz * dz;
        let (length, dir) = if len_sq > EPS_SQ && len_sq.is_finite() {
            let len = math::sqrt(len_sq);
            let inv = 1.0 / len;
            (len, [dx * inv, dy * inv, dz * inv])
        } else {
            (0.0, [1.0, 0.0, 0.0])
        };
        Self {
            sector_id,
            lane_id,
            start_pos,
            end_pos,
            length,
            dir,
            speed_limit,
            target_pods,
            flags,
            pod_start: 0,
            pod_count: 0,
        }
    }
}

/// State of one mass-traffic pod travelling along a lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PodState {
    /// Deterministic runtime ID of the pod.
    pub(crate) rid: u64,
    /// Containing sector ID.
    pub(crate) sector_id: u32,
    /// Owning lane ID within the sector.
    pub(crate) lane_id: u32,
    /// Arc distance along the lane in `[0.0, lane.length]` meters.
    pub(crate) dist_s: f64,
    /// Current forward speed along the lane in m/s.
    pub(crate) speed: f32,
    /// Current world-space position `[x, y, z]` in meters.
    pub(crate) pos: [f64; 3],
    /// Current world-space linear velocity `[vx, vy, vz]` in m/s.
    pub(crate) vel: [f32; 3],
    /// Pod flag bitmask (`POD_*`).
    pub(crate) flags: u32,
}

impl PodState {
    /// All-zero sentinel pod state for BSS initialization.
    pub(crate) const EMPTY: Self = Self {
        rid: 0,
        sector_id: 0,
        lane_id: 0,
        dist_s: 0.0,
        speed: 0.0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        flags: 0,
    };
}

/// Disjoint half-open lane slice `[first_lane, end_lane)` assigned to one parallel worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LaneSlice {
    /// Inclusive first lane index.
    pub(crate) first_lane: usize,
    /// Exclusive end lane index.
    pub(crate) end_lane: usize,
}

impl LaneSlice {
    /// Empty lane slice sentinel for fixed-size worker arrays.
    pub(crate) const EMPTY: Self = Self { first_lane: 0, end_lane: 0 };
}

/// Canonical ordering of lanes: `(sector_id, lane_id)` ascending.
#[inline]
pub(crate) fn cmp_lane(a: &LaneDesc, b: &LaneDesc) -> Ordering {
    a.sector_id.cmp(&b.sector_id).then_with(|| a.lane_id.cmp(&b.lane_id))
}

/// Canonical ordering of pods: `(sector_id, lane_id, rid)` ascending.
#[inline]
pub(crate) fn cmp_pod(a: &PodState, b: &PodState) -> Ordering {
    a.sector_id.cmp(&b.sector_id).then_with(|| a.lane_id.cmp(&b.lane_id)).then_with(|| a.rid.cmp(&b.rid))
}

/// Partition `lane_count` canonical lanes into disjoint `(sector_id, lane_id)` slices for `workers`.
pub(crate) fn partition_lane_groups(lane_count: usize, workers: usize) -> ([LaneSlice; MAX_WORKERS], usize) {
    let w = workers.clamp(1, MAX_WORKERS);
    let mut slices = [LaneSlice::EMPTY; MAX_WORKERS];
    if lane_count == 0 {
        return (slices, 0);
    }
    let active = w.min(lane_count);
    let base = lane_count / active;
    let rem = lane_count % active;
    let mut cursor = 0usize;
    for (i, slot) in slices.iter_mut().enumerate().take(active) {
        let len = base + usize::from(i < rem);
        *slot = LaneSlice { first_lane: cursor, end_lane: cursor + len };
        cursor += len;
    }
    (slices, active)
}

/// Sift down max-heap invariant for `lanes[0..end]` by canonical `(sector_id, lane_id)`.
fn sift_down_lanes(lanes: &mut [LaneDesc], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if cmp_lane(&lanes[largest], &lanes[left]) == Ordering::Less {
            largest = left;
        }
        let right = left + 1;
        if right < end && cmp_lane(&lanes[largest], &lanes[right]) == Ordering::Less {
            largest = right;
        }
        if largest == root {
            break;
        }
        lanes.swap(root, largest);
        root = largest;
    }
}

/// Sift down max-heap invariant for `pods[0..end]` by canonical `(sector_id, lane_id, rid)`.
fn sift_down_pods(pods: &mut [PodState], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if cmp_pod(&pods[largest], &pods[left]) == Ordering::Less {
            largest = left;
        }
        let right = left + 1;
        if right < end && cmp_pod(&pods[largest], &pods[right]) == Ordering::Less {
            largest = right;
        }
        if largest == root {
            break;
        }
        pods.swap(root, largest);
        root = largest;
    }
}

/// Single buffer of mass-traffic lanes and pods (one half of the double-buffered `LaneBuf[2]` pair).
pub(crate) struct LaneBuf<const L: usize, const P: usize> {
    /// Active lane count (`<= L`).
    pub(crate) lane_count: usize,
    /// Canonical lane descriptors sorted by `(sector_id, lane_id)`.
    pub(crate) lanes: [LaneDesc; L],
    /// Active pod count (`<= P`).
    pub(crate) pod_count: usize,
    /// Canonical pod states sorted by `(sector_id, lane_id, rid)`.
    pub(crate) pods: [PodState; P],
    /// Count of dropped lane registrations due to capacity limits.
    pub(crate) lane_overflow: u32,
    /// Count of dropped pod inserts due to capacity limits.
    pub(crate) pod_overflow: u32,
}

impl<const L: usize, const P: usize> LaneBuf<L, P> {
    /// Const-initialize an empty all-zero lane/pod buffer suitable for `.bss`.
    pub(crate) const fn new() -> Self {
        Self {
            lane_count: 0,
            lanes: [LaneDesc::EMPTY; L],
            pod_count: 0,
            pods: [PodState::EMPTY; P],
            lane_overflow: 0,
            pod_overflow: 0,
        }
    }

    /// Reset lane and pod counts to zero.
    pub(crate) fn clear(&mut self) {
        self.lane_count = 0;
        self.pod_count = 0;
        self.lane_overflow = 0;
        self.pod_overflow = 0;
    }

    /// Append one lane descriptor; returns `false` when lane capacity `L` is full.
    pub(crate) fn push_lane(&mut self, lane: LaneDesc) -> bool {
        if self.lane_count >= L {
            self.lane_overflow = self.lane_overflow.saturating_add(1);
            return false;
        }
        self.lanes[self.lane_count] = lane;
        self.lane_count += 1;
        true
    }

    /// Append one pod state; returns `false` when pod capacity `P` is full.
    pub(crate) fn push_pod(&mut self, pod: PodState) -> bool {
        if self.pod_count >= P {
            self.pod_overflow = self.pod_overflow.saturating_add(1);
            return false;
        }
        self.pods[self.pod_count] = pod;
        self.pod_count += 1;
        true
    }

    /// Binary-search canonical lane index matching `(sector_id, lane_id)`.
    pub(crate) fn find_lane(&self, sector_id: u32, lane_id: u32) -> Option<usize> {
        let mut lo = 0usize;
        let mut hi = self.lane_count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let l = &self.lanes[mid];
            match l.sector_id.cmp(&sector_id).then_with(|| l.lane_id.cmp(&lane_id)) {
                Ordering::Equal => return Some(mid),
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
            }
        }
        None
    }

    /// Compact dead pods, sort lanes and pods canonically, and rebuild per-lane pod slices.
    pub(crate) fn reindex_canonical(&mut self) {
        let ln = self.lane_count;
        if ln > 1 {
            for start in (0..ln / 2).rev() {
                sift_down_lanes(&mut self.lanes[..ln], start, ln);
            }
            for end in (1..ln).rev() {
                self.lanes.swap(0, end);
                sift_down_lanes(&mut self.lanes[..ln], 0, end);
            }
        }

        // Compact inactive pods before sorting live pods by `(sector_id, lane_id, rid)`.
        let old_p = self.pod_count.min(P);
        let mut live = 0usize;
        for read in 0..old_p {
            if (self.pods[read].flags & POD_ALIVE) == 0 {
                continue;
            }
            if live != read {
                self.pods[live] = self.pods[read];
            }
            live += 1;
        }
        for slot in &mut self.pods[live..old_p] {
            *slot = PodState::EMPTY;
        }
        self.pod_count = live;

        if live > 1 {
            for start in (0..live / 2).rev() {
                sift_down_pods(&mut self.pods[..live], start, live);
            }
            for end in (1..live).rev() {
                self.pods.swap(0, end);
                sift_down_pods(&mut self.pods[..live], 0, end);
            }
        }

        // Bind each lane's contiguous `[pod_start, pod_start + pod_count)` slice in one linear pass.
        let mut p = 0usize;
        for li in 0..ln {
            let sec = self.lanes[li].sector_id;
            let lid = self.lanes[li].lane_id;
            while p < live && (self.pods[p].sector_id, self.pods[p].lane_id) < (sec, lid) {
                p += 1;
            }
            let start = p;
            while p < live && self.pods[p].sector_id == sec && self.pods[p].lane_id == lid {
                p += 1;
            }
            self.lanes[li].pod_start = start as u32;
            self.lanes[li].pod_count = (p - start) as u32;
        }
    }

    /// Copy active lane table and pod slots from `src` into `self` before parallel lane-slice writes.
    pub(crate) fn copy_layout_from(&mut self, src: &Self) {
        self.lane_count = src.lane_count;
        self.lanes[..src.lane_count].copy_from_slice(&src.lanes[..src.lane_count]);
        self.pod_count = src.pod_count;
        self.pods[..src.pod_count].copy_from_slice(&src.pods[..src.pod_count]);
        self.lane_overflow = 0;
        self.pod_overflow = 0;
    }
}

/// Double-buffered standalone lane/pod store (`LaneBuf[2]`) for deterministic tests and stepping.
pub(crate) struct DoubleLaneTable<const L: usize, const P: usize> {
    /// Two alternating lane/pod buffers (`bufs[read_idx]` immutable, `bufs[read_idx ^ 1]` write target).
    pub(crate) bufs: [LaneBuf<L, P>; 2],
    /// Index of the current immutable read buffer (`0` or `1`).
    pub(crate) read_idx: usize,
    /// Monotonic deterministic pod runtime ID counter assigned on `MoveWorker` at join.
    pub(crate) next_rid: u64,
    /// Current simulation tick.
    pub(crate) tick: u64,
}

impl<const L: usize, const P: usize> DoubleLaneTable<L, P> {
    /// Const-initialize an empty double-buffered mass-traffic table.
    pub(crate) const fn new() -> Self {
        Self { bufs: [LaneBuf::new(), LaneBuf::new()], read_idx: 0, next_rid: 1, tick: 0 }
    }

    /// Clear both buffers and reset monotonic pod ID and tick counters.
    pub(crate) fn clear(&mut self) {
        self.bufs[0].clear();
        self.bufs[1].clear();
        self.read_idx = 0;
        self.next_rid = 1;
        self.tick = 0;
    }

    /// Immutable reference to the active read buffer `LaneBuf[read_idx]`.
    #[inline]
    pub(crate) fn read_buf(&self) -> &LaneBuf<L, P> {
        &self.bufs[self.read_idx]
    }

    /// Mutable reference to the active read buffer for pre-pass registration on `MoveWorker`.
    #[inline]
    pub(crate) fn read_buf_mut(&mut self) -> &mut LaneBuf<L, P> {
        &mut self.bufs[self.read_idx]
    }

    /// Synchronize lane layout from `read_idx` into `read_idx ^ 1` before parallel worker dispatch.
    pub(crate) fn prepare_write_buf(&mut self) {
        let r = self.read_idx;
        let w = r ^ 1;
        let (prev, next) = if r == 0 {
            let [a, b] = &mut self.bufs;
            (&*a, b)
        } else {
            let [a, b] = &mut self.bufs;
            (&*b, a)
        };
        next.copy_layout_from(prev);
        let _ = w;
    }

    /// Split immutable `prev` (`read_idx`) and mutable `next` (`read_idx ^ 1`) simultaneously.
    pub(crate) fn split_read_write(&mut self) -> (&LaneBuf<L, P>, &mut LaneBuf<L, P>) {
        if self.read_idx == 0 {
            let [a, b] = &mut self.bufs;
            (&*a, b)
        } else {
            let [a, b] = &mut self.bufs;
            (&*b, a)
        }
    }

    /// Flip the active double-buffer index after `MoveWorker` join commit.
    #[inline]
    pub(crate) fn flip(&mut self) {
        self.read_idx ^= 1;
    }
}

/// Cell-backed single lane/pod buffer enabling lock-free concurrent disjoint worker updates in `.bss`.
pub(crate) struct RuntimeLaneBuf<const L: usize, const P: usize> {
    /// Active lane count (`<= L`).
    pub(crate) lane_count: Cell<usize>,
    /// Canonical lane descriptors sorted by `(sector_id, lane_id)`.
    pub(crate) lanes: Cell<[LaneDesc; L]>,
    /// Active pod count (`<= P`).
    pub(crate) pod_count: Cell<usize>,
    /// Canonical pod states sorted by `(sector_id, lane_id, rid)`.
    pub(crate) pods: Cell<[PodState; P]>,
}

impl<const L: usize, const P: usize> RuntimeLaneBuf<L, P> {
    /// Const-initialize an empty cell-backed lane/pod buffer in `.bss`.
    pub(crate) const fn new() -> Self {
        Self {
            lane_count: Cell::new(0),
            lanes: Cell::new([LaneDesc::EMPTY; L]),
            pod_count: Cell::new(0),
            pods: Cell::new([PodState::EMPTY; P]),
        }
    }

    /// Clear lane and pod counts on `MoveWorker`.
    pub(crate) fn clear(&self) {
        self.lane_count.set(0);
        self.pod_count.set(0);
    }

    /// Append one lane descriptor on `MoveWorker`; returns `false` if full.
    pub(crate) fn push_lane(&self, lane: LaneDesc) -> bool {
        let i = self.lane_count.get();
        if i >= L {
            return false;
        }
        self.lanes.set_at(i, lane);
        self.lane_count.set(i + 1);
        true
    }

    /// Append one pod state on `MoveWorker`; returns `false` if full.
    pub(crate) fn push_pod(&self, pod: PodState) -> bool {
        let i = self.pod_count.get();
        if i >= P {
            return false;
        }
        self.pods.set_at(i, pod);
        self.pod_count.set(i + 1);
        true
    }

    /// Copy active lane table and pod slots from `src` on `MoveWorker` before worker dispatch.
    pub(crate) fn copy_layout_from(&self, src: &Self) {
        let ln = src.lane_count.get().min(L);
        for i in 0..ln {
            self.lanes.set_at(i, src.lanes.at(i));
        }
        self.lane_count.set(ln);
        let pn = src.pod_count.get().min(P);
        for i in 0..pn {
            self.pods.set_at(i, src.pods.at(i));
        }
        self.pod_count.set(pn);
    }

    /// Compact dead pods, sort canonically, and rebuild per-lane pod slices on `MoveWorker`.
    pub(crate) fn reindex_canonical(&self) {
        let ln = self.lane_count.get().min(L);
        self.lanes.with_mut(|lanes| {
            if ln > 1 {
                for start in (0..ln / 2).rev() {
                    sift_down_lanes(&mut lanes[..ln], start, ln);
                }
                for end in (1..ln).rev() {
                    lanes.swap(0, end);
                    sift_down_lanes(&mut lanes[..ln], 0, end);
                }
            }
        });

        let old_p = self.pod_count.get().min(P);
        let live = self.pods.with_mut(|pods| {
            let mut w = 0usize;
            for r in 0..old_p {
                if (pods[r].flags & POD_ALIVE) == 0 {
                    continue;
                }
                if w != r {
                    pods[w] = pods[r];
                }
                w += 1;
            }
            for slot in &mut pods[w..old_p] {
                *slot = PodState::EMPTY;
            }
            if w > 1 {
                for start in (0..w / 2).rev() {
                    sift_down_pods(&mut pods[..w], start, w);
                }
                for end in (1..w).rev() {
                    pods.swap(0, end);
                    sift_down_pods(&mut pods[..w], 0, end);
                }
            }
            w
        });
        self.pod_count.set(live);

        let mut p = 0usize;
        for li in 0..ln {
            let mut lane = self.lanes.at(li);
            while p < live
                && (self.pods.at(p).sector_id, self.pods.at(p).lane_id) < (lane.sector_id, lane.lane_id)
            {
                p += 1;
            }
            let start = p;
            while p < live
                && self.pods.at(p).sector_id == lane.sector_id
                && self.pods.at(p).lane_id == lane.lane_id
            {
                p += 1;
            }
            lane.pod_start = start as u32;
            lane.pod_count = (p - start) as u32;
            self.lanes.set_at(li, lane);
        }
    }

    /// Binary-search canonical lane index matching `(sector_id, lane_id)` on `MoveWorker`.
    pub(crate) fn find_lane(&self, sector_id: u32, lane_id: u32) -> Option<usize> {
        let mut lo = 0usize;
        let mut hi = self.lane_count.get().min(L);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let l = self.lanes.at(mid);
            match l.sector_id.cmp(&sector_id).then_with(|| l.lane_id.cmp(&lane_id)) {
                Ordering::Equal => return Some(mid),
                Ordering::Less => lo = mid + 1,
                Ordering::Greater => hi = mid,
            }
        }
        None
    }
}
