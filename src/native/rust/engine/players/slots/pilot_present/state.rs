//! What pilot present keeps (the umbrella's variables). Armed on the UI thread before tick 1; the scope, the
//! entries and the pass run on the frame thread (= the UI thread); the sound rules on any thread (counters
//! Interlocked); the restore at the session's stop from any thread. The parts still in C use these fields under
//! their C names through the shell.
use x4::{Address, AtomicI64, CText, Cell};

use super::c_api::{Functions, ListenerFn, PlanFn, SettingsHook, SoundMoveFn, VPL_BLOCK_MAX};

/// The bytes the fault text holds (C's pres_fault_text).
pub const FAULT_TEXT_BYTES: usize = 48;
/// The bytes the fault detail holds (C's pres_fault_detail).
pub const FAULT_DETAIL_BYTES: usize = 640;
/// The bytes the PILOT_PRESENT_DIFF text holds (C's pres_diff_text).
pub const DIFF_TEXT_BYTES: usize = 3584;
/// The bytes of X4's player kept for the scope (C's pres_player_saved).
pub const PLAYER_SAVED_BYTES: usize = 0x40;
/// The bytes of a call site's patch (a 5-byte call).
pub const SITE_BYTES: usize = 5;

/// X4's sound update in the scope (sound.h).
#[repr(C)]
pub struct Sound {
    /// Armed by gate.pilot_present_sound (UI thread).
    pub on: Cell<i32>,
    /// The sound update's VBI entry is ours (the lifecycle part).
    pub installed: Cell<i32>,
    /// X4's update (pres_use_image), or a test's.
    pub original: Cell<Option<SoundMoveFn>>,
    /// X4's listener function U::Player (player, 0), or a test's.
    pub listener: Cell<Option<ListenerFn>>,
}

/// Arming (UI thread) and the frame thread's lifecycle.
#[repr(C)]
pub struct Lifecycle {
    /// Armed by gate.pilot_present.
    pub armed: Cell<i32>,
    /// Presenting now (the pass starts and stops it).
    pub active: Cell<i32>,
    /// Paused around the probe's frame (gate.pilot_present_pause, pilot_aim).
    pub paused: Cell<i32>,
    /// The UI controller's VBI entry is ours.
    pub ui_installed: Cell<i32>,
    /// The camera's refill call site is ours.
    pub refill_installed: Cell<i32>,
    /// The frame pick's call site is ours.
    pub pick_installed: Cell<i32>,
    /// Pins checked: 0 not yet, 1 matched, -1 failed.
    pub pins_checked: Cell<i32>,
    /// The HUD's anchor moves too (1), or camera and UI only (0).
    pub hud: Cell<i32>,
    /// The UI anchor was moved by this module (anchor part).
    pub anchor_moved: Cell<i32>,
    /// Everything is back (1 at the start; the restore sets it).
    pub restored: Cell<i32>,
    /// This client's own slot (1..N; the pass writes it).
    pub slot: Cell<u32>,
    /// The lifecycle stage for the status row ("off" at the start).
    pub stage: Cell<CText>,
    /// Why presenting stopped or was refused ("-" at the start).
    pub why: Cell<CText>,
    /// The SIM region a refused write was found in ("-" at the start).
    pub refused_region: Cell<CText>,
    /// The tick presenting started at.
    pub started_tick: Cell<u64>,
    /// A walking slot shows no controlled ship in the scope (walk_hud switch).
    pub walk_hud: Cell<i32>,
    /// player_settings' per-slot hook: 1 at the end of the enter, 0 at the start of the leave.
    pub settings_hook: Cell<Option<SettingsHook>>,
}

