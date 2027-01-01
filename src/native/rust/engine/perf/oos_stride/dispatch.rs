//! Runtime dispatch for OOS wake staggering, `Sector::Move` stride, `X4MP_AI_BUDGET`, and 14-bucket spike logs.
//! Zero formatting or file I/O runs on normal ticks; spike lines emit only when `sim_us >= threshold_us`.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{ai_script_context, component, sector};
use x4::hook::Code;
use x4::{Address, Cell, Component, Row, gate, net, os, tls};

use crate::perf::sector_owner::{self, Decides};

use super::given_back;
use super::sites::{
    self, Eco4Fn, IDX_BODY_PASS, IDX_CLUSTER_MOVE, IDX_CONV_MOVE, IDX_DUE_EVENTS, IDX_ECO1, IDX_ECO2,
    IDX_ECO3, IDX_ECO4, IDX_END_UFU, IDX_PHYS_STEP, IDX_POST_BC, IDX_POST_PC, IDX_RELEASE_LIST,
    IDX_SECTOR_MOVE, IDX_WAKE_TREE_INSERT, NullaryFn, PhysStepFn, UnaryPtrFn, WakeEraseFn, WakeInsertFn,
};

/// Default fixed 60 Hz step duration fallback when `gate_step_dt()` is `<= 0` or non-finite.
const DEFAULT_STEP_DT_S: f64 = 1.0 / 60.0;
/// Maximum parent hops walked when locating an entity's enclosing sector.
const MAX_SECTOR_HOPS: usize = 16;
/// High-attention threshold matching `U::Sector::Move` (`>= 5` is in-sector / high attention).
const HIGH_ATTENTION_MIN: i32 = 5;
/// X4 TLS game-time ready flag offset (`+0x10`).
const OFF_TLS_TIME_READY: usize = 0x10;
/// X4 TLS current game-time offset (`+0x300`, `f64`).
const OFF_TLS_GAME_TIME: usize = 0x300;
/// Custom X4 wake RB-tree header `begin()` node offset (`director + 0x1c0 + 0x20`).
const OFF_TREE_BEGIN: usize = 0x20;
/// Custom X4 wake RB-tree node `parent` pointer offset (`+0x00`).
const OFF_NODE_PARENT: usize = 0x00;
/// Custom X4 wake RB-tree node `left` child pointer offset (`+0x08`).
const OFF_NODE_LEFT: usize = 0x08;
/// Custom X4 wake RB-tree node `right` child pointer offset (`+0x10`).
const OFF_NODE_RIGHT: usize = 0x10;
/// Custom X4 wake RB-tree node `wake_time` (`f64`) key offset (`+0x20`).
const OFF_NODE_WAKE_TIME: usize = 0x20;
/// Custom X4 wake RB-tree node `AIScriptContext *` value offset (`+0x28`).
const OFF_NODE_CTX: usize = 0x28;
/// Maximum due RB-tree nodes inspected per tick by `X4MP_AI_BUDGET`.
const MAX_WAKE_WALK: usize = 2048;
/// Maximum due OOS wake candidates collected per tick into `.bss` scratch for deterministic sorting.
pub(super) const MAX_OOS_CANDIDATES: usize = 2048;
/// Maximum parent/left hops allowed during one RB-tree successor step (guards against corrupted trees).
const MAX_TREE_DEPTH: usize = 64;
/// Default number of future ticks across which excess OOS AI wakes are deterministically spread (`1..=8`).
const AI_DEFER_SPREAD_TICKS: usize = 8;
/// Expanded deterministic spread window (`1..=16`) when a late-game burst exceeds `2 * budget` excess wakes.
const AI_DEFER_SPREAD_BURST: usize = 16;
/// Direct-mapped per-pass parent-to-sector memoization table size (power of two, frame-thread only).
const SECTOR_CACHE_LEN: usize = 128;
/// Environment variable overriding the spike log file path (default `x4mp_spikes.log`).
const SPIKE_FILE_KEY: &CStr = c"X4MP_SPIKE_FILE";
/// Default spike log filename when `X4MP_SPIKE_FILE` is unset.
const DEFAULT_SPIKE_FILE: &[u8] = b"x4mp_spikes.log";

/// Number of directly timed simulation slots (`s1..s8` plus `s9a..s9e`; `s9_other` is residual).
pub(super) const TIMED_SLOTS: usize = 13;
/// Slot 1 (`s1_ev`): `EventSystem::ProcessDueEvents`.
pub(super) const SLOT_EV: usize = 0;
/// Slot 2 (`s2_cl`): `U::Cluster::Move` (`Sector::Move` + `Zone::Move`).
pub(super) const SLOT_CL: usize = 1;
/// Slot 3 (`s3_rel`): `ReleaseList::Process`.
pub(super) const SLOT_REL: usize = 2;
/// Slot 4 (`s4_md_ai`): pure `MDScheduler::Update + AIDirector::Move` (`REL_END -> t0(conv_move) - s5_eco`).
pub(super) const SLOT_MD_AI: usize = 3;
/// Slot 5 (`s5_eco`): `PeriodicEco1..4`.
pub(super) const SLOT_ECO: usize = 4;
/// Slot 6 (`s6_body`): `Zone::PendingPhysicsPass`.
pub(super) const SLOT_BODY: usize = 5;
/// Slot 7 (`s7_phys`): `PhysicsScene::Step`.
pub(super) const SLOT_PHYS: usize = 6;
/// Slot 8 (`s8_conv`): `ConversationManager::Move`.
pub(super) const SLOT_CONV: usize = 7;
/// Sub-slot 9a (`s9a_swap`): `WaitAndSwapBuffers + PlayerController::Update + Highway` (`CONV_END -> t0(post_pc)`).
pub(super) const SLOT_SWAP: usize = 8;
/// Sub-slot 9b (`s9b_preb`): `post_pc + CutsceneManager + pre_body` (`t0(post_pc) -> t0(body_pass)`).
pub(super) const SLOT_PREB: usize = 9;
/// Sub-slot 9c (`s9c_bcache`): `BuildCache` (`PHYS_END -> t0(post_bc)`).
pub(super) const SLOT_BCACHE: usize = 10;
/// Sub-slot 9d (`s9d_pub`): `post_bc + PublishComponentViewCache + UFU tail` (`t0(post_bc) -> t1(end_ufu)`).
pub(super) const SLOT_PUB: usize = 11;
/// Sub-slot 9e (`s9e_gate`): `MoveWorker tail + FrameTick + Gate/WORLD_HASH/Relay/Path/UI/JobEngine`.
pub(super) const SLOT_GATE: usize = 12;

