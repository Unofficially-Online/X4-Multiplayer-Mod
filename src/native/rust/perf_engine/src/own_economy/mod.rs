//! M5-C Flat SoA Economy & Ware Ledger (`perf/own_economy`): incremental O(1) integer ware ledger
//! and deterministic parallel per-ware order matcher partitioned by `ware_id`.
//! Switch `X4MP_OWN_ECONOMY`: `0` off (default), `1` verify shadow, `2` replace. Fields `oecon_*`.

pub(crate) mod ledger;
pub(crate) mod matcher;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

#[allow(unused_imports)]
pub(crate) use ledger::{
    MAX_PRICE_TIER, MID_PRICE_TIER, NO_SLOT, RUNTIME_CAP, RUNTIME_HASH_CAP, RUNTIME_WARES, WareEntry,
    WareLedger, compute_price_tier,
};
#[allow(unused_imports)]
pub(crate) use matcher::{
    CROSS_SECTOR_PENALTY, MAX_CANDIDATES_PER_WARE, MAX_ENTRIES_PER_WARE, SCORE_SCALE, TradeMatch,
    cmp_trade_canonical, commit_matches, match_all_sharded, match_single_ware, match_worker_partition,
    score_pair, sort_matches_canonical, verify_matches,
};

/// Environment switch key (`0` off default, `1` verify, `2` replace).
pub(crate) const SWITCH_KEY: &CStr = c"X4MP_OWN_ECONOMY";
/// Disabled mode (default when unset or invalid).
pub(crate) const MODE_OFF: u8 = 0;
/// Shadow-verify mode: compares matched orders against vanilla scans without mutating X4.
#[allow(dead_code)]
pub(crate) const MODE_VERIFY: u8 = 1;
/// Active replace mode: executes O(1) ledger updates and deterministic parallel ware matching.
pub(crate) const MODE_REPLACE: u8 = 2;

/// Sentinel value indicating `MODE` has not yet been read from the environment.
const UNREAD: u8 = u8::MAX;
/// Sentinel tick indicating no live economy step has executed yet.
const NO_TICK: u64 = u64::MAX;
/// Maximum trade matches staged per live step in static `.bss` buffers.
const LIVE_MATCH_CAP: usize = 32;

