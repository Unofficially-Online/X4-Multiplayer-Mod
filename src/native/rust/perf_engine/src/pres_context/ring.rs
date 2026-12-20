//! Per-client 3-slot monotonic `SampleRing` for presentation snapshots captured at `slot 3` end.
//! Keeps Client 1 and Clients 2..N isolated and prevents A-B-A backward presentation jumps.
use core::sync::atomic::{
    AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::{Cell, math};

/// Number of slots per client ring: `S(N-1)`, `S(N)`, and one spare write slot.
pub(crate) const RING_SLOTS: usize = 3;
/// Maximum client slots supported in the default static ring table (`0..16`).
pub(crate) const MAX_CLIENTS: usize = 16;

/// Immutable presentation identity and kinematics snapshot captured once per step at `slot 3` end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ClientSnapshot {
    /// Simulation step tick when captured.
    pub tick: u64,
    /// Simulation clock in seconds at capture.
    pub sim_time: f64,
    /// Client slot identifier (`1` for host/client 1, `2..N` for remote clients).
    pub slot_id: u32,
    /// Runtime ID of this client's player entity.
    pub player_rid: u64,
    /// Runtime ID of this client's controlled ship.
    pub ship_rid: u64,
    /// Runtime ID of this client's current sector.
    pub sector_rid: u64,
    /// Runtime ID of this client's selected target.
    pub target_rid: u64,
    /// Camera position `[x, y, z]` in meters.
    pub camera_pos: [f64; 3],
    /// Camera orientation quaternion `[x, y, z, w]`.
    pub camera_rot: [f32; 4],
    /// Controlled ship linear velocity `[vx, vy, vz]` in m/s.
    pub ship_vel: [f32; 3],
}

impl ClientSnapshot {
    /// Zeroed placeholder snapshot before the first step is captured.
    pub(crate) const EMPTY: Self = Self {
        tick: 0,
        sim_time: 0.0,
        slot_id: 0,
        player_rid: 0,
        ship_rid: 0,
        sector_rid: 0,
        target_rid: 0,
        camera_pos: [0.0; 3],
        camera_rot: [0.0, 0.0, 0.0, 1.0],
        ship_vel: [0.0; 3],
    };
}

/// Interpolated presentation sample between `S(N-1)` and `S(N)` with monotonic timestamping.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InterpolatedSample {
    /// Tick of the earlier bracketing snapshot `S(N-1)`.
    pub prev_tick: u64,
    /// Tick of the latest snapshot `S(N)`.
    pub curr_tick: u64,
    /// Effective monotonic presentation time used to compute `alpha`.
    pub present_time: f64,
    /// Clamped interpolation fraction in `[0.0, 1.0]`.
    pub alpha: f64,
    /// Client slot identifier from `S(N)`.
    pub slot_id: u32,
    /// Player runtime ID from `S(N)`.
    pub player_rid: u64,
    /// Ship runtime ID from `S(N)`.
    pub ship_rid: u64,
    /// Sector runtime ID from `S(N)`.
    pub sector_rid: u64,
    /// Target runtime ID from `S(N)`.
    pub target_rid: u64,
    /// Interpolated camera position `[x, y, z]`.
    pub camera_pos: [f64; 3],
    /// Shortest-arc normalized interpolated camera orientation `[x, y, z, w]`.
    pub camera_rot: [f32; 4],
    /// Interpolated ship velocity `[vx, vy, vz]`.
    pub ship_vel: [f32; 3],
}

/// Read-only per-frame presentation context bound for one client on the presentation thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PresContext {
    /// Published view-cache bank index pinned for this frame.
    pub bank: u32,
    /// Published step tick pinned for this frame.
    pub tick: u64,
    /// Sampled client presentation state.
    pub sample: InterpolatedSample,
}

