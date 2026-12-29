//! Live CPU-Weighted OOS Sector Sharding & Lockstep-Safe Cadence (`X4MP_OOS_SHARD=0|1|2`, default OFF).
//! Mode 1 observes deterministic CPU-weighted shard maps; Mode 2 adds zero-desync 2x/4x/8x OOS cadence.

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

use super::oos_sharding::{
    MAX_OOS_PEERS, MAX_OOS_SECTORS, NO_OOS_OWNER, OosSectorLoad, OosShardConfig, OosShardPlan,
    OosShardPlanner, PeerCapacity,
};
use super::oos_stride::{EMPTY_OOS_MAX_ATT, HIGH_ATTENTION_MIN, fold_rid_u16};

/// Environment switch key (`0` off default, `1` observe shard map, `2` active lockstep-safe OOS cadence).
pub const OOS_SHARD_SWITCH: &CStr = c"X4MP_OOS_SHARD";
/// Optional deterministic per-slot CPU weights (e.g. `"16,12"`, `"1:16,2:12"`, `"1:80D,2:10,3:10"`).
pub const CPU_WEIGHTS_SWITCH: &CStr = c"X4MP_CPU_WEIGHTS";
/// Optional local client slot ID (`1..=16`, fallback `1`) used to classify `shard_own` vs `shard_remote`.
pub const LOCAL_SLOT_SWITCH: &CStr = c"X4MP_SLOT";

/// Disabled mode (default when unset or invalid).
pub const SHARD_MODE_OFF: u8 = 0;
/// Observe mode: computes live deterministic CPU-weighted shard ownership without skipping any work.
pub const SHARD_MODE_OBSERVE: u8 = 1;
/// Active mode: runs deterministic shard tracking plus lockstep-safe `2x`/`4x`/`8x` OOS cadence scaling.
pub const SHARD_MODE_ACTIVE: u8 = 2;

/// Deterministic replan cadence in simulation ticks (`60` ticks = `1 s` at 60 Hz).
pub const REPLAN_INTERVAL_TICKS: u64 = 60;
/// Deterministic wake-count threshold above which an OOS sector runs at `2x` stride instead of `4x`/`8x`.
pub const BUSY_OOS_WAKES_PER_WINDOW: u32 = 8;
/// Deep-idle OOS cadence stride for far sectors (`attention <= 2`) with zero wakes in the prior window.
pub const STRIDE_DEEP_IDLE_8X: u8 = 8;

/// Sentinel stored before `X4MP_OOS_SHARD` has been read from the environment.
const UNREAD: u8 = u8::MAX;

/// Deterministic per-sector activity tracker stored in sorted `sector_rid` order in `.bss`.
#[derive(Clone, Copy)]
struct LiveSector {
    /// Authoritative X4 `U::Sector` component runtime ID.
    sector_rid: u64,
    /// Last observed X4 attention level for this sector.
    attention: i32,
    /// Deterministic AI timed wakes observed in the current `REPLAN_INTERVAL_TICKS` window.
    wakes_window: u32,
    /// Deterministic AI timed wakes completed in the previous `REPLAN_INTERVAL_TICKS` window.
    wakes_prev: u32,
    /// `true` once at least one full `REPLAN_INTERVAL_TICKS` window has elapsed for this sector.
    window_settled: bool,
    /// `true` when this sector was last seen as High-Attention or occupied by any player bubble.
    is_ha: bool,
    /// Authoritative owner slot from the most recent deterministic `OosShardPlan`.
    owner_slot: u8,
}

impl LiveSector {
    /// Empty placeholder entry for fixed-array initialization.
    const EMPTY: Self = Self {
        sector_rid: 0,
        attention: 0,
        wakes_window: 0,
        wakes_prev: 0,
        window_settled: false,
        is_ha: false,
        owner_slot: NO_OOS_OWNER,
    };
}