/// Per-step nanosecond accumulators for all 13 timed slots.
static SLOT_NS: [AtomicU64; TIMED_SLOTS] = [const { AtomicU64::new(0) }; TIMED_SLOTS];
/// Timestamp (`ns`) captured at the first `s1_ev` call of the active simulation step.
static STEP_START_NS: AtomicU64 = AtomicU64::new(0);
/// Timestamp (`ns`) captured at `s3_rel` exit to derive pure `s4_md_ai` on `s8_conv` entry.
static REL_END_NS: AtomicU64 = AtomicU64::new(0);
/// Timestamp (`ns`) captured at `s8_conv` exit to derive `s9a_swap` on `post_pc` entry.
static CONV_END_NS: AtomicU64 = AtomicU64::new(0);
/// Timestamp (`ns`) captured at `post_pc` entry to derive `s9b_preb` on `body_pass` entry.
static POST_PC_START_NS: AtomicU64 = AtomicU64::new(0);
/// Timestamp (`ns`) captured at `s7_phys` exit to derive `s9c_bcache` on `post_bc` entry.
static PHYS_END_NS: AtomicU64 = AtomicU64::new(0);
/// Timestamp (`ns`) captured at `post_bc` entry to derive `s9d_pub` on `end_ufu` exit.
static POST_BC_START_NS: AtomicU64 = AtomicU64::new(0);
/// Timestamp (`ns`) captured at `end_ufu` exit to derive `s9e_gate` at next `on_step`.
static UFU_END_NS: AtomicU64 = AtomicU64::new(0);
/// Last tick ID handed to `on_step` so each boundary attributes the completed step accurately.
static PREV_TICK: AtomicU64 = AtomicU64::new(0);
/// Cumulative spike ticks logged (`sim_us >= threshold_us`).
static SPIKE_COUNT: AtomicU64 = AtomicU64::new(0);
/// Maximum observed `sim_us` among logged spike ticks.
static SPIKE_MAX_US: AtomicU64 = AtomicU64::new(0);
/// Most recent spike tick number (`0` when none observed).
static SPIKE_LAST_TICK: AtomicU64 = AtomicU64::new(0);
/// Most recent spike tick total `sim_us`.
static SPIKE_LAST_US: AtomicU64 = AtomicU64::new(0);
/// Cumulative wall-clock nanoseconds spent inside OOS (`attention < 5`) `U::Sector::Move` calls (telemetry only).
static OOS_SECTOR_NS: AtomicU64 = AtomicU64::new(0);
/// Cumulative OOS (`attention < 5`) `U::Sector::Move` calls executed (telemetry only).
static OOS_SECTOR_CALLS: AtomicU64 = AtomicU64::new(0);
/// Cumulative live `WakeTreeInsert` OOS wakes staggered in Mode 2 (`oosh_w_stag`).
static OOSH_W_STAG: AtomicU64 = AtomicU64::new(0);
/// Cumulative live `U::Sector::Move` OOS calls skipped in Mode 2 (`oosh_s_skip`).
static OOSH_S_SKIP: AtomicU64 = AtomicU64::new(0);
/// Cached `&g_AIDirector->wake_tree` pointer captured from `WakeTreeInsert` (`0` until first wake).
static WAKE_TREE_PTR: AtomicUsize = AtomicUsize::new(0);
/// Cumulative due OOS wakes observed by `X4MP_AI_BUDGET` (`aib_due`).
static AI_DUE_TOTAL: AtomicU64 = AtomicU64::new(0);
/// Cumulative excess OOS wakes deferred (or would-defer in Mode 1) by `X4MP_AI_BUDGET` (`aib_def`).
static AI_DEFER_TOTAL: AtomicU64 = AtomicU64::new(0);
/// Peak single-tick due OOS wake count observed by `X4MP_AI_BUDGET` (`aib_peak`).
static AI_PEAK_DUE: AtomicU64 = AtomicU64::new(0);

/// One due OOS AI script wake candidate collected for deterministic `(wake_bits, entity_key)` budget sorting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WakeCandidate {
    /// Raw IEEE-754 bits of the node's positive `f64` wake deadline (monotone with `f64` for `>= 0.0`).
    pub(super) wake_bits: u64,
    /// Cross-client portable entity key (`world_identity_key`, guaranteed non-zero).
    pub(super) entity_key: u64,
    /// Live `AIScriptContext *` pointer.
    pub(super) ctx_ptr: usize,
    /// Live RB-tree node pointer currently owned by `ctx_ptr`.
    pub(super) node_ptr: usize,
}

impl WakeCandidate {
    /// Empty placeholder candidate for `.bss` scratch initialization.
    pub(super) const EMPTY: Self = Self { wake_bits: 0, entity_key: 0, ctx_ptr: 0, node_ptr: 0 };
}

/// Frame-thread-only `.bss` scratch buffer holding due OOS wake candidates (zero heap allocation).
static WAKE_CANDS: Cell<[WakeCandidate; MAX_OOS_CANDIDATES]> =
    Cell::new([WakeCandidate::EMPTY; MAX_OOS_CANDIDATES]);

/// One per-pass memoized `parent_ptr -> (sector_key, is_player_sector)` entry for `apply_ai_wake_budget`.
#[derive(Clone, Copy)]
pub(super) struct ParentSectorSlot {
    /// Pass generation stamp (`0` = empty/invalid; strictly scoped to one immutable `apply_ai_wake_budget` pass).
    gen_id: u64,
    /// Direct parent component pointer (`entity + 0x70`).
    parent_ptr: usize,
    /// Cross-client portable sector key (`0` when unresolved).
    sector_key: u64,
    /// Non-zero when `sector_key` currently holds a live player.
    is_player_sector: u8,
}

impl ParentSectorSlot {
    /// Empty uninitialized cache slot.
    const EMPTY: Self = Self { gen_id: 0, parent_ptr: 0, sector_key: 0, is_player_sector: 0 };
}

/// Frame-thread-only per-pass direct-mapped `parent_ptr -> sector_key` cache (4 KiB `.bss`).
static PARENT_SECTOR_CACHE: Cell<[ParentSectorSlot; SECTOR_CACHE_LEN]> =
    Cell::new([ParentSectorSlot::EMPTY; SECTOR_CACHE_LEN]);
/// Monotonic generation counter bumped at the start of every `apply_ai_wake_budget` pass.
static BUDGET_PASS_GEN: AtomicU64 = AtomicU64::new(0);
/// Cumulative cache hits inside `apply_ai_wake_budget` (avoids repeated 16-hop parent walks).
static SECTOR_CACHE_HITS: AtomicU64 = AtomicU64::new(0);

/// Snapshot of one completed simulation step's 14-bucket timing breakdown in microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpikeBreakdown {
    /// Completed lockstep tick number.
    pub(super) tick: u64,
    /// Total frame-thread step time in microseconds.
    pub(super) sim_us: u64,
    /// Slot 1 (`EventSystem::ProcessDueEvents`) microseconds.
    pub(super) s1_ev: u64,
    /// Slot 2 (`U::Cluster::Move`) microseconds.
    pub(super) s2_cl: u64,
    /// Slot 3 (`ReleaseList::Process`) microseconds.
    pub(super) s3_rel: u64,
    /// Slot 4 (pure `MDScheduler::Update + AIDirector::Move`) microseconds.
    pub(super) s4_md_ai: u64,
    /// Slot 5 (`PeriodicEco1..4`) microseconds.
    pub(super) s5_eco: u64,
    /// Slot 6 (`Zone::PendingPhysicsPass`) microseconds.
    pub(super) s6_body: u64,
    /// Slot 7 (`PhysicsScene::Step`) microseconds.
    pub(super) s7_phys: u64,
    /// Slot 8 (`ConversationManager::Move`) microseconds.
    pub(super) s8_conv: u64,
    /// Sub-slot 9a (`WaitAndSwapBuffers + PlayerController + Highway`) microseconds.
    pub(super) s9a_swap: u64,
    /// Sub-slot 9b (`post_pc + CutsceneManager + pre_body`) microseconds.
    pub(super) s9b_preb: u64,
    /// Sub-slot 9c (`BuildCache`) microseconds.
    pub(super) s9c_bcache: u64,
    /// Sub-slot 9d (`post_bc + PublishComponentViewCache + UFU tail`) microseconds.
    pub(super) s9d_pub: u64,
    /// Sub-slot 9e (`MoveWorker tail + FrameTick + Gate/WORLD_HASH/Relay/Path/UI/JobEngine`) microseconds.
    pub(super) s9e_gate: u64,
    /// Residual (`GatePre` and any untimed micro-gaps) microseconds.
    pub(super) s9_other: u64,
}

