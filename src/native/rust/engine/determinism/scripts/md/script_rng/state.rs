//! The script RNG's state (C's md/script_rng/state.h and scope.h's variables): UI thread unless atomic.
use x4::{AtomicI32, AtomicI64, Cell};

use super::c_api::WatchFn;
use super::types::*;

/// Everything the script RNG keeps; the hooks (md/script_rng_hooks.h) arm, restore and report it.
#[repr(C, align(16))]
pub struct State {
    /// 1 while scopes are built (hooks: Interlocked; every entry reads it so).
    pub active: AtomicI32,
    /// 1 once armed (hooks).
    pub armed: Cell<i32>,
    /// MODE_KEY or MODE_OBSERVE (hooks).
    pub mode: Cell<i32>,
    /// 1 once restored (hooks).
    pub restored: Cell<i32>,
    /// 1 while the cue event hook is installed (hooks).
    pub cue_installed: Cell<i32>,
    /// 1 while the call-stack event hook is installed (hooks).
    pub stack_installed: Cell<i32>,
    /// 1 while the exec hook is ours (hooks).
    pub exec_owned: Cell<i32>,
    /// 1 when census rows are written (hooks, at arm).
    pub rows: Cell<i32>,
    /// Retain only outer AI executions with draws when the full trace is idle.
    pub draw_ring: Cell<i32>,
    /// KIND_AI | KIND_MD | MASK_BOOT (hooks, at arm).
    pub mask: Cell<u32>,
    /// Deepest nesting seen.
    pub depth_max: Cell<u32>,
    /// MD names cached.
    pub name_count: Cell<u32>,
    /// OPTION_* (hooks, at arm).
    pub options: Cell<u32>,
    /// AI owners keyed by option 2.
    pub unmapped_keyed: Cell<i64>,
    /// Natural rows written (option 1).
    pub unkeyed_rows: Cell<i64>,
    /// The ordinal table's epoch: a new tick is one increment.
    pub epoch: Cell<u32>,
    /// AI context identities by context (2-way set-associative, 768 KB total).
    pub ai_cache: [[AiEntry; AI_CACHE_WAYS]; AI_CACHE_SETS],
    /// AI script descriptor -> (hash, name) cache (2-way set-associative, 512 entries).
    pub script_name_cache: [[ScriptNameEntry; SCRIPT_NAME_WAYS]; SCRIPT_NAME_SETS],
    /// Round-robin victim bit for 2-way cache eviction.
    pub cache_victim: Cell<u32>,
    /// Runtime -> saved ID answers.
    pub saved_cache: [SavedEntry; SAVED_CACHE_SLOTS],
    /// The world identity table the caches belong to (its address).
    pub cache_table: Cell<usize>,
    /// AI identity cache hits.
    pub ai_hits: Cell<i64>,
    /// AI identity cache misses.
    pub ai_misses: Cell<i64>,
    /// TSC ticks spent in scope entry and exit, ever.
    pub self_ticks: Cell<u64>,
    /// The TSC at the clock start.
    pub tsc_start: Cell<u64>,
    /// The performance counter at the clock start.
    pub qpc_start: Cell<i64>,
    /// Per-tick ordinals.
    pub slots: [OrdinalSlot; ORDINAL_SLOTS],
    /// MD names by static cue.
    pub names: [CueName; NAME_SLOTS],
    /// Census rows by cursor.
    pub ring: [RingRow; RING_ROWS],
    /// This tick's tallies.
    pub now: Tally,
    /// The last closed tick's tallies.
    pub last: Tally,
    /// Rolling digest of steps with script entries.
    pub wake_digest: Cell<u64>,
    /// Number of steps with script entries.
    pub wake_steps: Cell<u64>,
    /// Rolling digest of steps with outermost AI wakes.
    pub ai_digest: Cell<u64>,
    /// Number of steps with outermost AI wakes.
    pub ai_steps: Cell<u64>,
    /// Most recent step with script entries.
    pub wake_last: Tally,
    /// Most recent step with outermost AI wakes.
    pub ai_last: Tally,
    /// Census rows ever written (any thread reads it).
    pub cursor: AtomicI64,
    /// Failures: stop 82 (core/gate.c reads it).
    pub failures: AtomicI64,
    /// Entries on other threads, passed through.
    pub threads: AtomicI64,
    /// Keyed scopes whose owner is a created ID.
    pub created: Cell<i64>,
    /// Entries per source.
    pub sources: Cell<[i64; SOURCES as usize]>,
    /// Unkeyed scopes per reason.
    pub why: Cell<[i64; WHY_TABLE_FULL as usize]>,
    /// Keyed outermost scopes.
    pub outer: Cell<i64>,
    /// Keyed child scopes.
    pub child: Cell<i64>,
    /// Same-owner scopes.
    pub same: Cell<i64>,
    /// Unkeyed scopes inside a keyed owner.
    pub nested_unkeyed: Cell<i64>,
    /// Unkeyed outermost scopes.
    pub unkeyed: Cell<i64>,
    /// Scopes that found the ordinal table full.
    pub table_full: Cell<i64>,
    /// Words restored at leave.
    pub restores: Cell<i64>,
    /// Keyed scopes whose steps were unknown.
    pub draws_unknown: Cell<i64>,
    /// Known generator steps of keyed scopes.
    pub draws: Cell<u64>,
    /// MD frames of X4's Guidance script begun (players/missions/mission_owners.h reads it).
    pub guidance_frames: AtomicI64,
    /// The optional observer of every scope entered (diagnostics/census/border_census.h sets it).
    pub watch: Cell<WatchFn>,
}