/// Static `.bss` runtime state for live CPU-weighted OOS sharding (`no_std`, zero heap allocation).
#[repr(C, align(16))]
struct LiveState {
    /// Cached `X4MP_OOS_SHARD` mode (`UNREAD` until first query).
    mode_raw: AtomicU8,
    /// Non-zero once `peers` and `local_slot` have been initialized from environment or explicit config.
    config_loaded: AtomicU8,
    /// Local player slot (`1..=16`, default `1`) for classifying `shard_own` vs `shard_remote`.
    local_slot: AtomicU8,
    /// Number of active peers configured in `peers[..peer_count]`.
    peer_count: Cell<usize>,
    /// Deterministic peer capacity profiles sorted by `slot_id`.
    peers: Cell<[PeerCapacity; MAX_OOS_PEERS]>,
    /// Number of unique sectors currently tracked in `sectors[..sector_count]`.
    sector_count: Cell<usize>,
    /// Tracked galaxy sectors sorted in ascending `sector_rid` order.
    sectors: Cell<[LiveSector; MAX_OOS_SECTORS]>,
    /// Number of tracked sectors during the last `replan()` call (detects initial discovery).
    planned_sector_count: Cell<usize>,
    /// Most recent tick on which `replan()` ran (`u64::MAX` = none yet).
    last_plan_tick: Cell<u64>,
    /// Most recent simulation tick observed in `on_sector_move` (`u64::MAX` = none yet).
    last_seen_tick: Cell<u64>,
    /// Deferred tick-boundary replan flag so all sectors of a replan tick are collected before planning.
    replan_pending: Cell<bool>,
    /// Embedded deterministic CPU-weighted LPT planner.
    planner: Cell<[OosShardPlanner; 1]>,
    /// Most recent `OosShardPlan` summary.
    last_plan: Cell<[OosShardPlan; 1]>,
    /// Cumulative High-Attention / player-bubble `Sector::Move` observations (`shard_ha`).
    shard_ha: AtomicU64,
    /// Cumulative OOS `Sector::Move` observations assigned to `local_slot` (`shard_own`).
    shard_own: AtomicU64,
    /// Cumulative OOS `Sector::Move` observations assigned to remote peer slots (`shard_remote`).
    shard_remote: AtomicU64,
    /// Cumulative anti-flap OOS sector ownership migrations (`shard_moves`).
    shard_moves: AtomicU64,
    /// Most recent permutation-invariant 64-bit `plan_digest` (`shard_digest`).
    plan_digest: AtomicU64,
    /// Estimated OOS load share assigned to remote peers in permille (`0..=1000`, `shard_offload_pm`).
    offload_permille: AtomicU64,
    /// Cumulative deep-idle `8x`-stride OOS skips applied in Mode 2 (`shard_skip8`).
    deep_idle_skips: AtomicU64,
}

impl LiveState {
    /// Const-initialize zeroed live sharding state in `.bss`.
    const fn new() -> Self {
        Self {
            mode_raw: AtomicU8::new(UNREAD),
            config_loaded: AtomicU8::new(0),
            local_slot: AtomicU8::new(1),
            peer_count: Cell::new(0),
            peers: Cell::new([PeerCapacity::EMPTY; MAX_OOS_PEERS]),
            sector_count: Cell::new(0),
            sectors: Cell::new([LiveSector::EMPTY; MAX_OOS_SECTORS]),
            planned_sector_count: Cell::new(0),
            last_plan_tick: Cell::new(u64::MAX),
            last_seen_tick: Cell::new(u64::MAX),
            replan_pending: Cell::new(false),
            planner: Cell::new([OosShardPlanner::new(OosShardConfig::DEFAULT)]),
            last_plan: Cell::new([OosShardPlan::EMPTY]),
            shard_ha: AtomicU64::new(0),
            shard_own: AtomicU64::new(0),
            shard_remote: AtomicU64::new(0),
            shard_moves: AtomicU64::new(0),
            plan_digest: AtomicU64::new(0),
            offload_permille: AtomicU64::new(0),
            deep_idle_skips: AtomicU64::new(0),
        }
    }
}

