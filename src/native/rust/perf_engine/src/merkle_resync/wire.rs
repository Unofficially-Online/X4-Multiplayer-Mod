//! Zero-allocation `#![no_std]` binary wire framing and zero-pause async resync session.
//! Drives root mismatch detection, subtree exchange, delta streaming, and canonical barrier apply.

use core::cmp::Ordering;

use super::patch::{EntityPatch, WakePatch};
use super::protocol::MAX_ROUNDS;
use super::tree::MAX_SECTORS;

/// Four-byte ASCII magic header identifying a Merkle resync wire frame (`X4MR`).
pub const WIRE_MAGIC: [u8; 4] = *b"X4MR";
/// Current binary wire protocol version byte.
pub const WIRE_VERSION: u8 = 1;
/// Fixed header size in bytes: magic(4) + version(1) + tag(1) + flags(2) + payload_len(4).
pub const WIRE_HEADER_LEN: usize = 12;
/// Fixed integrity trailer size in bytes: IEEE 802.3 CRC32 (little-endian `u32`).
pub const WIRE_TRAILER_LEN: usize = 4;
/// Total non-payload framing overhead per wire message (`WIRE_HEADER_LEN + WIRE_TRAILER_LEN`).
pub const WIRE_OVERHEAD: usize = WIRE_HEADER_LEN + WIRE_TRAILER_LEN;
/// Maximum payload bytes accepted by `encode_msg` and `decode_msg`.
pub const WIRE_MAX_PAYLOAD: usize = 2048;

/// Maximum `EntityPatch` entries carried in one `SectorPatchChunk` wire message.
pub const MAX_CHUNK_ENTITIES: usize = 16;
/// Maximum `WakePatch` entries carried in one `WakePatchBatch` wire message.
pub const MAX_WAKE_BATCH: usize = 32;
/// Serialized byte size of one `EntityPatch` record on the wire.
pub const ENTITY_PATCH_WIRE_BYTES: usize = 60;
/// Serialized byte size of one `WakePatch` record on the wire.
pub const WAKE_PATCH_WIRE_BYTES: usize = 24;
/// Serialized payload length of `RootAnnounce` in bytes.
pub const ROOT_ANNOUNCE_PAYLOAD_LEN: usize = 24;
/// Serialized payload length of `SubtreeRequest` in bytes.
pub const SUBTREE_REQUEST_PAYLOAD_LEN: usize = 52;
/// Fixed header size inside a `SectorPatchChunk` payload.
pub const SECTOR_CHUNK_HEADER_LEN: usize = 24;
/// Fixed header size inside a `WakePatchBatch` payload.
pub const WAKE_BATCH_HEADER_LEN: usize = 16;
/// Serialized payload length of `ApplyBarrierAck` in bytes.
pub const APPLY_BARRIER_ACK_PAYLOAD_LEN: usize = 24;

/// Maximum number of diverged sectors repaired inline before escalating to a full save resync.
pub const MAX_DIVERGED_SECTORS_BUDGET: u16 = 32;
/// Number of simulation ticks allocated to differing sector subtree mask exchange (`T+1..=T+3`).
pub const SUBTREE_EXCHANGE_TICKS: u64 = 3;
/// Default barrier lead `K` (`T_apply = T + K`) used when scheduling atomic patch application.
pub const DEFAULT_APPLY_LEAD_K: u64 = 12;
/// Default fixed capacity of staged canonical patches inside `AsyncResyncSession`.
pub const DEFAULT_STAGED_CAP: usize = 128;

/// Chunk flag indicating delta-encoded sector patch payload.
pub const CHUNK_FLAG_DELTA: u32 = 1 << 0;
/// Chunk flag indicating compressed sector patch payload.
pub const CHUNK_FLAG_COMPRESSED: u32 = 1 << 1;

/// Subtree exchange phase 1: peer requests subtree mask comparison at `T+1`.
pub const SUBTREE_PHASE_REQUEST: u8 = 1;
/// Subtree exchange phase 2: peer responds with differing sector mask at `T+2`.
pub const SUBTREE_PHASE_RESPONSE: u8 = 2;
/// Subtree exchange phase 3: final confirmed differing sector mask at `T+3`.
pub const SUBTREE_PHASE_CONFIRMED: u8 = 3;

/// Barrier ACK stage 0: client received all chunks and is ready to apply at `T_apply`.
pub const BARRIER_STAGE_READY: u8 = 0;
/// Barrier ACK stage 1: client applied patches at `T_apply` and verified post-apply Merkle root.
pub const BARRIER_STAGE_APPLIED_OK: u8 = 1;
/// Barrier ACK stage 2: client escalated to full save resync.
pub const BARRIER_STAGE_ESCALATE: u8 = 2;

/// Number of `u64` words in a 256-sector bitmask (`MAX_SECTORS / 64`).
pub const SECTOR_MASK_WORDS: usize = 4;

/// Discriminant tag for framed Merkle resync wire messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WireTag {
    /// Periodic or mismatch-triggered Merkle root announcement at tick `T`.
    RootAnnounce = 1,
    /// Differing sector subtree bitmask exchange across ticks `T+1..=T+3`.
    SubtreeRequest = 2,
    /// Streamed delta/compressed entity state patches for a diverging sector.
    SectorPatchChunk = 3,
    /// Streamed AI script wake-timer repair records for a diverging sector.
    WakePatchBatch = 4,
    /// Client readiness or post-apply verification ACK for barrier tick `T_apply`.
    ApplyBarrierAck = 5,
}

impl WireTag {
    /// Convert a raw wire tag byte into a typed `WireTag`.
    pub const fn from_u8(byte: u8) -> Result<Self, WireError> {
        match byte {
            1 => Ok(Self::RootAnnounce),
            2 => Ok(Self::SubtreeRequest),
            3 => Ok(Self::SectorPatchChunk),
            4 => Ok(Self::WakePatchBatch),
            5 => Ok(Self::ApplyBarrierAck),
            other => Err(WireError::UnknownTag(other)),
        }
    }
}

/// Errors produced by `encode_msg` and `decode_msg`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    /// Caller's output buffer is smaller than the serialized frame size.
    BufferTooSmall,
    /// Input buffer does not start with `WIRE_MAGIC`.
    BadMagic,
    /// Input header carries a version byte other than `WIRE_VERSION`.
    UnsupportedVersion(u8),
    /// Input header carries an unrecognized message tag byte.
    UnknownTag(u8),
    /// Input buffer is shorter than the header or declared frame length.
    TruncatedFrame,
    /// Declared or encoded payload length exceeds `WIRE_MAX_PAYLOAD`.
    PayloadTooLarge,
    /// Computed CRC32 over header + payload did not match the trailing checksum.
    ChecksumMismatch {
        /// Checksum read from the wire trailer.
        expected: u32,
        /// Checksum computed locally over header and payload bytes.
        actual: u32,
    },
    /// Payload length or entry count violates the message type's schema.
    MalformedPayload,
}

