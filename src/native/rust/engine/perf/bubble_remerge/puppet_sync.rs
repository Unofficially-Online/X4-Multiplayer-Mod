//! Part 2 — Zero-allocation safe `X4SA` puppet state capture and guarded live entity apply.
//! Uses verified `x4::data` offsets (`component`, `positional`, `destructible`, `navigation_controller`,
//! `pathing_state`, `shield_group`) with `#![forbid(unsafe_code)]` guarded reads/writes.

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{
    component, component_lifecycle, destructible, navigation_controller, pathing_state, positional, sector,
    shield_group,
};
use x4::float::{to_i32_c, to_u32_c};
use x4::{Address, image};

/// Four-byte ASCII magic header matching `perf_engine::split_attention::puppet::PUPPET_MAGIC`.
pub(super) const PUPPET_MAGIC: [u8; 4] = *b"X4SA";
/// Current `X4SA` binary wire protocol version.
pub(super) const PUPPET_VERSION: u8 = 1;
/// Fixed header size in bytes (`20 B`).
pub(super) const FRAME_HEADER_LEN: usize = 20;
/// Fixed integrity trailer size in bytes (IEEE CRC32, `4 B`).
pub(super) const FRAME_TRAILER_LEN: usize = 4;
/// Total framing overhead per `X4SA` datagram (`24 B`).
pub(super) const FRAME_OVERHEAD: usize = FRAME_HEADER_LEN + FRAME_TRAILER_LEN;
/// Serialized byte size of one `PuppetEntityDelta` record (`44 B`).
pub(super) const DELTA_WIRE_BYTES: usize = 44;
/// Maximum deltas per MTU-safe `X4SA` datagram (`24 * 44 + 24 = 1080 B < 1200 B`).
pub(super) const MAX_DELTAS_PER_FRAME: usize = 24;

/// Entity flag: entity is alive and active in its authoritative bubble.
pub(super) const ENTITY_FLAG_ALIVE: u8 = 1 << 0;
/// Entity flag: entity is destroyed (evict proxy, never write transforms).
pub(super) const ENTITY_FLAG_DESTROYED: u8 = 1 << 5;
/// Entity flag: entity is crossing a sector/bubble boundary.
#[allow(dead_code)]
pub(super) const ENTITY_FLAG_BOUNDARY_CROSS: u8 = 1 << 6;

/// Compact AI order tag: no active order.
pub(super) const ORDER_NONE: u8 = 0;
/// Compact AI order tag: fly/move to destination.
pub(super) const ORDER_MOVE: u8 = 1;
/// Compact AI order tag: patrol sector or zone.
pub(super) const ORDER_PATROL: u8 = 6;

/// Maximum parent-chain hops when resolving an entity's containing `U::Sector`.
const MAX_PARENT_HOPS: usize = 12;
/// Reciprocal square root of 2 (`1 / sqrt(2)`) for smallest-three quaternion packing bounds.
const INV_SQRT2: f32 = core::f32::consts::FRAC_1_SQRT_2;
/// Signed 10-bit quantization half-range (`-511..=+511`).
const QUAT_QUANT_MAX: i32 = 511;

/// Cumulative live entities captured into `X4SA` puppet deltas (`brm_puppets_cap`).
static PUPPETS_CAPTURED: AtomicU64 = AtomicU64::new(0);
/// Cumulative incoming `X4SA` puppet deltas applied cleanly (`brm_puppets_app`).
static PUPPETS_APPLIED: AtomicU64 = AtomicU64::new(0);

/// Wire-compatible 44-byte `X4SA` puppet delta matching `perf_engine::split_attention::puppet`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PuppetEntityDelta {
    /// Authoritative entity runtime ID (`rid`).
    pub(super) rid: u64,
    /// Containing sector identifier (`sector_rid as u32`).
    pub(super) sector_id: u32,
    /// Sector/zone-local position `[x, y, z]` in meters.
    pub(super) pos: [f32; 3],
    /// Linear velocity `[vx, vy, vz]` in m/s.
    pub(super) vel: [f32; 3],
    /// Smallest-three 32-bit packed orientation quaternion (`pack_quat`).
    pub(super) quat_packed: u32,
    /// Hull integrity percentage (`0..=100`).
    pub(super) hull_pct: u8,
    /// Shield integrity percentage (`0..=100`).
    pub(super) shield_pct: u8,
    /// Compact active flight/order tag (`ORDER_*`).
    pub(super) order_tag: u8,
    /// Entity status bitmask (`ENTITY_FLAG_*`).
    pub(super) flags: u8,
}