/// Process-wide static live OOS sharding state.
static STATE: LiveState = LiveState::new();

/// Telemetry snapshot returned by `snapshot()` for tests and diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OosShardTelemetry {
    /// Active `X4MP_OOS_SHARD` mode (`0` off, `1` observe, `2` active).
    pub mode: u8,
    /// Cumulative High-Attention / player-bubble sector calls (never sharded).
    pub shard_ha: u64,
    /// Cumulative OOS sector calls owned by `local_slot`.
    pub shard_own: u64,
    /// Cumulative OOS sector calls owned by remote peer slots.
    pub shard_remote: u64,
    /// Cumulative anti-flap sector migrations.
    pub shard_moves: u64,
    /// Most recent permutation-invariant 64-bit `plan_digest`.
    pub plan_digest: u64,
    /// Remote-peer share of total OOS load in integer permille (`0..=1000`).
    pub offload_permille: u64,
    /// Cumulative deep-idle `8x`-stride OOS skips applied in Mode 2.
    pub deep_idle_skips: u64,
}

/// Parse `X4MP_OOS_SHARD` from byte length `len` and leading byte `first` (`0..=2`, default `0`).
pub const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= SHARD_MODE_ACTIVE => digit,
        _ => SHARD_MODE_OFF,
    }
}

/// Parse an ASCII unsigned decimal integer from `bytes`, returning `None` on empty or non-digit input.
fn parse_u32_ascii(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() {
        return None;
    }
    let mut val = 0u64;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        val = val * 10 + u64::from(b - b'0');
        if val > u64::from(u32::MAX) {
            return None;
        }
    }
    Some(val as u32)
}

/// Trim leading and trailing ASCII whitespace bytes from `s`.
fn trim_ascii(mut s: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = s.split_first() {
        if first.is_ascii_whitespace() {
            s = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = s.split_last() {
        if last.is_ascii_whitespace() {
            s = rest;
        } else {
            break;
        }
    }
    s
}

/// Parse `X4MP_CPU_WEIGHTS` (`"16,12"`, `"1:16,2:12"`, `"1:80D,2:10,3:10"`) into sorted `PeerCapacity` entries.
pub fn parse_cpu_weights(bytes: &[u8], out: &mut [PeerCapacity; MAX_OOS_PEERS]) -> usize {
    let mut count = 0usize;
    let mut implicit_slot = 1u8;
    let mut start = 0usize;
    while start <= bytes.len() {
        let mut end = start;
        while end < bytes.len() && bytes[end] != b',' && bytes[end] != b';' {
            end += 1;
        }
        let token = trim_ascii(&bytes[start..end]);
        start = end + 1;
        if token.is_empty() || count >= MAX_OOS_PEERS {
            continue;
        }
        let (slot_id, weight_slice) = if let Some(colon) = token.iter().position(|&b| b == b':') {
            let Some(slot_num) = parse_u32_ascii(trim_ascii(&token[..colon])) else { continue };
            if slot_num >= MAX_OOS_PEERS as u32 {
                continue;
            }
            (slot_num as u8, trim_ascii(&token[colon + 1..]))
        } else {
            let s = implicit_slot;
            implicit_slot = implicit_slot.saturating_add(1);
            if usize::from(s) >= MAX_OOS_PEERS {
                continue;
            }
            (s, token)
        };
        let (digits, dedicated) = match weight_slice.last() {
            Some(b'd' | b'D') => (&weight_slice[..weight_slice.len() - 1], true),
            _ => (weight_slice, false),
        };
        let Some(weight) = parse_u32_ascii(digits) else { continue };
        let peer = PeerCapacity::with_weight(slot_id, weight, dedicated);
        if let Some(pos) = out[..count].iter().position(|p| p.slot_id == slot_id) {
            out[pos] = peer;
        } else {
            out[count] = peer;
            count += 1;
        }
    }
    // Canonical sort by `slot_id` so peer order is 100% deterministic.
    for i in 1..count {
        let key = out[i];
        let mut j = i;
        while j > 0 && out[j - 1].slot_id > key.slot_id {
            out[j] = out[j - 1];
            j -= 1;
        }
        out[j] = key;
    }
    count
}

/// Read and cache `X4MP_OOS_SHARD` (`0` off default, `1` observe, `2` active).
pub fn mode() -> u8 {
    match STATE.mode_raw.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let len = crate::switches::setting(OOS_SHARD_SWITCH, &mut text);
            let parsed = parse_mode(len, text[0]);
            STATE.mode_raw.store(parsed, Release);
            parsed
        }
        cached => cached,
    }
}