/// Periodic or on-demand Merkle root announcement for simulation tick `T`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RootAnnounce {
    /// Simulation tick `T` at which `merkle_root` was computed.
    pub tick: u64,
    /// Canonical Merkle root over all tracked sectors at `tick`.
    pub merkle_root: u64,
    /// Total number of sectors folded into `merkle_root`.
    pub sector_count: u16,
    /// Peer slot that emitted this announcement (`1` = host, `2..=8` = client).
    pub sender_slot: u8,
    /// Active resync round (`0` for steady-state announce, `1..=MAX_ROUNDS` in resync).
    pub round: u8,
    /// Compact CRC32 summary over per-sector digests for fast pre-check.
    pub subtree_summary_crc: u32,
}

/// Differing sector subtree bitmask exchanged during ticks `T+1..=T+3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubtreeRequest {
    /// Simulation tick `T` where root mismatch was first detected.
    pub detect_tick: u64,
    /// Current exchange tick (`T+1..=T+3`).
    pub exchange_tick: u64,
    /// 256-bit mask of diverging sector indices (`bit i` in word `i / 64`).
    pub sector_mask: [u64; SECTOR_MASK_WORDS],
    /// Peer slot emitting this subtree exchange message.
    pub sender_slot: u8,
    /// Exchange step (`SUBTREE_PHASE_REQUEST..=SUBTREE_PHASE_CONFIRMED`).
    pub phase: u8,
    /// Total count of diverging sectors represented by `sector_mask`.
    pub diverged_count: u16,
}

/// Fixed-capacity chunk of entity state patches streamed for future barrier `apply_tick`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectorPatchChunk {
    /// Future barrier tick `T_apply = T + K` at which patches are applied atomically.
    pub apply_tick: u64,
    /// Authoritative sector index owning all patches in this chunk.
    pub sector_id: u16,
    /// Zero-based chunk sequence index within this resync round.
    pub chunk_index: u16,
    /// Total number of `SectorPatchChunk` messages expected in this round.
    pub chunk_total: u16,
    /// Number of live entries populated in `entries[..entry_count]`.
    pub entry_count: u16,
    /// Bitflags describing encoding (`CHUNK_FLAG_DELTA`, `CHUNK_FLAG_COMPRESSED`).
    pub chunk_flags: u32,
    /// Active resync convergence round (`1..=MAX_ROUNDS`).
    pub round: u8,
    /// Fixed backing array of entity patches; indices `0..entry_count` are live.
    pub entries: [EntityPatch; MAX_CHUNK_ENTITIES],
}

impl SectorPatchChunk {
    /// Construct an empty `SectorPatchChunk` header with zeroed entry slots.
    pub const fn new(
        apply_tick: u64,
        sector_id: u16,
        chunk_index: u16,
        chunk_total: u16,
        round: u8,
        chunk_flags: u32,
    ) -> Self {
        Self {
            apply_tick,
            sector_id,
            chunk_index,
            chunk_total,
            entry_count: 0,
            chunk_flags,
            round,
            entries: [EntityPatch::EMPTY; MAX_CHUNK_ENTITIES],
        }
    }

    /// Append one `EntityPatch` into this chunk; returns false if `MAX_CHUNK_ENTITIES` is reached.
    pub fn push(&mut self, patch: EntityPatch) -> bool {
        let idx = usize::from(self.entry_count);
        if idx >= MAX_CHUNK_ENTITIES {
            return false;
        }
        self.entries[idx] = patch;
        self.entry_count += 1;
        true
    }

    /// Borrow the live `EntityPatch` entries stored in this chunk.
    pub fn as_slice(&self) -> &[EntityPatch] {
        let len = usize::from(self.entry_count).min(MAX_CHUNK_ENTITIES);
        &self.entries[..len]
    }
}

/// Fixed-capacity batch of AI script `WakePatch` repairs streamed for `apply_tick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WakePatchBatch {
    /// Future barrier tick `T_apply = T + K` at which wake timers are repaired atomically.
    pub apply_tick: u64,
    /// Authoritative sector index owning the entities in this wake batch.
    pub sector_id: u16,
    /// Number of live entries populated in `entries[..entry_count]`.
    pub entry_count: u16,
    /// Active resync convergence round (`1..=MAX_ROUNDS`).
    pub round: u8,
    /// Fixed backing array of AI wake patches; indices `0..entry_count` are live.
    pub entries: [WakePatch; MAX_WAKE_BATCH],
}

impl WakePatchBatch {
    /// Construct an empty `WakePatchBatch` header with zeroed entry slots.
    pub const fn new(apply_tick: u64, sector_id: u16, round: u8) -> Self {
        Self { apply_tick, sector_id, entry_count: 0, round, entries: [WakePatch::EMPTY; MAX_WAKE_BATCH] }
    }

    /// Append one `WakePatch` into this batch; returns false if `MAX_WAKE_BATCH` is reached.
    pub fn push(&mut self, patch: WakePatch) -> bool {
        let idx = usize::from(self.entry_count);
        if idx >= MAX_WAKE_BATCH {
            return false;
        }
        self.entries[idx] = patch;
        self.entry_count += 1;
        true
    }

    /// Borrow the live `WakePatch` entries stored in this batch.
    pub fn as_slice(&self) -> &[WakePatch] {
        let len = usize::from(self.entry_count).min(MAX_WAKE_BATCH);
        &self.entries[..len]
    }
}

/// Client barrier readiness or post-apply Merkle verification acknowledgement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplyBarrierAck {
    /// Barrier tick `T_apply` acknowledged by this message.
    pub apply_tick: u64,
    /// Client's post-apply Merkle root (0 when reporting pre-apply readiness).
    pub post_root: u64,
    /// Client slot sending this acknowledgement.
    pub client_slot: u8,
    /// Active convergence round (`1..=MAX_ROUNDS`).
    pub round: u8,
    /// Barrier stage (`BARRIER_STAGE_READY`, `BARRIER_STAGE_APPLIED_OK`, `BARRIER_STAGE_ESCALATE`).
    pub stage: u8,
    /// Machine-readable status or escalation code (`0` = OK).
    pub status: u8,
    /// Total entity and wake patches applied at `apply_tick`.
    pub applied_count: u32,
}

/// Framed Merkle resync protocol message (fixed-capacity POD variants for `#![no_std]`).
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WireMessage {
    /// Merkle root announcement at simulation tick `T`.
    RootAnnounce(RootAnnounce),
    /// Differing sector subtree mask exchange across ticks `T+1..=T+3`.
    SubtreeRequest(SubtreeRequest),
    /// Streamed entity delta patches for one diverging sector.
    SectorPatchChunk(SectorPatchChunk),
    /// Streamed AI script wake-timer repair batch for one diverging sector.
    WakePatchBatch(WakePatchBatch),
    /// Readiness or post-apply verification ACK for barrier tick `T_apply`.
    ApplyBarrierAck(ApplyBarrierAck),
}

impl WireMessage {
    /// Return the wire tag discriminant for this message variant.
    pub const fn tag(&self) -> WireTag {
        match self {
            Self::RootAnnounce(_) => WireTag::RootAnnounce,
            Self::SubtreeRequest(_) => WireTag::SubtreeRequest,
            Self::SectorPatchChunk(_) => WireTag::SectorPatchChunk,
            Self::WakePatchBatch(_) => WireTag::WakePatchBatch,
            Self::ApplyBarrierAck(_) => WireTag::ApplyBarrierAck,
        }
    }
}