impl PuppetEntityDelta {
    /// Zeroed placeholder delta for fixed-size stack arrays.
    pub(super) const EMPTY: Self = Self {
        rid: 0,
        sector_id: 0,
        pos: [0.0; 3],
        vel: [0.0; 3],
        quat_packed: 0,
        hull_pct: 0,
        shield_pct: 0,
        order_tag: ORDER_NONE,
        flags: 0,
    };

    /// Return `true` when every float coordinate and velocity lane is finite.
    pub(super) fn is_finite(&self) -> bool {
        self.pos.iter().all(|v| v.is_finite()) && self.vel.iter().all(|v| v.is_finite())
    }
}

/// Fail-closed outcome returned by `apply_puppet_to_entity_banks`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ApplyOutcome {
    /// Mode 1 (`observe`): verified live entity readable without writing memory.
    ObservedOnly,
    /// Mode 2 (`active`): transform, velocity, and health/shields applied safely.
    Applied,
    /// Rejected because entity pointer was null, unreadable, dead, or detached from universe.
    DeadOrInvalid,
    /// Rejected because live `component::RUNTIME_ID` did not match `delta.rid`.
    IdentityMismatch,
    /// Rejected because `delta` contained non-finite floats or destroyed flag.
    RejectedPayload,
    /// Rejected because a guarded memory write failed on a read-only or unmapped page.
    WriteFailed,
}

/// Deterministic pure-`core` `f32` square root via bit-level seed and 4 Newton-Raphson iterations.
fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000); // x4_build_table: not an RVA
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    0.5 * (y + x / y)
}

/// Normalize `-0.0` and non-finite `f32` values to `+0.0` for canonical wire determinism.
#[inline]
fn canon_f32(v: f32) -> f32 {
    if !v.is_finite() || v == 0.0 { 0.0 } else { v }
}

/// Pack a unit quaternion `[x, y, z, w]` into 32 bits via smallest-three 10-bit quantization.
pub(super) fn pack_quat(q: [f32; 4]) -> u32 {
    let mut c = [canon_f32(q[0]), canon_f32(q[1]), canon_f32(q[2]), canon_f32(q[3])];
    let norm_sq = c[0] * c[0] + c[1] * c[1] + c[2] * c[2] + c[3] * c[3];
    if norm_sq <= 1.0e-12 {
        c = [0.0, 0.0, 0.0, 1.0];
    } else {
        let inv = 1.0 / sqrt_f32(norm_sq);
        c = [c[0] * inv, c[1] * inv, c[2] * inv, c[3] * inv];
    }
    let mut largest = 0usize;
    let mut best_abs = c[0].abs();
    for (i, &val) in c.iter().enumerate().skip(1) {
        let a = val.abs();
        if a > best_abs {
            best_abs = a;
            largest = i;
        }
    }
    if c[largest] < 0.0 {
        for v in &mut c {
            *v = -*v;
        }
    }
    let mut packed = (largest as u32) << 30;
    let mut shift = 20u32;
    for (i, &val) in c.iter().enumerate() {
        if i == largest {
            continue;
        }
        let clamped = (val / INV_SQRT2).clamp(-1.0, 1.0);
        let scaled = clamped * (QUAT_QUANT_MAX as f32);
        let rounded =
            if scaled >= 0.0 { to_i32_c(f64::from(scaled + 0.5)) } else { to_i32_c(f64::from(scaled - 0.5)) };
        let biased = (rounded.clamp(-QUAT_QUANT_MAX, QUAT_QUANT_MAX) + QUAT_QUANT_MAX) as u32;
        packed |= (biased & 0x3ff) << shift;
        shift = shift.saturating_sub(10);
    }
    packed
}

