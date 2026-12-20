//! Compact zero-alloc delta-bundled input frame encoder/decoder (`InputBundle`) for 120 Hz lockstep.
//! Packs 1..=4 consecutive ticks' input deltas into one UDP packet with a 32-bit sequence ACK bitmask
//! so 120 Hz avoids packet spam and recovers cleanly from single-packet loss without stalling.

use super::ladder::PROTO_V6;

/// Wire magic prefix for Protocol v6 delta-bundled input packets (`"X6"`).
pub const BUNDLE_MAGIC: [u8; 2] = *b"X6";
/// Wire protocol version stored in every `InputBundle` packet header.
pub const BUNDLE_VERSION: u8 = PROTO_V6;
/// Maximum consecutive ticks packed into one `InputBundle` UDP packet.
pub const MAX_BUNDLE_FRAMES: usize = 4;
/// Fixed wire header byte size (`magic[2] + ver + count + slot + flags + seq + ack + mask + base_tick`).
pub const BUNDLE_HEADER_LEN: usize = 26;
/// Fixed wire base keyframe byte size (`buttons[4] + axes[12] + cmd_hash[4]`).
pub const BASE_FRAME_LEN: usize = 20;
/// Maximum delta-encoded follow-up frame byte size (`mask[1] + buttons[4] + axes[12] + cmd_hash[4]`).
pub const MAX_DELTA_FRAME_LEN: usize = 21;
/// Fixed trailing IEEE CRC-32 byte size.
pub const BUNDLE_TRAILER_LEN: usize = 4;
/// Maximum encoded wire size of a 4-frame `InputBundle` (`26 + 20 + 3 * 21 + 4 = 113` bytes).
pub const MAX_BUNDLE_WIRE_LEN: usize =
    BUNDLE_HEADER_LEN + BASE_FRAME_LEN + (MAX_BUNDLE_FRAMES - 1) * MAX_DELTA_FRAME_LEN + BUNDLE_TRAILER_LEN;
/// Equivalent single-tick uncompressed UDP payload size (header + one keyframe + CRC trailer = 50 bytes).
pub const SINGLE_TICK_PACKET_LEN: usize = BUNDLE_HEADER_LEN + BASE_FRAME_LEN + BUNDLE_TRAILER_LEN;

/// Packet flag bit indicating this bundle carries redundant ticks from prior packets for loss recovery.
pub const FLAG_REDUNDANT: u8 = 0x01;

/// Delta change-mask bit: `buttons` XOR delta present.
const MASK_BUTTONS: u8 = 0x01;
/// Delta change-mask bit: `cmd_hash` replacement present.
const MASK_CMD_HASH: u8 = 0x80;
/// Reversed IEEE 802.3 CRC-32 polynomial.
const CRC32_POLY: u32 = 0xedb8_8320;

/// Compact deterministic input snapshot for one player on one simulation tick.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputSample {
    /// Simulation tick this input targets.
    pub tick: u64,
    /// Player slot index (`0..16`).
    pub player_slot: u8,
    /// Digital action button bitmask.
    pub buttons: u32,
    /// Quantized flight/movement axes (`throttle, pitch, yaw, roll, strafe_x, strafe_y`).
    pub axes: [i16; 6],
    /// Deterministic order/command digest emitted on this tick (`0` when idle).
    pub cmd_hash: u32,
}

impl InputSample {
    /// Zero-initialized empty input sample for static `.bss` storage.
    pub const EMPTY: Self = Self { tick: 0, player_slot: 0, buttons: 0, axes: [0; 6], cmd_hash: 0 };
}

/// Fail-closed encoding/decoding error for `InputBundle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BundleError {
    /// Output buffer supplied to `encode` is too small.
    BufferTooSmall,
    /// Wire magic does not match `BUNDLE_MAGIC`.
    BadMagic,
    /// Wire protocol version is not `BUNDLE_VERSION`.
    UnsupportedVersion,
    /// Frame count is `0` or exceeds `MAX_BUNDLE_FRAMES`.
    BadFrameCount,
    /// Wire buffer ended before all declared fields or trailer were read.
    Truncated,
    /// Trailing IEEE CRC-32 failed verification.
    ChecksumMismatch,
    /// Frames passed to `InputBundle` did not have consecutive ticks (`base_tick + i`).
    NonContiguousTicks,
    /// Frames passed to `InputBundle` mixed different `player_slot` values.
    MismatchedPlayerSlot,
}