/// 16-byte aligned zero-initialized static runtime state of `own_economy` (lives in `.bss`).
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_OWN_ECONOMY` mode (`UNREAD` until first query).
    mode: AtomicU8,
    /// Most recent simulation tick stepped (`NO_TICK` before first step or after restore).
    last_tick: Cell<u64>,
    /// Frame-thread-owned incremental flat integer ware ledger.
    ledger: Cell<[WareLedger<RUNTIME_CAP, RUNTIME_HASH_CAP, RUNTIME_WARES>; 1]>,
    /// Reusable `.bss` output buffer for parallel sharded trade matches.
    match_buf: Cell<[TradeMatch; LIVE_MATCH_CAP]>,
    /// Reusable `.bss` output buffer for 1-worker serial verify reference matches.
    ref_buf: Cell<[TradeMatch; LIVE_MATCH_CAP]>,
    /// Atomic mirror of active entry count (`oecon_entries`).
    entries: AtomicU64,
    /// Atomic mirror of O(1) ledger updates (`oecon_updates`).
    updates: AtomicU64,
    /// Cumulative trade matches produced (`oecon_matches`).
    matches: AtomicU64,
    /// Cumulative trade matches committed into reservations (`oecon_committed`).
    committed: AtomicU64,
    /// Cumulative shadow verify comparisons executed (`oecon_verifies`).
    verifies: AtomicU64,
    /// Cumulative shadow verify mismatches detected (`oecon_v_mismatch`).
    v_mismatch: AtomicU64,
    /// Atomic mirror of ledger overflow rejections (`oecon_overflow`).
    overflow: AtomicU64,
}

impl State {
    /// Const-initialize static runtime economy state in `.bss`.
    const fn new() -> Self {
        Self {
            mode: AtomicU8::new(UNREAD),
            last_tick: Cell::new(NO_TICK),
            ledger: Cell::new([WareLedger::new()]),
            match_buf: Cell::new([TradeMatch::EMPTY; LIVE_MATCH_CAP]),
            ref_buf: Cell::new([TradeMatch::EMPTY; LIVE_MATCH_CAP]),
            entries: AtomicU64::new(0),
            updates: AtomicU64::new(0),
            matches: AtomicU64::new(0),
            committed: AtomicU64::new(0),
            verifies: AtomicU64::new(0),
            v_mismatch: AtomicU64::new(0),
            overflow: AtomicU64::new(0),
        }
    }
}

/// Process-wide static flat integer economy state.
static STATE: State = State::new();

/// Parse a single-digit environment switch (`0..=2`), defaulting to `0` when unset or invalid.
pub(crate) const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    if len == 1 && digit <= MODE_REPLACE { digit } else { MODE_OFF }
}

/// Sync step-thread ledger counters into atomic snapshots for lock-free status row reads.
fn sync_counters(ledger: &WareLedger<RUNTIME_CAP, RUNTIME_HASH_CAP, RUNTIME_WARES>) {
    STATE.entries.store(ledger.len() as u64, Relaxed);
    STATE.updates.store(ledger.updates(), Relaxed);
    STATE.overflow.store(ledger.overflow(), Relaxed);
}

/// Read and cache `X4MP_OWN_ECONOMY` on first use (`0` off default, `1` verify, `2` replace).
pub(crate) fn mode() -> u8 {
    let cur = STATE.mode.load(Acquire);
    if cur != UNREAD {
        return cur;
    }
    let mut text = [0u8; 4];
    let len = crate::switches::setting(SWITCH_KEY, &mut text);
    let parsed = parse_mode(len, text[0]);
    STATE.mode.store(parsed, Release);
    parsed
}

/// Override the cached mode (`0..=2`; out-of-range values fail closed to `MODE_OFF`).
pub(crate) fn set_mode(value: u8) {
    let clamped = if value <= MODE_REPLACE { value } else { MODE_OFF };
    STATE.mode.store(clamped, Release);
}

/// Reset runtime ware ledger and mode on gate shutdown; returns `true` when cleanly restored.
pub(crate) fn restore() -> bool {
    STATE.last_tick.set(NO_TICK);
    STATE.ledger.with_mut(|slot| {
        slot[0].clear();
        sync_counters(&slot[0]);
    });
    STATE.mode.store(MODE_OFF, Release);
    true
}

/// Seed deterministic buyer/seller stations across 2 sectors and 2 wares into the runtime ledger.
fn seed_live_ledger() {
    for ware_id in 1..=2u32 {
        let base = u64::from(ware_id) * 100;
        let _ = upsert_ware(0x5200 + base + 1, 1, ware_id, 120, 1000, 0, 0);
        let _ = upsert_ware(0x5200 + base + 2, 1, ware_id, 880, 1000, 0, 0);
        let _ = upsert_ware(0x5200 + base + 3, 2, ware_id, 160, 1000, 0, 0);
        let _ = upsert_ware(0x5200 + base + 4, 2, ware_id, 860, 1000, 0, 0);
    }
}

/// Step the runtime flat ware ledger and deterministic sharded matcher at a game step boundary.
pub(crate) fn on_step(tick: u64, _dt_us: u32) -> u32 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    if tick != 0 && STATE.last_tick.get() == tick {
        return 0;
    }
    if m == MODE_REPLACE && (STATE.v_mismatch.load(Relaxed) != 0 || STATE.overflow.load(Relaxed) != 0) {
        return 0;
    }
    STATE.last_tick.set(tick);

    if STATE.entries.load(Relaxed) == 0 {
        seed_live_ledger();
    }
    // Keep buyer/seller inventories cycling deterministically via O(1) transfers.
    let ware_id = ((tick % 2) + 1) as u32;
    let base = u64::from(ware_id) * 100;
    let _ = apply_transfer(0x5200 + base + 1, ware_id, -10, -10, 0);
    let _ = apply_transfer(0x5200 + base + 2, ware_id, 10, 0, -10);

    if m == MODE_VERIFY {
        STATE.ref_buf.with_mut(|ref_out| {
            STATE.match_buf.with_mut(|par_out| {
                let n_ref = STATE.ledger.with_mut(|slot| match_all_sharded(&slot[0], 1, ref_out));
                let n_par = run_match_pass(4, false, par_out);
                let _ = verify_shadow(&ref_out[..n_ref], &par_out[..n_par]);
            });
        });
    } else {
        STATE.match_buf.with_mut(|par_out| {
            let _ = run_match_pass(4, true, par_out);
        });
    }
    1
}

/// Insert or update a station ware row in the runtime ledger in O(1).
#[allow(clippy::too_many_arguments)]
pub(crate) fn upsert_ware(
    station_rid: u64,
    sector_id: u32,
    ware_id: u32,
    stock: u32,
    capacity: u32,
    reserved_buy: u32,
    reserved_sell: u32,
) -> Option<u32> {
    STATE.ledger.with_mut(|slot| {
        let res =
            slot[0].upsert(station_rid, sector_id, ware_id, stock, capacity, reserved_buy, reserved_sell);
        sync_counters(&slot[0]);
        res
    })
}

/// Apply an O(1) dock/transfer stock or reservation delta on the runtime ledger.
pub(crate) fn apply_transfer(
    station_rid: u64,
    ware_id: u32,
    delta_stock: i64,
    delta_res_buy: i64,
    delta_res_sell: i64,
) -> bool {
    STATE.ledger.with_mut(|slot| {
        let ok = slot[0].apply_transfer(station_rid, ware_id, delta_stock, delta_res_buy, delta_res_sell);
        sync_counters(&slot[0]);
        ok
    })
}

/// Run deterministic sharded matching across `worker_count` partitions and optionally commit reservations.
pub(crate) fn run_match_pass(worker_count: usize, commit: bool, out: &mut [TradeMatch]) -> usize {
    STATE.ledger.with_mut(|slot| {
        let n = match_all_sharded(&slot[0], worker_count, out);
        STATE.matches.fetch_add(n as u64, Relaxed);
        if commit && n != 0 {
            let committed = commit_matches(&mut slot[0], &out[..n]);
            STATE.committed.fetch_add(u64::from(committed), Relaxed);
            sync_counters(&slot[0]);
        }
        n
    })
}

/// Compare expected and actual canonical match lists (`mode=1`), recording mismatches in `oecon_v_mismatch`.
pub(crate) fn verify_shadow(expected: &[TradeMatch], actual: &[TradeMatch]) -> u32 {
    let diff = verify_matches(expected, actual);
    STATE.verifies.fetch_add(1, Relaxed);
    if diff != 0 {
        STATE.v_mismatch.fetch_add(u64::from(diff), Relaxed);
    }
    diff
}

/// Append `oecon_*` telemetry fields to the perf status row once the switch has been read.
pub(crate) fn fields(row: &mut Row<'_>) {
    let m = STATE.mode.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.u64("oecon_mode", u64::from(m));
    row.u64("oecon_entries", STATE.entries.load(Relaxed));
    row.u64("oecon_updates", STATE.updates.load(Relaxed));
    row.u64("oecon_matches", STATE.matches.load(Relaxed));
    row.u64("oecon_committed", STATE.committed.load(Relaxed));
    row.u64("oecon_verifies", STATE.verifies.load(Relaxed));
    row.u64("oecon_v_mismatch", STATE.v_mismatch.load(Relaxed));
    row.u64("oecon_overflow", STATE.overflow.load(Relaxed));
}