/// Unpack a smallest-three 32-bit packed quaternion back into a normalized `[x, y, z, w]` quaternion.
pub(super) fn unpack_quat(packed: u32) -> [f32; 4] {
    let largest = ((packed >> 30) & 0x3) as usize;
    let mut out = [0.0f32; 4];
    let mut sum_sq = 0.0f32;
    let mut shift = 20u32;
    for (i, slot) in out.iter_mut().enumerate() {
        if i == largest {
            continue;
        }
        let raw = ((packed >> shift) & 0x3ff) as i32;
        let signed = (raw - QUAT_QUANT_MAX).clamp(-QUAT_QUANT_MAX, QUAT_QUANT_MAX);
        let val = (signed as f32 / QUAT_QUANT_MAX as f32) * INV_SQRT2;
        *slot = val;
        sum_sq += val * val;
        shift = shift.saturating_sub(10);
    }
    out[largest] = sqrt_f32((1.0 - sum_sq).max(0.0));
    out
}

/// Convert X4's 3x3 orthonormal basis rows `[r0, r1, r2]` (`pathing_state + 0x10..+0x3f`) to `[x, y, z, w]`.
pub(super) fn rot_matrix_to_quat(r0: [f32; 3], r1: [f32; 3], r2: [f32; 3]) -> [f32; 4] {
    let m00 = canon_f32(r0[0]);
    let m01 = canon_f32(r0[1]);
    let m02 = canon_f32(r0[2]);
    let m10 = canon_f32(r1[0]);
    let m11 = canon_f32(r1[1]);
    let m12 = canon_f32(r1[2]);
    let m20 = canon_f32(r2[0]);
    let m21 = canon_f32(r2[1]);
    let m22 = canon_f32(r2[2]);
    let trace = m00 + m11 + m22;
    if trace > 0.0 {
        let s = sqrt_f32(trace + 1.0) * 2.0;
        if s > 1.0e-6 {
            return [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s];
        }
    }
    if m00 > m11 && m00 > m22 {
        let s = sqrt_f32((1.0 + m00 - m11 - m22).max(1.0e-12)) * 2.0;
        [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
    } else if m11 > m22 {
        let s = sqrt_f32((1.0 + m11 - m00 - m22).max(1.0e-12)) * 2.0;
        [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]
    } else {
        let s = sqrt_f32((1.0 + m22 - m00 - m11).max(1.0e-12)) * 2.0;
        [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
    }
}

/// Convert a unit quaternion `[x, y, z, w]` back into X4's 3x3 basis rows `[r0, r1, r2]`.
pub(super) fn quat_to_rot_matrix(q: [f32; 4]) -> [[f32; 3]; 3] {
    let [x, y, z, w] = q;
    let xx = x * x;
    let yy = y * y;
    let zz = z * z;
    let xy = x * y;
    let xz = x * z;
    let yz = y * z;
    let wx = w * x;
    let wy = w * y;
    let wz = w * z;
    [
        [1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy)],
        [2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx)],
        [2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy)],
    ]
}

/// Compute standard IEEE 802.3 CRC32 (reflected `0xEDB8_8320`) matching `X4SA` / `X4MR` wire trailers.
pub(super) fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32; // x4_build_table: not an RVA
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320u32 & mask); // x4_build_table: not an RVA
        }
    }
    !crc
}