/// Compute IEEE 802.3 CRC32 over `bytes` (matches Python `zlib.crc32` bit-for-bit).
pub const fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    let mut i = 0usize;
    while i < bytes.len() {
        crc ^= bytes[i] as u32;
        let mut bit = 0usize;
        while bit < 8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xEDB8_8320u32 & mask);
            bit += 1;
        }
        i += 1;
    }
    !crc
}

/// Write a little-endian `u16` at `buf[*pos..*pos + 2]` and advance `*pos`.
fn put_u16(buf: &mut [u8], pos: &mut usize, value: u16) {
    let bytes = value.to_le_bytes();
    buf[*pos..*pos + 2].copy_from_slice(&bytes);
    *pos += 2;
}

/// Write a little-endian `u32` at `buf[*pos..*pos + 4]` and advance `*pos`.
fn put_u32(buf: &mut [u8], pos: &mut usize, value: u32) {
    let bytes = value.to_le_bytes();
    buf[*pos..*pos + 4].copy_from_slice(&bytes);
    *pos += 4;
}

/// Write a little-endian `u64` at `buf[*pos..*pos + 8]` and advance `*pos`.
fn put_u64(buf: &mut [u8], pos: &mut usize, value: u64) {
    let bytes = value.to_le_bytes();
    buf[*pos..*pos + 8].copy_from_slice(&bytes);
    *pos += 8;
}

/// Read a little-endian `u16` from `buf[*pos..*pos + 2]` and advance `*pos`.
fn get_u16(buf: &[u8], pos: &mut usize) -> Result<u16, WireError> {
    if buf.len().saturating_sub(*pos) < 2 {
        return Err(WireError::MalformedPayload);
    }
    let bytes = [buf[*pos], buf[*pos + 1]];
    *pos += 2;
    Ok(u16::from_le_bytes(bytes))
}

/// Read a little-endian `u32` from `buf[*pos..*pos + 4]` and advance `*pos`.
fn get_u32(buf: &[u8], pos: &mut usize) -> Result<u32, WireError> {
    if buf.len().saturating_sub(*pos) < 4 {
        return Err(WireError::MalformedPayload);
    }
    let bytes = [buf[*pos], buf[*pos + 1], buf[*pos + 2], buf[*pos + 3]];
    *pos += 4;
    Ok(u32::from_le_bytes(bytes))
}

/// Read a little-endian `u64` from `buf[*pos..*pos + 8]` and advance `*pos`.
fn get_u64(buf: &[u8], pos: &mut usize) -> Result<u64, WireError> {
    if buf.len().saturating_sub(*pos) < 8 {
        return Err(WireError::MalformedPayload);
    }
    let bytes = [
        buf[*pos],
        buf[*pos + 1],
        buf[*pos + 2],
        buf[*pos + 3],
        buf[*pos + 4],
        buf[*pos + 5],
        buf[*pos + 6],
        buf[*pos + 7],
    ];
    *pos += 8;
    Ok(u64::from_le_bytes(bytes))
}

/// Read one byte from `buf[*pos]` and advance `*pos`.
fn get_u8(buf: &[u8], pos: &mut usize) -> Result<u8, WireError> {
    if *pos >= buf.len() {
        return Err(WireError::MalformedPayload);
    }
    let byte = buf[*pos];
    *pos += 1;
    Ok(byte)
}

/// Compute the exact payload byte length required for `msg`, validating entry counts.
fn payload_len_of(msg: &WireMessage) -> Result<usize, WireError> {
    let len = match msg {
        WireMessage::RootAnnounce(_) => ROOT_ANNOUNCE_PAYLOAD_LEN,
        WireMessage::SubtreeRequest(_) => SUBTREE_REQUEST_PAYLOAD_LEN,
        WireMessage::SectorPatchChunk(chunk) => {
            let count = usize::from(chunk.entry_count);
            if count > MAX_CHUNK_ENTITIES {
                return Err(WireError::MalformedPayload);
            }
            SECTOR_CHUNK_HEADER_LEN + count * ENTITY_PATCH_WIRE_BYTES
        }
        WireMessage::WakePatchBatch(batch) => {
            let count = usize::from(batch.entry_count);
            if count > MAX_WAKE_BATCH {
                return Err(WireError::MalformedPayload);
            }
            WAKE_BATCH_HEADER_LEN + count * WAKE_PATCH_WIRE_BYTES
        }
        WireMessage::ApplyBarrierAck(_) => APPLY_BARRIER_ACK_PAYLOAD_LEN,
    };
    if len > WIRE_MAX_PAYLOAD {
        return Err(WireError::PayloadTooLarge);
    }
    Ok(len)
}

/// Serialize `msg` into `out` with magic header, version, tag, payload length, and CRC32 trailer.
/// Returns the total encoded frame length in bytes with zero heap allocation.
pub fn encode_msg(msg: &WireMessage, out: &mut [u8]) -> Result<usize, WireError> {
    let payload_len = payload_len_of(msg)?;
    let total_len = WIRE_OVERHEAD + payload_len;
    if out.len() < total_len {
        return Err(WireError::BufferTooSmall);
    }

    out[0..4].copy_from_slice(&WIRE_MAGIC);
    out[4] = WIRE_VERSION;
    out[5] = msg.tag() as u8;
    let mut pos = 6usize;
    put_u16(out, &mut pos, 0);
    put_u32(out, &mut pos, payload_len as u32);

    match msg {
        WireMessage::RootAnnounce(m) => {
            put_u64(out, &mut pos, m.tick);
            put_u64(out, &mut pos, m.merkle_root);
            put_u16(out, &mut pos, m.sector_count);
            out[pos] = m.sender_slot;
            out[pos + 1] = m.round;
            pos += 2;
            put_u32(out, &mut pos, m.subtree_summary_crc);
        }
        WireMessage::SubtreeRequest(m) => {
            put_u64(out, &mut pos, m.detect_tick);
            put_u64(out, &mut pos, m.exchange_tick);
            for word in m.sector_mask {
                put_u64(out, &mut pos, word);
            }
            out[pos] = m.sender_slot;
            out[pos + 1] = m.phase;
            pos += 2;
            put_u16(out, &mut pos, m.diverged_count);
        }
        WireMessage::SectorPatchChunk(m) => {
            put_u64(out, &mut pos, m.apply_tick);
            put_u16(out, &mut pos, m.sector_id);
            put_u16(out, &mut pos, m.chunk_index);
            put_u16(out, &mut pos, m.chunk_total);
            put_u16(out, &mut pos, m.entry_count);
            put_u32(out, &mut pos, m.chunk_flags);
            out[pos] = m.round;
            out[pos + 1] = 0;
            out[pos + 2] = 0;
            out[pos + 3] = 0;
            pos += 4;
            for entry in m.as_slice() {
                put_u64(out, &mut pos, entry.rid);
                put_u16(out, &mut pos, entry.sector_id);
                put_u16(out, &mut pos, entry.flags);
                for coord in entry.pos {
                    put_u64(out, &mut pos, coord.to_bits());
                }
                for vel in entry.vel {
                    put_u32(out, &mut pos, vel.to_bits());
                }
                put_u32(out, &mut pos, entry.hull.to_bits());
                put_u32(out, &mut pos, entry.shield.to_bits());
                put_u32(out, &mut pos, entry.order_tag);
            }
        }
        WireMessage::WakePatchBatch(m) => {
            put_u64(out, &mut pos, m.apply_tick);
            put_u16(out, &mut pos, m.sector_id);
            put_u16(out, &mut pos, m.entry_count);
            out[pos] = m.round;
            out[pos + 1] = 0;
            out[pos + 2] = 0;
            out[pos + 3] = 0;
            pos += 4;
            for entry in m.as_slice() {
                put_u64(out, &mut pos, entry.owner_rid);
                put_u32(out, &mut pos, entry.script_id);
                put_u32(out, &mut pos, entry.pc);
                put_u64(out, &mut pos, entry.wake_tick);
            }
        }
        WireMessage::ApplyBarrierAck(m) => {
            put_u64(out, &mut pos, m.apply_tick);
            put_u64(out, &mut pos, m.post_root);
            out[pos] = m.client_slot;
            out[pos + 1] = m.round;
            out[pos + 2] = m.stage;
            out[pos + 3] = m.status;
            pos += 4;
            put_u32(out, &mut pos, m.applied_count);
        }
    }

    let crc = crc32_ieee(&out[..pos]);
    put_u32(out, &mut pos, crc);
    Ok(pos)
}

