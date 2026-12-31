//! What the UI guard keeps: the arming and install state (UI thread: arming, the replay's pass, the stop), the
//! per-entry arrays, the claims, the counters (any thread, interlocked) and the refusal ring (the guarded call's
//! thread, the UI thread), our code's region and trampolines (written by the kept near code, ui_guard/c_kept.h)
//! and the call's answer. The table stays C (ui_guard/c_shared.h).
use core::ffi::c_char;

use x4::c::Opaque;
use x4::lua::LuaState;
use x4::state::CText;
use x4::{Address, AtomicI64, AtomicU64, Cell};

use super::c_api::{ClaimHandler, LuaStringFn};
use super::types::{ARGS_TEXT, ENTRIES, JUMP_BYTES, MAX, NO_REFUSAL, PIN_WHY_BYTES, RING, Refusal, WAIT_OFF};

/// The counters of the status row (interlocked; tests read them).
#[repr(C)]
pub struct Counts {
    /// Calls let through to X4 (uiguard_passed).
    pub passed: AtomicI64,
    /// Calls let through as queries, their check-only argument set (uiguard_queries).
    pub queries: AtomicI64,
    /// Calls refused (uiguard_refused).
    pub refused: AtomicI64,
    /// Rows lost to a full ring (uiguard_ring_lost).
    pub ring_lost: AtomicI64,
    /// UI-only calls allowed (uiguard_allowed).
    pub allowed: AtomicI64,
    /// Calls refused per entry (uiguard_refused_by).
    pub refused_by: [AtomicI64; MAX],
}

/// The guard's state (one static, field cells).
#[repr(C, align(16))]
pub struct State {
    /// 1 while our jumps are in X4's entries (uiguard_installed; UI thread, tests write it).
    pub installed: Cell<i32>,
    /// 1 when no wanted entry is left patched (uiguard_restored; gate.c reads it).
    pub restored: Cell<i32>,
    /// 1 while the guard decides calls (uiguard_live; read by the shared routine's question on any thread).
    pub live: Cell<i32>,
    /// The pin check's cached answer: 0 not yet, 1 good, -1 failed (uiguard_pins_checked).
    pub pins_checked: Cell<i32>,
    /// The armed groups' bits (uiguard_groups).
    pub groups: Cell<u32>,
    /// The guard's stage for the status row (uiguard_stage).
    pub stage: Cell<CText>,
    /// Why the guard stopped the replay, "-" none (uiguard_why_text; ui_replay reads it).
    pub why_text: Cell<CText>,
    /// Why the arming refused, "-" none (uiguard_arm_why).
    pub arm_why: Cell<CText>,
    /// The pin refusal's text (C's static in uiguard_arm).
    pub pin_why_text: Cell<[u8; PIN_WHY_BYTES]>,
    /// The wait before the first step, WAIT_* (uiguard_wait; written by the arming and the main thread, read by the
    /// shared routine's question on any thread).
    pub wait: Cell<i32>,
    /// The groups refused in the wait, 0 counts alone (uiguard_wait_groups).
    pub wait_groups: Cell<u32>,
    /// Per entry: 1 while it is in for the wait alone (uiguard_wait_only).
    pub wait_only: Cell<[u8; MAX]>,
    /// Per entry: the calls of the wait (uiguard_wait_calls).
    pub wait_calls: [AtomicI64; MAX],
    /// Of the wait's calls those of the Lua's one frame behind the load (uiguard_wait_late).
    pub wait_late: AtomicI64,
    /// Per entry: the calls refused in the wait (uiguard_wait_refused).
    pub wait_refused: [AtomicI64; MAX],
    /// Per entry: 1 while our jump is in it (uiguard_on).
    pub on: Cell<[u8; MAX]>,
    /// Per entry: which arguments its rows name (uiguard_args_kind; written at the arming).
    pub args_kind: Cell<[u8; MAX]>,
    /// Per entry: 1 when a replay family claims it (uiguard_claimed).
    pub claimed: Cell<[u8; MAX]>,
    /// Per entry: the claiming family's handler (uiguard_claim_by).
    pub claim_by: Cell<[Option<ClaimHandler>; MAX]>,
    /// Why the last claim was refused, "-" none (uiguard_claim_why).
    pub claim_why: Cell<CText>,
    /// lua_tolstring, set at the arming: the rows' Lua arguments (uiguard_lua_string).
    pub lua_string: Cell<Option<LuaStringFn>>,
    /// X4's Lua, as the arming was called from it: whose stack names the page that calls an export.
    pub lua: Cell<Option<LuaState>>,
    /// Why a claim's handler refused this call, empty none; written by the handlers (uiguard_detail).
    pub detail: Cell<[c_char; ARGS_TEXT]>,
    /// The refusals waiting for the probe's log (uiguard_ring).
    pub ring: Cell<[Refusal; RING as usize]>,
    /// The ring's next write (uiguard_ring_head).
    pub ring_head: Cell<u32>,
    /// The ring's next read (uiguard_ring_tail).
    pub ring_tail: Cell<u32>,
    /// The table's length; tests swap it with the table (uiguard_count).
    pub count: Cell<u32>,
    /// Our code near X4's image, made once by the kept C, never freed (uiguard_region).
    pub region: Cell<Address>,
    /// The region's size at its first install (uiguard_region_size).
    pub region_size: Cell<usize>,
    /// Per entry: its trampoline in the region, X4's stolen bytes then the jump back (uiguard_tramp; the
    /// shared routine jumps through it, the claiming neighbours call X4's original through it).
    pub tramp: Cell<[Opaque; MAX]>,
    /// Per entry: the five bytes of our jump (uiguard_patched).
    pub patched: Cell<[[u8; JUMP_BYTES]; MAX]>,
    /// One refused call's answer; the shared routine reads it by address (uiguard_ret, volatile).
    pub ret: AtomicU64,
    /// The status counters.
    pub counts: Counts,
}

