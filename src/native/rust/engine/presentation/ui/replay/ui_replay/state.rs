//! What the UI replay keeps (C's ui_replay/state.h, less X4's functions, which stay C with the hook table). The
//! arming and the queue belong to the UI thread; the counters are atomics.
use core::ffi::{c_char, c_int, c_uint};

use x4::patch::CodePage;
use x4::{AtomicI32, AtomicI64, CText, Cell};

use super::c_api::{NumOrdersFn, PostShipFn};
use super::types::{
    ACT_ROWS, AP_LAST, ARGS, ActRow, CINE_HOOKS, Event, HOOKS, PAGE_BYTES, PILOT_SLOTS, Q_ALIASES, Q_PENDING,
    QUEUE, QueueAlias, REFUSALS, RING, ROUTE_SHOWN, Refusal, SITES, STRING_MAX, Staged, TARGET_TRACES,
    TargetTrace, Vector,
};

/// The bytes of a five-byte jump at an entry or a site.
pub type Patch = [u8; 5];

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// The stage the status shows ("off", "armed", ...).
    pub stage_name: Cell<CText>,
    /// Why the last arming or pass failed.
    pub why: Cell<CText>,
    /// 1 while the hooks are in.
    pub installed: Cell<i32>,
    /// 1 once restored (and before any install).
    pub restored: Cell<i32>,
    /// 1 once the pins were checked.
    pub pins_checked: Cell<i32>,
    /// Non-zero while the probe applies replayed calls (they run as they are).
    pub replaying: AtomicI32,
    /// Past the window: every wrapper is stock again.
    pub stopped: Cell<i32>,
    /// Above 0 while this client's calls are another PC's to make, -1 while it answers for all (`events_push::mute`).
    pub muted: Cell<i32>,
    /// The other PC's answer has run: the number of the rule it made that is told next, else 0 (`events_push::mute`).
    pub made: Cell<u32>,
    /// Calls taken while muted, or made while this client answers for all.
    pub muted_calls: Cell<u32>,
    /// Rules made in calls taken while muted.
    pub muted_creates: Cell<u32>,
    /// This client's captured events (a ring).
    pub queue: Cell<[Event; QUEUE]>,
    /// The queue's first event.
    pub queue_head: Cell<u32>,
    /// Events in the queue.
    pub queue_count: Cell<u32>,
    /// Staged sections, per slot, by apply tick.
    pub ring: Cell<[[Staged; RING]; PILOT_SLOTS]>,
    /// The refusal rows for the probe's log.
    pub refusals: Cell<[Refusal; REFUSALS]>,
    /// Refusals noted (absolute).
    pub refusal_head: Cell<u32>,
    /// Refusals given out (absolute).
    pub refusal_tail: Cell<u32>,
    /// The receipt of the last apply: its tick.
    pub frame_tick: Cell<u64>,
    /// The receipt's frame hash.
    pub frame_hash: Cell<u64>,
    /// The receipt's results hash.
    pub results_hash: Cell<u64>,
    /// The results' tick.
    pub results_tick: Cell<u64>,
    /// The receipt's events.
    pub frame_events: Cell<u32>,
    /// Events captured.
    pub captured: AtomicI64,
    /// Refusals noted.
    pub refused: AtomicI64,
    /// Events taken into sections.
    pub taken: AtomicI64,
    /// Sections staged.
    pub staged_count: AtomicI64,
    /// Native events applied.
    pub applied_native: AtomicI64,
    /// Lua-run events applied.
    pub applied_lua: AtomicI64,
    /// Stale sections.
    pub stale: AtomicI64,
    /// Calls passed through.
    pub passed: AtomicI64,
    /// Slot scopes started.
    pub scope_start: AtomicI64,
    /// Slot scopes stopped.
    pub scope_stop: AtomicI64,
    /// Slot scopes refused.
    pub scope_refused: AtomicI64,
    /// Nested slot scopes.
    pub scope_nested: AtomicI64,
    /// Applies that found X4's function unavailable.
    pub unavailable: AtomicI64,
    /// Calls the guard refused (not replayed yet).
    pub guard_refused: AtomicI64,
    /// Soft target calls passed.
    pub target_passed: AtomicI64,
    /// Lua-run events that failed.
    pub lua_errors: AtomicI64,
    /// Takes that waited (absent slot or no room).
    pub waits: AtomicI64,
    /// Generic calls applied.
    pub calls_applied: AtomicI64,
    /// Travel left by a stop.
    pub travel_left: AtomicI64,
    /// AutopilotStart targets sent as their sector and place.
    pub ap_placed: AtomicI64,
    /// Of those, rotated.
    pub ap_rotated: AtomicI64,
    /// Of those, unnamed.
    pub ap_unnamed: AtomicI64,
    /// The last such target, as text.
    pub ap_last: Cell<[c_char; AP_LAST]>,
    /// The queue editor's state (C's uirep_q_*).
    pub orders: Orders,
    /// The activity starts and stops (travel.h).
    pub travel: Travel,
    /// The soft target's route walk (target.h).
    pub target: Target,
    /// The generic calls' capture (calls.h).
    pub calls: Calls,
    /// The apply's argument buffers (apply.h).
    pub apply: Apply,
    /// The receipt: the soft target sweep and trace (frame.h).
    pub receipt: Receipt,
    /// The install: the page and the jumps written into X4 (install.h).
    pub install: Install,
}

