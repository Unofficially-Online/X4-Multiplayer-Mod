//! Hybrid Dedicated Server & Split-Attention Engine (`X4MP_SPLIT_ATTENTION`).
//! Switch `X4MP_SPLIT_ATTENTION`: `0` = off (default), `1` = observe/shadow, `2` = active split attention.

pub mod bubbles;
pub mod oos_shard_live;
pub mod oos_sharding;
pub mod oos_stride;
pub mod puppet;
pub mod sharding;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU8, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row};

pub use bubbles::{
    AuthorityMode, Bubble, BubbleConfig, BubblePlan, BubblePlanner, MAX_PLAYERS, MERGE_RADIUS_M,
    PlayerPresence, SERVER_SLOT, SPLIT_HOLD_TICKS, SPLIT_RADIUS_M,
};
pub use oos_shard_live::OosShardTelemetry;
pub use oos_sharding::{
    DEDICATED_SERVER_BONUS_PCT, DEFAULT_REBALANCE_DEADBAND_PCT, DEFAULT_REBALANCE_HOLD_TICKS,
    DEFAULT_STEP_BUDGET_US, MAX_OOS_MOVES_PER_PASS, MAX_OOS_PEERS, MAX_OOS_SECTORS, NO_OOS_OWNER,
    OosSectorLoad, OosSectorMove, OosShardConfig, OosShardPlan, OosShardPlanner, OosStridePolicy,
    PeerCapacity, STRIDE_EMPTY_4X, STRIDE_EVERY_TICK, STRIDE_QUIET_2X, should_tick_oos_sector,
};
pub use puppet::{
    DEFAULT_PUPPET_CAP, DELTA_WIRE_BYTES, ENTITY_FLAG_ALIVE, ENTITY_FLAG_BOOSTING,
    ENTITY_FLAG_BOUNDARY_CROSS, ENTITY_FLAG_DESTROYED, ENTITY_FLAG_DOCKED, ENTITY_FLAG_FIRING,
    ENTITY_FLAG_PLAYER_PILOTED, ENTITY_FLAG_TRAVEL_DRIVE, FRAME_FLAG_DEDICATED_SERVER, FRAME_FLAG_KEYFRAME,
    FRAME_FLAG_PRE_MERGE, FRAME_HEADER_LEN, FRAME_OVERHEAD, FRAME_TRAILER_LEN, MAX_DELTAS_PER_FRAME,
    MAX_FRAME_BYTES, ORDER_ATTACK, ORDER_DOCK, ORDER_FLEE, ORDER_MINE, ORDER_MOVE, ORDER_NONE, ORDER_PATROL,
    ORDER_TRADE, PUPPET_MAGIC, PUPPET_VERSION, PuppetApplyReport, PuppetCodecError, PuppetDeltaCodec,
    PuppetEntityDelta, PuppetEntry, PuppetFrameHeader, PuppetTable, crc32_ieee, pack_quat, unpack_quat,
};
pub use sharding::{
    ACK_MAGIC, ACK_WIRE_LEN, CrossShardEconomyDigest, DOCKED_CHILD_WIRE_BYTES, DockedChildState, ECON_MAGIC,
    GalaxyEconomySummary, GateHandoffLedger, GateLink, GateTransferFrame, GlobalWareState,
    HANDOFF_TIMEOUT_TICKS, HandoffAck, HandoffState, MAX_COMMITTED_LOG, MAX_DOCKED_CHILDREN,
    MAX_ECON_WIRE_LEN, MAX_GATE_LINKS, MAX_MIGRATIONS_PER_PASS, MAX_PENDING_HANDOFFS, MAX_SHARD_SECTORS,
    MAX_SHARDS, MAX_TRANSFER_WIRE_LEN, MAX_WARES, NO_SHARD, REBALANCE_HYSTERESIS_PCT, RebalanceReport,
    SHARD_WIRE_VERSION, SectorLoad, ShardError, ShardTopology, TRANSFER_FIXED_LEN, TRANSFER_MAGIC,
    WARE_DELTA_WIRE_BYTES, WareShardDelta, decode_ack, decode_economy_digest, decode_transfer_frame,
    encode_ack, encode_economy_digest, encode_transfer_frame,
};

/// Environment variable controlling split attention (`0` off default, `1` observe, `2` active).
pub const SWITCH: &CStr = c"X4MP_SPLIT_ATTENTION";
/// Mode value: split attention disabled; classic symmetric lockstep across all players (default).
pub const MODE_OFF: u8 = 0;
/// Mode value: shadow observe bubble plans and puppet codec metrics without gating view points.
pub const MODE_OBSERVE: u8 = 1;
/// Mode value: active split attention — high attention only for local bubble, puppets for remote bubbles.
pub const MODE_ACTIVE: u8 = 2;