impl SpikeBreakdown {
    /// Build a 14-bucket microsecond breakdown from raw nanosecond slot totals and `sim_us`.
    pub(super) const fn from_ns(tick: u64, sim_us: u64, slot_ns: [u64; TIMED_SLOTS]) -> Self {
        let s1_ev = slot_ns[SLOT_EV] / 1_000;
        let s2_cl = slot_ns[SLOT_CL] / 1_000;
        let s3_rel = slot_ns[SLOT_REL] / 1_000;
        let s4_md_ai = slot_ns[SLOT_MD_AI] / 1_000;
        let s5_eco = slot_ns[SLOT_ECO] / 1_000;
        let s6_body = slot_ns[SLOT_BODY] / 1_000;
        let s7_phys = slot_ns[SLOT_PHYS] / 1_000;
        let s8_conv = slot_ns[SLOT_CONV] / 1_000;
        let s9a_swap = slot_ns[SLOT_SWAP] / 1_000;
        let s9b_preb = slot_ns[SLOT_PREB] / 1_000;
        let s9c_bcache = slot_ns[SLOT_BCACHE] / 1_000;
        let s9d_pub = slot_ns[SLOT_PUB] / 1_000;
        let s9e_gate = slot_ns[SLOT_GATE] / 1_000;
        let sum = s1_ev
            .saturating_add(s2_cl)
            .saturating_add(s3_rel)
            .saturating_add(s4_md_ai)
            .saturating_add(s5_eco)
            .saturating_add(s6_body)
            .saturating_add(s7_phys)
            .saturating_add(s8_conv)
            .saturating_add(s9a_swap)
            .saturating_add(s9b_preb)
            .saturating_add(s9c_bcache)
            .saturating_add(s9d_pub)
            .saturating_add(s9e_gate);
        Self {
            tick,
            sim_us,
            s1_ev,
            s2_cl,
            s3_rel,
            s4_md_ai,
            s5_eco,
            s6_body,
            s7_phys,
            s8_conv,
            s9a_swap,
            s9b_preb,
            s9c_bcache,
            s9d_pub,
            s9e_gate,
            s9_other: sim_us.saturating_sub(sum),
        }
    }

    /// Format a single compact `NATIVE_GATE SPIKE ...` line into `buf`, returning bytes written.
    pub(super) fn format_line(&self, buf: &mut [u8]) -> usize {
        let mut row = Row::begin(buf);
        row.word("NATIVE_GATE");
        row.word("SPIKE");
        row.u64("tick", self.tick);
        row.u64("sim_us", self.sim_us);
        row.u64("s1_ev", self.s1_ev);
        row.u64("s2_cl", self.s2_cl);
        row.u64("s3_rel", self.s3_rel);
        row.u64("s4_md_ai", self.s4_md_ai);
        row.u64("s5_eco", self.s5_eco);
        row.u64("s6_body", self.s6_body);
        row.u64("s7_phys", self.s7_phys);
        row.u64("s8_conv", self.s8_conv);
        row.u64("s9a_swap", self.s9a_swap);
        row.u64("s9b_preb", self.s9b_preb);
        row.u64("s9c_bcache", self.s9c_bcache);
        row.u64("s9d_pub", self.s9d_pub);
        row.u64("s9e_gate", self.s9e_gate);
        row.u64("s9_other", self.s9_other);
        row.append_text("\n");
        let len = row.finish();
        len.min(buf.len().saturating_sub(1))
    }
}

/// Sanitize the gate's canonical step duration in seconds (fallback `1.0 / 60.0` only when `<= 0` or non-finite).
#[inline]
pub(super) fn sanitize_step_dt(raw: f64) -> f64 {
    if raw.is_finite() && raw > 0.0 { raw } else { DEFAULT_STEP_DT_S }
}

/// Read the gate's canonical dynamic-rate / SETA step duration (`gate_step_dt()`, fallback `1.0 / 60.0`).
#[inline]
fn read_step_dt_s() -> f64 {
    sanitize_step_dt(crate::core::gate::c_api::gate_step_dt_c())
}

/// Read the calling thread's current X4 game time (`f64`) safely from TLS.
fn read_tls_game_time() -> Option<f64> {
    let block = tls::x4_block();
    if block.is_null() {
        return None;
    }
    let ready = block.offset(OFF_TLS_TIME_READY).read::<u8>()?;
    if ready == 0 {
        return None;
    }
    let now = block.offset(OFF_TLS_GAME_TIME).read::<f64>()?;
    if now.is_finite() && now > 0.0 { Some(now) } else { None }
}

/// Resolve a client-local `Component::RUNTIME_ID` to its cross-client portable key (`0` = `KEY_NONE`, fail closed).
#[inline]
fn portable_key(runtime_id: u64) -> u64 {
    if runtime_id == 0 {
        return 0;
    }
    let mut klass: x4::c::c_uint = 0;
    let key = crate::determinism::attention::view_points::c_api::world_identity_key(runtime_id, &mut klass);
    if key == 0 || klass == crate::determinism::attention::view_points::c_api::world_key_none() {
        0
    } else {
        key
    }
}

/// Walk `entity`'s parent chain up to `MAX_SECTOR_HOPS` to find its enclosing sector runtime ID (`0` if none).
fn entity_sector_rid(entity_ptr: usize) -> u64 {
    let mut link = Component::from_ptr(entity_ptr as *const u8);
    for _ in 0..MAX_SECTOR_HOPS {
        let Some(candidate) = link else { break };
        match candidate.is_class(sector::CLASS_ID) {
            Some(true) => {
                return Address::of(candidate)
                    .offset(component::RUNTIME_ID.offset)
                    .read::<u64>()
                    .unwrap_or(0);
            }
            Some(false) => link = candidate.parent(),
            None => break,
        }
    }
    0
}

/// Compute the deterministic in-order successor of `node` in X4's custom wake RB-tree (`tree` = end sentinel).
fn wake_tree_next(tree: usize, node: usize) -> Option<usize> {
    let right = Address::new(node).offset(OFF_NODE_RIGHT).read::<usize>()?;
    if right != 0 {
        let mut cur = right;
        for _ in 0..MAX_TREE_DEPTH {
            let left = Address::new(cur).offset(OFF_NODE_LEFT).read::<usize>()?;
            if left == 0 {
                return Some(cur);
            }
            cur = left;
        }
        return None;
    }
    let mut child = node;
    for _ in 0..MAX_TREE_DEPTH {
        let parent = Address::new(child).offset(OFF_NODE_PARENT).read::<usize>()?;
        if parent == 0 || parent == tree {
            return Some(tree);
        }
        if Address::new(parent).offset(OFF_NODE_LEFT).read::<usize>()? == child {
            return Some(parent);
        }
        child = parent;
    }
    None
}

