//! Incremental deterministic spatial and economy search indexes (`X4MP_SEARCH_INDEX`, Phase 4a):
//! double-buffered 3D sector spatial grid and ware-to-trade-offer posting lists queried lock-free on `Bank[N-1]`.
//! Switch `X4MP_SEARCH_INDEX`: 0 off (default), 1 verify, 2 replace.
pub(crate) mod live_hooks;
pub(crate) mod spatial;
#[cfg(test)]
mod tests;
pub(crate) mod trade;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

use self::trade::TradeOffer;

/// Environment switch key (`0` off default, `1` verify, `2` replace).
const SWITCH_KEY: &CStr = c"X4MP_SEARCH_INDEX";
/// Marker before the switch has been read from the environment.
const UNREAD: u32 = u32::MAX;

/// Parsed switch mode (`0`, `1`, `2`, or `UNREAD`).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Total spatial bank rebuilds completed.
static SPATIAL_REBUILDS: AtomicU64 = AtomicU64::new(0);
/// Total spatial queries answered.
static SPATIAL_QUERIES: AtomicU64 = AtomicU64::new(0);
/// Total spatial verify-mode comparisons run.
static SPATIAL_VERIFIES: AtomicU64 = AtomicU64::new(0);
/// Spatial verify-mode mismatches detected against X4's baseline scan.
static SPATIAL_MISMATCHES: AtomicU64 = AtomicU64::new(0);
/// Total trade bank rebuilds completed.
static TRADE_REBUILDS: AtomicU64 = AtomicU64::new(0);
/// Total trade queries answered.
static TRADE_QUERIES: AtomicU64 = AtomicU64::new(0);
/// Total trade verify-mode comparisons run.
static TRADE_VERIFIES: AtomicU64 = AtomicU64::new(0);
/// Trade verify-mode mismatches detected against X4's baseline scan.
static TRADE_MISMATCHES: AtomicU64 = AtomicU64::new(0);

/// Parse a single-digit environment switch (`0..=2`), defaulting to `0` when unset or invalid.
fn parse_mode(len: u32, first: u8) -> u32 {
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= 2 { u32::from(digit) } else { 0 }
}

/// Read `X4MP_SEARCH_INDEX` once from the environment (`0` off default, `1` verify, `2` replace).
pub(crate) fn mode() -> u32 {
    let current = MODE.load(Acquire);
    if current != UNREAD {
        return current;
    }
    let mut text = [0u8; 4];
    let len = crate::switches::setting(SWITCH_KEY, &mut text);
    let parsed = parse_mode(len, text[0]);
    MODE.store(parsed, Release);
    parsed
}

/// Return `true` when verify mode (`mode == 1`) is enabled.
pub(crate) fn verify_enabled() -> bool {
    mode() == 1
}

/// Return `true` when replace mode (`mode == 2`) is enabled and zero verify mismatches occurred.
pub(crate) fn replace_enabled() -> bool {
    mode() == 2
        && SPATIAL_MISMATCHES.load(Relaxed) == 0
        && TRADE_MISMATCHES.load(Relaxed) == 0
        && live_hooks::verify_diffs() == 0
}

/// Record one spatial bank rebuild in the diagnostic counters.
pub(crate) fn record_spatial_rebuild() {
    SPATIAL_REBUILDS.fetch_add(1, Relaxed);
}

/// Record one spatial index query in the diagnostic counters.
pub(crate) fn record_spatial_query() {
    SPATIAL_QUERIES.fetch_add(1, Relaxed);
}

/// Record one trade bank rebuild in the diagnostic counters.
pub(crate) fn record_trade_rebuild() {
    TRADE_REBUILDS.fetch_add(1, Relaxed);
}

/// Record one trade index query in the diagnostic counters.
pub(crate) fn record_trade_query() {
    TRADE_QUERIES.fetch_add(1, Relaxed);
}

/// Compare spatial query results against a reference slice, bumping verify and mismatch counters.
pub(crate) fn verify_spatial(expected: &[u64], actual: &[u64]) -> bool {
    SPATIAL_VERIFIES.fetch_add(1, Relaxed);
    if expected == actual {
        return true;
    }
    SPATIAL_MISMATCHES.fetch_add(1, Relaxed);
    false
}

/// Compare trade query results against a reference slice, bumping verify and mismatch counters.
pub(crate) fn verify_trade(expected: &[TradeOffer], actual: &[TradeOffer]) -> bool {
    TRADE_VERIFIES.fetch_add(1, Relaxed);
    if expected == actual {
        return true;
    }
    TRADE_MISMATCHES.fetch_add(1, Relaxed);
    false
}

/// Current count of spatial verify-mode mismatches.
pub(crate) fn spatial_mismatches() -> u64 {
    SPATIAL_MISMATCHES.load(Relaxed)
}

/// Current count of trade verify-mode mismatches.
pub(crate) fn trade_mismatches() -> u64 {
    TRADE_MISMATCHES.load(Relaxed)
}

/// Override cached `X4MP_SEARCH_INDEX` mode (`0..=2`; out-of-range values fail closed to `0`).
pub(crate) fn set_mode(value: u32) {
    MODE.store(if value <= 2 { value } else { 0 }, Release);
}

/// Step live `SearchIndex` bank refreshes and queries at a game step boundary (`0` when off/skipped).
pub(crate) fn on_step(tick: u64, dt_us: u32) -> u32 {
    let m = mode();
    if m == 0 {
        return 0;
    }
    live_hooks::on_step(tick, dt_us, m)
}

/// Restore hook at gate stop (resets live step state); always returns `true`.
pub(crate) fn restore() -> bool {
    live_hooks::reset_step_state();
    true
}

/// Append `sidx_*` diagnostic fields to a perf status row once the switch has been read.
pub(crate) fn fields(row: &mut Row<'_>) {
    let current = MODE.load(Relaxed);
    if current == UNREAD {
        return;
    }
    row.u64("sidx_mode", u64::from(current));
    row.u64("sidx_sp_rebuilds", SPATIAL_REBUILDS.load(Relaxed));
    row.u64("sidx_sp_queries", SPATIAL_QUERIES.load(Relaxed));
    row.u64("sidx_sp_verifies", SPATIAL_VERIFIES.load(Relaxed));
    row.u64("sidx_sp_miss", SPATIAL_MISMATCHES.load(Relaxed));
    row.u64("sidx_tr_rebuilds", TRADE_REBUILDS.load(Relaxed));
    row.u64("sidx_tr_queries", TRADE_QUERIES.load(Relaxed));
    row.u64("sidx_tr_verifies", TRADE_VERIFIES.load(Relaxed));
    row.u64("sidx_tr_miss", TRADE_MISMATCHES.load(Relaxed));
    live_hooks::fields(row);
}
