//! Zero-allocation binary puppet delta codec (`X4SA`) and canonical ascending-RID proxy apply table.
//! Carries compact distant-bubble entity states with smallest-three quaternion packing and IEEE CRC32.

use x4::lockstep;

/// Four-byte ASCII magic header identifying a Split-Attention puppet delta frame (`X4SA`).
pub const PUPPET_MAGIC: [u8; 4] = *b"X4SA";
/// Current `X4SA` binary wire protocol version.
pub const PUPPET_VERSION: u8 = 1;
/// Fixed header size in bytes (`magic[4] + ver + flags + count + tick + auth + bubble + reserved`).
pub const FRAME_HEADER_LEN: usize = 20;
/// Fixed integrity trailer size in bytes (IEEE 802.3 CRC32 little-endian `u32`).
pub const FRAME_TRAILER_LEN: usize = 4;
/// Total non-payload framing overhead per `X4SA` datagram (`24 bytes`).
pub const FRAME_OVERHEAD: usize = FRAME_HEADER_LEN + FRAME_TRAILER_LEN;
/// Serialized byte width of one `PuppetEntityDelta` record on the wire (`44 bytes`).
pub const DELTA_WIRE_BYTES: usize = 44;
/// Maximum entity deltas per MTU-safe `X4SA` UDP datagram (`24 * 44 + 24 = 1080 bytes < 1200 B MTU`).
pub const MAX_DELTAS_PER_FRAME: usize = 24;
/// Maximum serialized byte size of one `X4SA` frame (`1080 bytes`).
pub const MAX_FRAME_BYTES: usize = FRAME_OVERHEAD + MAX_DELTAS_PER_FRAME * DELTA_WIRE_BYTES;
/// Default fixed entity capacity of the runtime distant-bubble `PuppetTable`.
pub const DEFAULT_PUPPET_CAP: usize = 256;

/// Frame flag: emitted by a dedicated/parked server (`SERVER_SLOT = 0`).
pub const FRAME_FLAG_DEDICATED_SERVER: u8 = 1 << 0;
/// Frame flag: full bubble keyframe (sent on connect or periodic refresh).
pub const FRAME_FLAG_KEYFRAME: u8 = 1 << 1;
/// Frame flag: high-rate pre-merge burst leading into an `X4MR` atomic handover barrier.
pub const FRAME_FLAG_PRE_MERGE: u8 = 1 << 2;

/// Entity flag: entity is alive and active in its authoritative bubble.
pub const ENTITY_FLAG_ALIVE: u8 = 1 << 0;
/// Entity flag: entity weapons or turrets are currently firing.
pub const ENTITY_FLAG_FIRING: u8 = 1 << 1;
/// Entity flag: ship engines are currently boosting.
pub const ENTITY_FLAG_BOOSTING: u8 = 1 << 2;
/// Entity flag: ship travel drive is active.
pub const ENTITY_FLAG_TRAVEL_DRIVE: u8 = 1 << 3;
/// Entity flag: entity is docked at a station or carrier.
pub const ENTITY_FLAG_DOCKED: u8 = 1 << 4;
/// Entity flag: entity was destroyed (evict from remote `PuppetTable`).
pub const ENTITY_FLAG_DESTROYED: u8 = 1 << 5;
/// Entity flag: entity is crossing a sector/bubble boundary (pair with `X4MR` state patch).
pub const ENTITY_FLAG_BOUNDARY_CROSS: u8 = 1 << 6;
/// Entity flag: entity is directly piloted by a human player slot.
pub const ENTITY_FLAG_PLAYER_PILOTED: u8 = 1 << 7;

/// Compact AI order tag: no active order.
pub const ORDER_NONE: u8 = 0;
/// Compact AI order tag: fly/move to destination.
pub const ORDER_MOVE: u8 = 1;
/// Compact AI order tag: engage hostile target.
pub const ORDER_ATTACK: u8 = 2;
/// Compact AI order tag: dock at container.
pub const ORDER_DOCK: u8 = 3;
/// Compact AI order tag: trade ware run.
pub const ORDER_TRADE: u8 = 4;
/// Compact AI order tag: harvest resource field.
pub const ORDER_MINE: u8 = 5;
/// Compact AI order tag: patrol sector or zone.
pub const ORDER_PATROL: u8 = 6;
/// Compact AI order tag: evade/flee combat.
pub const ORDER_FLEE: u8 = 7;