/// Encode up to `MAX_DELTAS_PER_FRAME` puppet deltas into a wire-compatible `X4SA` datagram.
pub(super) fn encode_x4sa_frame(
    tick: u64,
    authority_slot: u8,
    bubble_id: u8,
    frame_flags: u8,
    deltas: &[PuppetEntityDelta],
    out: &mut [u8],
) -> Option<usize> {
    let count = deltas.len();
    if count > MAX_DELTAS_PER_FRAME {
        return None;
    }
    let total = FRAME_OVERHEAD + count * DELTA_WIRE_BYTES;
    if out.len() < total {
        return None;
    }
    out[0..4].copy_from_slice(&PUPPET_MAGIC);
    out[4] = PUPPET_VERSION;
    out[5] = frame_flags;
    out[6..8].copy_from_slice(&(count as u16).to_le_bytes());
    out[8..16].copy_from_slice(&tick.to_le_bytes());
    out[16] = authority_slot;
    out[17] = bubble_id;
    out[18..20].copy_from_slice(&0u16.to_le_bytes());

    let mut off = FRAME_HEADER_LEN;
    for d in deltas {
        out[off..off + 8].copy_from_slice(&d.rid.to_le_bytes());
        out[off + 8..off + 12].copy_from_slice(&d.sector_id.to_le_bytes());
        out[off + 12..off + 16].copy_from_slice(&canon_f32(d.pos[0]).to_bits().to_le_bytes());
        out[off + 16..off + 20].copy_from_slice(&canon_f32(d.pos[1]).to_bits().to_le_bytes());
        out[off + 20..off + 24].copy_from_slice(&canon_f32(d.pos[2]).to_bits().to_le_bytes());
        out[off + 24..off + 28].copy_from_slice(&canon_f32(d.vel[0]).to_bits().to_le_bytes());
        out[off + 28..off + 32].copy_from_slice(&canon_f32(d.vel[1]).to_bits().to_le_bytes());
        out[off + 32..off + 36].copy_from_slice(&canon_f32(d.vel[2]).to_bits().to_le_bytes());
        out[off + 36..off + 40].copy_from_slice(&d.quat_packed.to_le_bytes());
        out[off + 40] = d.hull_pct.min(100);
        out[off + 41] = d.shield_pct.min(100);
        out[off + 42] = d.order_tag;
        out[off + 43] = d.flags;
        off += DELTA_WIRE_BYTES;
    }
    let crc = crc32_ieee(&out[..off]);
    out[off..off + 4].copy_from_slice(&crc.to_le_bytes());
    Some(total)
}

/// Validate magic, version, length, and IEEE CRC32 of an `X4SA` datagram and decode into `out`.
pub(super) fn decode_x4sa_frame(data: &[u8], out: &mut [PuppetEntityDelta]) -> Option<(u64, u8, usize)> {
    if data.len() < FRAME_OVERHEAD || data[0..4] != PUPPET_MAGIC || data[4] != PUPPET_VERSION {
        return None;
    }
    let count = usize::from(u16::from_le_bytes([data[6], data[7]]));
    let expected = FRAME_OVERHEAD + count * DELTA_WIRE_BYTES;
    if count > MAX_DELTAS_PER_FRAME || data.len() != expected || out.len() < count {
        return None;
    }
    let trailer = expected - FRAME_TRAILER_LEN;
    let rx_crc = u32::from_le_bytes([data[trailer], data[trailer + 1], data[trailer + 2], data[trailer + 3]]);
    if rx_crc != crc32_ieee(&data[..trailer]) {
        return None;
    }
    let tick =
        u64::from_le_bytes([data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15]]);
    let bubble_id = data[17];
    let mut off = FRAME_HEADER_LEN;
    for dst in out.iter_mut().take(count) {
        *dst = PuppetEntityDelta {
            rid: u64::from_le_bytes([
                data[off],
                data[off + 1],
                data[off + 2],
                data[off + 3],
                data[off + 4],
                data[off + 5],
                data[off + 6],
                data[off + 7],
            ]),
            sector_id: u32::from_le_bytes([data[off + 8], data[off + 9], data[off + 10], data[off + 11]]),
            pos: [
                canon_f32(f32::from_bits(u32::from_le_bytes([
                    data[off + 12],
                    data[off + 13],
                    data[off + 14],
                    data[off + 15],
                ]))),
                canon_f32(f32::from_bits(u32::from_le_bytes([
                    data[off + 16],
                    data[off + 17],
                    data[off + 18],
                    data[off + 19],
                ]))),
                canon_f32(f32::from_bits(u32::from_le_bytes([
                    data[off + 20],
                    data[off + 21],
                    data[off + 22],
                    data[off + 23],
                ]))),
            ],
            vel: [
                canon_f32(f32::from_bits(u32::from_le_bytes([
                    data[off + 24],
                    data[off + 25],
                    data[off + 26],
                    data[off + 27],
                ]))),
                canon_f32(f32::from_bits(u32::from_le_bytes([
                    data[off + 28],
                    data[off + 29],
                    data[off + 30],
                    data[off + 31],
                ]))),
                canon_f32(f32::from_bits(u32::from_le_bytes([
                    data[off + 32],
                    data[off + 33],
                    data[off + 34],
                    data[off + 35],
                ]))),
            ],
            quat_packed: u32::from_le_bytes([data[off + 36], data[off + 37], data[off + 38], data[off + 39]]),
            hull_pct: data[off + 40].min(100),
            shield_pct: data[off + 41].min(100),
            order_tag: data[off + 42],
            flags: data[off + 43],
        };
        off += DELTA_WIRE_BYTES;
    }
    Some((tick, bubble_id, count))
}

