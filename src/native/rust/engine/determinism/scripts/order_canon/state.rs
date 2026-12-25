//! What Order canon keeps. The install is written by the UI thread at arming and by the main thread at the check and
//! the stop (the kept C part writes it through the C names); the counters by the threads that pick or compare (rows
//! and failures interlocked, the rest plain, as C adds them); the census by the UI thread (rows interlocked).
use x4::{AtomicI32, AtomicI64, CText, Cell, Flag, OwnCells};

use super::c_api::NativeFn;
use super::types::{CENSUS_RING, CensusRowCells, Mode, RING, RowCells};

/// The install, the window, the rings, the counters and the census (C's order_canon.h statics; oc_page stays C).
#[repr(C, align(16))]
pub struct State {
    /// The armed mode (the kept C arming sets it; the restore clears it).
    pub mode: Cell<Mode>,
    /// The pick stub and the comparator detour are in place (kept C arming and restore).
    pub installed: Flag,
    /// The restore put every site back.
    pub restored: Flag,
    /// Bit i: pick site i is ours; bit PICKS: the comparator (kept C arming and restore).
    pub done: Cell<u32>,
    /// Non-zero while JobEngine::OrganiseSubordinates's map-loop detour is armed (kept C arming and restore).
    pub orgsub_done: Cell<u32>,
    /// The ring of pick rows, allocated at the first arming (C tests put their own in).
    pub ring: Cell<Option<OwnCells<RowCells, RING>>>,
    /// Pick rows claimed (interlocked).
    pub rows: AtomicI64,
    /// Failures: an order that could not be set, a site or pin changed (interlocked).
    pub failures: AtomicI64,
    /// Calls into JobEngine::OrganiseSubordinates map canonicalization while OC_CANONICAL (interlocked).
    pub orgsub_calls: AtomicI64,
    /// First tick of the row window (UI thread before arming).
    pub window_from: Cell<u64>,
    /// Last tick of the row window, 0 none (UI thread before arming).
    pub window_to: Cell<u64>,
    /// Picks of two or more candidates seen (plain, by the picking thread).
    pub picks_seen: Cell<u64>,
    /// Picks whose ID order differs from X4's (plain).
    pub moved: Cell<u64>,
    /// Comparisons of two different wares (plain, by the comparing thread).
    pub less_ware: Cell<u64>,
    /// Comparisons of two different macros (plain).
    pub less_macro: Cell<u64>,
    /// Ware comparisons whose ID order differs from X4's (plain).
    pub inverted_ware: Cell<u64>,
    /// Macro comparisons whose ID order differs from X4's (plain).
    pub inverted_macro: Cell<u64>,
    /// Where arming or the last failure stopped, for the status row.
    pub stage: Cell<CText>,
    /// X4's pick as the C tests replace it (None in the game).
    pub native: Cell<NativeFn>,
    /// The census rows, allocated at the census's arming (C tests put their own in).
    pub census_ring: Cell<Option<OwnCells<CensusRowCells, CENSUS_RING>>>,
    /// Census rows claimed (interlocked).
    pub census_rows: AtomicI64,
    /// The tick of the census's second sample.
    pub census_tick: Cell<u64>,
    /// Entries walked, by sample (0 arming, 1 tick) and kind (0 macros, 1 wares).
    pub census_totals: Cell<[[u64; 2]; 2]>,
    /// The census is armed (UI thread).
    pub census_armed: Flag,
    /// The second sample was taken (interlocked: claimed once).
    pub census_sampled: AtomicI32,
    /// Where the census's arming stopped, for its status row.
    pub census_stage: Cell<CText>,
}

/// The one state.
pub static STATE: State = State {
    mode: Cell::new(Mode::OFF),
    installed: Flag::new(false),
    restored: Flag::new(false),
    done: Cell::new(0),
    orgsub_done: Cell::new(0),
    ring: Cell::new(None),
    rows: AtomicI64::new(0),
    failures: AtomicI64::new(0),
    orgsub_calls: AtomicI64::new(0),
    window_from: Cell::new(0),
    window_to: Cell::new(0),
    picks_seen: Cell::new(0),
    moved: Cell::new(0),
    less_ware: Cell::new(0),
    less_macro: Cell::new(0),
    inverted_ware: Cell::new(0),
    inverted_macro: Cell::new(0),
    stage: Cell::new(CText::of(c"idle")),
    native: Cell::new(None),
    census_ring: Cell::new(None),
    census_rows: AtomicI64::new(0),
    census_tick: Cell::new(0),
    census_totals: Cell::new([[0; 2]; 2]),
    census_armed: Flag::new(false),
    census_sampled: AtomicI32::new(0),
    census_stage: Cell::new(CText::of(c"idle")),
};