/// The install (install.h): the frame thread's pass and the stop; the arming's refusal (the UI thread).
#[repr(C)]
pub struct Install {
    /// The code page near the image (C's uirep_page): allocated once, never freed.
    pub page: Cell<Option<CodePage<PAGE_BYTES>>>,
    /// Each hook's entry jump into its stride, as written.
    pub patched: Cell<[Patch; HOOKS as usize]>,
    /// Each soft target site's jump into its stride, as written.
    pub site_patched: Cell<[Patch; SITES as usize]>,
    /// Why the last arming was refused ("-" none).
    pub arm_why: Cell<CText>,
    /// The failed pin's text (C's static pin_why[32]).
    pub pin_why: Cell<[u8; 32]>,
}

/// The generic calls: the cinematic camera's last target and location, the counters (calls.h).
#[repr(C)]
pub struct Calls {
    /// The camera's last target (0) and location (1), as captured.
    pub cine_last: Cell<[u64; 2]>,
    /// Whether `cine_last` holds a value (0 / 1, as C's int).
    pub cine_have: Cell<[i32; 2]>,
    /// The camera hooks' calls, per hook from its activate.
    pub cine_calls: [AtomicI64; CINE_HOOKS],
    /// The camera's target or location again: not sent.
    pub cine_repeats: AtomicI64,
    /// Calls naming another player's ship, refused at capture.
    pub other_ship_refused: AtomicI64,
    /// Calls naming another player's ship, skipped at the apply.
    pub other_ship_skipped: AtomicI64,
}

/// The apply's argument buffers: X4 reads them during the call (C's function-level statics in apply.h).
#[repr(C)]
pub struct Apply {
    /// The vector arguments, 16-aligned.
    pub vectors: Cell<[Vector; ARGS]>,
    /// The text arguments, 0-terminated.
    pub strings: Cell<[[u8; STRING_MAX + 1]; ARGS]>,
}

/// The receipt's soft target: sweeps, slot 1's trace (frame.h).
#[repr(C)]
pub struct Receipt {
    /// Soft targets cleared because their component left the world.
    pub target_swept: AtomicI64,
    /// Slot 1's soft target at each change (a ring: `target_traced` modulo its length).
    pub target_trace: Cell<[TargetTrace; TARGET_TRACES]>,
    /// Trace rows written.
    pub target_traced: Cell<u32>,
}

/// A test's stand-in for the menu hold of slot k.
pub type MenuHoldFn = extern "C" fn(c_uint) -> c_int;
/// A test's stand-in for the activity event to slot k's listeners.
pub type ActivityTellFn = extern "C" fn(c_uint, *const u8);
/// A test's stand-in for the route walk: the frames above the soft target's function.
pub type RouteFn = extern "C" fn(c_uint, *mut u32, c_uint) -> c_uint;