/// Resolve an entity's containing `U::Sector` ID by walking `component::PARENT` safely up to 12 hops.
fn resolve_sector_id(object: Address, hint_sector: u32) -> u32 {
    if !image::mapped(sector::global::VTABLE.rva) {
        return hint_sector;
    }
    let sector_vt = image::address(sector::global::VTABLE.rva).value();
    let mut cur = object;
    for _ in 0..MAX_PARENT_HOPS {
        let Some(parent) = cur.offset(component::PARENT.offset).read::<usize>() else {
            break;
        };
        if parent == 0 {
            break;
        }
        cur = Address::new(parent);
        if cur.read::<usize>() == Some(sector_vt)
            && let Some(rid) = cur.offset(component::RUNTIME_ID.offset).read::<u64>()
        {
            return rid as u32;
        }
    }
    hint_sector
}

/// Read the active `navigation_controller` bank index (`0` or `1`), defaulting to `0` when unmapped.
pub(super) fn active_nav_bank() -> u32 {
    if !image::mapped(navigation_controller::proposed::global::BANK_READ.rva) {
        return 0;
    }
    image::address(navigation_controller::proposed::global::BANK_READ.rva)
        .read::<u32>()
        .filter(|&b| b <= 1)
        .unwrap_or(0)
}

/// Convert a positive `(value, maximum)` pair into a clamped integer percentage (`0..=100`).
fn to_pct(value: f64, maximum: f64) -> u8 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if !maximum.is_finite() || maximum <= 0.0 {
        return 100;
    }
    let scaled = ((value / maximum).clamp(0.0, 1.0) * 100.0) + 0.5;
    to_u32_c(scaled).min(100) as u8
}

/// Map X4's `pathing_state::FLIGHT_BEHAVIOUR` code to compact `X4SA` order tags.
const fn flight_behaviour_to_order(code: u32) -> u8 {
    match code {
        0 => ORDER_NONE,
        1..=5 => ORDER_MOVE,
        _ => ORDER_PATROL,
    }
}

/// Safe memory access abstraction for guarded live X4 reads/writes and offline unit-test fixtures.
pub(super) trait EntityMem {
    /// Read `out.len()` bytes from `addr`; returns `false` on any unreadable/unmapped byte.
    fn read_bytes(&self, addr: usize, out: &mut [u8]) -> bool;

    /// Write `data` to `addr`; returns `false` on any unwritable/unmapped byte.
    fn write_bytes(&mut self, addr: usize, data: &[u8]) -> bool;

    /// Read one `u8` at `addr`.
    fn read_u8(&self, addr: usize) -> Option<u8> {
        let mut b = [0u8; 1];
        self.read_bytes(addr, &mut b).then_some(b[0])
    }

    /// Read one little-endian `u32` at `addr`.
    fn read_u32(&self, addr: usize) -> Option<u32> {
        let mut b = [0u8; 4];
        self.read_bytes(addr, &mut b).then(|| u32::from_le_bytes(b))
    }

    /// Read one little-endian `u64` at `addr`.
    fn read_u64(&self, addr: usize) -> Option<u64> {
        let mut b = [0u8; 8];
        self.read_bytes(addr, &mut b).then(|| u64::from_le_bytes(b))
    }

    /// Read one native pointer-sized `usize` at `addr`.
    fn read_usize(&self, addr: usize) -> Option<usize> {
        let mut b = [0u8; size_of::<usize>()];
        self.read_bytes(addr, &mut b).then(|| usize::from_le_bytes(b))
    }

    /// Read one little-endian `f64` at `addr`.
    fn read_f64(&self, addr: usize) -> Option<f64> {
        self.read_u64(addr).map(f64::from_bits)
    }

    /// Read a 16-byte SIMD vector `[f32; 4]` at `addr`.
    fn read_f32x4(&self, addr: usize) -> Option<[f32; 4]> {
        let mut b = [0u8; 16];
        if !self.read_bytes(addr, &mut b) {
            return None;
        }
        Some([
            f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            f32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            f32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            f32::from_le_bytes([b[12], b[13], b[14], b[15]]),
        ])
    }

