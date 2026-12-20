//! Canonical RID-sorted deterministic binary/XML chunk serializer with running FNV-64/256 digest.
//! Runs on a background CCD-1/E-core thread over a frozen `CowArena` without blocking `MoveWorker`.

use core::cmp::Ordering;

use super::snapshot::{CowArena, EntityRef, RUNTIME_MAX_ENTITIES, RUNTIME_PAGE_BYTES};

/// Binary stream header magic (`"X4CS"`).
pub const BINARY_MAGIC: [u8; 4] = *b"X4CS";
/// Binary stream footer magic (`"X4CE"`).
pub const BINARY_FOOTER_MAGIC: [u8; 4] = *b"X4CE";
/// Binary stream wire format version.
pub const STREAM_VERSION: u16 = 1;
/// Minimum valid output chunk buffer size in bytes.
pub const MIN_CHUNK_BUF: usize = 32;
/// Internal staging buffer size for one serialized header, entity record, or footer.
const RECORD_STAGING_CAP: usize = 1024;

/// 64-bit FNV-1a prime.
const FNV64_PRIME: u64 = 0x0000_0100_0000_01b3;
/// 4-lane keyed FNV-1a-64 initial seeds forming a 256-bit streaming digest.
const DIGEST_SEEDS: [u64; 4] =
    [0xcbf2_9ce4_8422_2325, 0xaf63_dc4c_8601_ec8c, 0x8422_2325_cbf2_9ce4, 0x9e37_79b9_7f4a_7c15];
/// Distinct per-lane byte mixers for lanes 1..3 to prevent lane symmetry.
const LANE_MIX: [u8; 4] = [0x00, 0x5a, 0xa5, 0xc3];

/// Output wire format for `SaveStream`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamFormat {
    /// Compact deterministic little-endian framed binary format (autosave / join-in-progress).
    Binary,
    /// Canonical deterministic XML format with hex-encoded entity payloads.
    Xml,
}

/// Fail-closed reason why a streaming CoW save aborted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbortReason {
    /// No snapshot is currently open on this stream.
    NotStarted,
    /// The CoW shadow slab overflowed while `MoveWorker` mutated live pages.
    ShadowOverflow,
    /// Output buffer supplied to `next_chunk` was smaller than `MIN_CHUNK_BUF`.
    BufferTooSmall,
    /// Internal staging buffer could not hold an oversized entity record.
    RecordOverflow,
}

/// Result returned by one `SaveStream::next_chunk` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkStatus {
    /// Chunk emitted; more chunks remain.
    Data {
        /// Bytes written into `out_buf`.
        written: usize,
        /// Zero-based chunk sequence number.
        seq: u32,
        /// Cumulative entity records fully serialized so far.
        entities_emitted: u32,
    },
    /// Final chunk emitted; the stream is complete and the running digest is finalized.
    Finished {
        /// Bytes written into `out_buf` for this final chunk (may be 0 if already flushed).
        written: usize,
        /// Total serialized bytes emitted across the entire snapshot.
        total_bytes: u64,
        /// Final 64-bit FNV-1a digest over every emitted byte.
        digest64: u64,
        /// Final 256-bit 4-lane keyed FNV digest over every emitted byte.
        digest256: [u8; 32],
    },
    /// Stream failed closed and must not be committed as a valid save image.
    Aborted(AbortReason),
}

/// Zero-alloc streaming 64-bit FNV-1a + 256-bit 4-lane keyed digest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamDigest {
    /// Four independent 64-bit FNV-1a lanes (lane 0 is standard FNV-1a-64).
    lanes: [u64; 4],
    /// Total bytes fed into the digest.
    total_bytes: u64,
}

impl StreamDigest {
    /// Create a freshly seeded streaming digest.
    pub const fn new() -> Self {
        Self { lanes: DIGEST_SEEDS, total_bytes: 0 }
    }