/// Sentinel stored in `State::mode_raw` before `X4MP_SPLIT_ATTENTION` is read from the environment.
const UNREAD: u8 = u8::MAX;
/// Sentinel tick indicating no step has run yet or state was just restored.
const NO_TICK: u64 = u64::MAX;

/// Static `.bss` runtime state for `split_attention` (`no_std`, zero heap allocation).
#[repr(C, align(16))]
struct State {
    /// Cached `X4MP_SPLIT_ATTENTION` mode (`UNREAD` until first query).
    mode_raw: AtomicU8,
    /// Last tick executed by `on_step` (guards against duplicate same-tick calls).
    last_tick: Cell<u64>,
    /// Live bubble planner with pairwise hysteresis matrices.
    planner: Cell<[BubblePlanner; 1]>,
    /// Live canonical ascending-RID proxy table for distant non-local bubbles.
    puppets: Cell<[PuppetTable<DEFAULT_PUPPET_CAP>; 1]>,
    /// Reusable `.bss` decode scratch buffer for `receive_puppet_frame`.
    rx_scratch: Cell<[[PuppetEntityDelta; MAX_DELTAS_PER_FRAME]; 1]>,
    /// Reusable `.bss` wire buffer for `on_step` observe self-checks.
    wire_scratch: Cell<[u8; MAX_FRAME_BYTES]>,
    /// Live player presence slots fed from `view_points` (`slot - 1`).
    live_players: Cell<[PlayerPresence; MAX_PLAYERS]>,
    /// Simulation tick when each live player slot was last updated (`NO_TICK` = absent).
    live_seen_tick: Cell<[u64; MAX_PLAYERS]>,
    /// Most recent simulation tick fed through `update_player` (`NO_TICK` = none yet).
    live_tick: Cell<u64>,
    /// Non-zero when `live_players` has pending updates not yet planned into `last_plan`.
    live_dirty: Cell<bool>,
    /// Most recent `BubblePlan` produced from live player updates.
    last_plan: Cell<[BubblePlan; 1]>,
    /// Most recent active disjoint bubble count (`satt_bubbles`).
    bubbles: AtomicU32,
    /// Cumulative pairwise bubble merges observed (`satt_merges`).
    merges: AtomicU64,
    /// Cumulative pairwise bubble splits observed (`satt_splits`).
    splits: AtomicU64,
    /// Cumulative remote viewpoints outside the local bubble (`satt_would_split`).
    would_split: AtomicU64,
    /// Cumulative `PuppetEntityDelta` records encoded (`satt_puppets_tx`).
    puppets_tx: AtomicU64,
    /// Cumulative `PuppetEntityDelta` records decoded (`satt_puppets_rx`).
    puppets_rx: AtomicU64,
    /// Cumulative puppet inserts, updates, and removals applied (`satt_puppets_applied`).
    puppets_applied: AtomicU64,
    /// Cumulative wire/CRC32 decode errors rejected (`satt_crc_err`).
    crc_err: AtomicU64,
}

impl State {
    /// Const-initialize zeroed runtime state in `.bss`.
    const fn new() -> Self {
        Self {
            mode_raw: AtomicU8::new(UNREAD),
            last_tick: Cell::new(NO_TICK),
            planner: Cell::new([BubblePlanner::new(BubbleConfig::default_peer())]),
            puppets: Cell::new([PuppetTable::new()]),
            rx_scratch: Cell::new([[PuppetEntityDelta::EMPTY; MAX_DELTAS_PER_FRAME]]),
            wire_scratch: Cell::new([0u8; MAX_FRAME_BYTES]),
            live_players: Cell::new([PlayerPresence::EMPTY; MAX_PLAYERS]),
            live_seen_tick: Cell::new([NO_TICK; MAX_PLAYERS]),
            live_tick: Cell::new(NO_TICK),
            live_dirty: Cell::new(false),
            last_plan: Cell::new([BubblePlan::EMPTY]),
            bubbles: AtomicU32::new(0),
            merges: AtomicU64::new(0),
            splits: AtomicU64::new(0),
            would_split: AtomicU64::new(0),
            puppets_tx: AtomicU64::new(0),
            puppets_rx: AtomicU64::new(0),
            puppets_applied: AtomicU64::new(0),
            crc_err: AtomicU64::new(0),
        }
    }
}

/// Process-wide static split-attention runtime state.
static STATE: State = State::new();