/// The one instance.
pub static STATE: State = State {
    active: AtomicI32::new(0),
    armed: Cell::new(0),
    mode: Cell::new(0),
    restored: Cell::new(0),
    cue_installed: Cell::new(0),
    stack_installed: Cell::new(0),
    exec_owned: Cell::new(0),
    rows: Cell::new(0),
    draw_ring: Cell::new(0),
    mask: Cell::new(0),
    depth_max: Cell::new(0),
    name_count: Cell::new(0),
    options: Cell::new(0),
    unmapped_keyed: Cell::new(0),
    unkeyed_rows: Cell::new(0),
    epoch: Cell::new(0),
    ai_cache: [const { [const { AiEntry::new() }; AI_CACHE_WAYS] }; AI_CACHE_SETS],
    script_name_cache: [const { [const { ScriptNameEntry::new() }; SCRIPT_NAME_WAYS] }; SCRIPT_NAME_SETS],
    cache_victim: Cell::new(0),
    saved_cache: [const { SavedEntry::new() }; SAVED_CACHE_SLOTS],
    cache_table: Cell::new(0),
    ai_hits: Cell::new(0),
    ai_misses: Cell::new(0),
    self_ticks: Cell::new(0),
    tsc_start: Cell::new(0),
    qpc_start: Cell::new(0),
    slots: [const { OrdinalSlot::new() }; ORDINAL_SLOTS],
    names: [const { CueName::new() }; NAME_SLOTS],
    ring: [const { RingRow::new() }; RING_ROWS],
    now: Tally::new(),
    last: Tally::new(),
    wake_digest: Cell::new(0),
    wake_steps: Cell::new(0),
    ai_digest: Cell::new(0),
    ai_steps: Cell::new(0),
    wake_last: Tally::new(),
    ai_last: Tally::new(),
    cursor: AtomicI64::new(0),
    failures: AtomicI64::new(0),
    threads: AtomicI64::new(0),
    created: Cell::new(0),
    sources: Cell::new([0; SOURCES as usize]),
    why: Cell::new([0; WHY_TABLE_FULL as usize]),
    outer: Cell::new(0),
    child: Cell::new(0),
    same: Cell::new(0),
    nested_unkeyed: Cell::new(0),
    unkeyed: Cell::new(0),
    table_full: Cell::new(0),
    restores: Cell::new(0),
    draws_unknown: Cell::new(0),
    draws: Cell::new(0),
    guidance_frames: AtomicI64::new(0),
    watch: Cell::new(None),
};