    /// Write a 16-byte SIMD vector `[f32; 4]` at `addr`.
    fn write_f32x4(&mut self, addr: usize, v: [f32; 4]) -> bool {
        let mut b = [0u8; 16];
        b[0..4].copy_from_slice(&v[0].to_le_bytes());
        b[4..8].copy_from_slice(&v[1].to_le_bytes());
        b[8..12].copy_from_slice(&v[2].to_le_bytes());
        b[12..16].copy_from_slice(&v[3].to_le_bytes());
        self.write_bytes(addr, &b)
    }

    /// Write one little-endian `f64` at `addr`.
    fn write_f64(&mut self, addr: usize, v: f64) -> bool {
        self.write_bytes(addr, &v.to_le_bytes())
    }
}

/// Live guarded X4 process memory accessor using `x4::Address::read_into` and `write_bytes`.
pub(super) struct LiveX4Mem;

impl EntityMem for LiveX4Mem {
    /// Guarded read from live X4 address `addr`.
    fn read_bytes(&self, addr: usize, out: &mut [u8]) -> bool {
        addr != 0 && Address::new(addr).read_into(out)
    }

    /// Guarded write to live X4 address `addr`.
    fn write_bytes(&mut self, addr: usize, data: &[u8]) -> bool {
        addr != 0 && Address::new(addr).write_bytes(data)
    }
}

/// Safely capture one X4 ship/positional entity through `mem` using verified `x4::data` offsets.
pub(super) fn capture_entity_mem<M: EntityMem>(
    mem: &M,
    obj_addr: usize,
    bank_idx: u32,
    hint_sector: u32,
    hull_max_hint: f64,
    resolve_live_sector: bool,
) -> Option<PuppetEntityDelta> {
    if obj_addr == 0 || bank_idx > 1 {
        return None;
    }
    let rid = mem.read_u64(obj_addr + component::RUNTIME_ID.offset)?;
    if rid == 0 {
        return None;
    }
    let in_universe = mem.read_u8(obj_addr + component::IN_UNIVERSE.offset)?;
    let lifecycle = mem.read_u8(obj_addr + component::LIFECYCLE)?;
    if in_universe == 0 || lifecycle >= component_lifecycle::proposed::DEAD as u8 {
        return None;
    }
    let ctrl_ptr = mem.read_usize(obj_addr + positional::MOVEMENT_CONTROLLER)?;
    if ctrl_ptr == 0 {
        return None;
    }
    let slots_ptr = mem.read_usize(ctrl_ptr + navigation_controller::STATE_SLOTS)?;
    if slots_ptr == 0 {
        return None;
    }
    let bank = slots_ptr + bank_idx as usize * pathing_state::BANK_SIZE as usize;
    let pos4 = mem.read_f32x4(bank + pathing_state::TRANSFORM)?;
    let r0 = mem.read_f32x4(bank + pathing_state::proposed::ROTATION)?;
    let r1 = mem.read_f32x4(bank + pathing_state::proposed::ROTATION + 0x10)?;
    let r2 = mem.read_f32x4(bank + pathing_state::proposed::ROTATION + 0x20)?;
    let vel4 = mem.read_f32x4(bank + pathing_state::proposed::LINEAR_VELOCITY)?;
    let behaviour = mem.read_u32(bank + pathing_state::FLIGHT_BEHAVIOUR).unwrap_or(0);

    let hull = mem.read_f64(obj_addr + destructible::HULL).unwrap_or(hull_max_hint);
    let hull_pct = to_pct(hull, hull_max_hint);

    let shield_pct = match mem.read_usize(obj_addr + destructible::SHIELD_GROUP) {
        Some(sg_ptr) if sg_ptr != 0 => {
            let cur = mem.read_f64(sg_ptr + shield_group::proposed::VALUE).unwrap_or(0.0);
            let max = mem.read_f64(sg_ptr + shield_group::proposed::MAXIMUM).unwrap_or(0.0);
            to_pct(cur, max)
        }
        _ => 0,
    };

    let quat = rot_matrix_to_quat([r0[0], r0[1], r0[2]], [r1[0], r1[1], r1[2]], [r2[0], r2[1], r2[2]]);
    let sector_id = if resolve_live_sector {
        resolve_sector_id(Address::new(obj_addr), hint_sector)
    } else {
        hint_sector
    };
    let delta = PuppetEntityDelta {
        rid,
        sector_id,
        pos: [canon_f32(pos4[0]), canon_f32(pos4[1]), canon_f32(pos4[2])],
        vel: [canon_f32(vel4[0]), canon_f32(vel4[1]), canon_f32(vel4[2])],
        quat_packed: pack_quat(quat),
        hull_pct,
        shield_pct,
        order_tag: flight_behaviour_to_order(behaviour),
        flags: ENTITY_FLAG_ALIVE,
    };
    PUPPETS_CAPTURED.fetch_add(1, Relaxed);
    Some(delta)
}

