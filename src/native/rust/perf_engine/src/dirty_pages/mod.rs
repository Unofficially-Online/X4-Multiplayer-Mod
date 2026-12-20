//! Hardware `MEM_WRITE_WATCH` and software dirty-page tracking core (Section 6 #5).
//! Switch `X4MP_DIRTY_PAGES`: `0` off (default), `1` verify against full scan, `2` active.
//! Pure `#![no_std]`, `#![forbid(unsafe_code)]` core; fields `dp_*` in the perf status row.

pub mod bitmap;

#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

pub use bitmap::{BITS_PER_WORD, DirtyTracker, PAGE_SIZE, SUMMARY_WORDS, pages_for_bytes, words_for_pages};

/// Environment switch for dirty-page tracking: 0 off (default), 1 verify, 2 active.
const DIRTY_PAGES: &CStr = c"X4MP_DIRTY_PAGES";
/// Unread sentinel for cached switch state.
const UNREAD: u32 = u32::MAX;

/// Cached `X4MP_DIRTY_PAGES` mode (0 off, 1 verify, 2 active, or `UNREAD`).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// True while dirty-page tracking is actively armed for incremental census / snapshots.
static ACTIVE: AtomicBool = AtomicBool::new(false);
/// Total dirty pages marked via software byte ranges or direct page marks (`dp_marked`).
static MARKED: AtomicU64 = AtomicU64::new(0);
/// Total dirty pages drained for incremental census / snapshot diffing (`dp_drained`).
static DRAINED: AtomicU64 = AtomicU64::new(0);
/// Total dirty pages ingested from hardware `MEM_WRITE_WATCH` batches (`dp_watch_ingested`).
static WATCH_INGESTED: AtomicU64 = AtomicU64::new(0);
/// Total changed pages missed by dirty tracking during verify full-scan checks (`dp_v_missed`).
static V_MISSED: AtomicU64 = AtomicU64::new(0);

/// Decode a one-digit switch setting from length `k` and first byte `first`; invalid text fails closed to 0.
fn mode_of(k: u32, first: u8, max: u8, unset: u32) -> u32 {
    let digit = first.wrapping_sub(b'0');
    match k {
        0 => unset,
        1 if digit <= max => u32::from(digit),
        _ => 0,
    }
}

/// Read and cache `X4MP_DIRTY_PAGES`: 0 off (default), 1 verify, 2 active.
pub fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let k = crate::switches::setting(DIRTY_PAGES, &mut text);
            let parsed = mode_of(k, text[0], 2, 0);
            MODE.store(parsed, Release);
            parsed
        }
        m => m,
    }
}

/// Mark dirty-page tracking active or inactive for telemetry reporting.
pub fn set_active(active: bool) {
    ACTIVE.store(active, Release);
}

/// Account `count` newly software-marked dirty pages in `dp_marked`.
pub fn record_marked(count: u64) {
    if count != 0 {
        MARKED.fetch_add(count, Relaxed);
    }
}

/// Account `count` drained dirty pages in `dp_drained`.
pub fn record_drained(count: u64) {
    if count != 0 {
        DRAINED.fetch_add(count, Relaxed);
    }
}

/// Account `count` hardware `MEM_WRITE_WATCH` ingested pages in `dp_watch_ingested`.
pub fn record_watch_ingested(count: u64) {
    if count != 0 {
        WATCH_INGESTED.fetch_add(count, Relaxed);
    }
}

/// Account `missed` dirty pages detected by `verify_against_full_scan` in `dp_v_missed`.
pub fn record_verify_missed(missed: u32) {
    if missed != 0 {
        V_MISSED.fetch_add(u64::from(missed), Relaxed);
    }
}

/// Disarm active dirty-page tracking state at gate stop; returns true when clean.
pub fn restore() -> bool {
    ACTIVE.store(false, Release);
    true
}

/// Append `dp_*` telemetry fields to the perf status row once `X4MP_DIRTY_PAGES` has been read.
pub fn fields(row: &mut Row<'_>) {
    let current = MODE.load(Relaxed);
    if current == UNREAD {
        return;
    }
    row.u64("dp_mode", u64::from(current));
    row.flag("dp_active", ACTIVE.load(Acquire));
    row.u64("dp_marked", MARKED.load(Relaxed));
    row.u64("dp_drained", DRAINED.load(Relaxed));
    row.u64("dp_watch_ingested", WATCH_INGESTED.load(Relaxed));
    row.u64("dp_v_missed", V_MISSED.load(Relaxed));
}