/// Decode one framed `WireMessage` from `buf`, verifying magic, version, length, and CRC32.
/// Returns `(decoded_message, bytes_consumed)` with zero heap allocation.
pub fn decode_msg(buf: &[u8]) -> Result<(WireMessage, usize), WireError> {
    if buf.len() < WIRE_OVERHEAD {
        return Err(WireError::TruncatedFrame);
    }
    if buf[0..4] != WIRE_MAGIC {
        return Err(WireError::BadMagic);
    }
    if buf[4] != WIRE_VERSION {
        return Err(WireError::UnsupportedVersion(buf[4]));
    }
    let tag = WireTag::from_u8(buf[5])?;
    let mut header_pos = 6usize;
    let _flags = get_u16(buf, &mut header_pos)?;
    let payload_len = get_u32(buf, &mut header_pos)? as usize;
    if payload_len > WIRE_MAX_PAYLOAD {
        return Err(WireError::PayloadTooLarge);
    }
    let total_len = WIRE_OVERHEAD + payload_len;
    if buf.len() < total_len {
        return Err(WireError::TruncatedFrame);
    }

    let payload_end = WIRE_HEADER_LEN + payload_len;
    let mut trailer_pos = payload_end;
    let expected_crc = get_u32(buf, &mut trailer_pos)?;
    let actual_crc = crc32_ieee(&buf[..payload_end]);
    if expected_crc != actual_crc {
        return Err(WireError::ChecksumMismatch { expected: expected_crc, actual: actual_crc });
    }

    let payload = &buf[WIRE_HEADER_LEN..payload_end];
    let msg = decode_payload(tag, payload)?;
    Ok((msg, total_len))
}

/// Decode a verified payload slice according to `tag`.
fn decode_payload(tag: WireTag, payload: &[u8]) -> Result<WireMessage, WireError> {
    let mut pos = 0usize;
    match tag {
        WireTag::RootAnnounce => {
            if payload.len() != ROOT_ANNOUNCE_PAYLOAD_LEN {
                return Err(WireError::MalformedPayload);
            }
            let tick = get_u64(payload, &mut pos)?;
            let merkle_root = get_u64(payload, &mut pos)?;
            let sector_count = get_u16(payload, &mut pos)?;
            let sender_slot = get_u8(payload, &mut pos)?;
            let round = get_u8(payload, &mut pos)?;
            let subtree_summary_crc = get_u32(payload, &mut pos)?;
            Ok(WireMessage::RootAnnounce(RootAnnounce {
                tick,
                merkle_root,
                sector_count,
                sender_slot,
                round,
                subtree_summary_crc,
            }))
        }
        WireTag::SubtreeRequest => {
            if payload.len() != SUBTREE_REQUEST_PAYLOAD_LEN {
                return Err(WireError::MalformedPayload);
            }
            let detect_tick = get_u64(payload, &mut pos)?;
            let exchange_tick = get_u64(payload, &mut pos)?;
            let mut sector_mask = [0u64; SECTOR_MASK_WORDS];
            for word in &mut sector_mask {
                *word = get_u64(payload, &mut pos)?;
            }
            let sender_slot = get_u8(payload, &mut pos)?;
            let phase = get_u8(payload, &mut pos)?;
            let diverged_count = get_u16(payload, &mut pos)?;
            Ok(WireMessage::SubtreeRequest(SubtreeRequest {
                detect_tick,
                exchange_tick,
                sector_mask,
                sender_slot,
                phase,
                diverged_count,
            }))
        }
        WireTag::SectorPatchChunk => {
            if payload.len() < SECTOR_CHUNK_HEADER_LEN {
                return Err(WireError::MalformedPayload);
            }
            let apply_tick = get_u64(payload, &mut pos)?;
            let sector_id = get_u16(payload, &mut pos)?;
            let chunk_index = get_u16(payload, &mut pos)?;
            let chunk_total = get_u16(payload, &mut pos)?;
            let entry_count = get_u16(payload, &mut pos)?;
            let chunk_flags = get_u32(payload, &mut pos)?;
            let round = get_u8(payload, &mut pos)?;
            pos += 3;
            let count = usize::from(entry_count);
            if count > MAX_CHUNK_ENTITIES
                || payload.len() != SECTOR_CHUNK_HEADER_LEN + count * ENTITY_PATCH_WIRE_BYTES
            {
                return Err(WireError::MalformedPayload);
            }
            let mut chunk =
                SectorPatchChunk::new(apply_tick, sector_id, chunk_index, chunk_total, round, chunk_flags);
            for _ in 0..count {
                let rid = get_u64(payload, &mut pos)?;
                let entry_sector = get_u16(payload, &mut pos)?;
                let flags = get_u16(payload, &mut pos)?;
                let pos_x = f64::from_bits(get_u64(payload, &mut pos)?);
                let pos_y = f64::from_bits(get_u64(payload, &mut pos)?);
                let pos_z = f64::from_bits(get_u64(payload, &mut pos)?);
                let vel_x = f32::from_bits(get_u32(payload, &mut pos)?);
                let vel_y = f32::from_bits(get_u32(payload, &mut pos)?);
                let vel_z = f32::from_bits(get_u32(payload, &mut pos)?);
                let hull = f32::from_bits(get_u32(payload, &mut pos)?);
                let shield = f32::from_bits(get_u32(payload, &mut pos)?);
                let order_tag = get_u32(payload, &mut pos)?;
                let _ = chunk.push(EntityPatch {
                    rid,
                    sector_id: entry_sector,
                    flags,
                    pos: [pos_x, pos_y, pos_z],
                    vel: [vel_x, vel_y, vel_z],
                    hull,
                    shield,
                    order_tag,
                });
            }
            Ok(WireMessage::SectorPatchChunk(chunk))
        }
        WireTag::WakePatchBatch => {
            if payload.len() < WAKE_BATCH_HEADER_LEN {
                return Err(WireError::MalformedPayload);
            }
            let apply_tick = get_u64(payload, &mut pos)?;
            let sector_id = get_u16(payload, &mut pos)?;
            let entry_count = get_u16(payload, &mut pos)?;
            let round = get_u8(payload, &mut pos)?;
            pos += 3;
            let count = usize::from(entry_count);
            if count > MAX_WAKE_BATCH
                || payload.len() != WAKE_BATCH_HEADER_LEN + count * WAKE_PATCH_WIRE_BYTES
            {
                return Err(WireError::MalformedPayload);
            }
            let mut batch = WakePatchBatch::new(apply_tick, sector_id, round);
            for _ in 0..count {
                let owner_rid = get_u64(payload, &mut pos)?;
                let script_id = get_u32(payload, &mut pos)?;
                let pc = get_u32(payload, &mut pos)?;
                let wake_tick = get_u64(payload, &mut pos)?;
                let _ = batch.push(WakePatch { owner_rid, script_id, pc, wake_tick });
            }
            Ok(WireMessage::WakePatchBatch(batch))
        }
        WireTag::ApplyBarrierAck => {
            if payload.len() != APPLY_BARRIER_ACK_PAYLOAD_LEN {
                return Err(WireError::MalformedPayload);
            }
            let apply_tick = get_u64(payload, &mut pos)?;
            let post_root = get_u64(payload, &mut pos)?;
            let client_slot = get_u8(payload, &mut pos)?;
            let round = get_u8(payload, &mut pos)?;
            let stage = get_u8(payload, &mut pos)?;
            let status = get_u8(payload, &mut pos)?;
            let applied_count = get_u32(payload, &mut pos)?;
            Ok(WireMessage::ApplyBarrierAck(ApplyBarrierAck {
                apply_tick,
                post_root,
                client_slot,
                round,
                stage,
                status,
                applied_count,
            }))
        }
    }
}