    /// Feed `bytes` into all four running digest lanes in canonical byte order.
    pub fn update(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.lanes[0] = (self.lanes[0] ^ u64::from(b ^ LANE_MIX[0])).wrapping_mul(FNV64_PRIME);
            self.lanes[1] = (self.lanes[1] ^ u64::from(b ^ LANE_MIX[1])).wrapping_mul(FNV64_PRIME);
            self.lanes[2] = (self.lanes[2] ^ u64::from(b ^ LANE_MIX[2])).wrapping_mul(FNV64_PRIME);
            self.lanes[3] = (self.lanes[3] ^ u64::from(b ^ LANE_MIX[3])).wrapping_mul(FNV64_PRIME);
        }
        self.total_bytes = self.total_bytes.saturating_add(bytes.len() as u64);
    }

    /// Return the standard 64-bit FNV-1a digest (lane 0).
    pub const fn digest64(&self) -> u64 {
        self.lanes[0]
    }

    /// Return the 256-bit 4-lane digest encoded in little-endian byte order.
    pub fn digest256(&self) -> [u8; 32] {
        let mut out = [0u8; 32];
        for (i, &lane) in self.lanes.iter().enumerate() {
            out[i * 8..(i + 1) * 8].copy_from_slice(&lane.to_le_bytes());
        }
        out
    }

    /// Return total bytes absorbed into this digest.
    pub const fn total_bytes(&self) -> u64 {
        self.total_bytes
    }
}

impl Default for StreamDigest {
    /// Default freshly seeded digest.
    fn default() -> Self {
        Self::new()
    }
}

/// Internal phase of `SaveStream`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// No snapshot bound.
    Idle,
    /// Emitting header bytes.
    Header,
    /// Emitting RID-sorted entity records.
    Entities,
    /// Emitting footer bytes.
    Footer,
    /// All bytes emitted and digest finalized.
    Done,
    /// Aborted due to error or shadow overflow.
    Aborted(AbortReason),
}

/// Canonical deterministic ordering key for entities: `(rid, sector_id, kind, flags)`.
#[inline]
pub fn cmp_entity_canonical(a: &EntityRef, b: &EntityRef) -> Ordering {
    a.rid
        .cmp(&b.rid)
        .then_with(|| a.sector_id.cmp(&b.sector_id))
        .then_with(|| a.kind.cmp(&b.kind))
        .then_with(|| a.flags.cmp(&b.flags))
}

/// In-place zero-alloc heapsort of frozen `EntityRef` descriptors into canonical RID order.
pub fn sort_entities_canonical(slice: &mut [EntityRef]) {
    let n = slice.len();
    if n < 2 {
        return;
    }
    let mut start = n / 2;
    while start > 0 {
        start -= 1;
        sift_down(slice, start, n);
    }
    let mut end = n;
    while end > 1 {
        end -= 1;
        slice.swap(0, end);
        sift_down(slice, 0, end);
    }
}

/// Restore max-heap invariant on `slice[..end]` starting at `root`.
fn sift_down(slice: &mut [EntityRef], mut root: usize, end: usize) {
    loop {
        let left = root * 2 + 1;
        if left >= end {
            break;
        }
        let mut largest = root;
        if cmp_entity_canonical(&slice[largest], &slice[left]) == Ordering::Less {
            largest = left;
        }
        let right = left + 1;
        if right < end && cmp_entity_canonical(&slice[largest], &slice[right]) == Ordering::Less {
            largest = right;
        }
        if largest == root {
            break;
        }
        slice.swap(root, largest);
        root = largest;
    }
}

/// Append raw bytes into `buf[pos..]` and advance `pos`; returns false on overflow.
fn push_bytes(buf: &mut [u8], pos: &mut usize, src: &[u8]) -> bool {
    let end = pos.saturating_add(src.len());
    if end > buf.len() {
        return false;
    }
    buf[*pos..end].copy_from_slice(src);
    *pos = end;
    true
}

/// Append unsigned decimal ASCII digits of `val` into `buf[pos..]` without `core::fmt` overhead.
fn push_u64_dec(buf: &mut [u8], pos: &mut usize, mut val: u64) -> bool {
    let mut tmp = [0u8; 20];
    let mut len = 0usize;
    if val == 0 {
        tmp[0] = b'0';
        len = 1;
    } else {
        while val > 0 {
            tmp[len] = b'0' + (val % 10) as u8;
            val /= 10;
            len += 1;
        }
    }
    if pos.saturating_add(len) > buf.len() {
        return false;
    }
    for i in 0..len {
        buf[*pos + i] = tmp[len - 1 - i];
    }
    *pos += len;
    true
}