/// Zero-alloc bundle of `1..=4` consecutive ticks' input frames with UDP sequence and 32-bit ACK bitmask.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputBundle {
    /// Monotonic UDP bundle sequence number (`1..`).
    pub packet_seq: u32,
    /// Highest remote bundle sequence number acknowledged by the sender.
    pub ack_seq: u32,
    /// 32-bit ACK bitmask where bit `i` (`0..32`) acknowledges `ack_seq - 1 - i`.
    pub ack_mask: u32,
    /// Player slot owning all frames in this bundle.
    pub player_slot: u8,
    /// Packet flags (`FLAG_REDUNDANT`, etc.).
    pub flags: u8,
    /// Number of valid consecutive frames (`1..=MAX_BUNDLE_FRAMES`).
    pub count: u8,
    /// Consecutive input frames (`frames[0..count as usize]`).
    pub frames: [InputSample; MAX_BUNDLE_FRAMES],
}

impl InputBundle {
    /// Create an empty bundle shell (not valid on wire until at least 1 frame is pushed).
    pub const fn new(packet_seq: u32, ack_seq: u32, ack_mask: u32, player_slot: u8, flags: u8) -> Self {
        Self {
            packet_seq,
            ack_seq,
            ack_mask,
            player_slot,
            flags,
            count: 0,
            frames: [InputSample::EMPTY; MAX_BUNDLE_FRAMES],
        }
    }

    /// Build a validated bundle from `1..=4` consecutive `InputSample` frames.
    pub fn from_slice(
        packet_seq: u32,
        ack_seq: u32,
        ack_mask: u32,
        flags: u8,
        slice: &[InputSample],
    ) -> Result<Self, BundleError> {
        if slice.is_empty() || slice.len() > MAX_BUNDLE_FRAMES {
            return Err(BundleError::BadFrameCount);
        }
        let slot = slice[0].player_slot;
        let base_tick = slice[0].tick;
        let mut bundle = Self::new(packet_seq, ack_seq, ack_mask, slot, flags);
        for (i, &frame) in slice.iter().enumerate() {
            if frame.player_slot != slot {
                return Err(BundleError::MismatchedPlayerSlot);
            }
            if frame.tick != base_tick.saturating_add(i as u64) {
                return Err(BundleError::NonContiguousTicks);
            }
            bundle.frames[i] = frame;
        }
        bundle.count = slice.len() as u8;
        Ok(bundle)
    }

    /// Return the slice of valid frames carried by this bundle.
    pub fn frames_slice(&self) -> &[InputSample] {
        let n = (self.count as usize).min(MAX_BUNDLE_FRAMES);
        &self.frames[..n]
    }

    /// Encode this bundle using compact delta compression into `out`, returning encoded wire byte length.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, BundleError> {
        let count = self.count as usize;
        if count == 0 || count > MAX_BUNDLE_FRAMES {
            return Err(BundleError::BadFrameCount);
        }
        let base_tick = self.frames[0].tick;
        for i in 0..count {
            if self.frames[i].player_slot != self.player_slot {
                return Err(BundleError::MismatchedPlayerSlot);
            }
            if self.frames[i].tick != base_tick.saturating_add(i as u64) {
                return Err(BundleError::NonContiguousTicks);
            }
        }
        if out.len() < BUNDLE_HEADER_LEN + BASE_FRAME_LEN + BUNDLE_TRAILER_LEN {
            return Err(BundleError::BufferTooSmall);
        }

        let mut pos = 0usize;
        write_bytes(out, &mut pos, &BUNDLE_MAGIC)?;
        write_u8(out, &mut pos, BUNDLE_VERSION)?;
        write_u8(out, &mut pos, self.count)?;
        write_u8(out, &mut pos, self.player_slot)?;
        write_u8(out, &mut pos, self.flags)?;
        write_u32(out, &mut pos, self.packet_seq)?;
        write_u32(out, &mut pos, self.ack_seq)?;
        write_u32(out, &mut pos, self.ack_mask)?;
        write_u64(out, &mut pos, base_tick)?;

        // Frame 0: full base keyframe.
        let mut prev = self.frames[0];
        write_u32(out, &mut pos, prev.buttons)?;
        for axis in prev.axes {
            write_i16(out, &mut pos, axis)?;
        }
        write_u32(out, &mut pos, prev.cmd_hash)?;