/// A zero counter.
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicI64 = AtomicI64::new(0);

/// The guard's state, as C initialises it.
pub static STATE: State = State {
    installed: Cell::new(0),
    restored: Cell::new(1),
    live: Cell::new(0),
    pins_checked: Cell::new(0),
    groups: Cell::new(0),
    stage: Cell::new(CText::of(c"off")),
    why_text: Cell::new(CText::of(c"-")),
    arm_why: Cell::new(CText::of(c"-")),
    pin_why_text: Cell::new([0; PIN_WHY_BYTES]),
    wait: Cell::new(WAIT_OFF),
    wait_groups: Cell::new(0),
    wait_only: Cell::new([0; MAX]),
    wait_calls: [ZERO; MAX],
    wait_late: ZERO,
    wait_refused: [ZERO; MAX],
    on: Cell::new([0; MAX]),
    args_kind: Cell::new([0; MAX]),
    claimed: Cell::new([0; MAX]),
    claim_by: Cell::new([None; MAX]),
    claim_why: Cell::new(CText::of(c"-")),
    lua_string: Cell::new(None),
    lua: Cell::new(None),
    detail: Cell::new([0; ARGS_TEXT]),
    ring: Cell::new([NO_REFUSAL; RING as usize]),
    ring_head: Cell::new(0),
    ring_tail: Cell::new(0),
    count: Cell::new(ENTRIES),
    region: Cell::new(Address::new(0)),
    region_size: Cell::new(0),
    tramp: Cell::new([Opaque::NULL; MAX]),
    patched: Cell::new([[0; JUMP_BYTES]; MAX]),
    ret: AtomicU64::new(0),
    counts: Counts {
        passed: ZERO,
        queries: ZERO,
        refused: ZERO,
        ring_lost: ZERO,
        allowed: ZERO,
        refused_by: [ZERO; MAX],
    },
};

/// InterlockedIncrement64 of a counter.
pub fn bump(counter: &AtomicI64) {
    counter.fetch_add(1, x4::Ordering::SeqCst);
}

/// A counter's value as C's plain read of a volatile LONG64.
pub fn count(counter: &AtomicI64) -> i64 {
    counter.load(x4::Ordering::Relaxed)
}