/// The activity starts and stops: the diagnostics rows, the setter's depth, the deferred travel start (travel.h;
/// the held slot stays C: uirep_travel_held).
#[repr(C)]
pub struct Travel {
    /// The last starts and stops (a ring: `act_head` modulo its length).
    pub act_rows: Cell<[ActRow; ACT_ROWS]>,
    /// Rows written.
    pub act_head: Cell<u32>,
    /// The tests' menu hold.
    pub menu_hold_test: Cell<Option<MenuHoldFn>>,
    /// Inside the setter: what it causes is the setter's.
    pub setter_depth: Cell<i32>,
    /// Activity events told to slot k's listeners.
    pub activity_told: AtomicI64,
    /// The tests' event receiver.
    pub activity_tell_test: Cell<Option<ActivityTellFn>>,
    /// Non-zero while slots' travel start runs: a travel start waits for its end.
    pub defer: Cell<i32>,
    /// Travel starts deferred.
    pub deferred: AtomicI64,
}

/// The soft target outside the local phases: the UI's own, MD's, the last UI route (target.h).
#[repr(C)]
pub struct Target {
    /// Calls captured as the UI's own.
    pub ui: AtomicI64,
    /// Of those, refused (not the frame thread).
    pub ui_refused: AtomicI64,
    /// MD's calls let run.
    pub md: AtomicI64,
    /// Walks that faulted.
    pub route_faults: AtomicI64,
    /// The last UI route (9.00 RVAs).
    pub route_last: Cell<[u32; ROUTE_SHOWN]>,
    /// Frames in `route_last`.
    pub route_last_count: Cell<u32>,
    /// The last walk got to the stride (tests).
    pub route_reached: AtomicI32,
    /// The tests' route.
    pub route_override: Cell<Option<RouteFn>>,
}

/// The queue editor: the order index aliases, this client's creates in flight, the counters (queue.h).
#[repr(C)]
pub struct Orders {
    /// The aliases (a ring: `alias_count` modulo its length).
    pub aliases: Cell<[QueueAlias; Q_ALIASES]>,
    /// Aliases recorded since the reset.
    pub alias_count: Cell<u32>,
    /// The controllable of each create in flight, at its sequence number modulo the length.
    pub pending_ctl: Cell<[u64; Q_PENDING]>,
    /// The sequence number of each create in flight.
    pub pending_seq: Cell<[u32; Q_PENDING]>,
    /// This client's captured creates (their sequence numbers).
    pub captured_creates: Cell<u32>,
    /// Creates applied per slot (index slot - 1).
    pub applied: Cell<[u32; PILOT_SLOTS]>,
    /// Queue calls captured.
    pub captured: AtomicI64,
    /// Queue events X4 ran.
    pub calls: AtomicI64,
    /// Indices an alias changed.
    pub mapped: AtomicI64,
    /// Creates X4 numbered otherwise than predicted.
    pub moved: AtomicI64,
    /// Creates numbered.
    pub creates: AtomicI64,
    /// Queue events skipped (gone or a slot ship).
    pub skipped: AtomicI64,
    /// The text arguments of the event being run (X4 reads them during the call).
    pub strings: Cell<[[u8; STRING_MAX + 1]; ARGS]>,
    /// The tests' stand-ins: X4's GetNumOrders, the ship slot k holds a post on.
    pub num_orders_test: Cell<Option<NumOrdersFn>>,
    /// The ship slot k's player holds a post on (tests).
    pub post_ship_test: Cell<Option<PostShipFn>>,
}

/// "-" in a zeroed text buffer (C's `= "-"`).
const fn dash() -> [c_char; AP_LAST] {
    let mut text = [0 as c_char; AP_LAST];
    text[0] = b'-' as c_char;
    text
}