        // Frames 1..count: compact delta frames against previous tick.
        for i in 1..count {
            let cur = self.frames[i];
            let mut mask = 0u8;
            if cur.buttons != prev.buttons {
                mask |= MASK_BUTTONS;
            }
            for (axis_idx, (&c, &p)) in cur.axes.iter().zip(prev.axes.iter()).enumerate() {
                if c != p {
                    mask |= 1u8 << (axis_idx + 1);
                }
            }
            if cur.cmd_hash != prev.cmd_hash {
                mask |= MASK_CMD_HASH;
            }
            write_u8(out, &mut pos, mask)?;
            if (mask & MASK_BUTTONS) != 0 {
                write_u32(out, &mut pos, cur.buttons ^ prev.buttons)?;
            }
            for (axis_idx, (&c, &p)) in cur.axes.iter().zip(prev.axes.iter()).enumerate() {
                if (mask & (1u8 << (axis_idx + 1))) != 0 {
                    write_i16(out, &mut pos, c.wrapping_sub(p))?;
                }
            }
            if (mask & MASK_CMD_HASH) != 0 {
                write_u32(out, &mut pos, cur.cmd_hash)?;
            }
            prev = cur;
        }

        let crc = crc32_ieee(&out[..pos]);
        write_u32(out, &mut pos, crc)?;
        Ok(pos)
    }

    /// Decode and verify an `InputBundle` from wire bytes `data` without heap allocation.
    pub fn decode(data: &[u8]) -> Result<Self, BundleError> {
        let min_len = BUNDLE_HEADER_LEN + BASE_FRAME_LEN + BUNDLE_TRAILER_LEN;
        if data.len() < min_len {
            return Err(BundleError::Truncated);
        }
        let body_len = data.len() - BUNDLE_TRAILER_LEN;
        let expected_crc =
            u32::from_le_bytes([data[body_len], data[body_len + 1], data[body_len + 2], data[body_len + 3]]);
        if crc32_ieee(&data[..body_len]) != expected_crc {
            return Err(BundleError::ChecksumMismatch);
        }

        let body = &data[..body_len];
        let mut pos = 0usize;
        if body[0..2] != BUNDLE_MAGIC {
            return Err(BundleError::BadMagic);
        }
        pos += 2;
        let version = read_u8(body, &mut pos)?;
        if version != BUNDLE_VERSION {
            return Err(BundleError::UnsupportedVersion);
        }
        let count = read_u8(body, &mut pos)?;
        if count == 0 || (count as usize) > MAX_BUNDLE_FRAMES {
            return Err(BundleError::BadFrameCount);
        }
        let player_slot = read_u8(body, &mut pos)?;
        let flags = read_u8(body, &mut pos)?;
        let packet_seq = read_u32(body, &mut pos)?;
        let ack_seq = read_u32(body, &mut pos)?;
        let ack_mask = read_u32(body, &mut pos)?;
        let base_tick = read_u64(body, &mut pos)?;

        let mut bundle = Self::new(packet_seq, ack_seq, ack_mask, player_slot, flags);
        bundle.count = count;

        // Decode frame 0 keyframe.
        let mut prev = InputSample {
            tick: base_tick,
            player_slot,
            buttons: read_u32(body, &mut pos)?,
            axes: [
                read_i16(body, &mut pos)?,
                read_i16(body, &mut pos)?,
                read_i16(body, &mut pos)?,
                read_i16(body, &mut pos)?,
                read_i16(body, &mut pos)?,
                read_i16(body, &mut pos)?,
            ],
            cmd_hash: read_u32(body, &mut pos)?,
        };
        bundle.frames[0] = prev;

        // Decode frames 1..count deltas.
        for i in 1..(count as usize) {
            let mask = read_u8(body, &mut pos)?;
            let mut cur = prev;
            cur.tick = base_tick.saturating_add(i as u64);
            if (mask & MASK_BUTTONS) != 0 {
                cur.buttons = prev.buttons ^ read_u32(body, &mut pos)?;
            }
            for axis_idx in 0..6 {
                if (mask & (1u8 << (axis_idx + 1))) != 0 {
                    cur.axes[axis_idx] = prev.axes[axis_idx].wrapping_add(read_i16(body, &mut pos)?);
                }
            }
            if (mask & MASK_CMD_HASH) != 0 {
                cur.cmd_hash = read_u32(body, &mut pos)?;
            }
            bundle.frames[i] = cur;
            prev = cur;
        }
        if pos != body_len {
            return Err(BundleError::Truncated);
        }
        Ok(bundle)
    }
}