/// Reciprocal square root of 2 (`1 / sqrt(2)`) used for smallest-three quaternion packing bounds.
const INV_SQRT2: f32 = core::f32::consts::FRAC_1_SQRT_2;
/// Signed 10-bit quantization half-range (`-511..=+511`, biased by `+511` into `0..=1022`).
const QUAT_QUANT_MAX: i32 = 511;

/// Deterministic pure-`core` `f32` square root via bit-level initial guess and 4 Newton-Raphson steps.
fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    0.5 * (y + x / y)
}

/// Normalize a single `f32` for deterministic wire serialization (`-0.0` and non-finite -> `+0.0`).
#[inline]
fn canon_f32(v: f32) -> f32 {
    if !v.is_finite() || v == 0.0 { 0.0 } else { v }
}

/// Pack a unit quaternion `[x, y, z, w]` into 32 bits using smallest-three 10-bit quantization (< 0.07 deg error).
pub fn pack_quat(q: [f32; 4]) -> u32 {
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
        let rounded = if scaled >= 0.0 { (scaled + 0.5) as i32 } else { (scaled - 0.5) as i32 };
        let biased = (rounded.clamp(-QUAT_QUANT_MAX, QUAT_QUANT_MAX) + QUAT_QUANT_MAX) as u32;
        packed |= (biased & 0x3ff) << shift;
        shift = shift.saturating_sub(10);
    }
    packed
}

/// Unpack a smallest-three 32-bit packed quaternion back into a normalized `[x, y, z, w]` quaternion.
pub fn unpack_quat(packed: u32) -> [f32; 4] {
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

/// Compact 44-byte authoritative state delta for one entity inside a distant non-local bubble.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PuppetEntityDelta {
    /// Authoritative entity runtime ID (`rid`).
    pub rid: u64,
    /// Containing sector ID.
    pub sector_id: u32,
    /// Sector-local position `[x, y, z]` in meters.
    pub pos: [f32; 3],
    /// Linear velocity `[vx, vy, vz]` in m/s.
    pub vel: [f32; 3],
    /// Smallest-three 32-bit packed orientation quaternion (`pack_quat`).
    pub quat_packed: u32,
    /// Hull integrity percentage (`0..=100`).
    pub hull_pct: u8,
    /// Shield integrity percentage (`0..=100`).
    pub shield_pct: u8,
    /// Compact active AI order tag (`ORDER_*`).
    pub order_tag: u8,
    /// Entity status bitmask (`ENTITY_FLAG_*`).
    pub flags: u8,
}

impl PuppetEntityDelta {
    /// Placeholder zeroed entity delta for fixed-array initialization.
    pub const EMPTY: Self = Self {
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

    /// Return a canonicalized copy (`-0.0`/non-finite -> `+0.0`, percentages clamped to `0..=100`).
    pub fn canonicalize(self) -> Self {
        Self {
            rid: self.rid,
            sector_id: self.sector_id,
            pos: [canon_f32(self.pos[0]), canon_f32(self.pos[1]), canon_f32(self.pos[2])],
            vel: [canon_f32(self.vel[0]), canon_f32(self.vel[1]), canon_f32(self.vel[2])],
            quat_packed: self.quat_packed,
            hull_pct: self.hull_pct.min(100),
            shield_pct: self.shield_pct.min(100),
            order_tag: self.order_tag,
            flags: self.flags,
        }
    }

    /// Return `true` if every integer field and IEEE-754 float bit pattern matches `other`.
    pub fn bit_eq(&self, other: &Self) -> bool {
        self.rid == other.rid
            && self.sector_id == other.sector_id
            && self.pos[0].to_bits() == other.pos[0].to_bits()
            && self.pos[1].to_bits() == other.pos[1].to_bits()
            && self.pos[2].to_bits() == other.pos[2].to_bits()
            && self.vel[0].to_bits() == other.vel[0].to_bits()
            && self.vel[1].to_bits() == other.vel[1].to_bits()
            && self.vel[2].to_bits() == other.vel[2].to_bits()
            && self.quat_packed == other.quat_packed
            && self.hull_pct == other.hull_pct
            && self.shield_pct == other.shield_pct
            && self.order_tag == other.order_tag
            && self.flags == other.flags
    }
}

/// Decoded header of one `X4SA` puppet delta datagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PuppetFrameHeader {
    /// Authoritative simulation tick at which these puppet states were sampled.
    pub tick: u64,
    /// Slot emitting the frame (`0` = dedicated server, `1..=16` = bubble owner slot).
    pub authority_slot: u8,
    /// Canonical bubble identifier (`1..=16`) owning these entities.
    pub bubble_id: u8,
    /// Frame bitflags (`FRAME_FLAG_*`).
    pub frame_flags: u8,
    /// Number of `PuppetEntityDelta` records carried in this frame (`0..=MAX_DELTAS_PER_FRAME`).
    pub entry_count: u16,
}

