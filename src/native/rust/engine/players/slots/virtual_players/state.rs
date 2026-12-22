//! What virtual players keep (C's vpl_* statics). Armed on the UI thread before the first tick; each pass's
//! observation on the UI thread (vpl_pass checks it); the scopes on the MoveWorker (tests only). The pilot slots,
//! the kept C 'construct' part and the tests read and write the fields under their C names (c_api.rs).
use core::ffi::{c_int, c_uint};

use x4::c::Opaque;
use crate::win_ffi::c_ulong;
use x4::{Address, CText, Cell};

use super::c_api::{ThreadFn, thread_now};
use super::types::{
    BLOCK_MAX, CENSUS_LIST, CensusEntry, Env, GUARD_COUNT, MAP_KINDS, NEIGHBOURS, PAGE, REGIONS, SLOTS_MAX,
    Store, class, handler,
};

/// The module's state (C's vpl_* statics).
#[repr(C, align(16))]
pub struct State {
    /// The image (or a test region) and the controller lookup (vpl_e).
    pub env: Cell<Env>,
    /// 'observe' armed (vpl_armed).
    pub armed: Cell<c_int>,
    /// The census: 0 not yet, 1 taken, -1 given up (vpl_census_done).
    pub census_done: Cell<c_int>,
    /// The observation's stage (vpl_stage).
    pub stage: Cell<CText>,
    /// Passes observed (vpl_passes).
    pub passes: Cell<u64>,
    /// Passes without a player (vpl_missing).
    pub missing: Cell<u64>,
    /// Passes whose player, controller or controlled component changed (vpl_identity_changes).
    pub identity_changes: Cell<u64>,
    /// Passes with a config region changed (vpl_config_changes).
    pub config_changes: Cell<u64>,
    /// Passes with the reentry flag set or unreadable (vpl_reentry_seen).
    pub reentry_seen: Cell<u64>,
    /// Passes with an unbound controller (vpl_unbound).
    pub unbound: Cell<u64>,
    /// Failed reads (vpl_read_failures).
    pub read_failures: Cell<u64>,
    /// The last pass's tick (vpl_last_tick).
    pub last_tick: Cell<u64>,
    /// Region changes per class (vpl_class_changes).
    pub class_changes: Cell<[u64; class::CLASSES]>,
    /// The last pass's hash per class (vpl_class_hash).
    pub class_hash: Cell<[u64; class::CLASSES]>,
    /// Passes in which each region changed (vpl_region_changes).
    pub region_changes: Cell<[u64; REGIONS]>,
    /// The tick of each region's first change (vpl_region_first).
    pub region_first: Cell<[u64; REGIONS]>,
    /// The tick of each region's last change (vpl_region_last).
    pub region_last: Cell<[u64; REGIONS]>,
    /// Regions that changed in the last pass (vpl_changed_mask).
    pub changed_mask: Cell<u64>,
    /// This pass's block (vpl_now).
    pub now: Cell<[u8; BLOCK_MAX]>,
    /// The last pass's block (vpl_prev).
    pub prev: Cell<[u8; BLOCK_MAX]>,
    /// `prev` holds a pass (vpl_have_prev).
    pub have_prev: Cell<c_int>,
    /// The last pass's player (vpl_seen_player).
    pub seen_player: Cell<Opaque>,
    /// The last pass's PlayerController (vpl_seen_controller).
    pub seen_controller: Cell<Opaque>,
    /// The last pass's controlled component (vpl_seen_component).
    pub seen_component: Cell<Opaque>,
    /// Each guard page as the last pass read it (vpl_guard_prev).
    pub guard_prev: Cell<[[u8; PAGE]; GUARD_COUNT]>,
    /// Each guard byte's owner: 0 undeclared, 1 a region, 2 + k neighbour k (vpl_guard_declared).
    pub guard_declared: Cell<[[u8; PAGE]; GUARD_COUNT]>,
    /// Undeclared guard bytes that ever changed, one bit each (vpl_guard_ever).
    pub guard_ever: Cell<[[u8; PAGE / 8]; GUARD_COUNT]>,
    /// `guard_prev` holds a pass (vpl_guard_have).
    pub guard_have: Cell<c_int>,
    /// Undeclared guard byte changes (vpl_undeclared_changes).
    pub undeclared_changes: Cell<u64>,
    /// Passes in which any of neighbour k's guard bytes changed (vpl_neighbour_changes).
    pub neighbour_changes: Cell<[u64; NEIGHBOURS]>,
    /// Registrations per multimap and handler kind (vpl_census).
    pub census: Cell<[[c_uint; handler::KINDS]; MAP_KINDS]>,
    /// Registrations seen (vpl_census_nodes).
    pub census_nodes: Cell<c_uint>,
    /// The unknown and addon registrations (vpl_census_list).
    pub census_list: Cell<[CensusEntry; CENSUS_LIST]>,
    /// Entries in `census_list` (vpl_census_listed).
    pub census_listed: Cell<c_uint>,
    /// Unknown or addon registrations past the list (vpl_census_dropped).
    pub census_dropped: Cell<c_uint>,
    /// Census attempts that failed (vpl_census_failures).
    pub census_failures: Cell<c_uint>,
    /// Slot k's stored SIM block, k = 2..SLOTS_MAX (vpl_stores).
    pub stores: Cell<[Store; SLOTS_MAX + 1]>,
    /// The slot whose scope is open, 0 none (vpl_scope_slot).
    pub scope_slot: Cell<c_uint>,
    /// The thread that opened it (vpl_scope_thread).
    pub scope_thread: Cell<c_ulong>,
    /// The canonical SIM block's hash when it opened (vpl_scope_hash).
    pub scope_hash: Cell<u64>,
    /// The player it opened on (vpl_scope_player).
    pub scope_player: Cell<Address>,
    /// Scopes opened (vpl_scope_opened).
    pub scope_opened: Cell<u64>,
    /// Scope openings and closings refused (vpl_scope_refused).
    pub scope_refused: Cell<u64>,
    /// The calling thread's id (vpl_thread_fn; the tests' stand-in).
    pub thread_fn: Cell<Option<ThreadFn>>,
}