/// What the scope's enter keeps for its leave (frame thread; LIFO).
#[repr(C)]
pub struct Saves {
    /// The room's attention before the enter.
    pub room_attention: Cell<i32>,
    /// The room's published attention in the render bank before the enter.
    pub room_view_attention: Cell<i32>,
    /// The other view bank's cache entry, when the frame thread reads that one (pilot_eye's peye_enter_main).
    pub main_at: Cell<Address>,
    /// The player's published parent in the other view bank before the enter.
    pub main_parent: Cell<Address>,
    /// The room's published attention in the other view bank before the enter.
    pub main_attention: Cell<i32>,
    /// The image's SIM and DEVICE regions before the enter.
    pub block: Cell<[u8; VPL_BLOCK_MAX]>,
    /// X4's player's SIM fields before the enter.
    pub player: Cell<[u8; PLAYER_SAVED_BYTES]>,
    /// The universe's local camera seen at the enter.
    pub camera: Cell<Address>,
    /// X4's player's parent before the enter.
    pub parent: Cell<Address>,
    /// X4's player's published view-cache parent before the enter.
    pub view_parent: Cell<Address>,
    /// The render bank's cache entry of X4's player.
    pub view_at: Cell<Address>,
    /// X4's player's controlled-object vector (begin, end, capacity) before the enter.
    pub vector: Cell<[Address; 3]>,
    /// X4's player's control position before the enter.
    pub position: Cell<i32>,
    /// The soft target was set in the scope.
    pub target_set: Cell<i32>,
    /// This client's own soft target (kept between scopes).
    pub local_target: Cell<u64>,
}

/// The UI's game plan, cockpit or first person (game_plan part).
#[repr(C)]
pub struct Plan {
    /// X4's two handlers: [0] sits, [1] on foot (tests replace them).
    pub handlers: Cell<[Option<PlanFn>; 2]>,
    /// 0 not set up, 1 usable, -1 left to X4 (pins or a fault).
    pub state: Cell<i32>,
    /// The byte before this module's first change (put back at the stop; -1 none).
    pub first: Cell<i32>,
    /// How often the plan was told again since presenting started.
    pub kicked: Cell<u32>,
    /// The tick of the later telling.
    pub kick_due_tick: Cell<u64>,
}

/// The module's counters (C's volatile LONG64 pres_* counts).
#[repr(C)]
pub struct Counts {
    /// Soft targets set in a scope.
    pub targets: AtomicI64,
    /// Scopes of a walking slot.
    pub walk_scopes: AtomicI64,
    /// Scopes in which slot k's cover was not slot 1's.
    pub covers: AtomicI64,
    /// Game plan changes.
    pub plan_changes: AtomicI64,
    /// Faults in the plan handlers.
    pub plan_faults: AtomicI64,
    /// Plan bytes that could not be read.
    pub plan_unreadable: AtomicI64,
    /// Plan tellings again.
    pub plan_kicks: AtomicI64,
    /// Scopes opened.
    pub scopes: AtomicI64,
    /// UI moves in a scope.
    pub ui: AtomicI64,
    /// Renders in a scope.
    pub render: AtomicI64,
    /// Local scopes (pilot_stock, md_fullscreen).
    pub local: AtomicI64,
    /// View-bank refills in a scope.
    pub refills: AtomicI64,
    /// Frame picks in a scope.
    pub picks: AtomicI64,
    /// Click picks in a scope.
    pub clicks: AtomicI64,
    /// Clicks of a walking player in an open menu, kept from the chair behind it.
    pub menu_clicks: AtomicI64,
    /// SIM writes made in a scope and discarded.
    pub refused: AtomicI64,
    /// Player SIM field writes made in a scope and discarded.
    pub refused_player: AtomicI64,
    /// Faults in a scope.
    pub faults: AtomicI64,
    /// Entries that ran X4's own path (no scope).
    pub skipped: AtomicI64,
    /// UI anchor moves.
    pub anchor_moves: AtomicI64,
    /// Calls of this client's own that moved the thread's simulation RNG word (put back).
    pub rng_moved: AtomicI64,
}