/// Parse `X4MP_SPLIT_ATTENTION` from byte length `len` and leading byte `first` (`0..=2`, default `0`).
pub const fn parse_mode(len: u32, first: u8) -> u8 {
    let digit = first.wrapping_sub(b'0');
    match len {
        1 if digit <= MODE_ACTIVE => digit,
        _ => MODE_OFF,
    }
}

/// Who works out each sector (`perf::sector_owner` in the engine).
const OWNERS: &CStr = c"X4MP_SECTOR_OWNER";

/// The mode for the texts of `X4MP_SPLIT_ATTENTION` and `X4MP_SECTOR_OWNER`. By the owners' rule `far` all PCs work out a
/// player's surroundings alike; by `near` that player's alone does, or all do, and the owners say whose view counts.
pub(super) fn mode_of(loading: &[u8], owners: &[u8]) -> u8 {
    if owners == b"far" || owners.starts_with(b"far@") {
        return MODE_OFF;
    }
    if owners == b"near" || owners.starts_with(b"near@") {
        return MODE_ACTIVE;
    }
    loading.first().map_or(MODE_ACTIVE, |&first| parse_mode(loading.len() as u32, first))
}

/// Return cached `X4MP_SPLIT_ATTENTION` mode (experimental build defaults ON = `2` when unset; set `0` to disable).
pub fn mode() -> u8 {
    match STATE.mode_raw.load(Acquire) {
        UNREAD => {
            let (mut text, mut owners) = ([0u8; 4], [0u8; 32]);
            let len = super::switches::setting(SWITCH, &mut text) as usize;
            let owners_len = super::switches::setting(OWNERS, &mut owners) as usize;
            // A text with no room here is neither a mode nor the rule.
            let parsed =
                mode_of(text.get(..len).unwrap_or(b"-"), owners.get(..owners_len).unwrap_or_default());
            STATE.mode_raw.store(parsed, Release);
            parsed
        }
        cached => cached,
    }
}

/// Override cached `X4MP_SPLIT_ATTENTION` mode (`0..=2`; out-of-range values fail closed to `0`).
pub fn set_mode(value: u8) {
    let clamped = if value <= MODE_ACTIVE { value } else { MODE_OFF };
    STATE.mode_raw.store(clamped, Release);
}

/// Configure the runtime `BubblePlanner` (e.g. switch between `PeerHost` and `DedicatedServer`).
pub fn configure_planner(config: BubbleConfig) {
    STATE.planner.with_mut(|p| p[0].set_config(config));
}

/// Run one deterministic `BubblePlanner::plan` pass and update `satt_*` bubble telemetry counters.
pub fn plan_step(tick: u64, players: &[PlayerPresence]) -> BubblePlan {
    let (plan, total_merges, total_splits) = STATE.planner.with_mut(|p| {
        let plan = p[0].plan(tick, players);
        (plan, p[0].total_merges(), p[0].total_splits())
    });
    STATE.bubbles.store(plan.bubble_count as u32, Relaxed);
    STATE.merges.store(total_merges, Relaxed);
    STATE.splits.store(total_splits, Relaxed);
    plan
}

/// Record one live player's portable sector ID and position at `tick` (active for split-attention or OOS stride).
pub fn update_player(slot: u32, sector_id: u32, x: f32, y: f32, z: f32, tick: u64) {
    if (mode() == MODE_OFF && oos_stride::mode() == 0) || slot == 0 || (slot as usize) > MAX_PLAYERS {
        return;
    }
    let idx = (slot - 1) as usize;
    let presence = PlayerPresence {
        slot_id: slot as u8,
        sector_id,
        zone_id: 0,
        pos: [
            if x.is_finite() { f64::from(x) } else { 0.0 },
            if y.is_finite() { f64::from(y) } else { 0.0 },
            if z.is_finite() { f64::from(z) } else { 0.0 },
        ],
    };
    STATE.live_players.with_mut(|players| players[idx] = presence);
    STATE.live_seen_tick.with_mut(|seen| seen[idx] = tick);
    STATE.live_tick.set(tick);
    STATE.live_dirty.set(true);
}

/// Recompute and cache `last_plan` whenever live player snapshots changed since the last query.
fn flush_live_plan() -> BubblePlan {
    if !STATE.live_dirty.get() {
        return STATE.last_plan.with_mut(|plan| plan[0]);
    }
    let tick = STATE.live_tick.get();
    let mut present = [PlayerPresence::EMPTY; MAX_PLAYERS];
    let mut count = 0usize;
    STATE.live_players.with_mut(|players| {
        STATE.live_seen_tick.with_mut(|seen| {
            for i in 0..MAX_PLAYERS {
                if seen[i] == tick {
                    present[count] = players[i];
                    count += 1;
                }
            }
        });
    });
    let plan = plan_step(tick, &present[..count]);
    STATE.last_plan.with_mut(|cached| cached[0] = plan);
    STATE.live_dirty.set(false);
    plan
}

