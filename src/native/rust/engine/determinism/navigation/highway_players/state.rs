//! What Highway players keeps. The arming (kept C, UI thread) sets `armed` and `installed`; the uninstall clears
//! `installed` first. The records under `lock` (any thread that runs a rule); the counters interlocked.
use x4::sync::SrwLock;
use x4::{Address, AtomicI32, AtomicI64, AtomicU32, Cell, Flag};

use super::c_api::{Functions, NO_FUNCTIONS, SlotShipFn};
use super::types::{KINDS, RECORDS, Record};

/// The arming, the records, the counters, X4's functions (C's highway_players.h statics; the page, the patched
/// bytes and the why texts stay C: c_shared.h, c_kept.h).
#[repr(C, align(16))]
pub struct State {
    /// The arming succeeded (kept C).
    pub armed: Flag,
    /// The sites are ours; the rules answer X4's when clear (kept C install and uninstall).
    pub installed: Flag,
    /// The highways' recorded players (under `lock`; the install clears them).
    pub records: Cell<[Record; RECORDS]>,
    /// Exclusive to add or remove a record, shared to read them.
    pub lock: SrwLock,
    /// Calls per kind (camera, ship, ID).
    pub calls: [AtomicI64; KINDS],
    /// Out answers replaced by the highway's player.
    pub follow: AtomicI64,
    /// Slot ships answered as the player at an add or a remove.
    pub players: AtomicI64,
    /// IDs answered as the player's.
    pub ids: AtomicI64,
    /// Records made.
    pub recorded: AtomicI64,
    /// Records released at a remove.
    pub released: AtomicI64,
    /// Adds refused: the table was full.
    pub full: AtomicI64,
    /// Context calls whose object is in no highway.
    pub no_highway: AtomicI64,
    /// Number of camera answers that differ from the selected rider.
    pub camera_local: AtomicI64,
    /// Bit per site that observed a local answer.
    pub local_mask: AtomicI32,
    /// Most recent divergent camera site.
    pub last_local_site: AtomicI32,
    /// Tick of the last divergent camera answer.
    pub last_local_tick: AtomicI64,
    /// Highway ID, local ID and simulation rider ID at the last such site.
    pub last_local_ids: [Cell<u64>; 3],
    /// Stale records replaced.
    pub stale: AtomicI64,
    /// Adds beside X4's player or another slot's recorded one (or the table full).
    pub shared: AtomicI64,
    /// Takes of a ship's controls on a highway.
    pub takes: AtomicI64,
    /// Ships taken out of the scene's traffic for a take.
    pub freed: AtomicI64,
    /// Ships still in the scene behind a take.
    pub left: AtomicI64,
    /// The slot whose take of `taking_ship` is under way (UI thread), 0 none.
    pub taking: AtomicU32,
    /// That ship.
    pub taking_ship: Cell<Address>,
    /// X4's functions and the highway vtable (filled by the kept C pins), or a test's.
    pub functions: Cell<Functions>,
    /// A test's stand-in for the seated slot ship (None: pilot_slots' table).
    pub slot_ship: Cell<SlotShipFn>,
}

/// The one state.
pub static STATE: State = State {
    armed: Flag::new(false),
    installed: Flag::new(false),
    records: Cell::new([Record::ZERO; RECORDS]),
    lock: SrwLock::new(),
    calls: [const { AtomicI64::new(0) }; KINDS],
    follow: AtomicI64::new(0),
    players: AtomicI64::new(0),
    ids: AtomicI64::new(0),
    recorded: AtomicI64::new(0),
    released: AtomicI64::new(0),
    full: AtomicI64::new(0),
    no_highway: AtomicI64::new(0),
    camera_local: AtomicI64::new(0),
    local_mask: AtomicI32::new(0),
    last_local_site: AtomicI32::new(-1),
    last_local_tick: AtomicI64::new(-1),
    last_local_ids: [const { Cell::new(0) }; 3],
    stale: AtomicI64::new(0),
    shared: AtomicI64::new(0),
    takes: AtomicI64::new(0),
    freed: AtomicI64::new(0),
    left: AtomicI64::new(0),
    taking: AtomicU32::new(0),
    taking_ship: Cell::new(Address::NULL),
    functions: Cell::new(NO_FUNCTIONS),
    slot_ship: Cell::new(None),
};