/// Build a 256-bit differing sector mask and popcount from host and client per-sector digests.
pub fn compute_sector_diff_mask(
    host_digests: &[u64],
    client_digests: &[u64],
) -> ([u64; SECTOR_MASK_WORDS], u16) {
    let mut mask = [0u64; SECTOR_MASK_WORDS];
    let mut count = 0u16;
    let limit = host_digests.len().min(MAX_SECTORS);
    for (idx, &host_digest) in host_digests.iter().take(limit).enumerate() {
        let client_digest = client_digests.get(idx).copied().unwrap_or(0);
        if host_digest != client_digest {
            mask[idx / 64] |= 1u64 << (idx % 64);
            count += 1;
        }
    }
    (mask, count)
}

/// Count how many sector bits are set across a 256-bit sector mask.
pub const fn count_mask_sectors(mask: &[u64; SECTOR_MASK_WORDS]) -> u16 {
    (mask[0].count_ones() + mask[1].count_ones() + mask[2].count_ones() + mask[3].count_ones()) as u16
}

/// Return true if `sector_id` is marked in `mask`.
pub const fn mask_has_sector(mask: &[u64; SECTOR_MASK_WORDS], sector_id: u16) -> bool {
    let idx = sector_id as usize;
    if idx >= MAX_SECTORS {
        return false;
    }
    (mask[idx / 64] & (1u64 << (idx % 64))) != 0
}

/// One staged entity or AI wake patch tagged with its sector for canonical barrier ordering.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CanonicalPatch {
    /// Entity state patch applied in `(patch.sector_id, patch.rid)` order.
    Entity(EntityPatch),
    /// AI script wake-timer repair applied in `(sector_id, patch.owner_rid)` order.
    Wake {
        /// Authoritative sector index owning this AI script entity.
        sector_id: u16,
        /// Authoritative AI wake-timer patch payload.
        patch: WakePatch,
    },
}

impl CanonicalPatch {
    /// Return the authoritative sector index of this staged patch.
    pub const fn sector_id(&self) -> u16 {
        match self {
            Self::Entity(p) => p.sector_id,
            Self::Wake { sector_id, .. } => *sector_id,
        }
    }

    /// Return the component runtime ID of this staged patch.
    pub const fn component_rid(&self) -> u64 {
        match self {
            Self::Entity(p) => p.rid,
            Self::Wake { patch, .. } => patch.owner_rid,
        }
    }

    /// Return the tie-break rank (`0` = Entity, `1` = Wake) for identical `(sector_id, rid)`.
    pub const fn kind_rank(&self) -> u8 {
        match self {
            Self::Entity(_) => 0,
            Self::Wake { .. } => 1,
        }
    }

    /// Return the strict canonical sort key `(sector_id, component_rid, kind_rank, sub_a, sub_b)`.
    pub const fn sort_key(&self) -> (u16, u64, u8, u32, u32) {
        match self {
            Self::Entity(p) => (p.sector_id, p.rid, 0, p.order_tag, p.flags as u32),
            Self::Wake { sector_id, patch } => (*sector_id, patch.owner_rid, 1, patch.script_id, patch.pc),
        }
    }
}

/// Reason why `AsyncResyncSession` escalated cleanly to a full save resync.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscalationReason {
    /// Diverged sector count exceeded `MAX_DIVERGED_SECTORS_BUDGET` (`> 32` sectors).
    SectorBudgetExceeded {
        /// Observed count of diverging sectors.
        diverged: u16,
        /// Maximum inline repair sector budget (`32`).
        budget: u16,
    },
    /// Post-apply Merkle root still diverged after exhausting `MAX_ROUNDS`.
    PostApplyRootMismatch {
        /// Authoritative host Merkle root at `apply_tick`.
        host_root: u64,
        /// Observed client Merkle root after atomic apply.
        client_root: u64,
    },
    /// Staged patch buffer capacity was exhausted during streaming.
    BatchCapacityExceeded,
    /// Simulation advanced past `apply_tick` before atomic barrier apply executed.
    MissedApplyBarrier {
        /// Current simulation tick.
        current_tick: u64,
        /// Missed barrier tick.
        apply_tick: u64,
    },
    /// Peer signalled an unrepairable mismatch or invalid barrier parameters.
    UnrepairableMismatch,
}

impl EscalationReason {
    /// Convert an `EscalationReason` into a compact wire status byte.
    pub const fn wire_status(&self) -> u8 {
        match self {
            Self::SectorBudgetExceeded { .. } => 1,
            Self::PostApplyRootMismatch { .. } => 2,
            Self::BatchCapacityExceeded => 3,
            Self::MissedApplyBarrier { .. } => 4,
            Self::UnrepairableMismatch => 5,
        }
    }
}