/// Append lowercase hexadecimal bytes of `src` into `buf[pos..]`.
fn push_hex(buf: &mut [u8], pos: &mut usize, src: &[u8]) -> bool {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let need = src.len().saturating_mul(2);
    if pos.saturating_add(need) > buf.len() {
        return false;
    }
    for &b in src {
        buf[*pos] = HEX[(b >> 4) as usize];
        buf[*pos + 1] = HEX[(b & 0x0f) as usize];
        *pos += 2;
    }
    true
}

/// Deterministic chunked serializer streaming a frozen `CowArena` generation in canonical RID order.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SaveStream<const MAX_ENTITIES: usize = RUNTIME_MAX_ENTITIES> {
    /// Current state-machine phase.
    phase: Phase,
    /// Selected output format (`Binary` or `Xml`).
    format: StreamFormat,
    /// Frozen simulation tick captured at `open`.
    tick: u64,
    /// Canonical RID-sorted copy of the frozen entity directory.
    sorted_entities: [EntityRef; MAX_ENTITIES],
    /// Number of valid frozen entities in `sorted_entities`.
    entity_count: usize,
    /// Next entity index in `sorted_entities` to stage.
    entity_cursor: usize,
    /// Zero-based chunk sequence counter.
    chunk_seq: u32,
    /// Internal staging buffer holding the current header, record, or footer bytes.
    staging: [u8; RECORD_STAGING_CAP],
    /// Total valid bytes in `staging`.
    staging_len: usize,
    /// Read offset within `staging`.
    staging_pos: usize,
    /// Running FNV-64 + 256-bit digest over every emitted byte.
    digest: StreamDigest,
}

impl<const MAX_ENTITIES: usize> SaveStream<MAX_ENTITIES> {
    /// Const-initialize an idle `SaveStream` suitable for static `.bss` storage.
    pub const fn new() -> Self {
        Self {
            phase: Phase::Idle,
            format: StreamFormat::Binary,
            tick: 0,
            sorted_entities: [EntityRef::EMPTY; MAX_ENTITIES],
            entity_count: 0,
            entity_cursor: 0,
            chunk_seq: 0,
            staging: [0u8; RECORD_STAGING_CAP],
            staging_len: 0,
            staging_pos: 0,
            digest: StreamDigest::new(),
        }
    }

    /// Reset the stream to `Idle`.
    pub fn reset(&mut self) {
        self.phase = Phase::Idle;
        self.entity_count = 0;
        self.entity_cursor = 0;
        self.chunk_seq = 0;
        self.staging_len = 0;
        self.staging_pos = 0;
        self.digest = StreamDigest::new();
    }

    /// Bind the stream to an already-frozen `CowArena` generation and sort frozen entities by canonical RID.
    pub fn open<const PAGES: usize, const SHADOW_SLOTS: usize, const PAGE_BYTES: usize>(
        &mut self,
        arena: &CowArena<PAGES, SHADOW_SLOTS, MAX_ENTITIES, PAGE_BYTES>,
        format: StreamFormat,
    ) -> bool {
        if !arena.is_snapshot_active() {
            self.phase = Phase::Aborted(AbortReason::NotStarted);
            return false;
        }
        self.format = format;
        self.tick = arena.snapshot_tick();
        self.entity_cursor = 0;
        self.chunk_seq = 0;
        self.staging_len = 0;
        self.staging_pos = 0;
        self.digest = StreamDigest::new();

        let frozen = arena.frozen_entity_count().min(MAX_ENTITIES);
        let mut count = 0usize;
        for i in 0..frozen {
            if let Some(ent) = arena.entity_at(i) {
                self.sorted_entities[count] = ent;
                count += 1;
            }
        }
        sort_entities_canonical(&mut self.sorted_entities[..count]);
        self.entity_count = count;
        self.phase = Phase::Header;
        true
    }