/// Rolling 4-tick redundant sender packing recent local input ticks into compact delta bundles.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct BundleSender {
    /// Local player slot index.
    player_slot: u8,
    /// Next outgoing UDP bundle sequence number (`1..`).
    next_seq: u32,
    /// Rolling window of the most recent `1..=4` local input ticks (oldest at index 0).
    history: [InputSample; MAX_BUNDLE_FRAMES],
    /// Number of valid ticks currently stored in `history`.
    history_len: usize,
    /// Cumulative bundles emitted.
    bundles_tx: u64,
    /// Cumulative bytes saved versus unbundled single-tick packets.
    bytes_saved: u64,
}

impl BundleSender {
    /// Const-initialize a redundant delta-bundle sender for `player_slot`.
    pub const fn new(player_slot: u8) -> Self {
        Self {
            player_slot,
            next_seq: 1,
            history: [InputSample::EMPTY; MAX_BUNDLE_FRAMES],
            history_len: 0,
            bundles_tx: 0,
            bytes_saved: 0,
        }
    }

    /// Reset sender history and sequence counter.
    pub fn reset(&mut self) {
        self.next_seq = 1;
        self.history = [InputSample::EMPTY; MAX_BUNDLE_FRAMES];
        self.history_len = 0;
        self.bundles_tx = 0;
        self.bytes_saved = 0;
    }

    /// Push one new local tick's input sample into the rolling 4-tick redundancy window.
    pub fn push_input(&mut self, mut sample: InputSample) {
        sample.player_slot = self.player_slot;
        // If tick is not contiguous with prior history (e.g. seek/resync), start a fresh window.
        if self.history_len > 0 {
            let last_tick = self.history[self.history_len - 1].tick;
            if sample.tick != last_tick.saturating_add(1) {
                self.history_len = 0;
            }
        }
        if self.history_len < MAX_BUNDLE_FRAMES {
            self.history[self.history_len] = sample;
            self.history_len += 1;
        } else {
            for i in 1..MAX_BUNDLE_FRAMES {
                self.history[i - 1] = self.history[i];
            }
            self.history[MAX_BUNDLE_FRAMES - 1] = sample;
        }
    }

    /// Encode the current rolling 1..=4 tick window into `out` carrying peer `(ack_seq, ack_mask)`.
    pub fn emit_bundle(&mut self, ack_seq: u32, ack_mask: u32, out: &mut [u8]) -> Result<usize, BundleError> {
        if self.history_len == 0 {
            return Err(BundleError::BadFrameCount);
        }
        let seq = self.next_seq;
        let flags = if self.history_len > 1 { FLAG_REDUNDANT } else { 0 };
        let bundle =
            InputBundle::from_slice(seq, ack_seq, ack_mask, flags, &self.history[..self.history_len])?;
        let wire_len = bundle.encode(out)?;
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        self.bundles_tx = self.bundles_tx.saturating_add(1);
        let unbundled = self.history_len * SINGLE_TICK_PACKET_LEN;
        self.bytes_saved = self.bytes_saved.saturating_add(unbundled.saturating_sub(wire_len) as u64);
        Ok(wire_len)
    }

    /// Return total bundles emitted by this sender.
    pub const fn bundles_tx(&self) -> u64 {
        self.bundles_tx
    }

    /// Return cumulative wire bytes saved relative to sending unbundled single-tick packets.
    pub const fn bytes_saved(&self) -> u64 {
        self.bytes_saved
    }
}

/// Summary of newly recovered frames extracted from one received `InputBundle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReceiveSummary {
    /// Packet sequence number received.
    pub packet_seq: u32,
    /// Number of brand-new (non-duplicate) input frames delivered into `out_frames`.
    pub new_frames: usize,
    /// Number of previously missing ticks recovered from redundant deltas after UDP packet loss.
    pub recovered_on_loss: usize,
    /// Updated highest remote sequence number (`ack_seq`).
    pub ack_seq: u32,
    /// Updated 32-bit ACK bitmask covering `ack_seq - 1 ..= ack_seq - 32`.
    pub ack_mask: u32,
}