/// Return `true` when `other_slot` shares `local_slot`'s merged high-attention bubble; records `satt_would_split`.
pub fn in_local_bubble(local_slot: u32, other_slot: u32) -> bool {
    let m = mode();
    if m == MODE_OFF
        || local_slot == 0
        || local_slot == other_slot
        || (local_slot as usize) > MAX_PLAYERS
        || other_slot == 0
        || (other_slot as usize) > MAX_PLAYERS
        || STATE.live_tick.get() == NO_TICK
    {
        return true;
    }
    let plan = flush_live_plan();
    let local = local_slot as u8;
    let other = other_slot as u8;
    if plan.bubble_for_slot(local).is_none() || plan.bubble_for_slot(other).is_none() {
        return true;
    }
    let same = plan.is_high_attention_peer(local, other);
    if !same {
        STATE.would_split.fetch_add(1, Relaxed);
    }
    same
}

/// Return cumulative remote viewpoints outside the local bubble (`satt_would_split`).
pub fn would_split_count() -> u64 {
    STATE.would_split.load(Relaxed)
}

/// Return `true` when `X4MP_SPLIT_ATTENTION=2` is active and players currently occupy `> 1` disjoint bubbles.
pub fn is_split_active() -> bool {
    mode() == MODE_ACTIVE && STATE.bubbles.load(Relaxed) > 1
}

/// Return the current count of disjoint high-attention bubbles (`0` before first plan).
pub fn bubble_count() -> u32 {
    STATE.bubbles.load(Relaxed)
}

/// Return the number of pairwise bubble merge transitions recorded on the most recent planned step.
pub fn last_merges_this_tick() -> u32 {
    STATE.last_plan.with_mut(|plan| plan[0].merges_this_tick)
}

/// Whether any live player is in folded `sector_id` (never sharded or strided). The list holds all players of the
/// session, so the answer is the same on every PC; `None` before the first list.
pub(super) fn player_in_sector(sector_id: u32) -> Option<bool> {
    let tick = STATE.live_tick.get();
    if tick == NO_TICK {
        return None;
    }
    if sector_id == 0 {
        return Some(false);
    }
    let mut found = false;
    STATE.live_players.with_mut(|players| {
        STATE.live_seen_tick.with_mut(|seen| {
            for (player, &seen_at) in players.iter().zip(seen.iter()) {
                if seen_at == tick && player.sector_id == sector_id {
                    found = true;
                    break;
                }
            }
        });
    });
    Some(found)
}

/// Encode an `X4SA` puppet delta frame into `out` and record transmitted delta telemetry.
pub fn encode_puppet_frame(
    header: PuppetFrameHeader,
    deltas: &[PuppetEntityDelta],
    out: &mut [u8],
) -> Result<usize, PuppetCodecError> {
    let len = PuppetDeltaCodec::encode_frame(header, deltas, out)?;
    STATE.puppets_tx.fetch_add(deltas.len() as u64, Relaxed);
    Ok(len)
}

/// Decode an `X4SA` puppet frame, apply it in ascending `rid` order, and update `satt_*` telemetry.
pub fn receive_puppet_frame(data: &[u8], local_bubble_id: u8) -> Result<PuppetApplyReport, PuppetCodecError> {
    STATE.rx_scratch.with_mut(|scratch| {
        let decoded = PuppetDeltaCodec::decode_frame(data, &mut scratch[0]);
        let (header, count) = match decoded {
            Ok(v) => v,
            Err(err) => {
                STATE.crc_err.fetch_add(1, Relaxed);
                return Err(err);
            }
        };
        STATE.puppets_rx.fetch_add(count as u64, Relaxed);
        let report =
            STATE.puppets.with_mut(|tbl| tbl[0].apply_frame(header, &scratch[0][..count], local_bubble_id));
        let applied = u64::from(report.inserted) + u64::from(report.updated) + u64::from(report.removed);
        STATE.puppets_applied.fetch_add(applied, Relaxed);
        Ok(report)
    })
}

/// Evict all puppet proxies in `sector_id` when that sector merges into local high attention.
pub fn evict_puppet_sector(sector_id: u32) -> u32 {
    STATE.puppets.with_mut(|tbl| tbl[0].evict_sector(sector_id))
}