    /// Stage the deterministic header for the active format into `self.staging`.
    fn stage_header(&mut self) -> bool {
        let mut pos = 0usize;
        let ok = match self.format {
            StreamFormat::Binary => {
                push_bytes(&mut self.staging, &mut pos, &BINARY_MAGIC)
                    && push_bytes(&mut self.staging, &mut pos, &STREAM_VERSION.to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, &0u16.to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, &self.tick.to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, &(self.entity_count as u32).to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, &0u32.to_le_bytes())
            }
            StreamFormat::Xml => {
                push_bytes(&mut self.staging, &mut pos, b"<x4save tick=\"")
                    && push_u64_dec(&mut self.staging, &mut pos, self.tick)
                    && push_bytes(&mut self.staging, &mut pos, b"\" entities=\"")
                    && push_u64_dec(&mut self.staging, &mut pos, self.entity_count as u64)
                    && push_bytes(&mut self.staging, &mut pos, b"\">\n")
            }
        };
        if ok {
            self.staging_len = pos;
            self.staging_pos = 0;
        }
        ok
    }

    /// Stage one canonical frozen entity record into `self.staging`.
    fn stage_entity<const PAGES: usize, const SHADOW_SLOTS: usize, const PAGE_BYTES: usize>(
        &mut self,
        arena: &CowArena<PAGES, SHADOW_SLOTS, MAX_ENTITIES, PAGE_BYTES>,
        ent: EntityRef,
    ) -> bool {
        let mut page = [0u8; PAGE_BYTES];
        if !arena.read_frozen_page(ent.page_id as usize, &mut page) {
            return false;
        }
        let start = ent.offset as usize;
        let end = start.saturating_add(ent.len as usize);
        if end > PAGE_BYTES {
            return false;
        }
        let payload = &page[start..end];
        let mut pos = 0usize;
        let ok = match self.format {
            StreamFormat::Binary => {
                push_bytes(&mut self.staging, &mut pos, &ent.rid.to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, &ent.sector_id.to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, &ent.kind.to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, &ent.flags.to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, &ent.len.to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, payload)
            }
            StreamFormat::Xml => {
                push_bytes(&mut self.staging, &mut pos, b"  <e rid=\"")
                    && push_u64_dec(&mut self.staging, &mut pos, ent.rid)
                    && push_bytes(&mut self.staging, &mut pos, b"\" sec=\"")
                    && push_u64_dec(&mut self.staging, &mut pos, u64::from(ent.sector_id))
                    && push_bytes(&mut self.staging, &mut pos, b"\" k=\"")
                    && push_u64_dec(&mut self.staging, &mut pos, u64::from(ent.kind))
                    && push_bytes(&mut self.staging, &mut pos, b"\" f=\"")
                    && push_u64_dec(&mut self.staging, &mut pos, u64::from(ent.flags))
                    && push_bytes(&mut self.staging, &mut pos, b"\" d=\"")
                    && push_hex(&mut self.staging, &mut pos, payload)
                    && push_bytes(&mut self.staging, &mut pos, b"\"/>\n")
            }
        };
        if ok {
            self.staging_len = pos;
            self.staging_pos = 0;
        }
        ok
    }

    /// Stage the deterministic footer into `self.staging`.
    fn stage_footer(&mut self) -> bool {
        let mut pos = 0usize;
        let ok = match self.format {
            StreamFormat::Binary => {
                push_bytes(&mut self.staging, &mut pos, &BINARY_FOOTER_MAGIC)
                    && push_bytes(&mut self.staging, &mut pos, &(self.entity_count as u32).to_le_bytes())
                    && push_bytes(&mut self.staging, &mut pos, &self.digest.digest64().to_le_bytes())
            }
            StreamFormat::Xml => push_bytes(&mut self.staging, &mut pos, b"</x4save>\n"),
        };
        if ok {
            self.staging_len = pos;
            self.staging_pos = 0;
        }
        ok
    }