/// Peer bundle receiver tracking 32-bit sequence ACK bitmask, deduplication, and packet-loss recovery.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct BundleReceiver {
    /// Highest remote UDP bundle sequence number received.
    ack_seq: u32,
    /// 32-bit ACK bitmask covering the 32 sequence numbers prior to `ack_seq`.
    ack_mask: u32,
    /// Highest tick delivered cleanly in order so far (`0` before first frame).
    highest_tick: u64,
    /// True once at least one frame has been delivered.
    has_received: bool,
    /// Cumulative valid bundles decoded.
    bundles_rx: u64,
    /// Cumulative corrupt or invalid bundles rejected fail-closed.
    corrupt_rejected: u64,
    /// Cumulative ticks recovered via redundancy after a lost UDP packet.
    loss_recovered: u64,
}

impl BundleReceiver {
    /// Const-initialize a fresh bundle receiver.
    pub const fn new() -> Self {
        Self {
            ack_seq: 0,
            ack_mask: 0,
            highest_tick: 0,
            has_received: false,
            bundles_rx: 0,
            corrupt_rejected: 0,
            loss_recovered: 0,
        }
    }

    /// Reset receiver ACK state and counters.
    pub fn reset(&mut self) {
        self.ack_seq = 0;
        self.ack_mask = 0;
        self.highest_tick = 0;
        self.has_received = false;
        self.bundles_rx = 0;
        self.corrupt_rejected = 0;
        self.loss_recovered = 0;
    }

    /// Return current `(ack_seq, ack_mask)` for piggybacking onto outgoing bundles.
    pub const fn ack_state(&self) -> (u32, u32) {
        (self.ack_seq, self.ack_mask)
    }

    /// Return true when sequence `seq` is already acknowledged by `(self.ack_seq, self.ack_mask)`.
    pub const fn is_seq_acked(&self, seq: u32) -> bool {
        if self.ack_seq == 0 || seq == 0 || seq > self.ack_seq {
            return false;
        }
        if seq == self.ack_seq {
            return true;
        }
        let diff = self.ack_seq - seq;
        if diff > 32 { false } else { (self.ack_mask & (1u32 << (diff - 1))) != 0 }
    }

    /// Update `(ack_seq, ack_mask)` on receipt of `seq`; returns true if a packet gap preceded `seq`.
    fn record_seq(&mut self, seq: u32) -> bool {
        if seq == 0 {
            return false;
        }
        if self.ack_seq == 0 {
            self.ack_seq = seq;
            self.ack_mask = 0;
            return seq > 1;
        }
        if seq > self.ack_seq {
            let diff = seq - self.ack_seq;
            let had_gap = diff > 1;
            if diff >= 32 {
                self.ack_mask = if diff == 32 { 1u32 << 31 } else { 0 };
            } else {
                self.ack_mask = (self.ack_mask << diff) | (1u32 << (diff - 1));
            }
            self.ack_seq = seq;
            had_gap
        } else if seq < self.ack_seq {
            let diff = self.ack_seq - seq;
            if diff <= 32 {
                self.ack_mask |= 1u32 << (diff - 1);
            }
            false
        } else {
            false
        }
    }

    /// Decode an incoming UDP bundle, extract all unseen ticks into `out_frames`, and update ACK bitmask.
    pub fn receive(
        &mut self,
        data: &[u8],
        out_frames: &mut [InputSample; MAX_BUNDLE_FRAMES],
    ) -> Result<ReceiveSummary, BundleError> {
        let bundle = match InputBundle::decode(data) {
            Ok(b) => b,
            Err(err) => {
                self.corrupt_rejected = self.corrupt_rejected.saturating_add(1);
                return Err(err);
            }
        };

        let had_seq_gap = self.record_seq(bundle.packet_seq);
        self.bundles_rx = self.bundles_rx.saturating_add(1);

        let mut new_frames = 0usize;
        for &frame in bundle.frames_slice() {
            if !self.has_received || frame.tick > self.highest_tick {
                out_frames[new_frames] = frame;
                new_frames += 1;
                self.highest_tick = frame.tick;
                self.has_received = true;
            }
        }

        // If a sequence gap occurred and this redundant bundle delivered >1 unseen frames,
        // the extra frames directly recovered ticks lost in the dropped packet(s).
        let recovered_on_loss = if had_seq_gap && new_frames > 1 { new_frames - 1 } else { 0 };
        self.loss_recovered = self.loss_recovered.saturating_add(recovered_on_loss as u64);

        Ok(ReceiveSummary {
            packet_seq: bundle.packet_seq,
            new_frames,
            recovered_on_loss,
            ack_seq: self.ack_seq,
            ack_mask: self.ack_mask,
        })
    }