/// Return the current canonical 64-bit digest of the runtime distant-bubble `PuppetTable`.
pub fn puppet_table_digest() -> u64 {
    STATE.puppets.with_mut(|tbl| tbl[0].digest())
}

/// Step the split-attention runtime at a deterministic game step boundary (`0` when off or duplicate tick).
pub fn on_step(tick: u64, _dt_us: u32) -> u32 {
    let m = mode();
    if m == MODE_OFF {
        return 0;
    }
    let prev = STATE.last_tick.get();
    if tick != 0 && prev == tick {
        return 0;
    }
    STATE.last_tick.set(tick);

    // In observe mode without external live player feeders, run a lightweight 2-bubble self-check pass.
    if STATE.live_tick.get() != NO_TICK {
        if STATE.live_dirty.get() {
            let _ = flush_live_plan();
        }
    } else if m == MODE_OBSERVE && (prev == NO_TICK || tick.is_multiple_of(30)) {
        let sample_players = [
            PlayerPresence { slot_id: 1, sector_id: 101, zone_id: 1, pos: [0.0, 0.0, 0.0] },
            PlayerPresence { slot_id: 2, sector_id: 202, zone_id: 1, pos: [0.0, 0.0, 0.0] },
        ];
        let plan = plan_step(tick, &sample_players);
        let delta = PuppetEntityDelta {
            rid: 10_000 + (tick & 0x0f),
            sector_id: 202,
            pos: [1200.0, 0.0, -450.0],
            vel: [120.0, 0.0, 0.0],
            quat_packed: pack_quat([0.0, 0.0, 0.0, 1.0]),
            hull_pct: 100,
            shield_pct: 100,
            order_tag: ORDER_PATROL,
            flags: ENTITY_FLAG_ALIVE | ENTITY_FLAG_PLAYER_PILOTED,
        };
        let hdr = PuppetFrameHeader {
            tick,
            authority_slot: plan.bubbles[1].authority_slot,
            bubble_id: plan.bubbles[1].bubble_id,
            frame_flags: FRAME_FLAG_KEYFRAME,
            entry_count: 1,
        };
        STATE.wire_scratch.with_mut(|wire| {
            if let Ok(len) = encode_puppet_frame(hdr, &[delta], wire) {
                let _ = receive_puppet_frame(&wire[..len], plan.bubbles[0].bubble_id);
            }
        });
    }
    1
}

/// Reset runtime planner, puppet table, and telemetry counters at gate shutdown; always returns `true`.
pub fn restore() -> bool {
    STATE.last_tick.set(NO_TICK);
    STATE.live_players.with_mut(|players| players.fill(PlayerPresence::EMPTY));
    STATE.live_seen_tick.with_mut(|seen| seen.fill(NO_TICK));
    STATE.live_tick.set(NO_TICK);
    STATE.live_dirty.set(false);
    STATE.last_plan.with_mut(|plan| plan[0] = BubblePlan::EMPTY);
    STATE.planner.with_mut(|p| {
        p[0].set_config(BubbleConfig::default_peer());
        p[0].reset();
    });
    STATE.puppets.with_mut(|tbl| tbl[0].clear());
    STATE.bubbles.store(0, Relaxed);
    STATE.merges.store(0, Relaxed);
    STATE.splits.store(0, Relaxed);
    STATE.would_split.store(0, Relaxed);
    STATE.puppets_tx.store(0, Relaxed);
    STATE.puppets_rx.store(0, Relaxed);
    STATE.puppets_applied.store(0, Relaxed);
    STATE.crc_err.store(0, Relaxed);
    oos_stride::restore()
}

/// Append `satt_*` telemetry fields to a status row once `X4MP_SPLIT_ATTENTION` has been read.
pub fn fields(row: &mut Row<'_>) {
    let m = STATE.mode_raw.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.uint("satt_mode", u32::from(m));
    row.uint("satt_bubbles", STATE.bubbles.load(Relaxed));
    row.u64("satt_merges", STATE.merges.load(Relaxed));
    row.u64("satt_splits", STATE.splits.load(Relaxed));
    row.u64("satt_would_split", STATE.would_split.load(Relaxed));
    row.u64("satt_puppets_tx", STATE.puppets_tx.load(Relaxed));
    row.u64("satt_puppets_rx", STATE.puppets_rx.load(Relaxed));
    row.u64("satt_puppets_applied", STATE.puppets_applied.load(Relaxed));
    row.u64("satt_crc_err", STATE.crc_err.load(Relaxed));
}