/// Safely capture one live X4 ship/positional entity into an `X4SA` `PuppetEntityDelta` using `bank_idx`.
pub(super) fn capture_entity_from_banks(
    object: Address,
    bank_idx: u32,
    hint_sector: u32,
    hull_max_hint: f64,
) -> Option<PuppetEntityDelta> {
    capture_entity_mem(&LiveX4Mem, object.value(), bank_idx, hint_sector, hull_max_hint, true)
}

/// Capture one live X4 entity using the running image's active `BANK_READ` index.
#[allow(dead_code)]
pub(super) fn capture_entity(
    object: Address,
    hint_sector: u32,
    hull_max_hint: f64,
) -> Option<PuppetEntityDelta> {
    capture_entity_from_banks(object, active_nav_bank(), hint_sector, hull_max_hint)
}

/// Apply one incoming `X4SA` puppet delta through `mem` with fail-closed identity and liveness guards.
pub(super) fn apply_puppet_mem<M: EntityMem>(
    mem: &mut M,
    obj_addr: usize,
    delta: &PuppetEntityDelta,
    hull_max_hint: f64,
    write_live: bool,
) -> ApplyOutcome {
    if delta.rid == 0 || !delta.is_finite() || (delta.flags & ENTITY_FLAG_DESTROYED) != 0 {
        return ApplyOutcome::RejectedPayload;
    }
    if obj_addr == 0 {
        return ApplyOutcome::DeadOrInvalid;
    }
    let Some(live_rid) = mem.read_u64(obj_addr + component::RUNTIME_ID.offset) else {
        return ApplyOutcome::DeadOrInvalid;
    };
    if live_rid != delta.rid {
        return ApplyOutcome::IdentityMismatch;
    }
    let Some(in_universe) = mem.read_u8(obj_addr + component::IN_UNIVERSE.offset) else {
        return ApplyOutcome::DeadOrInvalid;
    };
    let Some(lifecycle) = mem.read_u8(obj_addr + component::LIFECYCLE) else {
        return ApplyOutcome::DeadOrInvalid;
    };
    if in_universe == 0 || lifecycle >= component_lifecycle::proposed::DEAD as u8 {
        return ApplyOutcome::DeadOrInvalid;
    }
    let Some(ctrl_ptr) = mem.read_usize(obj_addr + positional::MOVEMENT_CONTROLLER) else {
        return ApplyOutcome::DeadOrInvalid;
    };
    if ctrl_ptr == 0 {
        return ApplyOutcome::DeadOrInvalid;
    }
    let Some(slots_ptr) = mem.read_usize(ctrl_ptr + navigation_controller::STATE_SLOTS) else {
        return ApplyOutcome::DeadOrInvalid;
    };
    if slots_ptr == 0 {
        return ApplyOutcome::DeadOrInvalid;
    }
    if !write_live {
        return ApplyOutcome::ObservedOnly;
    }

    let pos4 = [canon_f32(delta.pos[0]), canon_f32(delta.pos[1]), canon_f32(delta.pos[2]), 1.0f32];
    let vel4 = [canon_f32(delta.vel[0]), canon_f32(delta.vel[1]), canon_f32(delta.vel[2]), 0.0f32];
    let rot = quat_to_rot_matrix(unpack_quat(delta.quat_packed));
    let r0 = [rot[0][0], rot[0][1], rot[0][2], 0.0f32];
    let r1 = [rot[1][0], rot[1][1], rot[1][2], 0.0f32];
    let r2 = [rot[2][0], rot[2][1], rot[2][2], 0.0f32];

    // Write both pathing-state banks so read/write bank swap at the next tick sees identical state.
    for bank_idx in 0..2usize {
        let bank = slots_ptr + bank_idx * pathing_state::BANK_SIZE as usize;
        if !mem.write_f32x4(bank + pathing_state::TRANSFORM, pos4)
            || !mem.write_f32x4(bank + pathing_state::proposed::ROTATION, r0)
            || !mem.write_f32x4(bank + pathing_state::proposed::ROTATION + 0x10, r1)
            || !mem.write_f32x4(bank + pathing_state::proposed::ROTATION + 0x20, r2)
            || !mem.write_f32x4(bank + pathing_state::proposed::LINEAR_VELOCITY, vel4)
        {
            return ApplyOutcome::WriteFailed;
        }
    }

    if hull_max_hint.is_finite() && hull_max_hint > 0.0 {
        let target_hull = hull_max_hint * (f64::from(delta.hull_pct.min(100)) / 100.0);
        if !mem.write_f64(obj_addr + destructible::HULL, target_hull) {
            return ApplyOutcome::WriteFailed;
        }
    }

    if let Some(sg_ptr) = mem.read_usize(obj_addr + destructible::SHIELD_GROUP)
        && sg_ptr != 0
        && let Some(max_shield) = mem.read_f64(sg_ptr + shield_group::proposed::MAXIMUM)
        && max_shield.is_finite()
        && max_shield > 0.0
    {
        let target_shield = max_shield * (f64::from(delta.shield_pct.min(100)) / 100.0);
        if !mem.write_f64(sg_ptr + shield_group::proposed::VALUE, target_shield) {
            return ApplyOutcome::WriteFailed;
        }
    }

    PUPPETS_APPLIED.fetch_add(1, Relaxed);
    ApplyOutcome::Applied
}