/// Deterministically sort due OOS wake candidates by ascending `(wake_bits, entity_key)` (zero heap, `no_std`).
pub(super) fn sort_wake_candidates(cands: &mut [WakeCandidate]) {
    let len = cands.len();
    let mut gap = len / 2;
    while gap > 0 {
        for i in gap..len {
            let cur = cands[i];
            let mut j = i;
            while j >= gap {
                let prev = cands[j - gap];
                if (prev.wake_bits, prev.entity_key) <= (cur.wake_bits, cur.entity_key) {
                    break;
                }
                cands[j] = prev;
                j -= gap;
            }
            cands[j] = cur;
        }
        gap /= 2;
    }
}

/// Hash a parent component pointer into a direct-mapped `SECTOR_CACHE_LEN` slot index.
#[inline]
pub(super) const fn parent_cache_slot(parent_ptr: usize) -> usize {
    let mixed = (parent_ptr as u64 >> 4).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    ((mixed ^ (mixed >> 32)) as usize) & (SECTOR_CACHE_LEN - 1)
}

/// Resolve `(sector_key, is_player_sector)` for `entity_ptr` using the per-pass `PARENT_SECTOR_CACHE`.
/// Safe because `apply_ai_wake_budget` runs synchronously on the frame thread while hierarchy pointers are immutable.
#[inline]
fn resolve_entity_sector_cached(pass_gen: u64, entity_ptr: usize) -> (u64, bool) {
    let parent_ptr = Address::new(entity_ptr).offset(component::PARENT.offset).read::<usize>().unwrap_or(0);
    if parent_ptr != 0 {
        let idx = parent_cache_slot(parent_ptr);
        let hit = PARENT_SECTOR_CACHE.with_mut(|tbl| {
            let slot = tbl[idx];
            if slot.gen_id == pass_gen && slot.parent_ptr == parent_ptr {
                Some((slot.sector_key, slot.is_player_sector != 0))
            } else {
                None
            }
        });
        if let Some(res) = hit {
            SECTOR_CACHE_HITS.fetch_add(1, Relaxed);
            return res;
        }
        // Only cache when `entity_ptr` itself is not a Sector (its enclosing sector equals `parent_ptr`'s).
        let is_self_sector = Component::from_ptr(entity_ptr as *const u8)
            .and_then(|c| c.is_class(sector::CLASS_ID))
            .unwrap_or(false);
        if !is_self_sector {
            let sector_rid = entity_sector_rid(parent_ptr);
            let sector_key = portable_key(sector_rid);
            let is_player = has_player(sector_key, sector_rid);
            PARENT_SECTOR_CACHE.with_mut(|tbl| {
                tbl[idx] = ParentSectorSlot {
                    gen_id: pass_gen,
                    parent_ptr,
                    sector_key,
                    is_player_sector: u8::from(is_player),
                };
            });
            return (sector_key, is_player);
        }
    }
    let sector_rid = entity_sector_rid(entity_ptr);
    let sector_key = portable_key(sector_rid);
    (sector_key, has_player(sector_key, sector_rid))
}

/// Whether a player is in the sector `sector_key` with the runtime ID `sector_rid`, for the scripts' budget: by where their own
/// PC says they are, or by X4's answer where that is alike on all PCs.
fn has_player(sector_key: u64, sector_rid: u64) -> bool {
    sector_key != 0
        && (crate::determinism::attention::view_points::is_player_sector_key(sector_key)
            || sector_owner::full_pace::has_player(sector_key, sector_rid))
}

/// Choose a deterministic deferral spread window (`8` normally, `16` during severe bursts `> 2 * budget`).
#[inline]
pub(super) const fn adaptive_defer_spread(excess_count: usize, budget: usize) -> usize {
    if budget != 0 && excess_count > budget.saturating_mul(2) {
        AI_DEFER_SPREAD_BURST
    } else {
        AI_DEFER_SPREAD_TICKS
    }
}

/// Compute the deterministic deferred wake timestamp for the `excess_idx`-th over-budget OOS wake
/// spread evenly across `1..=spread` ticks.
#[inline]
pub(super) fn deferred_wake_time_spread(now_s: f64, step_dt_s: f64, excess_idx: usize, spread: usize) -> f64 {
    let span = if spread == 0 { AI_DEFER_SPREAD_TICKS } else { spread };
    let slot_ahead = 1u64 + (excess_idx % span) as u64;
    now_s + (slot_ahead as f64) * step_dt_s
}

/// Compute the deterministic deferred wake timestamp for the `excess_idx`-th over-budget OOS wake (`8`-tick spread).
#[cfg(test)]
#[inline]
pub(super) fn deferred_wake_time(now_s: f64, step_dt_s: f64, excess_idx: usize) -> f64 {
    deferred_wake_time_spread(now_s, step_dt_s, excess_idx, AI_DEFER_SPREAD_TICKS)
}

/// Move the wake at `node` of `context` to `wake` in X4's own tree and in the context.
fn move_wake(tree: usize, erase_fn: WakeEraseFn, context: usize, node: usize, wake: f64) -> bool {
    let mut out_iter: usize = 0;
    let _ = erase_fn(tree, &raw mut out_iter as usize, node);
    let mut wake_val: f64 = wake;
    let mut ctx_slot: usize = context;
    let mut ins_iter: usize = 0;
    let ret = sites::original_wake_insert()(
        tree,
        &raw mut ins_iter as usize,
        &raw mut wake_val as usize,
        &raw mut ctx_slot as usize,
    );
    if ret == 0 || ins_iter == 0 {
        return false;
    }
    let context = Address::new(context);
    context.offset(ai_script_context::WAKE_NODE).store_plain::<usize>(ins_iter);
    context.offset(ai_script_context::WAKE_TIME).store_plain::<f64>(wake);
    true
}

/// A new pass over scripts' entities with the hierarchy unchanged: what `entity_sector_key` remembers holds for it.
pub(in crate::perf) fn sector_pass() -> u64 {
    BUDGET_PASS_GEN.fetch_add(1, Relaxed).wrapping_add(1).max(1)
}

/// The portable key of the sector the object at `entity` lies in (0: none), remembered for the pass.
pub(in crate::perf) fn entity_sector_key(pass: u64, entity: usize) -> u64 {
    resolve_entity_sector_cached(pass, entity).0
}

/// What becomes of a wake in X4's tree (`WakeTree::renew`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::perf) enum Wake {
    /// It stays, and none behind it is looked at.
    Ends,
    /// It stays.
    Stays,
    /// It moves to this game time.
    At(f64),
}

/// X4's tree of timed script wakes.
pub(in crate::perf) struct WakeTree {
    /// The tree's head, which ends every walk.
    tree: usize,
    /// X4's erase, checked with the sites.
    erase: WakeEraseFn,
    /// The game time of the step.
    now: f64,
}

