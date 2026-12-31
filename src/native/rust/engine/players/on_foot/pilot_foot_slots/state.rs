//! What foot slots keep. Armed on the UI thread before the first tick; the pass, stand-ups, sit-downs, the walking
//! update and the receipt on the frame thread in or around slot scopes; counters interlocked; the status row from any
//! thread. pfslot_armed and pfslot_why stay C (c_shared.h): modules before this one read them.
use x4::{AtomicI64, CText, Cell, Flag};

use super::c_api::{ChairFunctions, DockTestFn, Functions, OwnerTestFn, ShipDockedTestFn};
use super::types::{CHAIR_DOMAIN, ChairSlot, FootSlot, LAST_SLOT};

/// The slots' entries: index = slot number (0 and 1 unused).
pub const ENTRIES: usize = LAST_SLOT as usize + 1;

/// The module's state.
#[repr(C, align(16))]
pub struct State {
    /// X4's functions the module calls (set at arming from the image; C tests set fakes).
    pub functions: Cell<Functions>,
    /// Per slot: its walk (the frame thread, in or around slot k's scope).
    pub slots: [FootSlot; ENTRIES],
    /// Failed (stop reason 185 through pilot_foot's pfoot_failed).
    pub failed: Flag,
    /// Pins: 0 not checked, 1 matched, -1 failed (the kept C check writes it).
    pub pins_checked: Cell<i32>,
    /// The re-pointed walking update call is ours.
    pub hook_installed: Flag,
    /// The call site's five bytes as our install wrote them (the pass compares X4's with them).
    pub site_patched: Cell<[u8; 5]>,
    /// The tick of the last walking update X4 called.
    pub update_tick: Cell<u64>,
    /// "off", "armed", "early", "live", "walking", "released", "hook_left" or "failed".
    pub stage: Cell<CText>,
    /// X4's calls of the re-pointed update.
    pub hook_calls: AtomicI64,
    /// Passes that updated the walkers because X4 skipped the call.
    pub late: AtomicI64,
    /// The docked menu's Get Up claims of clients 2..N (pilot_foot_guard counts them).
    pub getups_claimed: AtomicI64,
    /// Walking updates skipped because the walker's ship was dying.
    pub dying_skips: AtomicI64,
    /// Walking updates with the input bank reset before the window.
    pub early: AtomicI64,
    /// Stock controllers released after undocking, before a slot takes the seat.
    pub giveback_drops: AtomicI64,
    /// Takes after an undocking.
    pub dock_takes: AtomicI64,
    /// Sit-downs at a docked ship.
    pub dock_sits: AtomicI64,
    /// Get-ups from a docked seat.
    pub dock_getups: AtomicI64,
    /// Ships found docked by a container above them (stored in a carrier).
    pub dock_inside: AtomicI64,
    /// Left-over dock connections and docking controllers without a docking bay above.
    pub dock_leftovers: AtomicI64,
    /// Seat changes into another ship of the slot's faction.
    pub reseats: AtomicI64,
    /// Sit-downs refused in a foreign ship.
    pub foreign: AtomicI64,
    /// Seats taken in a ship that carries the slot's own.
    pub carrier_seats: AtomicI64,
    /// Sit-downs at a secondary post.
    pub post_sits: AtomicI64,
    /// Get-ups from a secondary post.
    pub post_getups: AtomicI64,
    /// Sit-downs at a post of another ship of the slot's faction.
    pub aboard_sits: AtomicI64,
    /// Stand-ups whose base pose came from the slot's own seat.
    pub seeded: AtomicI64,
    /// Placing stand-ups that kept the base pose (no target, anchor or function).
    pub unseeded: AtomicI64,
    /// Seated controllers set to identity at a stand-up (the stopgap).
    pub settled: AtomicI64,
    /// GET_UP keys while walking (nothing, as X4's own).
    pub walk_keys: AtomicI64,
    /// Seat clicks.
    pub seat_clicks: AtomicI64,
    /// native_gate_pfslot_seed armed.
    pub seed_on: Flag,
    /// native_gate_pfslot_settle armed.
    pub settle_on: Flag,
    /// Tests: an answer in place of the ship's docked question.
    pub ship_docked_test: Cell<Option<ShipDockedTestFn>>,
    /// Tests: a dock in place of X4's dock answer.
    pub dock_test: Cell<Option<DockTestFn>>,
    /// Tests: 1 when one faction owns both ships.
    pub owner_test: Cell<Option<OwnerTestFn>>,
    /// Test substitute for the pilot position, zero reads the image.
    pub pilot_position_test: Cell<i32>,
    /// The pilot chair's X4 functions (set at its arming; C tests set fakes).
    pub chair_functions: Cell<ChairFunctions>,
    /// Per slot: its chair (the frame thread, in slot k's scope).
    pub chairs: [ChairSlot; ENTRIES],
    /// The chair armed.
    pub chair_armed: Flag,
    /// The chair's pins: 0 not checked, 1 matched, -1 failed.
    pub chair_pins_checked: Cell<i32>,
    /// A joiner's rebuilt seats post nothing (pilot_join sets it around them).
    pub chair_hold: Flag,
    /// FNV-1a over every chair post (tick, slot, target, config, instant).
    pub chair_digest: Cell<u64>,
    /// The chair's "off", "live" or "failed".
    pub chair_stage: Cell<CText>,
    /// The chair's first failure, "-" none.
    pub chair_why: Cell<CText>,
}