/// Phase of the zero-pause four-stage `AsyncResyncSession` state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncPhase {
    /// No divergence detected; simulation runs normally.
    Idle,
    /// Stage 1-2: root mismatch detected at `detect_tick`; exchanging sector masks over `T+1..=T+3`.
    SubtreeExchange {
        /// Simulation tick `T` where root mismatch was detected.
        detect_tick: u64,
        /// Final tick (`T+3`) of the subtree mask exchange window.
        exchange_end_tick: u64,
        /// Authoritative host Merkle root observed at `detect_tick`.
        host_root: u64,
        /// Local client Merkle root observed at `detect_tick`.
        client_root: u64,
        /// Active convergence round (`1..=MAX_ROUNDS`).
        round: u8,
    },
    /// Stage 3: streaming `SectorPatchChunk` and `WakePatchBatch` scheduled for `apply_tick = T + K`.
    StreamingPatches {
        /// Detection tick `T`.
        detect_tick: u64,
        /// Future atomic apply barrier tick `T_apply = T + K`.
        apply_tick: u64,
        /// Number of diverging sectors confirmed (`<= 32`).
        diverged_sectors: u16,
        /// Total `SectorPatchChunk` messages expected in this round.
        chunks_expected: u16,
        /// Number of `SectorPatchChunk` messages received so far.
        chunks_received: u16,
        /// Number of `WakePatchBatch` messages received so far.
        wakes_received: u16,
        /// Bitmask of required clients that have sent `BARRIER_STAGE_READY`.
        ready_ack_mask: u32,
        /// Active convergence round (`1..=MAX_ROUNDS`).
        round: u8,
    },
    /// Stage 4 pre-barrier: all patches staged and ACKed; simulation runs uninterrupted until `apply_tick`.
    WaitingBarrier {
        /// Future barrier tick `T_apply` at which staged patches apply atomically.
        apply_tick: u64,
        /// Active convergence round (`1..=MAX_ROUNDS`).
        round: u8,
    },
    /// Stage 4 complete: atomic apply at `applied_tick` restored bit-exact Merkle root parity.
    Converged {
        /// Tick `T_apply` on which atomic apply succeeded.
        applied_tick: u64,
        /// Number of convergence rounds used (`1..=MAX_ROUNDS`).
        rounds_used: u8,
        /// Number of `EntityPatch` records applied at `applied_tick`.
        entities_applied: u32,
        /// Number of `WakePatch` records applied at `applied_tick`.
        wakes_applied: u32,
    },
    /// Fail-closed escalation requesting a full save resync.
    EscalateFullSave {
        /// Exact escalation cause (e.g. `> 32` diverged sectors).
        reason: EscalationReason,
    },
}

/// Per-tick action produced by `AsyncResyncSession::advance_tick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncTickAction {
    /// Host and client continue stepping simulation normally (zero pause).
    ContinueSim,
    /// Barrier tick `T_apply` reached: execute atomic canonical apply now.
    ApplyBarrierNow,
    /// Session escalated to full save resync.
    EscalateFullSave,
}