/// Override cached `X4MP_OOS_SHARD` mode (`0..=2`; out-of-range values fail closed to `0`).
pub fn set_mode(value: u8) {
    let clamped = if value <= SHARD_MODE_ACTIVE { value } else { SHARD_MODE_OFF };
    STATE.mode_raw.store(clamped, Release);
}

/// Explicitly configure peer capacity weights and `local_slot` (deterministic across all sessions/tests).
pub fn configure_peers(local_slot: u8, peers: &[PeerCapacity]) {
    let clamped_local =
        if local_slot == 0 || usize::from(local_slot) >= MAX_OOS_PEERS { 1 } else { local_slot };
    STATE.local_slot.store(clamped_local, Release);
    let mut copy = [PeerCapacity::EMPTY; MAX_OOS_PEERS];
    let n = peers.len().min(MAX_OOS_PEERS);
    copy[..n].copy_from_slice(&peers[..n]);
    for i in 1..n {
        let key = copy[i];
        let mut j = i;
        while j > 0 && copy[j - 1].slot_id > key.slot_id {
            copy[j] = copy[j - 1];
            j -= 1;
        }
        copy[j] = key;
    }
    STATE.peers.with_mut(|dst| dst.copy_from_slice(&copy));
    STATE.peer_count.set(n);
    STATE.config_loaded.store(1, Release);
}

/// Lazily load `X4MP_CPU_WEIGHTS` and `X4MP_SLOT` once from the environment when not configured explicitly.
fn ensure_config_loaded() {
    if STATE.config_loaded.load(Acquire) != 0 {
        return;
    }
    let mut slot_buf = [0u8; 8];
    let slot_len = crate::switches::setting(LOCAL_SLOT_SWITCH, &mut slot_buf) as usize;
    let local = if slot_len > 0 && slot_len <= slot_buf.len() {
        parse_u32_ascii(trim_ascii(&slot_buf[..slot_len]))
            .filter(|&s| s >= 1 && (s as usize) < MAX_OOS_PEERS)
            .map_or(1u8, |s| s as u8)
    } else {
        1u8
    };
    let mut w_buf = [0u8; 128];
    let w_len = crate::switches::setting(CPU_WEIGHTS_SWITCH, &mut w_buf) as usize;
    let mut parsed_peers = [PeerCapacity::EMPTY; MAX_OOS_PEERS];
    let count = if w_len > 0 && w_len <= w_buf.len() {
        parse_cpu_weights(&w_buf[..w_len], &mut parsed_peers)
    } else {
        0
    };
    if count >= 1 {
        configure_peers(local, &parsed_peers[..count]);
    } else {
        let default_peers =
            [PeerCapacity::with_weight(1, 100, false), PeerCapacity::with_weight(2, 100, false)];
        configure_peers(local, &default_peers);
    }
}

/// Fold a 64-bit sector runtime ID to the same non-zero `u32` used by `view_points::fold_sector_id`.
#[inline]
pub const fn fold_sector_id_u32(rid: u64) -> u32 {
    if rid == 0 {
        return 0;
    }
    let folded = (rid as u32) ^ ((rid >> 32) as u32);
    if folded == 0 { 1 } else { folded }
}