impl WakeTree {
    /// The tree at `tree`; None while the sites or the game time are not there.
    pub(in crate::perf) fn at(tree: Address) -> Option<Self> {
        Some(Self { tree: tree.value(), erase: sites::wake_tree_erase()?, now: read_tls_game_time()? })
    }

    /// Go through the wakes, the earliest first, and do with each what `to` says of its context, its time and now; how many
    /// moved.
    pub(in crate::perf) fn renew(&self, mut to: impl FnMut(usize, f64, f64) -> Wake) -> u64 {
        let mut moved = 0;
        let mut node = Address::new(self.tree).offset(OFF_TREE_BEGIN).read::<usize>().unwrap_or(0);
        while node != 0 && node != self.tree {
            let at = Address::new(node);
            let Some(wake) = at.offset(OFF_NODE_WAKE_TIME).read::<f64>() else { break };
            // Read before the node goes. The walk may meet the moved one again.
            let next = wake_tree_next(self.tree, node).unwrap_or(0);
            let context = at.offset(OFF_NODE_CTX).read::<usize>().unwrap_or(0);
            let linked = context != 0
                && Address::new(context).offset(ai_script_context::WAKE_NODE).read::<usize>() == Some(node);
            match to(context, wake, self.now) {
                Wake::Ends => break,
                Wake::At(time) if linked => {
                    moved += u64::from(move_wake(self.tree, self.erase, context, node, time));
                }
                Wake::At(_) | Wake::Stays => (),
            }
            node = next;
        }
        moved
    }
}

/// Inspect `g_AIDirector->wake_tree` before `AIDirector::Move` and defer excess OOS wakes beyond `budget`.
fn apply_ai_wake_budget(mode: u32, budget: usize) {
    if mode == 0 || budget == 0 || !gate::active() || gate::boot_phase() != 3 || !gate::on_frame_thread() {
        return;
    }
    let tree = WAKE_TREE_PTR.load(Relaxed);
    if tree == 0 {
        return;
    }
    let Some(now) = read_tls_game_time() else {
        return;
    };
    let Some(mut node) = Address::new(tree).offset(OFF_TREE_BEGIN).read::<usize>() else {
        return;
    };
    if node == 0 || node == tree {
        return;
    }

    let pass_gen = sector_pass();
    let mut oos_count = 0usize;
    let mut total_oos_due = 0u64;
    WAKE_CANDS.with_mut(|cands| {
        let mut walked = 0;
        while walked < MAX_WAKE_WALK {
            if node == 0 || node == tree {
                break;
            }
            walked += 1;
            let Some(wake_time) = Address::new(node).offset(OFF_NODE_WAKE_TIME).read::<f64>() else {
                break;
            };
            if !wake_time.is_finite() || wake_time > now {
                break;
            }
            if let Some(ctx_ptr) = Address::new(node).offset(OFF_NODE_CTX).read::<usize>()
                && ctx_ptr != 0
                && let Some(entity_ptr) =
                    Address::new(ctx_ptr).offset(ai_script_context::ENTITY).read::<usize>()
                && entity_ptr != 0
            {
                let entity = Address::new(entity_ptr);
                if let Some(entity_rid) = entity.offset(component::RUNTIME_ID.offset).read::<u64>() {
                    let (sector_key, is_player_sec) = resolve_entity_sector_cached(pass_gen, entity_ptr);
                    if sector_owner::decides(sector_key) != Decides::Everyone {
                        // Due on the owner only: the budget of all PCs, and how far this walk gets, must not see it.
                        walked -= 1;
                    } else if sector_key != 0 && !is_player_sec {
                        let entity_key = portable_key(entity_rid);
                        if entity_key != 0
                            && Address::new(ctx_ptr).offset(ai_script_context::WAKE_NODE).read::<usize>()
                                == Some(node)
                        {
                            total_oos_due += 1;
                            if oos_count < MAX_OOS_CANDIDATES {
                                cands[oos_count] = WakeCandidate {
                                    wake_bits: wake_time.to_bits(),
                                    entity_key,
                                    ctx_ptr,
                                    node_ptr: node,
                                };
                                oos_count += 1;
                            }
                        }
                    }
                }
            }
            let Some(next) = wake_tree_next(tree, node) else {
                break;
            };
            node = next;
        }

        if total_oos_due != 0 {
            AI_DUE_TOTAL.fetch_add(total_oos_due, Relaxed);
            let _ = AI_PEAK_DUE.fetch_max(total_oos_due, Relaxed);
        }
        if oos_count <= budget {
            return;
        }
        let excess = oos_count - budget;
        if mode == 1 {
            AI_DEFER_TOTAL.fetch_add(excess as u64, Relaxed);
            return;
        }
        let Some(erase_fn) = sites::wake_tree_erase() else {
            return;
        };
        sort_wake_candidates(&mut cands[..oos_count]);
        let step_dt = read_step_dt_s();
        let spread = adaptive_defer_spread(excess, budget);
        let mut deferred = 0u64;
        for (excess_idx, cand) in cands[budget..oos_count].iter().enumerate() {
            let ctx_addr = Address::new(cand.ctx_ptr);
            if ctx_addr.offset(ai_script_context::WAKE_NODE).read::<usize>() != Some(cand.node_ptr) {
                continue;
            }
            let new_wake = deferred_wake_time_spread(now, step_dt, excess_idx, spread);
            if !new_wake.is_finite() || new_wake <= now {
                continue;
            }
            if move_wake(tree, erase_fn, cand.ctx_ptr, cand.node_ptr, new_wake) {
                deferred += 1;
            }
        }
        if deferred != 0 {
            AI_DEFER_TOTAL.fetch_add(deferred, Relaxed);
        }
    });
}

/// Detour for `WakeTreeInsert` (`0x10c85d0`): `r9` is `&ctx` (`ctx_slot_ptr`); staggers OOS wakes deterministically.
extern "C" fn wake_insert_hook(
    tree: usize,
    out_iter: usize,
    wake_time_ptr: usize,
    ctx_slot_ptr: usize,
) -> usize {
    if tree != 0 && WAKE_TREE_PTR.load(Relaxed) != tree && gate::on_frame_thread() {
        WAKE_TREE_PTR.store(tree, Relaxed);
    }
    if x4::perf_hooks::oos_stride_mode() != 0
        && gate::active()
        && gate::boot_phase() == 3
        && gate::on_frame_thread()
        && wake_time_ptr != 0
        && ctx_slot_ptr != 0
    {
        let wake_addr = Address::new(wake_time_ptr);
        if let (Some(orig_wake), Some(ctx_ptr)) =
            (wake_addr.read::<f64>(), Address::new(ctx_slot_ptr).read::<usize>())
            && ctx_ptr != 0
        {
            let ctx_addr = Address::new(ctx_ptr);
            if let Some(entity_ptr) = ctx_addr.offset(ai_script_context::ENTITY).read::<usize>()
                && entity_ptr != 0
            {
                let entity = Address::new(entity_ptr);
                if let (Some(attention), Some(entity_rid)) = (
                    entity.offset(component::ATTENTION.offset).read::<i32>(),
                    entity.offset(component::RUNTIME_ID.offset).read::<u64>(),
                ) {
                    // Which wakes move is asked of the session's list of players' sectors (oos_stagger_wake), not of
                    // this PC's attention.
                    let entity_key = portable_key(entity_rid);
                    let sector_rid = entity_sector_rid(entity_ptr);
                    let sector_key = portable_key(sector_rid);
                    if entity_key != 0 && sector_key != 0 {
                        let step_dt = read_step_dt_s();
                        let next_wake = if sector_owner::full_pace::has_player(sector_key, sector_rid) {
                            orig_wake
                        } else {
                            x4::perf_hooks::oos_stagger_wake(
                                orig_wake, step_dt, sector_key, entity_key, attention,
                            )
                        };
                        if next_wake.to_bits() != orig_wake.to_bits() {
                            OOSH_W_STAG.fetch_add(1, Relaxed);
                            wake_addr.store_plain::<f64>(next_wake);
                            let ctx_wake_addr = ctx_addr.offset(ai_script_context::WAKE_TIME);
                            if ctx_wake_addr.read::<f64>().is_some_and(|w| w.to_bits() == orig_wake.to_bits())
                            {
                                ctx_wake_addr.store_plain::<f64>(next_wake);
                            }
                        }
                        // Mirror live OOS wake into `own_wakewheel` when explicitly enabled (`0`-cost branch when off).
                        if x4::perf_hooks::owake_mode() != 0 && next_wake.is_finite() && next_wake > 0.0 {
                            let wake_tick = x4::float::to_u64_c(next_wake / step_dt);
                            let kind = attention.max(0) as u16;
                            let _ = x4::perf_hooks::owake_observe_live(entity_key, wake_tick, kind);
                        }
                    }
                }
            }
        }
    }
    sites::original_wake_insert()(tree, out_iter, wake_time_ptr, ctx_slot_ptr)
}