    /// Return total valid bundles decoded.
    pub const fn bundles_rx(&self) -> u64 {
        self.bundles_rx
    }

    /// Return total corrupted bundles rejected fail-closed.
    pub const fn corrupt_rejected(&self) -> u64 {
        self.corrupt_rejected
    }

    /// Return total input ticks recovered without stall via redundant deltas after packet loss.
    pub const fn loss_recovered(&self) -> u64 {
        self.loss_recovered
    }
}

impl Default for BundleReceiver {
    /// Default empty bundle receiver.
    fn default() -> Self {
        Self::new()
    }
}

/// Compute standard IEEE 802.3 CRC-32 over `bytes` with zero lookup-table bloat.
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (CRC32_POLY & mask);
        }
    }
    !crc
}

/// Write raw slice `src` into `out[pos..]` and advance `pos`.
fn write_bytes(out: &mut [u8], pos: &mut usize, src: &[u8]) -> Result<(), BundleError> {
    let end = pos.saturating_add(src.len());
    if end > out.len() {
        return Err(BundleError::BufferTooSmall);
    }
    out[*pos..end].copy_from_slice(src);
    *pos = end;
    Ok(())
}

/// Write one `u8` into `out[pos..]` and advance `pos`.
fn write_u8(out: &mut [u8], pos: &mut usize, val: u8) -> Result<(), BundleError> {
    write_bytes(out, pos, &[val])
}

/// Write one little-endian `i16` into `out[pos..]` and advance `pos`.
fn write_i16(out: &mut [u8], pos: &mut usize, val: i16) -> Result<(), BundleError> {
    write_bytes(out, pos, &val.to_le_bytes())
}

/// Write one little-endian `u32` into `out[pos..]` and advance `pos`.
fn write_u32(out: &mut [u8], pos: &mut usize, val: u32) -> Result<(), BundleError> {
    write_bytes(out, pos, &val.to_le_bytes())
}

/// Write one little-endian `u64` into `out[pos..]` and advance `pos`.
fn write_u64(out: &mut [u8], pos: &mut usize, val: u64) -> Result<(), BundleError> {
    write_bytes(out, pos, &val.to_le_bytes())
}

/// Read one `u8` from `src[pos..]` and advance `pos`.
fn read_u8(src: &[u8], pos: &mut usize) -> Result<u8, BundleError> {
    if *pos >= src.len() {
        return Err(BundleError::Truncated);
    }
    let val = src[*pos];
    *pos += 1;
    Ok(val)
}

/// Read one little-endian `i16` from `src[pos..]` and advance `pos`.
fn read_i16(src: &[u8], pos: &mut usize) -> Result<i16, BundleError> {
    let end = pos.saturating_add(2);
    if end > src.len() {
        return Err(BundleError::Truncated);
    }
    let val = i16::from_le_bytes([src[*pos], src[*pos + 1]]);
    *pos = end;
    Ok(val)
}

/// Read one little-endian `u32` from `src[pos..]` and advance `pos`.
fn read_u32(src: &[u8], pos: &mut usize) -> Result<u32, BundleError> {
    let end = pos.saturating_add(4);
    if end > src.len() {
        return Err(BundleError::Truncated);
    }
    let val = u32::from_le_bytes([src[*pos], src[*pos + 1], src[*pos + 2], src[*pos + 3]]);
    *pos = end;
    Ok(val)
}

/// Read one little-endian `u64` from `src[pos..]` and advance `pos`.
fn read_u64(src: &[u8], pos: &mut usize) -> Result<u64, BundleError> {
    let end = pos.saturating_add(8);
    if end > src.len() {
        return Err(BundleError::Truncated);
    }
    let val = u64::from_le_bytes([
        src[*pos],
        src[*pos + 1],
        src[*pos + 2],
        src[*pos + 3],
        src[*pos + 4],
        src[*pos + 5],
        src[*pos + 6],
        src[*pos + 7],
    ]);
    *pos = end;
    Ok(val)
}
