//! What UI lazy keeps: the arming and install state (the UI thread at the arming, the main thread at the stop),
//! the decision's counters (the UI thread, plain; the other-thread and failure counters interlocked), the row
//! window, the callers table (the MoveWorker only, no lock) and the tests' substitutes. The rows' ring and its
//! count stay C (ui_lazy/c_shared_ring.h); our page's code is written by the kept C (ui_lazy/c_kept_code.h).
use x4::state::CText;
use x4::{Address, AtomicI64, Cell};

use super::c_api::{FromLuaFn, TlsWordFn};
use super::types::{CALLERS, Caller, NO_CALLER, NO_SITE, Site, TARGETS};

/// The UI_LAZY_CALLERS text's buffer (C's `static char out[65536]` in lua_ui_lazy_callers).
pub const CALLERS_TEXT_BYTES: usize = 65536;

/// The state of the module (one static; every field a cell).
#[repr(C, align(16))]
pub struct State {
    /// Map ship refreshes skipped (ul_map_blocked; the detour's thread).
    pub map_blocked: Cell<u64>,
    /// Map ship refreshes run (ul_map_passed).
    pub map_passed: Cell<u64>,
    /// The row window's first tick (ul_window_from; 0/0: UI queries only).
    pub window_from: Cell<u64>,
    /// The row window's last tick (ul_window_to).
    pub window_to: Cell<u64>,
    /// The mode (ul_mode: UL_OFF .. UL_KEY).
    pub mode: Cell<i32>,
    /// 1 while the detours are ours (ul_installed).
    pub installed: Cell<i32>,
    /// 1 once the stop gave X4 its bytes back (ul_restored).
    pub restored: Cell<i32>,
    /// One bit per target patched (ul_done).
    pub done: Cell<u32>,
    /// Our page near the image: per target a trampoline, then its entry stub 32 bytes on (ul_page).
    pub page: Cell<Address>,
    /// Tick checks that failed (ul_failures; interlocked).
    pub failures: AtomicI64,
    /// Calls from threads other than the UI's, per target (ul_other; interlocked).
    pub other: [AtomicI64; TARGETS],
    /// UI queries per target (ul_lua).
    pub lua: Cell<[u64; TARGETS]>,
    /// The simulation's own calls per target (ul_sim).
    pub sim: Cell<[u64; TARGETS]>,
    /// UI queries skipped (ul_blocked).
    pub blocked: Cell<u64>,
    /// UI queries whose container has no portable key (ul_unmapped).
    pub unmapped: Cell<u64>,
    /// Calls run with the RNG word keyed, per target (ul_keyed; the kept detours write it).
    pub keyed: Cell<[u64; TARGETS]>,
    /// Calls in 'key' left unkeyed (ul_unkeyed; the kept detours write it).
    pub unkeyed: Cell<u64>,
    /// Forced updates of replayed calls: run, not blocked (ul_replayed).
    pub replayed: Cell<u64>,
    /// Nesting depth inside an admitted replayed lazy step on the UI thread (ul_replayed_depth).
    pub replayed_depth: Cell<u32>,
    /// The TLS word's source in place of actor_all_tls_rng (ul_tls_word_fn; tests substitute).
    pub tls_word_fn: Cell<Option<TlsWordFn>>,
    /// lua51_64.dll's first byte in memory (ul_lua_base; the kept module search writes it).
    pub lua_base: Cell<usize>,
    /// lua51_64.dll's end (ul_lua_end).
    pub lua_end: Cell<usize>,
    /// Where the arming stopped, or "armed" (ul_stage).
    pub stage: Cell<CText>,
    /// The stack walk in place of ul_stack_from_lua (ul_from_lua_fn; tests substitute).
    pub from_lua_fn: Cell<Option<FromLuaFn>>,
    /// The simulation's calls by call site (ul_callers).
    pub callers: [Caller; CALLERS],
    /// Calls no free entry was left for (ul_callers_full).
    pub callers_full: Cell<u64>,
    /// Display-site queries skipped (ul_display_blocked).
    pub display_blocked: Cell<u64>,
    /// Looks held before the first step (ul_early; the main thread's).
    pub early: Cell<u64>,
    /// Display-site queries run (ul_display_passed).
    pub display_passed: Cell<u64>,
    /// Skipped presentation requests by update kind.
    pub display_target: Cell<[u64; TARGETS]>,
    /// The used callers entries, sorted for the text (ul_callers_text's static).
    pub sorted: Cell<[Site; CALLERS]>,
    /// lua_ui_lazy_callers's text (its static buffer).
    pub callers_text: Cell<[u8; CALLERS_TEXT_BYTES]>,
}

/// A zero counter.
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicI64 = AtomicI64::new(0);

/// The module's state (C's statics, zero but the stage "idle").
pub static STATE: State = State {
    map_blocked: Cell::new(0),
    map_passed: Cell::new(0),
    window_from: Cell::new(0),
    window_to: Cell::new(0),
    mode: Cell::new(0),
    installed: Cell::new(0),
    restored: Cell::new(0),
    done: Cell::new(0),
    page: Cell::new(Address::new(0)),
    failures: ZERO,
    other: [ZERO; TARGETS],
    lua: Cell::new([0; TARGETS]),
    sim: Cell::new([0; TARGETS]),
    blocked: Cell::new(0),
    unmapped: Cell::new(0),
    keyed: Cell::new([0; TARGETS]),
    unkeyed: Cell::new(0),
    replayed: Cell::new(0),
    replayed_depth: Cell::new(0),
    tls_word_fn: Cell::new(None),
    lua_base: Cell::new(0),
    lua_end: Cell::new(0),
    stage: Cell::new(CText::of(c"idle")),
    from_lua_fn: Cell::new(None),
    callers: [NO_CALLER; CALLERS],
    callers_full: Cell::new(0),
    display_blocked: Cell::new(0),
    early: Cell::new(0),
    display_passed: Cell::new(0),
    display_target: Cell::new([0; TARGETS]),
    sorted: Cell::new([NO_SITE; CALLERS]),
    callers_text: Cell::new([0; CALLERS_TEXT_BYTES]),
};

/// C's InterlockedIncrement64 on a counter.
pub fn bump(counter: &AtomicI64) {
    counter.fetch_add(1, x4::Ordering::SeqCst);
}

/// Sets the stage text (ul_stage = "...").
pub fn set_stage(stage: &'static core::ffi::CStr) {
    STATE.stage.set(CText::of(stage));
}
