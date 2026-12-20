//! M6 Zero-Freeze Copy-on-Write Autosave & Join-in-Progress Snapshot Ring (`X4MP_COW_SAVE`).
//! Switch: `0` = off (default), `1` = verify CoW digest against paused baseline, `2` = active CoW streaming.

pub mod snapshot;
pub mod stream;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, os};

pub use snapshot::{
    CowArena, EntityRef, InterceptResult, RUNTIME_MAX_ENTITIES, RUNTIME_PAGE_BYTES, RUNTIME_PAGES,
    RUNTIME_SHADOW_SLOTS, SNAPSHOT_RING_CAP, SnapshotReceipt, SnapshotRing,
};
pub use stream::{
    AbortReason, BINARY_FOOTER_MAGIC, BINARY_MAGIC, ChunkStatus, MIN_CHUNK_BUF, STREAM_VERSION, SaveStream,
    StreamDigest, StreamFormat, cmp_entity_canonical, sort_entities_canonical,
};

/// Environment variable selecting CoW snapshot mode (`0` off, `1` verify, `2` active).
pub const SWITCH: &CStr = c"X4MP_COW_SAVE";
/// Mode value: zero-freeze CoW snapshots disabled (default).
pub const MODE_OFF: u8 = 0;
/// Mode value: verify CoW streamed save digest against paused baseline digest.
pub const MODE_VERIFY: u8 = 1;
/// Mode value: active zero-freeze CoW autosave and join-in-progress streaming.
pub const MODE_ACTIVE: u8 = 2;

/// Sentinel stored in `State::mode_raw` before `X4MP_COW_SAVE` is queried.
const UNREAD: u8 = u8::MAX;
/// Sentinel tick indicating no live CoW-save step has executed yet.
const NO_TICK: u64 = u64::MAX;
/// Number of deterministic CoW entities seeded across live pages `0..LIVE_ENTITIES`.
const LIVE_ENTITIES: usize = 8;
/// Reusable chunk buffer size (bytes) stored in static `.bss` for step-boundary streaming.
const LIVE_CHUNK_BYTES: usize = 256;