/// The one instance.
pub static STATE: State = State {
    env: Cell::new(Env::ZERO),
    armed: Cell::new(0),
    census_done: Cell::new(0),
    stage: Cell::new(CText::of(c"off")),
    passes: Cell::new(0),
    missing: Cell::new(0),
    identity_changes: Cell::new(0),
    config_changes: Cell::new(0),
    reentry_seen: Cell::new(0),
    unbound: Cell::new(0),
    read_failures: Cell::new(0),
    last_tick: Cell::new(0),
    class_changes: Cell::new([0; class::CLASSES]),
    class_hash: Cell::new([0; class::CLASSES]),
    region_changes: Cell::new([0; REGIONS]),
    region_first: Cell::new([0; REGIONS]),
    region_last: Cell::new([0; REGIONS]),
    changed_mask: Cell::new(0),
    now: Cell::new([0; BLOCK_MAX]),
    prev: Cell::new([0; BLOCK_MAX]),
    have_prev: Cell::new(0),
    seen_player: Cell::new(Opaque::NULL),
    seen_controller: Cell::new(Opaque::NULL),
    seen_component: Cell::new(Opaque::NULL),
    guard_prev: Cell::new([[0; PAGE]; GUARD_COUNT]),
    guard_declared: Cell::new([[0; PAGE]; GUARD_COUNT]),
    guard_ever: Cell::new([[0; PAGE / 8]; GUARD_COUNT]),
    guard_have: Cell::new(0),
    undeclared_changes: Cell::new(0),
    neighbour_changes: Cell::new([0; NEIGHBOURS]),
    census: Cell::new([[0; handler::KINDS]; MAP_KINDS]),
    census_nodes: Cell::new(0),
    census_list: Cell::new([CensusEntry::ZERO; CENSUS_LIST]),
    census_listed: Cell::new(0),
    census_dropped: Cell::new(0),
    census_failures: Cell::new(0),
    stores: Cell::new([Store::ZERO; SLOTS_MAX + 1]),
    scope_slot: Cell::new(0),
    scope_thread: Cell::new(0),
    scope_hash: Cell::new(0),
    scope_player: Cell::new(Address::NULL),
    scope_opened: Cell::new(0),
    scope_refused: Cell::new(0),
    thread_fn: Cell::new(Some(thread_now)),
};