/// The one state.
pub static STATE: State = State {
    functions: Cell::new(Functions::NONE),
    slots: [const { FootSlot::new() }; ENTRIES],
    failed: Flag::new(false),
    pins_checked: Cell::new(0),
    hook_installed: Flag::new(false),
    site_patched: Cell::new([0; 5]),
    update_tick: Cell::new(0),
    stage: Cell::new(CText::of(c"off")),
    hook_calls: AtomicI64::new(0),
    late: AtomicI64::new(0),
    getups_claimed: AtomicI64::new(0),
    dying_skips: AtomicI64::new(0),
    early: AtomicI64::new(0),
    giveback_drops: AtomicI64::new(0),
    dock_takes: AtomicI64::new(0),
    dock_sits: AtomicI64::new(0),
    dock_getups: AtomicI64::new(0),
    dock_inside: AtomicI64::new(0),
    dock_leftovers: AtomicI64::new(0),
    reseats: AtomicI64::new(0),
    foreign: AtomicI64::new(0),
    carrier_seats: AtomicI64::new(0),
    post_sits: AtomicI64::new(0),
    post_getups: AtomicI64::new(0),
    aboard_sits: AtomicI64::new(0),
    seeded: AtomicI64::new(0),
    unseeded: AtomicI64::new(0),
    settled: AtomicI64::new(0),
    walk_keys: AtomicI64::new(0),
    seat_clicks: AtomicI64::new(0),
    seed_on: Flag::new(false),
    settle_on: Flag::new(false),
    ship_docked_test: Cell::new(None),
    dock_test: Cell::new(None),
    owner_test: Cell::new(None),
    pilot_position_test: Cell::new(0),
    chair_functions: Cell::new(ChairFunctions::NONE),
    chairs: [const { ChairSlot::new() }; ENTRIES],
    chair_armed: Flag::new(false),
    chair_pins_checked: Cell::new(0),
    chair_hold: Flag::new(false),
    chair_digest: Cell::new(CHAIR_DOMAIN),
    chair_stage: Cell::new(CText::of(c"off")),
    chair_why: Cell::new(CText::of(c"-")),
};

/// Slot k's walk.
pub fn slot(k: u32) -> &'static FootSlot {
    &STATE.slots[k as usize]
}

/// Slot k's chair.
pub fn chair(k: u32) -> &'static ChairSlot {
    &STATE.chairs[k as usize]
}

/// A counter's value as the status reads it.
pub fn n(counter: &AtomicI64) -> i64 {
    counter.load(x4::Ordering::Relaxed)
}

/// C's InterlockedIncrement64 of a counter.
pub fn bump(counter: &AtomicI64) {
    counter.fetch_add(1, x4::Ordering::SeqCst);
}