/// Detour for `U::Sector::Move` (`0x784230`): skips off-stride OOS sectors using portable keys (fail closed on `0`),
/// and saves/restores the sim thread's natural RNG word around split-owned player sectors so high-attention
/// local impulses never shift the natural RNG stream seen by outside sectors.
extern "C" fn sector_move_hook(sector_ptr: usize) {
    sector_owner::by_sector::moved(sector_ptr, || move_sector(sector_ptr));
}

/// See `sector_move_hook`: the Move itself, by whoever decides for the sector.
fn move_sector(sector_ptr: usize) {
    let mut is_oos = false;
    let mut isolate_rng = false;
    let mut decides = Decides::Everyone;
    let mut owned_key = 0;
    let mut flies = false;
    if gate::active() && gate::boot_phase() == 3 && gate::on_frame_thread() && sector_ptr != 0 {
        let base = Address::new(sector_ptr);
        if let (Some(attention), Some(sector_rid)) = (
            base.offset(component::ATTENTION.offset).read::<i32>(),
            base.offset(component::RUNTIME_ID.offset).read::<u64>(),
        ) {
            is_oos = attention < HIGH_ATTENTION_MIN;
            let sector_key = portable_key(sector_rid);
            if sector_key != 0
                && !x4::perf_hooks::oos_should_tick_sector(gate::tick(), sector_key, attention)
                && !sector_owner::full_pace::moves(sector_key, sector_rid)
            {
                OOSH_S_SKIP.fetch_add(1, Relaxed);
                sector_owner::triggers::left_out(sector_key, sector_rid, false);
                return;
            }
            decides = sector_owner::decides(sector_key);
            sector_owner::count_move(decides);
            // One that was handed over and flies moves on every PC, as its owner's own work (`flies`).
            // Where its ships have yet to make up for the steps they missed it stands, and that Move is one of them
            // (`missed`).
            let is_so = decides != Decides::Everyone && sector_owner::flies::is_so(sector_key);
            flies = is_so && !sector_owner::missed::stands(sector_key);
            let stands = match decides {
                Decides::Everyone => false,
                Decides::Here if !flies && sector_owner::turns::is_still(sector_key) => {
                    let goes_on = sector_owner::flies::closes(sector_key);
                    if goes_on {
                        sector_owner::flies::moves_on();
                    }
                    !goes_on
                }
                Decides::Here => false,
                Decides::Elsewhere => !flies,
            };
            let somebody_dies =
                decides != Decides::Everyone && sector_owner::leave::somebody_dies(sector_key);
            if is_so && !somebody_dies {
                sector_owner::flies::moves(sector_key);
            }
            if stands || somebody_dies {
                if decides == Decides::Here && !is_so {
                    sector_owner::triggers::left_out(sector_key, sector_rid, true);
                }
                return;
            }
            owned_key = sector_key;
            if crate::perf::bubble_remerge::split_routing_active()
                && crate::determinism::attention::view_points::is_player_sector_rid(sector_rid)
            {
                isolate_rng = true;
            }
        }
    }
    if decides == Decides::Here || flies {
        sector_owner::spent::moved(decides, || {
            sector_owner::local::owned_move(owned_key, || sites::original_unary(IDX_SECTOR_MOVE)(sector_ptr));
        });
        return;
    }
    let saved_rng = if isolate_rng {
        let block = tls::x4_block();
        if !block.is_null() {
            Some((block, block.offset(x4::data::thread_state::RNG_STATE).load_plain::<u64>()))
        } else {
            None
        }
    } else {
        None
    };
    if is_oos {
        let t0 = os::now_ns();
        sites::original_unary(IDX_SECTOR_MOVE)(sector_ptr);
        OOS_SECTOR_NS.fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
        OOS_SECTOR_CALLS.fetch_add(1, Relaxed);
    } else {
        sites::original_unary(IDX_SECTOR_MOVE)(sector_ptr);
    }
    if let Some((block, word)) = saved_rng {
        block.offset(x4::data::thread_state::RNG_STATE).store_plain::<u64>(word);
    }
}