/// Apply one incoming `X4SA` puppet delta onto a live X4 entity with guarded writes (fail-closed).
/// Rejects stale cross-sector deltas or sudden >50 km pre-warp snaps so warped ships are never pulled back.
pub(super) fn apply_puppet_to_entity_banks(
    object: Address,
    delta: &PuppetEntityDelta,
    hull_max_hint: f64,
    write_live: bool,
) -> ApplyOutcome {
    if write_live && delta.sector_id != 0 {
        let live_sec = resolve_sector_id(object, 0);
        if live_sec == 0 || live_sec != delta.sector_id {
            return ApplyOutcome::RejectedPayload;
        }
        let mem = LiveX4Mem;
        if let Some(ctrl_ptr) = mem.read_usize(object.value() + positional::MOVEMENT_CONTROLLER)
            && ctrl_ptr != 0
            && let Some(slots_ptr) = mem.read_usize(ctrl_ptr + navigation_controller::STATE_SLOTS)
            && slots_ptr != 0
        {
            let bank = slots_ptr + active_nav_bank() as usize * pathing_state::BANK_SIZE as usize;
            if let Some(cur_pos) = mem.read_f32x4(bank + pathing_state::TRANSFORM) {
                let dx = f64::from(delta.pos[0]) - f64::from(cur_pos[0]);
                let dy = f64::from(delta.pos[1]) - f64::from(cur_pos[1]);
                let dz = f64::from(delta.pos[2]) - f64::from(cur_pos[2]);
                // Guard against cross-zone / post-warp snapbacks (> 50 km jump in one frame).
                if dx * dx + dy * dy + dz * dz > 50_000.0 * 50_000.0 {
                    return ApplyOutcome::RejectedPayload;
                }
            }
        }
    }
    apply_puppet_mem(&mut LiveX4Mem, object.value(), delta, hull_max_hint, write_live)
}

/// Return cumulative live entities captured into `X4SA` deltas (`brm_puppets_cap`).
pub(super) fn puppets_captured() -> u64 {
    PUPPETS_CAPTURED.load(Relaxed)
}

/// Return cumulative incoming `X4SA` deltas applied cleanly (`brm_puppets_app`).
pub(super) fn puppets_applied() -> u64 {
    PUPPETS_APPLIED.load(Relaxed)
}

/// Reset capture and apply counters cleanly.
pub(super) fn reset_stats() {
    PUPPETS_CAPTURED.store(0, Relaxed);
    PUPPETS_APPLIED.store(0, Relaxed);
}