/// Restore max-heap order downward from `root` in `slice[..end]` by canonical `(sector_id, rid)`.
fn sift_down_canonical(slice: &mut [CanonicalPatch], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let right = left + 1;
        let mut largest = root;
        if slice[left].sort_key() > slice[largest].sort_key() {
            largest = left;
        }
        if right < end && slice[right].sort_key() > slice[largest].sort_key() {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Zero-pause 4-stage async Merkle resync state machine with fixed-capacity canonical staging.
#[derive(Clone)]
pub struct AsyncResyncSession<const CAP: usize = DEFAULT_STAGED_CAP> {
    /// Current state-machine phase.
    phase: AsyncPhase,
    /// Bitmask of client slots that must ACK readiness before entering `WaitingBarrier`.
    required_clients_mask: u32,
    /// Differing 256-sector bitmask confirmed during `SubtreeExchange`.
    sector_mask: [u64; SECTOR_MASK_WORDS],
    /// Count of diverging sectors in `sector_mask`.
    diverged_sectors: u16,
    /// Barrier lead `K` (`T_apply = T + K`) used for this session.
    apply_lead_k: u64,
    /// Host pause ticks incurred (strictly 0 throughout the zero-pause protocol).
    host_pause_ticks: u64,
    /// Uninterrupted simulation ticks advanced while resyncing.
    sim_ticks_advanced: u64,
    /// Fixed backing store for staged entity and wake patches applied at `T_apply`.
    staged: [CanonicalPatch; CAP],
    /// Number of live staged patches in `staged[..staged_len]`.
    staged_len: usize,
}

impl<const CAP: usize> AsyncResyncSession<CAP> {
    /// Placeholder record used to initialize unused slots in `staged`.
    const EMPTY_PATCH: CanonicalPatch = CanonicalPatch::Entity(EntityPatch::EMPTY);

    /// Construct a new `AsyncResyncSession` in the `Idle` phase with zero host pause ticks.
    pub const fn new() -> Self {
        Self {
            phase: AsyncPhase::Idle,
            required_clients_mask: 0,
            sector_mask: [0; SECTOR_MASK_WORDS],
            diverged_sectors: 0,
            apply_lead_k: DEFAULT_APPLY_LEAD_K,
            host_pause_ticks: 0,
            sim_ticks_advanced: 0,
            staged: [Self::EMPTY_PATCH; CAP],
            staged_len: 0,
        }
    }

    /// Reset the session to `Idle` and clear all staged patches and masks.
    pub fn reset(&mut self) {
        self.phase = AsyncPhase::Idle;
        self.required_clients_mask = 0;
        self.sector_mask = [0; SECTOR_MASK_WORDS];
        self.diverged_sectors = 0;
        self.apply_lead_k = DEFAULT_APPLY_LEAD_K;
        self.host_pause_ticks = 0;
        self.sim_ticks_advanced = 0;
        self.staged_len = 0;
    }

    /// Return the current protocol phase.
    pub const fn phase(&self) -> AsyncPhase {
        self.phase
    }

    /// Return the number of host pause ticks incurred (always `0` for zero-pause resync).
    pub const fn host_pause_ticks(&self) -> u64 {
        self.host_pause_ticks
    }

    /// Return the number of uninterrupted simulation ticks advanced during resync.
    pub const fn sim_ticks_advanced(&self) -> u64 {
        self.sim_ticks_advanced
    }

    /// Return the current 256-bit differing sector mask.
    pub const fn sector_mask(&self) -> &[u64; SECTOR_MASK_WORDS] {
        &self.sector_mask
    }

    /// Return the number of diverging sectors recorded for the active round.
    pub const fn diverged_sectors(&self) -> u16 {
        self.diverged_sectors
    }

    /// Return the number of patches currently staged for atomic barrier apply.
    pub const fn staged_len(&self) -> usize {
        self.staged_len
    }

    /// Borrow the currently staged patches slice.
    pub fn staged_patches(&self) -> &[CanonicalPatch] {
        &self.staged[..self.staged_len]
    }

    /// Return `Some(apply_tick)` when streaming or awaiting the scheduled barrier tick.
    pub const fn apply_tick(&self) -> Option<u64> {
        match self.phase {
            AsyncPhase::StreamingPatches { apply_tick, .. }
            | AsyncPhase::WaitingBarrier { apply_tick, .. } => Some(apply_tick),
            _ => None,
        }
    }

    /// Stage 1: compare host `RootAnnounce` against `local_root` at tick `T` without pausing host.
    /// Transitions to `SubtreeExchange` (`T+1..=T+3`) on mismatch and returns `true`.
    pub fn on_root_announce(
        &mut self,
        announce: &RootAnnounce,
        local_root: u64,
        required_clients_mask: u32,
        apply_lead_k: u64,
    ) -> bool {
        if matches!(self.phase, AsyncPhase::EscalateFullSave { .. }) {
            return false;
        }
        if announce.merkle_root == local_root {
            return false;
        }
        if required_clients_mask == 0 || apply_lead_k <= SUBTREE_EXCHANGE_TICKS {
            self.phase = AsyncPhase::EscalateFullSave { reason: EscalationReason::UnrepairableMismatch };
            return false;
        }
        let next_round = match self.phase {
            AsyncPhase::Idle | AsyncPhase::Converged { .. } => 1,
            AsyncPhase::SubtreeExchange { round, .. } => round,
            _ => return false,
        };
        self.required_clients_mask = required_clients_mask;
        self.apply_lead_k = apply_lead_k;
        self.sector_mask = [0; SECTOR_MASK_WORDS];
        self.diverged_sectors = 0;
        self.staged_len = 0;
        self.phase = AsyncPhase::SubtreeExchange {
            detect_tick: announce.tick,
            exchange_end_tick: announce.tick.saturating_add(SUBTREE_EXCHANGE_TICKS),
            host_root: announce.merkle_root,
            client_root: local_root,
            round: next_round,
        };
        true
    }

    /// Stage 2: build a `SubtreeRequest` during `T+1..=T+3` from host and client sector digests.
    /// Escalates cleanly to `EscalateFullSave` if diverged sectors exceed `32`.
    pub fn build_subtree_request(
        &mut self,
        exchange_tick: u64,
        host_digests: &[u64],
        client_digests: &[u64],
        sender_slot: u8,
        phase_step: u8,
    ) -> Result<SubtreeRequest, AsyncPhase> {
        let AsyncPhase::SubtreeExchange { detect_tick, .. } = self.phase else {
            return Err(self.phase);
        };
        let (mask, diverged_count) = compute_sector_diff_mask(host_digests, client_digests);
        self.sector_mask = mask;
        self.diverged_sectors = diverged_count;
        if diverged_count > MAX_DIVERGED_SECTORS_BUDGET {
            self.phase = AsyncPhase::EscalateFullSave {
                reason: EscalationReason::SectorBudgetExceeded {
                    diverged: diverged_count,
                    budget: MAX_DIVERGED_SECTORS_BUDGET,
                },
            };
            return Err(self.phase);
        }
        Ok(SubtreeRequest {
            detect_tick,
            exchange_tick,
            sector_mask: mask,
            sender_slot,
            phase: phase_step,
            diverged_count,
        })
    }

    /// Stage 2 -> Stage 3: ingest a `SubtreeRequest`; escalates if `> 32` sectors, else schedules `T_apply`.
    pub fn on_subtree_request(&mut self, req: &SubtreeRequest, chunks_expected: u16) -> AsyncPhase {
        let AsyncPhase::SubtreeExchange { detect_tick, exchange_end_tick, round, .. } = self.phase else {
            return self.phase;
        };
        let mask_count = count_mask_sectors(&req.sector_mask);
        let diverged = if req.diverged_count > mask_count { req.diverged_count } else { mask_count };
        self.sector_mask = req.sector_mask;
        self.diverged_sectors = diverged;

        if diverged > MAX_DIVERGED_SECTORS_BUDGET {
            self.phase = AsyncPhase::EscalateFullSave {
                reason: EscalationReason::SectorBudgetExceeded {
                    diverged,
                    budget: MAX_DIVERGED_SECTORS_BUDGET,
                },
            };
            return self.phase;
        }
        if diverged == 0 || chunks_expected == 0 {
            self.phase = AsyncPhase::EscalateFullSave { reason: EscalationReason::UnrepairableMismatch };
            return self.phase;
        }

        if req.phase >= SUBTREE_PHASE_CONFIRMED || req.exchange_tick >= exchange_end_tick {
            let mut apply_tick = detect_tick.saturating_add(self.apply_lead_k);
            if apply_tick <= req.exchange_tick {
                apply_tick = req.exchange_tick.saturating_add(1);
            }
            self.phase = AsyncPhase::StreamingPatches {
                detect_tick,
                apply_tick,
                diverged_sectors: diverged,
                chunks_expected,
                chunks_received: 0,
                wakes_received: 0,
                ready_ack_mask: 0,
                round,
            };
        }
        self.phase
    }

    /// Stage 3: ingest one `SectorPatchChunk` and stage all its `EntityPatch` entries for `T_apply`.
    pub fn on_sector_patch_chunk(&mut self, chunk: &SectorPatchChunk) -> AsyncPhase {
        let AsyncPhase::StreamingPatches {
            detect_tick,
            apply_tick,
            diverged_sectors,
            chunks_expected,
            chunks_received,
            wakes_received,
            ready_ack_mask,
            round,
        } = self.phase
        else {
            return self.phase;
        };
        if chunk.apply_tick != apply_tick || chunk.round != round {
            return self.phase;
        }
        for &entry in chunk.as_slice() {
            if self.staged_len >= CAP {
                self.phase = AsyncPhase::EscalateFullSave { reason: EscalationReason::BatchCapacityExceeded };
                return self.phase;
            }
            self.staged[self.staged_len] = CanonicalPatch::Entity(entry);
            self.staged_len += 1;
        }
        let next_chunks = chunks_received.saturating_add(1);
        self.phase = AsyncPhase::StreamingPatches {
            detect_tick,
            apply_tick,
            diverged_sectors,
            chunks_expected,
            chunks_received: next_chunks,
            wakes_received,
            ready_ack_mask,
            round,
        };
        self.phase
    }

    /// Stage 3: ingest one `WakePatchBatch` and stage its AI wake repairs for `T_apply`.
    pub fn on_wake_patch_batch(&mut self, batch: &WakePatchBatch) -> AsyncPhase {
        let AsyncPhase::StreamingPatches {
            detect_tick,
            apply_tick,
            diverged_sectors,
            chunks_expected,
            chunks_received,
            wakes_received,
            ready_ack_mask,
            round,
        } = self.phase
        else {
            return self.phase;
        };
        if batch.apply_tick != apply_tick || batch.round != round {
            return self.phase;
        }
        for &entry in batch.as_slice() {
            if self.staged_len >= CAP {
                self.phase = AsyncPhase::EscalateFullSave { reason: EscalationReason::BatchCapacityExceeded };
                return self.phase;
            }
            self.staged[self.staged_len] = CanonicalPatch::Wake { sector_id: batch.sector_id, patch: entry };
            self.staged_len += 1;
        }
        self.phase = AsyncPhase::StreamingPatches {
            detect_tick,
            apply_tick,
            diverged_sectors,
            chunks_expected,
            chunks_received,
            wakes_received: wakes_received.saturating_add(1),
            ready_ack_mask,
            round,
        };
        self.phase
    }

    /// Stage 3 -> Stage 4: record a client's barrier readiness ACK; transitions to `WaitingBarrier`.
    pub fn on_barrier_ack(&mut self, ack: &ApplyBarrierAck) -> AsyncPhase {
        if ack.stage == BARRIER_STAGE_ESCALATE {
            self.phase = AsyncPhase::EscalateFullSave { reason: EscalationReason::UnrepairableMismatch };
            return self.phase;
        }
        let AsyncPhase::StreamingPatches {
            detect_tick,
            apply_tick,
            diverged_sectors,
            chunks_expected,
            chunks_received,
            wakes_received,
            ready_ack_mask,
            round,
        } = self.phase
        else {
            return self.phase;
        };
        if ack.apply_tick != apply_tick || ack.round != round || ack.client_slot >= 32 {
            return self.phase;
        }
        let new_mask = ready_ack_mask | (1u32 << u32::from(ack.client_slot));
        let all_acked = self.required_clients_mask != 0
            && (new_mask & self.required_clients_mask) == self.required_clients_mask;
        if all_acked && chunks_received >= chunks_expected {
            self.phase = AsyncPhase::WaitingBarrier { apply_tick, round };
        } else {
            self.phase = AsyncPhase::StreamingPatches {
                detect_tick,
                apply_tick,
                diverged_sectors,
                chunks_expected,
                chunks_received,
                wakes_received,
                ready_ack_mask: new_mask,
                round,
            };
        }
        self.phase
    }

    /// Advance one simulation tick without pausing the host; returns `ApplyBarrierNow` at `T_apply`.
    pub fn advance_tick(&mut self, tick: u64) -> AsyncTickAction {
        match self.phase {
            AsyncPhase::Idle | AsyncPhase::Converged { .. } => AsyncTickAction::ContinueSim,
            AsyncPhase::SubtreeExchange { .. } => {
                self.sim_ticks_advanced = self.sim_ticks_advanced.wrapping_add(1);
                AsyncTickAction::ContinueSim
            }
            AsyncPhase::StreamingPatches { apply_tick, .. } => {
                if tick > apply_tick {
                    self.phase = AsyncPhase::EscalateFullSave {
                        reason: EscalationReason::MissedApplyBarrier { current_tick: tick, apply_tick },
                    };
                    AsyncTickAction::EscalateFullSave
                } else {
                    self.sim_ticks_advanced = self.sim_ticks_advanced.wrapping_add(1);
                    AsyncTickAction::ContinueSim
                }
            }
            AsyncPhase::WaitingBarrier { apply_tick, .. } => match tick.cmp(&apply_tick) {
                Ordering::Less => {
                    self.sim_ticks_advanced = self.sim_ticks_advanced.wrapping_add(1);
                    AsyncTickAction::ContinueSim
                }
                Ordering::Equal => AsyncTickAction::ApplyBarrierNow,
                Ordering::Greater => {
                    self.phase = AsyncPhase::EscalateFullSave {
                        reason: EscalationReason::MissedApplyBarrier { current_tick: tick, apply_tick },
                    };
                    AsyncTickAction::EscalateFullSave
                }
            },
            AsyncPhase::EscalateFullSave { .. } => AsyncTickAction::EscalateFullSave,
        }
    }

    /// Sort staged patches in place by canonical `(sector_id, component_rid, kind_rank)`.
    pub fn sort_staged_canonical(&mut self) {
        let n = self.staged_len;
        if n <= 1 {
            return;
        }
        let slice = &mut self.staged[..n];
        let mut start = n / 2;
        while start > 0 {
            start -= 1;
            sift_down_canonical(slice, start, n);
        }
        let mut end = n;
        while end > 1 {
            end -= 1;
            slice.swap(0, end);
            sift_down_canonical(slice, 0, end);
        }
    }

    /// Stage 4: apply staged patches atomically at `T_apply` in canonical `(sector_id, rid)` order.
    /// Passes `ctx` sequentially to `apply_visitor` and `compute_client_root`, then checks `host_root`.
    pub fn apply_and_verify_at_barrier<C, F, R>(
        &mut self,
        tick: u64,
        client_slot: u8,
        ctx: &mut C,
        mut apply_visitor: F,
        compute_client_root: R,
        host_root: u64,
    ) -> ApplyBarrierAck
    where
        F: FnMut(&mut C, &CanonicalPatch),
        R: FnOnce(&mut C) -> u64,
    {
        let AsyncPhase::WaitingBarrier { apply_tick, round } = self.phase else {
            return ApplyBarrierAck {
                apply_tick: tick,
                post_root: 0,
                client_slot,
                round: 0,
                stage: BARRIER_STAGE_ESCALATE,
                status: EscalationReason::UnrepairableMismatch.wire_status(),
                applied_count: 0,
            };
        };
        if tick != apply_tick {
            let reason = EscalationReason::MissedApplyBarrier { current_tick: tick, apply_tick };
            self.phase = AsyncPhase::EscalateFullSave { reason };
            return ApplyBarrierAck {
                apply_tick,
                post_root: 0,
                client_slot,
                round,
                stage: BARRIER_STAGE_ESCALATE,
                status: reason.wire_status(),
                applied_count: 0,
            };
        }

        self.sort_staged_canonical();
        let mut entities_applied = 0u32;
        let mut wakes_applied = 0u32;
        for record in &self.staged[..self.staged_len] {
            apply_visitor(ctx, record);
            match record {
                CanonicalPatch::Entity(_) => entities_applied += 1,
                CanonicalPatch::Wake { .. } => wakes_applied += 1,
            }
        }
        let total_applied = entities_applied.saturating_add(wakes_applied);
        let client_root = compute_client_root(ctx);

        if client_root == host_root {
            self.phase = AsyncPhase::Converged {
                applied_tick: tick,
                rounds_used: round,
                entities_applied,
                wakes_applied,
            };
            ApplyBarrierAck {
                apply_tick: tick,
                post_root: client_root,
                client_slot,
                round,
                stage: BARRIER_STAGE_APPLIED_OK,
                status: 0,
                applied_count: total_applied,
            }
        } else if round < MAX_ROUNDS {
            self.staged_len = 0;
            self.phase = AsyncPhase::SubtreeExchange {
                detect_tick: tick,
                exchange_end_tick: tick.saturating_add(SUBTREE_EXCHANGE_TICKS),
                host_root,
                client_root,
                round: round + 1,
            };
            ApplyBarrierAck {
                apply_tick: tick,
                post_root: client_root,
                client_slot,
                round,
                stage: BARRIER_STAGE_READY,
                status: 0,
                applied_count: total_applied,
            }
        } else {
            let reason = EscalationReason::PostApplyRootMismatch { host_root, client_root };
            self.phase = AsyncPhase::EscalateFullSave { reason };
            ApplyBarrierAck {
                apply_tick: tick,
                post_root: client_root,
                client_slot,
                round,
                stage: BARRIER_STAGE_ESCALATE,
                status: reason.wire_status(),
                applied_count: total_applied,
            }
        }
    }
}

impl<const CAP: usize> Default for AsyncResyncSession<CAP> {
    /// Construct an `Idle` `AsyncResyncSession`.
    fn default() -> Self {
        Self::new()
    }
}