/// Find or insert `sector_rid` in ascending `sector_rid` order; returns its index or `None` if full.
fn find_or_insert_sector(sectors: &mut [LiveSector], count: &mut usize, rid: u64) -> Option<usize> {
    if rid == 0 {
        return None;
    }
    match sectors[..*count].binary_search_by_key(&rid, |s| s.sector_rid) {
        Ok(idx) => Some(idx),
        Err(pos) => {
            if *count >= sectors.len() {
                return None;
            }
            let mut i = *count;
            while i > pos {
                sectors[i] = sectors[i - 1];
                i -= 1;
            }
            sectors[pos] = LiveSector { sector_rid: rid, ..LiveSector::EMPTY };
            *count += 1;
            Some(pos)
        }
    }
}

/// Compute the deterministic integer `OosSectorLoad` from one tracked OOS sector's activity counts.
#[inline]
const fn sector_load_from_entry(idx: usize, entry: &LiveSector) -> OosSectorLoad {
    let wakes = if entry.window_settled { entry.wakes_prev } else { entry.wakes_window };
    let ship_count = if wakes > 0 {
        wakes
    } else if entry.attention > EMPTY_OOS_MAX_ATT {
        3
    } else {
        0
    };
    OosSectorLoad {
        sector_id: idx as u16,
        ship_count,
        station_count: if entry.attention > EMPTY_OOS_MAX_ATT { 1 } else { 0 },
        turret_count: 0,
        active_combat: false,
        has_player_assets: false,
    }
}

/// Compute the deterministic lockstep-safe OOS tick stride (`1`, `2`, `4`, or `8`) for one sector.
#[inline]
pub const fn deterministic_oos_stride(
    attention: i32,
    is_ha: bool,
    wakes_prev: u32,
    window_settled: bool,
) -> u8 {
    if is_ha || attention >= HIGH_ATTENTION_MIN {
        1
    } else if attention > EMPTY_OOS_MAX_ATT || wakes_prev >= BUSY_OOS_WAKES_PER_WINDOW {
        2
    } else if window_settled && wakes_prev == 0 {
        STRIDE_DEEP_IDLE_8X
    } else {
        4
    }
}

/// Deterministic provisional owner for a newly-discovered OOS sector before its first tick-boundary replan.
fn provisional_owner(sector_key: u64) -> u8 {
    let p_count = STATE.peer_count.get();
    if p_count == 0 {
        return NO_OOS_OWNER;
    }
    let mut active = [NO_OOS_OWNER; MAX_OOS_PEERS];
    let mut n = 0usize;
    STATE.peers.with_mut(|peers| {
        for peer in &peers[..p_count] {
            if peer.compute_weight() > 0 {
                active[n] = peer.slot_id;
                n += 1;
            }
        }
    });
    if n == 0 {
        return NO_OOS_OWNER;
    }
    active[usize::from(fold_rid_u16(sector_key)) % n]
}