/// Errors produced by `PuppetDeltaCodec::encode_frame` and `PuppetDeltaCodec::decode_frame`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PuppetCodecError {
    /// Caller's output slice is too small for the encoded frame or decoded deltas.
    BufferTooSmall,
    /// Input delta count exceeds `MAX_DELTAS_PER_FRAME`.
    TooManyDeltas,
    /// Frame does not start with `PUPPET_MAGIC` (`X4SA`).
    BadMagic,
    /// Frame header version byte is not `PUPPET_VERSION`.
    UnsupportedVersion(u8),
    /// Frame byte slice is shorter than `FRAME_OVERHEAD` or its declared entry payload.
    TruncatedFrame,
    /// Trailing IEEE CRC32 did not match locally computed CRC32 over header + payload.
    ChecksumMismatch {
        /// CRC32 read from the frame trailer.
        expected: u32,
        /// CRC32 computed over `data[..len - 4]`.
        actual: u32,
    },
    /// Frame declares an invalid entry count or trailing byte mismatch.
    MalformedPayload,
}

/// Compute standard IEEE 802.3 CRC32 (reflected polynomial `0xEDB8_8320`), matching `merkle_resync`.
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320u32 & mask);
        }
    }
    !crc
}

/// Write a `u16` in little-endian into `dst[off..off + 2]`.
#[inline]
fn put_u16(dst: &mut [u8], off: usize, v: u16) {
    dst[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

/// Write a `u32` in little-endian into `dst[off..off + 4]`.
#[inline]
fn put_u32(dst: &mut [u8], off: usize, v: u32) {
    dst[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

/// Write a `u64` in little-endian into `dst[off..off + 8]`.
#[inline]
fn put_u64(dst: &mut [u8], off: usize, v: u64) {
    dst[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

/// Read a little-endian `u16` from `src[off..off + 2]`.
#[inline]
fn get_u16(src: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([src[off], src[off + 1]])
}

/// Read a little-endian `u32` from `src[off..off + 4]`.
#[inline]
fn get_u32(src: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([src[off], src[off + 1], src[off + 2], src[off + 3]])
}

/// Read a little-endian `u64` from `src[off..off + 8]`.
#[inline]
fn get_u64(src: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        src[off],
        src[off + 1],
        src[off + 2],
        src[off + 3],
        src[off + 4],
        src[off + 5],
        src[off + 6],
        src[off + 7],
    ])
}

/// Sort `deltas` in-place by ascending `rid` via insertion sort (`len <= MAX_DELTAS_PER_FRAME`).
fn sort_deltas_by_rid(deltas: &mut [PuppetEntityDelta]) {
    for i in 1..deltas.len() {
        let key = deltas[i];
        let mut j = i;
        while j > 0 && deltas[j - 1].rid > key.rid {
            deltas[j] = deltas[j - 1];
            j -= 1;
        }
        deltas[j] = key;
    }
}

/// Zero-allocation encoder and fail-closed decoder for `X4SA` puppet delta datagrams.
pub struct PuppetDeltaCodec;

impl PuppetDeltaCodec {
    /// Return the exact serialized wire length in bytes for `count` entity deltas.
    pub const fn encoded_len(count: usize) -> usize {
        FRAME_OVERHEAD + count * DELTA_WIRE_BYTES
    }

    /// Encode `header` and `deltas` (canonicalized and sorted by ascending `rid`) with CRC32 into `out`.
    pub fn encode_frame(
        header: PuppetFrameHeader,
        deltas: &[PuppetEntityDelta],
        out: &mut [u8],
    ) -> Result<usize, PuppetCodecError> {
        let count = deltas.len();
        if count > MAX_DELTAS_PER_FRAME {
            return Err(PuppetCodecError::TooManyDeltas);
        }
        let total_len = Self::encoded_len(count);
        if out.len() < total_len {
            return Err(PuppetCodecError::BufferTooSmall);
        }

        let mut sorted = [PuppetEntityDelta::EMPTY; MAX_DELTAS_PER_FRAME];
        for (dst, &src) in sorted.iter_mut().zip(deltas.iter()) {
            *dst = src.canonicalize();
        }
        sort_deltas_by_rid(&mut sorted[..count]);

        out[0..4].copy_from_slice(&PUPPET_MAGIC);
        out[4] = PUPPET_VERSION;
        out[5] = header.frame_flags;
        put_u16(out, 6, count as u16);
        put_u64(out, 8, header.tick);
        out[16] = header.authority_slot;
        out[17] = header.bubble_id;
        put_u16(out, 18, 0);

        let mut off = FRAME_HEADER_LEN;
        for d in &sorted[..count] {
            put_u64(out, off, d.rid);
            put_u32(out, off + 8, d.sector_id);
            put_u32(out, off + 12, d.pos[0].to_bits());
            put_u32(out, off + 16, d.pos[1].to_bits());
            put_u32(out, off + 20, d.pos[2].to_bits());
            put_u32(out, off + 24, d.vel[0].to_bits());
            put_u32(out, off + 28, d.vel[1].to_bits());
            put_u32(out, off + 32, d.vel[2].to_bits());
            put_u32(out, off + 36, d.quat_packed);
            out[off + 40] = d.hull_pct;
            out[off + 41] = d.shield_pct;
            out[off + 42] = d.order_tag;
            out[off + 43] = d.flags;
            off += DELTA_WIRE_BYTES;
        }

        let crc = crc32_ieee(&out[..off]);
        put_u32(out, off, crc);
        Ok(total_len)
    }

    /// Validate magic, version, length, and CRC32, then decode deltas into `out_deltas`.
    pub fn decode_frame(
        data: &[u8],
        out_deltas: &mut [PuppetEntityDelta],
    ) -> Result<(PuppetFrameHeader, usize), PuppetCodecError> {
        if data.len() < FRAME_OVERHEAD {
            return Err(PuppetCodecError::TruncatedFrame);
        }
        if data[0..4] != PUPPET_MAGIC {
            return Err(PuppetCodecError::BadMagic);
        }
        if data[4] != PUPPET_VERSION {
            return Err(PuppetCodecError::UnsupportedVersion(data[4]));
        }
        let frame_flags = data[5];
        let entry_count = get_u16(data, 6);
        let count = usize::from(entry_count);
        if count > MAX_DELTAS_PER_FRAME {
            return Err(PuppetCodecError::MalformedPayload);
        }
        let expected_len = Self::encoded_len(count);
        if data.len() < expected_len {
            return Err(PuppetCodecError::TruncatedFrame);
        }
        if data.len() != expected_len {
            return Err(PuppetCodecError::MalformedPayload);
        }
        if out_deltas.len() < count {
            return Err(PuppetCodecError::BufferTooSmall);
        }

        let trailer_off = expected_len - FRAME_TRAILER_LEN;
        let expected_crc = get_u32(data, trailer_off);
        let actual_crc = crc32_ieee(&data[..trailer_off]);
        if expected_crc != actual_crc {
            return Err(PuppetCodecError::ChecksumMismatch { expected: expected_crc, actual: actual_crc });
        }

        let header = PuppetFrameHeader {
            tick: get_u64(data, 8),
            authority_slot: data[16],
            bubble_id: data[17],
            frame_flags,
            entry_count,
        };

        let mut off = FRAME_HEADER_LEN;
        for dst in out_deltas.iter_mut().take(count) {
            *dst = PuppetEntityDelta {
                rid: get_u64(data, off),
                sector_id: get_u32(data, off + 8),
                pos: [
                    f32::from_bits(get_u32(data, off + 12)),
                    f32::from_bits(get_u32(data, off + 16)),
                    f32::from_bits(get_u32(data, off + 20)),
                ],
                vel: [
                    f32::from_bits(get_u32(data, off + 24)),
                    f32::from_bits(get_u32(data, off + 28)),
                    f32::from_bits(get_u32(data, off + 32)),
                ],
                quat_packed: get_u32(data, off + 36),
                hull_pct: data[off + 40],
                shield_pct: data[off + 41],
                order_tag: data[off + 42],
                flags: data[off + 43],
            }
            .canonicalize();
            off += DELTA_WIRE_BYTES;
        }

        Ok((header, count))
    }
}

/// One live distant-bubble proxy record stored inside `PuppetTable`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PuppetEntry {
    /// Latest canonical entity delta received from the bubble authority.
    pub delta: PuppetEntityDelta,
    /// Simulation tick of the most recent accepted update for this entity.
    pub last_tick: u64,
    /// Authoritative slot ID that produced `delta`.
    pub authority_slot: u8,
    /// Bubble ID that owned this entity when `delta` was emitted.
    pub bubble_id: u8,
}

impl PuppetEntry {
    /// Empty placeholder entry for fixed-array initialization.
    pub const EMPTY: Self =
        Self { delta: PuppetEntityDelta::EMPTY, last_tick: 0, authority_slot: 0, bubble_id: 0 };
}

/// Summary returned by `PuppetTable::apply_frame`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PuppetApplyReport {
    /// New distant puppet entries inserted in ascending `rid` order.
    pub inserted: u32,
    /// Existing puppet entries updated in place.
    pub updated: u32,
    /// Destroyed or dead puppet entries evicted from the table.
    pub removed: u32,
    /// Deltas ignored because they belonged to the client's own local high-attention bubble.
    pub ignored_local: u32,
    /// Out-of-order stale deltas dropped (`header.tick < entry.last_tick`).
    pub stale_dropped: u32,
    /// Current live entry count in `PuppetTable`.
    pub table_len: usize,
    /// Canonical 64-bit digest over all live entries in ascending `rid` order.
    pub table_digest: u64,
}

/// Fixed-capacity canonical ascending-RID proxy table for distant non-local bubbles (`no_std`).
#[derive(Clone, Copy, Debug)]
pub struct PuppetTable<const CAP: usize> {
    /// Live remote proxy entries maintained strictly sorted by ascending `delta.rid`.
    entries: [PuppetEntry; CAP],
    /// Number of valid entries in `entries[..len]`.
    len: usize,
    /// Cached canonical 64-bit digest of `entries[..len]`.
    digest: u64,
}

impl<const CAP: usize> PuppetTable<CAP> {
    /// Const-initialize an empty canonical puppet table.
    pub const fn new() -> Self {
        Self { entries: [PuppetEntry::EMPTY; CAP], len: 0, digest: 0 }
    }

    /// Clear all proxy entries and reset the table digest.
    pub fn clear(&mut self) {
        self.len = 0;
        self.digest = 0;
    }

    /// Return the number of live remote puppet entries.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Return `true` when no remote puppet entries are stored.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Borrow all live entries in strictly ascending `rid` order.
    pub fn as_slice(&self) -> &[PuppetEntry] {
        &self.entries[..self.len]
    }

    /// Look up one remote puppet by `rid` in `O(log N)` time.
    pub fn get(&self, rid: u64) -> Option<&PuppetEntry> {
        self.entries[..self.len]
            .binary_search_by_key(&rid, |e| e.delta.rid)
            .ok()
            .map(|idx| &self.entries[idx])
    }

    /// Return the canonical 64-bit digest over all live entries in ascending `rid` order.
    pub const fn digest(&self) -> u64 {
        self.digest
    }

    /// Recompute `self.digest` from `self.entries[..self.len]` in ascending `rid` order.
    fn refresh_digest(&mut self) {
        let mut h = lockstep::mix(0x5834_5341_5055_5031 ^ (self.len as u64));
        for e in &self.entries[..self.len] {
            let d = e.delta;
            h = lockstep::mix(h ^ d.rid);
            h = lockstep::mix(h ^ (u64::from(d.sector_id) << 32 | u64::from(d.quat_packed)));
            let p01 = (u64::from(d.pos[0].to_bits()) << 32) | u64::from(d.pos[1].to_bits());
            let p2v0 = (u64::from(d.pos[2].to_bits()) << 32) | u64::from(d.vel[0].to_bits());
            let v12 = (u64::from(d.vel[1].to_bits()) << 32) | u64::from(d.vel[2].to_bits());
            let meta = (u64::from(d.hull_pct) << 24)
                | (u64::from(d.shield_pct) << 16)
                | (u64::from(d.order_tag) << 8)
                | u64::from(d.flags);
            h = lockstep::mix(h ^ p01);
            h = lockstep::mix(h ^ p2v0);
            h = lockstep::mix(h ^ v12);
            h = lockstep::mix(h ^ meta);
        }
        self.digest = h;
    }

    /// Apply one decoded `X4SA` frame in ascending `rid` order, skipping the client's local bubble.
    pub fn apply_frame(
        &mut self,
        header: PuppetFrameHeader,
        deltas: &[PuppetEntityDelta],
        local_bubble_id: u8,
    ) -> PuppetApplyReport {
        if header.bubble_id != 0 && header.bubble_id == local_bubble_id {
            return PuppetApplyReport {
                ignored_local: deltas.len() as u32,
                table_len: self.len,
                table_digest: self.digest,
                ..PuppetApplyReport::default()
            };
        }

        // Canonicalize and sort an incoming batch up to MAX_DELTAS_PER_FRAME by ascending rid.
        let count = deltas.len().min(MAX_DELTAS_PER_FRAME);
        let mut sorted = [PuppetEntityDelta::EMPTY; MAX_DELTAS_PER_FRAME];
        for (dst, &src) in sorted.iter_mut().zip(deltas.iter().take(count)) {
            *dst = src.canonicalize();
        }
        sort_deltas_by_rid(&mut sorted[..count]);

        let mut report = PuppetApplyReport::default();
        for &delta in &sorted[..count] {
            if delta.rid == 0 {
                continue;
            }
            let dead = (delta.flags & ENTITY_FLAG_DESTROYED) != 0 || (delta.flags & ENTITY_FLAG_ALIVE) == 0;
            match self.entries[..self.len].binary_search_by_key(&delta.rid, |e| e.delta.rid) {
                Ok(idx) => {
                    if header.tick < self.entries[idx].last_tick {
                        report.stale_dropped += 1;
                        continue;
                    }
                    if dead {
                        for k in idx..self.len - 1 {
                            self.entries[k] = self.entries[k + 1];
                        }
                        self.len -= 1;
                        self.entries[self.len] = PuppetEntry::EMPTY;
                        report.removed += 1;
                    } else {
                        self.entries[idx] = PuppetEntry {
                            delta,
                            last_tick: header.tick,
                            authority_slot: header.authority_slot,
                            bubble_id: header.bubble_id,
                        };
                        report.updated += 1;
                    }
                }
                Err(insert_pos) => {
                    if dead || self.len >= CAP {
                        continue;
                    }
                    let mut k = self.len;
                    while k > insert_pos {
                        self.entries[k] = self.entries[k - 1];
                        k -= 1;
                    }
                    self.entries[insert_pos] = PuppetEntry {
                        delta,
                        last_tick: header.tick,
                        authority_slot: header.authority_slot,
                        bubble_id: header.bubble_id,
                    };
                    self.len += 1;
                    report.inserted += 1;
                }
            }
        }

        self.refresh_digest();
        report.table_len = self.len;
        report.table_digest = self.digest;
        report
    }

    /// Evict all puppet entries in `sector_id` (used when merging `sector_id` into local high attention).
    pub fn evict_sector(&mut self, sector_id: u32) -> u32 {
        let mut write = 0usize;
        let mut evicted = 0u32;
        for read in 0..self.len {
            if self.entries[read].delta.sector_id == sector_id {
                evicted += 1;
            } else {
                if write != read {
                    self.entries[write] = self.entries[read];
                }
                write += 1;
            }
        }
        for slot in &mut self.entries[write..self.len] {
            *slot = PuppetEntry::EMPTY;
        }
        self.len = write;
        self.refresh_digest();
        evicted
    }
}

impl<const CAP: usize> Default for PuppetTable<CAP> {
    /// Default empty canonical puppet table.
    fn default() -> Self {
        Self::new()
    }
}