/// The module's state (the umbrella's variables; the parts' own variables stay with their parts).
#[repr(C, align(16))]
pub struct State {
    /// X4's sound update in the scope.
    pub sound: Sound,
    /// X4's functions the scope and the entries call (pres_use_image), or a test's.
    pub functions: Cell<Functions>,
    /// Arming and the lifecycle.
    pub lifecycle: Lifecycle,
    /// What the enter keeps for the leave.
    pub saves: Saves,
    /// The PILOT_PRESENT_DIFF text is ready to take.
    pub diff_ready: Cell<i32>,
    /// The PILOT_PRESENT_DIFF text (gate.pilot_present_diff takes it once).
    pub diff_text: Cell<[core::ffi::c_char; DIFF_TEXT_BYTES]>,
    /// A fault in a scope: "entry_fault:rva".
    pub fault_text: Cell<[core::ffi::c_char; FAULT_TEXT_BYTES]>,
    /// A fault in a scope: registers, exception information and the frame chain.
    pub fault_detail: Cell<[core::ffi::c_char; FAULT_DETAIL_BYTES]>,
    /// The UI's game plan.
    pub plan: Plan,
    /// The refill call site's patch bytes.
    pub site_patched: Cell<[u8; SITE_BYTES]>,
    /// The pick call site's patch bytes.
    pub pick_patched: Cell<[u8; SITE_BYTES]>,
    /// The ship X4's GetPlayerOccupiedShipID answered in the last scope.
    pub asked_ship: Cell<u64>,
    /// The ship X4's GetPlayerControlledShipID answered in the last scope.
    pub asked_controlled: Cell<u64>,
    /// The zone X4's GetPlayerZoneID answered in the last scope.
    pub asked_zone: Cell<u64>,
    /// The counters.
    pub counts: Counts,
}

/// A zeroed counter.
const fn zero() -> AtomicI64 {
    AtomicI64::new(0)
}

/// The one state.
pub static STATE: State = State {
    sound: Sound {
        on: Cell::new(0),
        installed: Cell::new(0),
        original: Cell::new(None),
        listener: Cell::new(None),
    },
    functions: Cell::new(Functions::NONE),
    lifecycle: Lifecycle {
        armed: Cell::new(0),
        active: Cell::new(0),
        paused: Cell::new(0),
        ui_installed: Cell::new(0),
        refill_installed: Cell::new(0),
        pick_installed: Cell::new(0),
        pins_checked: Cell::new(0),
        hud: Cell::new(0),
        anchor_moved: Cell::new(0),
        restored: Cell::new(1),
        slot: Cell::new(0),
        stage: Cell::new(CText::of(c"off")),
        why: Cell::new(CText::of(c"-")),
        refused_region: Cell::new(CText::of(c"-")),
        started_tick: Cell::new(0),
        walk_hud: Cell::new(0),
        settings_hook: Cell::new(None),
    },
    saves: Saves {
        room_attention: Cell::new(0),
        room_view_attention: Cell::new(0),
        main_at: Cell::new(Address::NULL),
        main_parent: Cell::new(Address::NULL),
        main_attention: Cell::new(0),
        block: Cell::new([0; VPL_BLOCK_MAX]),
        player: Cell::new([0; PLAYER_SAVED_BYTES]),
        camera: Cell::new(Address::NULL),
        parent: Cell::new(Address::NULL),
        view_parent: Cell::new(Address::NULL),
        view_at: Cell::new(Address::NULL),
        vector: Cell::new([Address::NULL; 3]),
        position: Cell::new(0),
        target_set: Cell::new(0),
        local_target: Cell::new(0),
    },
    diff_ready: Cell::new(0),
    diff_text: Cell::new([0; DIFF_TEXT_BYTES]),
    fault_text: Cell::new([0; FAULT_TEXT_BYTES]),
    fault_detail: Cell::new([0; FAULT_DETAIL_BYTES]),
    plan: Plan {
        handlers: Cell::new([None; 2]),
        state: Cell::new(0),
        first: Cell::new(-1),
        kicked: Cell::new(0),
        kick_due_tick: Cell::new(0),
    },
    site_patched: Cell::new([0; SITE_BYTES]),
    pick_patched: Cell::new([0; SITE_BYTES]),
    asked_ship: Cell::new(0),
    asked_controlled: Cell::new(0),
    asked_zone: Cell::new(0),
    counts: Counts {
        targets: zero(),
        walk_scopes: zero(),
        covers: zero(),
        plan_changes: zero(),
        plan_faults: zero(),
        plan_unreadable: zero(),
        plan_kicks: zero(),
        scopes: zero(),
        ui: zero(),
        render: zero(),
        local: zero(),
        refills: zero(),
        picks: zero(),
        clicks: zero(),
        menu_clicks: zero(),
        refused: zero(),
        refused_player: zero(),
        faults: zero(),
        skipped: zero(),
        anchor_moves: zero(),
        rng_moved: zero(),
    },
};