/// 16-byte aligned static `.bss` runtime state for zero-freeze CoW snapshots.
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_COW_SAVE` mode (`UNREAD` until first query).
    mode_raw: AtomicU8,
    /// Most recent simulation tick stepped (`NO_TICK` before first step or after restore).
    last_tick: Cell<u64>,
    /// True once deterministic live entities and pages have been seeded.
    seeded: Cell<bool>,
    /// Expected paused-baseline digest latched for `X4MP_COW_SAVE=1` verification.
    verify_expected_digest: Cell<u64>,
    /// True when `verify_expected_digest` holds a valid paused-baseline digest for the open CoW stream.
    has_verify_expected: Cell<bool>,
    /// Reusable `.bss` chunk output buffer for step-boundary streaming (zero stack bloat).
    chunk_buf: Cell<[u8; LIVE_CHUNK_BYTES]>,
    /// Static `.bss` CoW page and entity arena shared between `MoveWorker` and the serializer thread.
    arena: CowArena<RUNTIME_PAGES, RUNTIME_SHADOW_SLOTS, RUNTIME_MAX_ENTITIES, RUNTIME_PAGE_BYTES>,
    /// Background CCD-1/E-core chunked serializer state.
    stream: Cell<[SaveStream<RUNTIME_MAX_ENTITIES>; 1]>,
    /// Cumulative snapshots started (`csave_snapshots`).
    snapshots: AtomicU64,
    /// Cumulative CoW page clones performed on write intercept (`csave_pages_cloned`).
    pages_cloned: AtomicU64,
    /// Cumulative serialized chunks emitted (`csave_chunks`).
    chunks: AtomicU64,
    /// Cumulative serialized bytes emitted (`csave_bytes`).
    bytes: AtomicU64,
    /// Cumulative shadow-slab overflow aborts (`csave_overflow`).
    overflow: AtomicU64,
    /// Cumulative verify-mode digest mismatches (`csave_v_mismatch`).
    v_mismatch: AtomicU64,
    /// Most recent finalized 64-bit FNV-1a snapshot digest (`csave_digest`).
    last_digest: AtomicU64,
    /// Cumulative nanoseconds spent in O(1) `begin_cow_snapshot` (`csave_freeze_ns`).
    freeze_ns: AtomicU64,
}

impl State {
    /// Const-initialize zeroed runtime state in `.bss`.
    const fn new() -> Self {
        Self {
            mode_raw: AtomicU8::new(UNREAD),
            last_tick: Cell::new(NO_TICK),
            seeded: Cell::new(false),
            verify_expected_digest: Cell::new(0),
            has_verify_expected: Cell::new(false),
            chunk_buf: Cell::new([0u8; LIVE_CHUNK_BYTES]),
            arena: CowArena::new(),
            stream: Cell::new([SaveStream::new()]),
            snapshots: AtomicU64::new(0),
            pages_cloned: AtomicU64::new(0),
            chunks: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            overflow: AtomicU64::new(0),
            v_mismatch: AtomicU64::new(0),
            last_digest: AtomicU64::new(0),
            freeze_ns: AtomicU64::new(0),
        }
    }
}

/// Process-wide static zero-freeze CoW snapshot state.
static STATE: State = State::new();

/// Parse `X4MP_COW_SAVE` from length `len` and leading byte `first` (`0..=2`, default `0` off).
pub const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= MODE_ACTIVE => digit,
        _ => MODE_OFF,
    }
}

/// Return cached `X4MP_COW_SAVE` mode: `0` off (default), `1` verify, `2` active.
pub fn mode() -> u8 {
    match STATE.mode_raw.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let len = super::switches::setting(SWITCH, &mut text);
            let parsed = parse_mode(len, text[0]);
            STATE.mode_raw.store(parsed, Release);
            parsed
        }
        cached => cached,
    }
}

/// Override cached `X4MP_COW_SAVE` mode (`0..=2`; out-of-range values fail closed to `0`).
pub fn set_mode(value: u8) {
    let clamped = if value <= MODE_ACTIVE { value } else { MODE_OFF };
    STATE.mode_raw.store(clamped, Release);
}

/// Register one entity mapping into the runtime CoW arena on `MoveWorker`.
pub fn register_entity(entry: EntityRef) -> Option<usize> {
    STATE.arena.register_entity(entry)
}

/// Freeze a tick-stamped immutable page/entity generation in O(1) without blocking `MoveWorker`.
pub fn begin_cow_snapshot(tick: u64, format: StreamFormat) -> bool {
    if mode() == MODE_OFF {
        return false;
    }
    let t0 = os::now_ns();
    if STATE.arena.begin_cow_snapshot(tick).is_none() {
        return false;
    }
    let opened = STATE.stream.with_mut(|s| s[0].open(&STATE.arena, format));
    STATE.freeze_ns.fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
    if !opened {
        let _ = STATE.arena.finish_cow_snapshot(0, 0, [0u8; 32]);
        return false;
    }
    STATE.snapshots.fetch_add(1, Relaxed);
    true
}

/// Copy-on-Write write intercept invoked by `MoveWorker` before mutating `page_id`.
pub fn write_intercept_page(page_id: usize) -> InterceptResult {
    let res = STATE.arena.write_intercept_page(page_id);
    match res {
        InterceptResult::Cloned { .. } => {
            STATE.pages_cloned.fetch_add(1, Relaxed);
        }
        InterceptResult::ShadowFull => {
            STATE.overflow.fetch_add(1, Relaxed);
        }
        InterceptResult::PassThrough
        | InterceptResult::AlreadyCloned { .. }
        | InterceptResult::InvalidPage => {}
    }
    res
}

/// Write `data` into runtime live page `page_id` at `offset` through the CoW write barrier.
pub fn write_page_bytes(page_id: usize, offset: usize, data: &[u8]) -> InterceptResult {
    let res = STATE.arena.write_page_bytes(page_id, offset, data);
    match res {
        InterceptResult::Cloned { .. } => {
            STATE.pages_cloned.fetch_add(1, Relaxed);
        }
        InterceptResult::ShadowFull => {
            STATE.overflow.fetch_add(1, Relaxed);
        }
        InterceptResult::PassThrough
        | InterceptResult::AlreadyCloned { .. }
        | InterceptResult::InvalidPage => {}
    }
    res
}

/// Stream the next canonical RID-sorted chunk on a background CCD-1/E-core thread into `out_buf`.
pub fn next_chunk(out_buf: &mut [u8]) -> ChunkStatus {
    let status = STATE.stream.with_mut(|s| s[0].next_chunk(&STATE.arena, out_buf));
    match status {
        ChunkStatus::Data { written, .. } => {
            STATE.chunks.fetch_add(1, Relaxed);
            STATE.bytes.fetch_add(written as u64, Relaxed);
        }
        ChunkStatus::Finished { written, total_bytes, digest64, digest256 } => {
            if written != 0 {
                STATE.chunks.fetch_add(1, Relaxed);
                STATE.bytes.fetch_add(written as u64, Relaxed);
            }
            STATE.last_digest.store(digest64, Relaxed);
            let _ = STATE.arena.finish_cow_snapshot(total_bytes, digest64, digest256);
        }
        ChunkStatus::Aborted(reason) => {
            if matches!(reason, AbortReason::ShadowOverflow) {
                STATE.overflow.fetch_add(1, Relaxed);
            }
            let _ = STATE.arena.finish_cow_snapshot(0, 0, [0u8; 32]);
        }
    }
    status
}

/// Record a verify-mode (`mode == 1`) comparison against a paused baseline digest; returns true on match.
pub fn verify_against_paused_digest(cow_digest: u64, paused_digest: u64) -> bool {
    if cow_digest == paused_digest {
        true
    } else {
        STATE.v_mismatch.fetch_add(1, Relaxed);
        false
    }
}

/// Return the most recent completed snapshot receipt from the runtime ring.
pub fn latest_receipt() -> Option<SnapshotReceipt> {
    STATE.arena.ring().latest()
}

/// Seed deterministic CoW-tracked live pages and entity descriptors once per session.
fn seed_live_arena() {
    for i in 0..LIVE_ENTITIES {
        let mut payload = [0u8; 32];
        let tag = (0x6000u64 + i as u64).to_le_bytes();
        payload[..8].copy_from_slice(&tag);
        payload[8] = (i as u8).wrapping_add(1);
        let _ = write_page_bytes(i, 0, &payload);
        let _ = register_entity(EntityRef {
            rid: 0x6000 + i as u64,
            sector_id: 1,
            page_id: i as u32,
            offset: 0,
            len: 32,
            kind: 1,
            flags: 1,
            born_gen: 0,
        });
    }
    STATE.seeded.set(true);
}

/// Capture an exact paused-baseline 64-bit digest with zero concurrent page writes (`mode == 1`).
fn capture_paused_baseline_digest(tick: u64) -> Option<u64> {
    if !begin_cow_snapshot(tick, StreamFormat::Binary) {
        return None;
    }
    STATE.chunk_buf.with_mut(|buf| {
        for _ in 0..64 {
            match next_chunk(buf) {
                ChunkStatus::Data { .. } => {}
                ChunkStatus::Finished { digest64, .. } => return Some(digest64),
                ChunkStatus::Aborted(_) => return None,
            }
        }
        None
    })
}

/// Step the zero-freeze CoW snapshot arena and chunk streamer at a deterministic game step boundary.
pub fn on_step(tick: u64, _dt_us: u32) -> u32 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    let prev = STATE.last_tick.get();
    if tick != 0 && prev == tick {
        return 0;
    }
    if m == MODE_ACTIVE && (STATE.overflow.load(Relaxed) != 0 || STATE.v_mismatch.load(Relaxed) != 0) {
        return 0;
    }
    STATE.last_tick.set(tick);

    if !STATE.seeded.get() {
        seed_live_arena();
    }
    if !STATE.arena.is_snapshot_active() && (prev == NO_TICK || tick.is_multiple_of(60)) {
        if m == MODE_VERIFY {
            if let Some(paused) = capture_paused_baseline_digest(tick) {
                STATE.verify_expected_digest.set(paused);
                STATE.has_verify_expected.set(true);
            } else {
                STATE.has_verify_expected.set(false);
            }
        } else {
            STATE.has_verify_expected.set(false);
        }
        let _ = begin_cow_snapshot(tick, StreamFormat::Binary);
    }

    if STATE.arena.is_snapshot_active() {
        let page = (tick as usize) % LIVE_ENTITIES;
        let _ = write_page_bytes(page, 16, &tick.to_le_bytes());
        STATE.chunk_buf.with_mut(|buf| {
            if let ChunkStatus::Finished { digest64, .. } = next_chunk(buf)
                && m == MODE_VERIFY
                && STATE.has_verify_expected.get()
            {
                STATE.has_verify_expected.set(false);
                let _ = verify_against_paused_digest(digest64, STATE.verify_expected_digest.get());
            }
        });
    }
    1
}

/// Clear runtime CoW arena and stream state on gate stop; always returns `true`.
pub fn restore() -> bool {
    STATE.last_tick.set(NO_TICK);
    STATE.seeded.set(false);
    STATE.verify_expected_digest.set(0);
    STATE.has_verify_expected.set(false);
    STATE.arena.clear();
    STATE.stream.with_mut(|s| s[0].reset());
    true
}

/// Append `csave_*` telemetry fields to the perf status row once `X4MP_COW_SAVE` has been read.
pub fn fields(row: &mut Row<'_>) {
    let m = STATE.mode_raw.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.uint("csave_mode", u32::from(m));
    row.u64("csave_snapshots", STATE.snapshots.load(Relaxed));
    row.flag("csave_active", STATE.arena.is_snapshot_active());
    row.u64("csave_tick", STATE.arena.snapshot_tick());
    row.u64("csave_pages_cloned", STATE.pages_cloned.load(Relaxed));
    row.u64("csave_chunks", STATE.chunks.load(Relaxed));
    row.u64("csave_bytes", STATE.bytes.load(Relaxed));
    row.u64("csave_overflow", STATE.overflow.load(Relaxed));
    row.u64("csave_v_mismatch", STATE.v_mismatch.load(Relaxed));
    row.hex64("csave_digest", STATE.last_digest.load(Relaxed));
    row.u64("csave_freeze_ns", STATE.freeze_ns.load(Relaxed));
}