/// Run one deterministic `OosShardPlanner::reconcile` pass across all tracked OOS sectors.
fn run_replan(tick: u64) {
    ensure_config_loaded();
    let p_count = STATE.peer_count.get();
    if p_count == 0 {
        return;
    }
    let mut peers = [PeerCapacity::EMPTY; MAX_OOS_PEERS];
    STATE.peers.with_mut(|src| peers[..p_count].copy_from_slice(&src[..p_count]));

    let mut loads = [OosSectorLoad::EMPTY; MAX_OOS_SECTORS];
    let mut load_count = 0usize;
    let s_count = STATE.sector_count.get();
    let prev_planned = STATE.planned_sector_count.get();

    STATE.sectors.with_mut(|sectors| {
        for entry in &mut sectors[..s_count] {
            if !entry.is_ha && entry.attention < HIGH_ATTENTION_MIN {
                loads[load_count] = sector_load_from_entry(load_count, entry);
                load_count += 1;
            }
            entry.wakes_prev = entry.wakes_window;
            entry.wakes_window = 0;
            entry.window_settled = true;
        }
    });

    if load_count == 0 {
        STATE.last_plan_tick.set(tick);
        return;
    }

    let plan = STATE.planner.with_mut(|p| {
        if prev_planned != s_count {
            // Re-seed planner cleanly when new sectors join the sorted table so ranks stay permutation-invariant.
            p[0] = OosShardPlanner::new(OosShardConfig::DEFAULT);
        }
        p[0].plan(tick, &peers[..p_count], &loads[..load_count])
    });

    STATE.sectors.with_mut(|sectors| {
        let mut oos_rank = 0usize;
        for entry in &mut sectors[..s_count] {
            entry.owner_slot = if entry.is_ha || entry.attention >= HIGH_ATTENTION_MIN {
                NO_OOS_OWNER
            } else {
                let owner = plan.owner_of(oos_rank as u16).unwrap_or(NO_OOS_OWNER);
                oos_rank += 1;
                owner
            };
        }
    });

    STATE.planned_sector_count.set(s_count);
    STATE.last_plan_tick.set(tick);
    STATE.last_plan.with_mut(|dst| dst[0] = plan);
    STATE.plan_digest.store(plan.plan_digest, Relaxed);
    if plan.move_count != 0 {
        STATE.shard_moves.fetch_add(plan.move_count as u64, Relaxed);
    }
    let local = STATE.local_slot.load(Acquire);
    let local_share = u64::from(plan.load_share_permille(local));
    let total = plan.total_load();
    let remote_pm = if total == 0 { 0 } else { 1_000u64.saturating_sub(local_share) };
    STATE.offload_permille.store(remote_pm, Relaxed);
}

/// Record one deterministic OOS AI timed wake for `sector_rid` (no wall-clock inputs).
pub fn observe_wake(sector_rid: u64, attention: i32) {
    if mode() == SHARD_MODE_OFF || sector_rid == 0 || attention >= HIGH_ATTENTION_MIN {
        return;
    }
    let mut s_count = STATE.sector_count.get();
    STATE.sectors.with_mut(|sectors| {
        if let Some(idx) = find_or_insert_sector(sectors, &mut s_count, sector_rid) {
            sectors[idx].wakes_window = sectors[idx].wakes_window.saturating_add(1);
            sectors[idx].attention = attention;
        }
    });
    STATE.sector_count.set(s_count);
}

/// Observe one `U::Sector::Move` call with portable `sector_key` (fails closed on `0`).
pub fn on_sector_move(tick: u64, sector_key: u64, attention: i32, player_in_sector: bool) -> bool {
    let m = mode();
    if m == SHARD_MODE_OFF || sector_key == 0 {
        return true;
    }
    ensure_config_loaded();
    let is_ha = attention >= HIGH_ATTENTION_MIN || player_in_sector;
    if is_ha {
        STATE.shard_ha.fetch_add(1, Relaxed);
    }

    let last_tick = STATE.last_seen_tick.get();
    if last_tick != u64::MAX && tick != last_tick {
        if STATE.replan_pending.get()
            && STATE.sector_count.get() != 0
            && STATE.last_plan_tick.get() != last_tick
        {
            run_replan(last_tick);
        }
        STATE.replan_pending.set(false);
    }
    STATE.last_seen_tick.set(tick);
    if tick != 0 && tick.is_multiple_of(REPLAN_INTERVAL_TICKS) {
        STATE.replan_pending.set(true);
    }

    let mut s_count = STATE.sector_count.get();
    let mut entry_snap = LiveSector::EMPTY;
    STATE.sectors.with_mut(|sectors| {
        if let Some(idx) = find_or_insert_sector(sectors, &mut s_count, sector_key) {
            sectors[idx].attention = attention;
            sectors[idx].is_ha = is_ha;
            entry_snap = sectors[idx];
        }
    });
    STATE.sector_count.set(s_count);

    if is_ha {
        return true;
    }

    let local = STATE.local_slot.load(Acquire);
    let owner = if entry_snap.owner_slot == NO_OOS_OWNER {
        provisional_owner(sector_key)
    } else {
        entry_snap.owner_slot
    };
    if owner == local || owner == NO_OOS_OWNER {
        STATE.shard_own.fetch_add(1, Relaxed);
    } else {
        STATE.shard_remote.fetch_add(1, Relaxed);
    }

    if m != SHARD_MODE_ACTIVE {
        return true;
    }

    let stride = deterministic_oos_stride(attention, false, entry_snap.wakes_prev, entry_snap.window_settled);
    if stride <= 1 {
        return true;
    }
    let key = u64::from(fold_rid_u16(sector_key));
    let due = tick.wrapping_add(key).is_multiple_of(u64::from(stride));
    if !due && stride == STRIDE_DEEP_IDLE_8X {
        STATE.deep_idle_skips.fetch_add(1, Relaxed);
    }
    due
}