/// Lock-free 3-slot monotonic snapshot ring for a single client.
pub(crate) struct SampleRing {
    /// Three snapshot slots rotated by `published % 3`.
    slots: [Cell<ClientSnapshot>; RING_SLOTS],
    /// Total snapshots published into this ring (monotonically increasing).
    published: AtomicU64,
    /// IEEE-754 bit pattern of the highest presentation time ever sampled.
    last_present_time_bits: AtomicU64,
    /// Count of calls where `present_time` regressed and was clamped to `last_present_time`.
    clamped_backward: AtomicU64,
}

impl SampleRing {
    /// Create an empty 3-slot sample ring at compile time.
    pub(crate) const fn new() -> Self {
        Self {
            slots: [const { Cell::new(ClientSnapshot::EMPTY) }; RING_SLOTS],
            published: AtomicU64::new(0),
            last_present_time_bits: AtomicU64::new(f64::NEG_INFINITY.to_bits()),
            clamped_backward: AtomicU64::new(0),
        }
    }

    /// Clear published history and reset monotonic presentation time tracking.
    pub(crate) fn reset(&self) {
        self.published.store(0, Release);
        self.last_present_time_bits.store(f64::NEG_INFINITY.to_bits(), Release);
        self.clamped_backward.store(0, Relaxed);
    }

    /// Record one completed step snapshot outside any `pslot_enter` scope (single writer).
    pub(crate) fn push(&self, snapshot: ClientSnapshot) {
        let count = self.published.load(Relaxed);
        let idx = (count % RING_SLOTS as u64) as usize;
        self.slots[idx].set(snapshot);
        self.published.store(count.wrapping_add(1), Release);
    }

    /// Number of snapshots published into this ring so far.
    pub(crate) fn published_count(&self) -> u64 {
        self.published.load(Acquire)
    }

    /// Count of backward-time sample requests clamped to maintain monotonicity.
    pub(crate) fn clamped_backward(&self) -> u64 {
        self.clamped_backward.load(Relaxed)
    }

    /// Read a consistent `(prev, curr)` snapshot pair without blocking the writer.
    fn read_pair(&self) -> Option<(ClientSnapshot, ClientSnapshot)> {
        for _ in 0..8 {
            let count = self.published.load(Acquire);
            if count == 0 {
                return None;
            }
            let curr_idx = ((count - 1) % RING_SLOTS as u64) as usize;
            let prev_idx = if count >= 2 { ((count - 2) % RING_SLOTS as u64) as usize } else { curr_idx };
            let curr = self.slots[curr_idx].get();
            let prev = self.slots[prev_idx].get();
            if self.published.load(Acquire) == count {
                return Some((prev, curr));
            }
        }
        None
    }

    /// Advance `last_present_time` monotonically, clamping any regressing timestamp.
    fn monotonic_time(&self, present_time: f64) -> f64 {
        let mut bits = self.last_present_time_bits.load(Acquire);
        loop {
            let last = f64::from_bits(bits);
            if present_time < last {
                self.clamped_backward.fetch_add(1, Relaxed);
                return last;
            }
            if present_time.to_bits() == bits {
                return present_time;
            }
            match self.last_present_time_bits.compare_exchange_weak(
                bits,
                present_time.to_bits(),
                AcqRel,
                Acquire,
            ) {
                Ok(_) => return present_time,
                Err(actual) => bits = actual,
            }
        }
    }