    /// Stream the next deterministic chunk into `out_buf` and update the running digest.
    pub fn next_chunk<const PAGES: usize, const SHADOW_SLOTS: usize, const PAGE_BYTES: usize>(
        &mut self,
        arena: &CowArena<PAGES, SHADOW_SLOTS, MAX_ENTITIES, PAGE_BYTES>,
        out_buf: &mut [u8],
    ) -> ChunkStatus {
        if out_buf.len() < MIN_CHUNK_BUF {
            return ChunkStatus::Aborted(AbortReason::BufferTooSmall);
        }
        if let Phase::Aborted(reason) = self.phase {
            return ChunkStatus::Aborted(reason);
        }
        if matches!(self.phase, Phase::Idle) {
            return ChunkStatus::Aborted(AbortReason::NotStarted);
        }
        if arena.is_snapshot_aborted() {
            self.phase = Phase::Aborted(AbortReason::ShadowOverflow);
            return ChunkStatus::Aborted(AbortReason::ShadowOverflow);
        }
        if matches!(self.phase, Phase::Done) {
            return ChunkStatus::Finished {
                written: 0,
                total_bytes: self.digest.total_bytes(),
                digest64: self.digest.digest64(),
                digest256: self.digest.digest256(),
            };
        }

        let mut out_pos = 0usize;
        while out_pos < out_buf.len() {
            // Drain any pending staged bytes first so chunk size never alters byte order.
            if self.staging_pos < self.staging_len {
                let avail = self.staging_len - self.staging_pos;
                let take = avail.min(out_buf.len() - out_pos);
                let slice = &self.staging[self.staging_pos..self.staging_pos + take];
                out_buf[out_pos..out_pos + take].copy_from_slice(slice);
                self.digest.update(slice);
                self.staging_pos += take;
                out_pos += take;
                continue;
            }

            // Stage the next logical section.
            match self.phase {
                Phase::Header => {
                    if !self.stage_header() {
                        self.phase = Phase::Aborted(AbortReason::RecordOverflow);
                        return ChunkStatus::Aborted(AbortReason::RecordOverflow);
                    }
                    self.phase = Phase::Entities;
                }
                Phase::Entities => {
                    if self.entity_cursor < self.entity_count {
                        let ent = self.sorted_entities[self.entity_cursor];
                        self.entity_cursor += 1;
                        if !self.stage_entity(arena, ent) {
                            self.phase = Phase::Aborted(AbortReason::RecordOverflow);
                            return ChunkStatus::Aborted(AbortReason::RecordOverflow);
                        }
                    } else {
                        self.phase = Phase::Footer;
                    }
                }
                Phase::Footer => {
                    if !self.stage_footer() {
                        self.phase = Phase::Aborted(AbortReason::RecordOverflow);
                        return ChunkStatus::Aborted(AbortReason::RecordOverflow);
                    }
                    self.phase = Phase::Done;
                }
                Phase::Done => break,
                Phase::Idle => return ChunkStatus::Aborted(AbortReason::NotStarted),
                Phase::Aborted(r) => return ChunkStatus::Aborted(r),
            }
        }

        // Re-check shadow overflow after reading pages during this chunk.
        if arena.is_snapshot_aborted() {
            self.phase = Phase::Aborted(AbortReason::ShadowOverflow);
            return ChunkStatus::Aborted(AbortReason::ShadowOverflow);
        }

        let seq = self.chunk_seq;
        self.chunk_seq = self.chunk_seq.saturating_add(1);
        if matches!(self.phase, Phase::Done) && self.staging_pos >= self.staging_len {
            ChunkStatus::Finished {
                written: out_pos,
                total_bytes: self.digest.total_bytes(),
                digest64: self.digest.digest64(),
                digest256: self.digest.digest256(),
            }
        } else {
            ChunkStatus::Data { written: out_pos, seq, entities_emitted: self.entity_cursor as u32 }
        }
    }

    /// Return the current running digest snapshot.
    pub const fn digest(&self) -> StreamDigest {
        self.digest
    }

    /// Return the number of entities sorted into this stream.
    pub const fn entity_count(&self) -> usize {
        self.entity_count
    }

    /// Return the runtime page byte size constant for documentation and callers.
    pub const fn runtime_page_bytes() -> usize {
        RUNTIME_PAGE_BYTES
    }
}

impl<const MAX_ENTITIES: usize> Default for SaveStream<MAX_ENTITIES> {
    /// Default idle `SaveStream`.
    fn default() -> Self {
        Self::new()
    }
}