/// Return the current live OOS shard telemetry snapshot.
pub fn snapshot() -> OosShardTelemetry {
    let m = STATE.mode_raw.load(Relaxed);
    OosShardTelemetry {
        mode: if m == UNREAD { SHARD_MODE_OFF } else { m },
        shard_ha: STATE.shard_ha.load(Relaxed),
        shard_own: STATE.shard_own.load(Relaxed),
        shard_remote: STATE.shard_remote.load(Relaxed),
        shard_moves: STATE.shard_moves.load(Relaxed),
        plan_digest: STATE.plan_digest.load(Relaxed),
        offload_permille: STATE.offload_permille.load(Relaxed),
        deep_idle_skips: STATE.deep_idle_skips.load(Relaxed),
    }
}

/// Reset live OOS sharding state and counters cleanly at gate stop; always returns `true`.
pub fn restore() -> bool {
    STATE.config_loaded.store(0, Release);
    STATE.local_slot.store(1, Release);
    STATE.peer_count.set(0);
    STATE.peers.with_mut(|p| p.fill(PeerCapacity::EMPTY));
    STATE.sector_count.set(0);
    STATE.sectors.with_mut(|s| s.fill(LiveSector::EMPTY));
    STATE.planned_sector_count.set(0);
    STATE.last_plan_tick.set(u64::MAX);
    STATE.last_seen_tick.set(u64::MAX);
    STATE.replan_pending.set(false);
    STATE.planner.with_mut(|p| p[0] = OosShardPlanner::new(OosShardConfig::DEFAULT));
    STATE.last_plan.with_mut(|p| p[0] = OosShardPlan::EMPTY);
    STATE.shard_ha.store(0, Relaxed);
    STATE.shard_own.store(0, Relaxed);
    STATE.shard_remote.store(0, Relaxed);
    STATE.shard_moves.store(0, Relaxed);
    STATE.plan_digest.store(0, Relaxed);
    STATE.offload_permille.store(0, Relaxed);
    STATE.deep_idle_skips.store(0, Relaxed);
    true
}

/// Append compact `oos_sh_*` telemetry fields to the status row when `X4MP_OOS_SHARD` is enabled.
pub fn fields(row: &mut Row<'_>) {
    let m = STATE.mode_raw.load(Relaxed);
    if m == UNREAD || m == SHARD_MODE_OFF {
        return;
    }
    row.uint("oos_sh_mode", u32::from(m));
    row.u64("oos_sh_ha", STATE.shard_ha.load(Relaxed));
    row.u64("oos_sh_own", STATE.shard_own.load(Relaxed));
    row.u64("oos_sh_rem", STATE.shard_remote.load(Relaxed));
    row.hex64("oos_sh_dig", STATE.plan_digest.load(Relaxed));
    row.u64("oos_sh_moves", STATE.shard_moves.load(Relaxed));
    row.u64("oos_sh_offpm", STATE.offload_permille.load(Relaxed));
    row.u64("oos_sh_skip8", STATE.deep_idle_skips.load(Relaxed));
}