/// Detour for `EventSystem::ProcessDueEvents` (`s1_ev`): marks step start and accumulates `SLOT_EV`.
extern "C" fn due_events_hook() {
    if !gate::on_frame_thread() {
        sites::original_nullary(IDX_DUE_EVENTS)();
        return;
    }
    let t0 = os::now_ns();
    if STEP_START_NS.load(Relaxed) == 0 {
        STEP_START_NS.store(t0, Relaxed);
    }
    sites::original_nullary(IDX_DUE_EVENTS)();
    SLOT_NS[SLOT_EV].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `U::Cluster::Move` (`s2_cl`): accumulates cluster/sector/zone move duration.
extern "C" fn cluster_move_hook(cluster_ptr: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(IDX_CLUSTER_MOVE)(cluster_ptr);
        return;
    }
    let t0 = os::now_ns();
    sites::original_unary(IDX_CLUSTER_MOVE)(cluster_ptr);
    SLOT_NS[SLOT_CL].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `ReleaseList` (`s3_rel`): X4's walk under its own lock (`given_back`); runs `X4MP_AI_BUDGET` pre-AI pass and marks
/// `REL_END_NS`.
extern "C" fn release_list_hook(list_ptr: usize) {
    let walk = || {
        given_back::walk_alone(Address::new(list_ptr), || sites::original_unary(IDX_RELEASE_LIST)(list_ptr));
    };
    if !gate::on_frame_thread() {
        walk();
        return;
    }
    let spike_on = super::spike_threshold_now() != 0;
    let t0 = if spike_on { os::now_ns() } else { 0 };
    walk();
    if sector_owner::requested() {
        sector_owner::clock::count(sector_owner::clock::Part::Hold, sector_owner::hold::before_scripts);
    }
    let (ai_mode, ai_budget) = super::ai_budget_now();
    if ai_mode != 0 {
        apply_ai_wake_budget(ai_mode, ai_budget);
    }
    if spike_on {
        let t1 = os::now_ns();
        SLOT_NS[SLOT_REL].fetch_add(t1.saturating_sub(t0), Relaxed);
        REL_END_NS.store(t1, Relaxed);
    }
}

/// Shared timing wrapper for unary periodic economy passes (`PeriodicEco1..3` -> `s5_eco`).
fn timed_eco_unary(site_idx: usize, arg: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(site_idx)(arg);
        return;
    }
    let t0 = os::now_ns();
    sites::original_unary(site_idx)(arg);
    SLOT_NS[SLOT_ECO].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `PeriodicEco1` (`0x7a3fe0` -> `s5_eco`).
extern "C" fn eco1_hook(arg: usize) {
    timed_eco_unary(IDX_ECO1, arg);
}

/// Detour for `PeriodicEco2` (`0x7a4750` -> `s5_eco`).
extern "C" fn eco2_hook(arg: usize) {
    timed_eco_unary(IDX_ECO2, arg);
}

/// Detour for `PeriodicEco3` (`0x7a4ed0` -> `s5_eco`).
extern "C" fn eco3_hook(arg: usize) {
    timed_eco_unary(IDX_ECO3, arg);
}

/// Detour for `PeriodicEco4` (`0x7a56c0` -> `s5_eco`).
extern "C" fn eco4_hook(mgr: usize, flags: u32, flag: u8) {
    if !gate::on_frame_thread() {
        sites::original_eco4()(mgr, flags, flag);
        return;
    }
    let t0 = os::now_ns();
    sites::original_eco4()(mgr, flags, flag);
    SLOT_NS[SLOT_ECO].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `ConversationManager::Move` (`s8_conv`): derives pure `s4_md_ai` on entry, marks `CONV_END_NS`.
extern "C" fn conv_move_hook(mgr: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(IDX_CONV_MOVE)(mgr);
        return;
    }
    let t0 = os::now_ns();
    let rel_end = REL_END_NS.swap(0, Relaxed);
    if rel_end != 0 && t0 > rel_end {
        let eco_ns = SLOT_NS[SLOT_ECO].load(Relaxed);
        let md_ai_ns = t0.saturating_sub(rel_end).saturating_sub(eco_ns);
        SLOT_NS[SLOT_MD_AI].fetch_add(md_ai_ns, Relaxed);
    }
    sites::original_unary(IDX_CONV_MOVE)(mgr);
    let t1 = os::now_ns();
    SLOT_NS[SLOT_CONV].fetch_add(t1.saturating_sub(t0), Relaxed);
    CONV_END_NS.store(t1, Relaxed);
}

/// Detour for post-`PlayerController` (`0x9fd870`): attributes `s9a_swap` (`WaitAndSwap + PC + Highway`).
extern "C" fn post_pc_hook(arg: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(IDX_POST_PC)(arg);
        return;
    }
    let t0 = os::now_ns();
    let conv_end = CONV_END_NS.swap(0, Relaxed);
    if conv_end != 0 && t0 > conv_end {
        SLOT_NS[SLOT_SWAP].fetch_add(t0.saturating_sub(conv_end), Relaxed);
    }
    POST_PC_START_NS.store(t0, Relaxed);
    sites::original_unary(IDX_POST_PC)(arg);
}

/// Detour for `Zone::PendingPhysicsPass` (`s6_body`): attributes `s9b_preb` on entry, then times `BodyPass`.
extern "C" fn body_pass_hook() {
    if !gate::on_frame_thread() {
        sites::original_nullary(IDX_BODY_PASS)();
        return;
    }
    let t0 = os::now_ns();
    let post_pc = POST_PC_START_NS.swap(0, Relaxed);
    if post_pc != 0 && t0 > post_pc {
        SLOT_NS[SLOT_PREB].fetch_add(t0.saturating_sub(post_pc), Relaxed);
    }
    sites::original_nullary(IDX_BODY_PASS)();
    SLOT_NS[SLOT_BODY].fetch_add(os::now_ns().saturating_sub(t0), Relaxed);
}

/// Detour for `PhysicsScene::Step` (`s7_phys`): preserves `xmm1` (`f64`) via LTCG stub and marks `PHYS_END_NS`.
extern "C" fn phys_step_hook(scene: usize, dt: f64) {
    if !gate::on_frame_thread() {
        sites::original_phys_step()(scene, dt);
        return;
    }
    let t0 = os::now_ns();
    sector_owner::by_sector::stepped(scene, || sites::original_phys_step()(scene, dt));
    let t1 = os::now_ns();
    SLOT_NS[SLOT_PHYS].fetch_add(t1.saturating_sub(t0), Relaxed);
    PHYS_END_NS.store(t1, Relaxed);
}

/// Detour for post-`BuildCache` (`0x8e7c90`): attributes `s9c_bcache` (`BuildCache`) and marks `POST_BC_START_NS`.
extern "C" fn post_bc_hook(arg: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(IDX_POST_BC)(arg);
        return;
    }
    let t0 = os::now_ns();
    let phys_end = PHYS_END_NS.swap(0, Relaxed);
    if phys_end != 0 && t0 > phys_end {
        SLOT_NS[SLOT_BCACHE].fetch_add(t0.saturating_sub(phys_end), Relaxed);
    }
    POST_BC_START_NS.store(t0, Relaxed);
    sites::original_unary(IDX_POST_BC)(arg);
}

/// Detour for `UniverseFrameUpdate` tail (`0x717ed0`): attributes `s9d_pub` (`PublishViews + tail`) and marks `UFU_END_NS`.
extern "C" fn end_ufu_hook(arg: usize) {
    if !gate::on_frame_thread() {
        sites::original_unary(IDX_END_UFU)(arg);
        return;
    }
    sites::original_unary(IDX_END_UFU)(arg);
    let t1 = os::now_ns();
    let post_bc = POST_BC_START_NS.swap(0, Relaxed);
    if post_bc != 0 && t1 > post_bc {
        SLOT_NS[SLOT_PUB].fetch_add(t1.saturating_sub(post_bc), Relaxed);
    }
    UFU_END_NS.store(t1, Relaxed);
}

/// Append one formatted spike line to `X4MP_SPIKE_FILE` (default `x4mp_spikes.log`), ignoring I/O errors.
fn append_spike_line(line: &[u8]) {
    let mut env_buf = [0u8; 256];
    let n = net::environment_variable(SPIKE_FILE_KEY, &mut env_buf) as usize;
    let src = if n > 0 && n < env_buf.len() { &env_buf[..n] } else { DEFAULT_SPIKE_FILE };
    let mut wide = [0u16; 260];
    let copy_len = src.len().min(wide.len() - 1);
    for (dst, &byte) in wide.iter_mut().zip(src.iter()).take(copy_len) {
        *dst = u16::from(byte);
    }
    wide[copy_len] = 0;
    if let Some(mut file) = os::File::open_append(&wide[..=copy_len]) {
        let _ = file.write(line);
    }
}