/// The one instance (C's statics).
pub static STATE: State = State {
    stage_name: Cell::new(CText::of(c"off")),
    why: Cell::new(CText::of(c"-")),
    installed: Cell::new(0),
    restored: Cell::new(1),
    pins_checked: Cell::new(0),
    replaying: AtomicI32::new(0),
    stopped: Cell::new(0),
    muted: Cell::new(0),
    made: Cell::new(0),
    muted_calls: Cell::new(0),
    muted_creates: Cell::new(0),
    queue: Cell::new([Event::EMPTY; QUEUE]),
    queue_head: Cell::new(0),
    queue_count: Cell::new(0),
    ring: Cell::new([[Staged::EMPTY; RING]; PILOT_SLOTS]),
    refusals: Cell::new([Refusal::EMPTY; REFUSALS]),
    refusal_head: Cell::new(0),
    refusal_tail: Cell::new(0),
    frame_tick: Cell::new(0),
    frame_hash: Cell::new(0),
    results_hash: Cell::new(0),
    results_tick: Cell::new(0),
    frame_events: Cell::new(0),
    captured: AtomicI64::new(0),
    refused: AtomicI64::new(0),
    taken: AtomicI64::new(0),
    staged_count: AtomicI64::new(0),
    applied_native: AtomicI64::new(0),
    applied_lua: AtomicI64::new(0),
    stale: AtomicI64::new(0),
    passed: AtomicI64::new(0),
    scope_start: AtomicI64::new(0),
    scope_stop: AtomicI64::new(0),
    scope_refused: AtomicI64::new(0),
    scope_nested: AtomicI64::new(0),
    unavailable: AtomicI64::new(0),
    guard_refused: AtomicI64::new(0),
    target_passed: AtomicI64::new(0),
    lua_errors: AtomicI64::new(0),
    waits: AtomicI64::new(0),
    calls_applied: AtomicI64::new(0),
    travel_left: AtomicI64::new(0),
    ap_placed: AtomicI64::new(0),
    ap_rotated: AtomicI64::new(0),
    ap_unnamed: AtomicI64::new(0),
    ap_last: Cell::new(dash()),
    orders: Orders {
        aliases: Cell::new([QueueAlias::EMPTY; Q_ALIASES]),
        alias_count: Cell::new(0),
        pending_ctl: Cell::new([0; Q_PENDING]),
        pending_seq: Cell::new([0; Q_PENDING]),
        captured_creates: Cell::new(0),
        applied: Cell::new([0; PILOT_SLOTS]),
        captured: AtomicI64::new(0),
        calls: AtomicI64::new(0),
        mapped: AtomicI64::new(0),
        moved: AtomicI64::new(0),
        creates: AtomicI64::new(0),
        skipped: AtomicI64::new(0),
        strings: Cell::new([[0; STRING_MAX + 1]; ARGS]),
        num_orders_test: Cell::new(None),
        post_ship_test: Cell::new(None),
    },
    travel: Travel {
        act_rows: Cell::new([ActRow::EMPTY; ACT_ROWS]),
        act_head: Cell::new(0),
        menu_hold_test: Cell::new(None),
        setter_depth: Cell::new(0),
        activity_told: AtomicI64::new(0),
        activity_tell_test: Cell::new(None),
        defer: Cell::new(0),
        deferred: AtomicI64::new(0),
    },
    target: Target {
        ui: AtomicI64::new(0),
        ui_refused: AtomicI64::new(0),
        md: AtomicI64::new(0),
        route_faults: AtomicI64::new(0),
        route_last: Cell::new([0; ROUTE_SHOWN]),
        route_last_count: Cell::new(0),
        route_reached: AtomicI32::new(0),
        route_override: Cell::new(None),
    },
    calls: Calls {
        cine_last: Cell::new([0; 2]),
        cine_have: Cell::new([0; 2]),
        cine_calls: [const { AtomicI64::new(0) }; CINE_HOOKS],
        cine_repeats: AtomicI64::new(0),
        other_ship_refused: AtomicI64::new(0),
        other_ship_skipped: AtomicI64::new(0),
    },
    apply: Apply {
        vectors: Cell::new([Vector::EMPTY; ARGS]),
        strings: Cell::new([[0; STRING_MAX + 1]; ARGS]),
    },
    receipt: Receipt {
        target_swept: AtomicI64::new(0),
        target_trace: Cell::new([TargetTrace::EMPTY; TARGET_TRACES]),
        target_traced: Cell::new(0),
    },
    install: Install {
        page: Cell::new(None),
        patched: Cell::new([[0; 5]; HOOKS as usize]),
        site_patched: Cell::new([[0; 5]; SITES as usize]),
        arm_why: Cell::new(CText::of(c"-")),
        pin_why: Cell::new([0; 32]),
    },
};