    /// Sample an interpolated pose at `present_time` with clamped `[0, 1]` alpha and strict monotonicity.
    pub(crate) fn sample_for(&self, present_time: f64) -> Option<InterpolatedSample> {
        if !present_time.is_finite() {
            return None;
        }
        let (prev, curr) = self.read_pair()?;
        let effective_time = self.monotonic_time(present_time);
        let same_space = prev.sector_rid == curr.sector_rid && prev.ship_rid == curr.ship_rid;
        let dt = curr.sim_time - prev.sim_time;
        let alpha = if !same_space || dt <= 0.0 || !dt.is_finite() {
            1.0
        } else {
            ((effective_time - prev.sim_time) / dt).clamp(0.0, 1.0)
        };
        let camera_pos = lerp3_f64(prev.camera_pos, curr.camera_pos, alpha);
        let camera_rot = nlerp_quat(prev.camera_rot, curr.camera_rot, alpha as f32);
        let ship_vel = lerp3_f32(prev.ship_vel, curr.ship_vel, alpha as f32);
        Some(InterpolatedSample {
            prev_tick: prev.tick,
            curr_tick: curr.tick,
            present_time: effective_time,
            alpha,
            slot_id: curr.slot_id,
            player_rid: curr.player_rid,
            ship_rid: curr.ship_rid,
            sector_rid: curr.sector_rid,
            target_rid: curr.target_rid,
            camera_pos,
            camera_rot,
            ship_vel,
        })
    }
}

/// Fixed-capacity table of isolated per-client sample rings (zero heap allocation).
pub(crate) struct ClientRingTable<const N: usize = MAX_CLIENTS> {
    /// One independent 3-slot ring per client slot index.
    rings: [SampleRing; N],
}

impl<const N: usize> ClientRingTable<N> {
    /// Create a table of `N` empty per-client sample rings at compile time.
    pub(crate) const fn new() -> Self {
        Self { rings: [const { SampleRing::new() }; N] }
    }

    /// Reset all client rings in the table.
    pub(crate) fn reset(&self) {
        for ring in &self.rings {
            ring.reset();
        }
    }

    /// Push a snapshot into the ring for `snapshot.slot_id`; returns `false` if out of range.
    pub(crate) fn capture(&self, snapshot: ClientSnapshot) -> bool {
        let Some(ring) = self.rings.get(snapshot.slot_id as usize) else {
            return false;
        };
        ring.push(snapshot);
        true
    }

    /// Sample the isolated ring for `slot_id` at `present_time`.
    pub(crate) fn sample_for(&self, slot_id: u32, present_time: f64) -> Option<InterpolatedSample> {
        self.rings.get(slot_id as usize)?.sample_for(present_time)
    }

    /// Return a reference to the ring for `slot_id`, if in range.
    pub(crate) fn ring(&self, slot_id: u32) -> Option<&SampleRing> {
        self.rings.get(slot_id as usize)
    }

    /// Sum of backward-clamped sample requests across all client rings.
    pub(crate) fn total_clamped_backward(&self) -> u64 {
        self.rings.iter().map(SampleRing::clamped_backward).sum()
    }
}

/// Linearly interpolate a 3D `f64` vector by `alpha` in `[0.0, 1.0]`.
fn lerp3_f64(a: [f64; 3], b: [f64; 3], alpha: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * alpha, a[1] + (b[1] - a[1]) * alpha, a[2] + (b[2] - a[2]) * alpha]
}

/// Linearly interpolate a 3D `f32` vector by `alpha` in `[0.0, 1.0]`.
fn lerp3_f32(a: [f32; 3], b: [f32; 3], alpha: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * alpha, a[1] + (b[1] - a[1]) * alpha, a[2] + (b[2] - a[2]) * alpha]
}

/// Shortest-arc normalized linear interpolation between two quaternions `[x, y, z, w]`.
fn nlerp_quat(a: [f32; 4], b: [f32; 4], alpha: f32) -> [f32; 4] {
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let sign = if dot < 0.0 { -1.0f32 } else { 1.0f32 };
    let q = [
        a[0] + (b[0] * sign - a[0]) * alpha,
        a[1] + (b[1] * sign - a[1]) * alpha,
        a[2] + (b[2] * sign - a[2]) * alpha,
        a[3] + (b[3] * sign - a[3]) * alpha,
    ];
    let len_sq = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
    let len = math::sqrtf(len_sq);
    if !len.is_finite() || len <= 1e-12 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
}