/// Finalize the previous step's slot counters and record a spike if `sim_us >= threshold_us`.
pub(super) fn evaluate_step(
    completed_tick: u64,
    sim_us: u64,
    threshold_us: u64,
    slot_ns: [u64; TIMED_SLOTS],
    write_file: bool,
) -> Option<SpikeBreakdown> {
    if threshold_us == 0 || completed_tick == 0 || sim_us < threshold_us {
        return None;
    }
    let breakdown = SpikeBreakdown::from_ns(completed_tick, sim_us, slot_ns);
    SPIKE_COUNT.fetch_add(1, Relaxed);
    SPIKE_LAST_TICK.store(completed_tick, Relaxed);
    SPIKE_LAST_US.store(sim_us, Relaxed);
    let _ = SPIKE_MAX_US.fetch_max(sim_us, Relaxed);
    if write_file {
        let mut line = [0u8; 448];
        let len = breakdown.format_line(&mut line);
        if len > 0 {
            append_spike_line(&line[..len]);
        }
    }
    Some(breakdown)
}

/// Frame-thread step boundary: drains completed step timers and logs only when `sim_us >= threshold_us`.
pub(super) fn on_step(next_tick: u64, threshold_us: u64) {
    let now = os::now_ns();
    let prev_tick = PREV_TICK.swap(next_tick, Relaxed);
    let step_start = STEP_START_NS.swap(0, Relaxed);
    let ufu_end = UFU_END_NS.swap(0, Relaxed);
    REL_END_NS.store(0, Relaxed);
    CONV_END_NS.store(0, Relaxed);
    POST_PC_START_NS.store(0, Relaxed);
    PHYS_END_NS.store(0, Relaxed);
    POST_BC_START_NS.store(0, Relaxed);
    let mut slot_ns = [0u64; TIMED_SLOTS];
    for (dst, acc) in slot_ns.iter_mut().zip(SLOT_NS.iter()) {
        *dst = acc.swap(0, Relaxed);
    }
    if ufu_end != 0 && now > ufu_end {
        slot_ns[SLOT_GATE] = slot_ns[SLOT_GATE].saturating_add(now.saturating_sub(ufu_end));
    }
    if threshold_us == 0 || prev_tick == 0 || step_start == 0 {
        return;
    }
    let sim_us = now.saturating_sub(step_start) / 1_000;
    let _ = evaluate_step(prev_tick, sim_us, threshold_us, slot_ns, true);
}

/// Return the typed wrapper entry `Code` for site `i` in `SPECS` order.
pub(super) fn wrapper(i: usize) -> Option<Code> {
    match i {
        IDX_WAKE_TREE_INSERT => Some(Code::of::<WakeInsertFn>(wake_insert_hook)),
        IDX_SECTOR_MOVE => Some(Code::of::<UnaryPtrFn>(sector_move_hook)),
        IDX_DUE_EVENTS => Some(Code::of::<NullaryFn>(due_events_hook)),
        IDX_CLUSTER_MOVE => Some(Code::of::<UnaryPtrFn>(cluster_move_hook)),
        IDX_RELEASE_LIST => Some(Code::of::<UnaryPtrFn>(release_list_hook)),
        IDX_ECO1 => Some(Code::of::<UnaryPtrFn>(eco1_hook)),
        IDX_ECO2 => Some(Code::of::<UnaryPtrFn>(eco2_hook)),
        IDX_ECO3 => Some(Code::of::<UnaryPtrFn>(eco3_hook)),
        IDX_ECO4 => Some(Code::of::<Eco4Fn>(eco4_hook)),
        IDX_BODY_PASS => Some(Code::of::<NullaryFn>(body_pass_hook)),
        IDX_PHYS_STEP => Some(Code::of::<PhysStepFn>(phys_step_hook)),
        IDX_CONV_MOVE => Some(Code::of::<UnaryPtrFn>(conv_move_hook)),
        IDX_POST_PC => Some(Code::of::<UnaryPtrFn>(post_pc_hook)),
        IDX_POST_BC => Some(Code::of::<UnaryPtrFn>(post_bc_hook)),
        IDX_END_UFU => Some(Code::of::<UnaryPtrFn>(end_ufu_hook)),
        _ => None,
    }
}

/// Reset all per-step timing accumulators, AI budget counters, and spike summary counters at gate stop.
pub(super) fn reset() {
    STEP_START_NS.store(0, Relaxed);
    REL_END_NS.store(0, Relaxed);
    CONV_END_NS.store(0, Relaxed);
    POST_PC_START_NS.store(0, Relaxed);
    PHYS_END_NS.store(0, Relaxed);
    POST_BC_START_NS.store(0, Relaxed);
    UFU_END_NS.store(0, Relaxed);
    PREV_TICK.store(0, Relaxed);
    WAKE_TREE_PTR.store(0, Relaxed);
    for acc in &SLOT_NS {
        acc.store(0, Relaxed);
    }
    SPIKE_COUNT.store(0, Relaxed);
    SPIKE_MAX_US.store(0, Relaxed);
    SPIKE_LAST_TICK.store(0, Relaxed);
    SPIKE_LAST_US.store(0, Relaxed);
    OOS_SECTOR_NS.store(0, Relaxed);
    OOS_SECTOR_CALLS.store(0, Relaxed);
    OOSH_W_STAG.store(0, Relaxed);
    OOSH_S_SKIP.store(0, Relaxed);
    AI_DUE_TOTAL.store(0, Relaxed);
    AI_DEFER_TOTAL.store(0, Relaxed);
    AI_PEAK_DUE.store(0, Relaxed);
    BUDGET_PASS_GEN.store(0, Relaxed);
    SECTOR_CACHE_HITS.store(0, Relaxed);
}

/// Return cumulative logged spike count.
pub(super) fn spike_count() -> u64 {
    SPIKE_COUNT.load(Relaxed)
}

/// Return peak logged spike `sim_us`.
pub(super) fn spike_max_us() -> u64 {
    SPIKE_MAX_US.load(Relaxed)
}

/// Return most recent logged spike `(tick, sim_us)`.
pub(super) fn spike_last() -> (u64, u64) {
    (SPIKE_LAST_TICK.load(Relaxed), SPIKE_LAST_US.load(Relaxed))
}

/// Return cumulative measured OOS `Sector::Move` time in microseconds (telemetry only).
pub(super) fn oos_sector_us() -> u64 {
    OOS_SECTOR_NS.load(Relaxed) / 1_000
}

/// Return cumulative executed OOS `Sector::Move` calls (telemetry only).
pub(super) fn oos_sector_calls() -> u64 {
    OOS_SECTOR_CALLS.load(Relaxed)
}

/// Return cumulative live staggered OOS wakes and skipped OOS `Sector::Move` calls.
pub(super) fn oos_action_counts() -> (u64, u64) {
    (OOSH_W_STAG.load(Relaxed), OOSH_S_SKIP.load(Relaxed))
}

/// Return cumulative `(ai_due_total, ai_defer_total, ai_peak_due)` telemetry for `X4MP_AI_BUDGET`.
pub(super) fn ai_budget_counts() -> (u64, u64, u64) {
    (AI_DUE_TOTAL.load(Relaxed), AI_DEFER_TOTAL.load(Relaxed), AI_PEAK_DUE.load(Relaxed))
}
