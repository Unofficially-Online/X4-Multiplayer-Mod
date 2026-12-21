//! Pilot death's numbers the Rust parts use (C's names in pilot_death's parts and pilot_inputs; c_api.rs
//! checks them against C), and the records of its state.
use core::ffi::{c_int, c_uint};

use x4::Address;

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const PLAYER_SLOTS: u32 = 8;
/// A window's last tick (pilot_inputs' PILOT_TICK_MAX): a longer respawn delay is armed as one past it.
pub const TICK_MAX: u32 = 8_388_607;
/// X4's scan posts forwarded in a slot's scope (PVEHK_SCAN_POSTS): the status row's count.
pub const SCAN_POSTS: u32 = 5;
/// The wares of one suit list (PSUIT_WARES).
pub const SUIT_WARES: usize = 32;
/// The longest ware or macro id of a suit list (PSUIT_ID).
pub const SUIT_ID: usize = 64;
/// The suit wares' text's buffer (`char text[PSUIT_WARES * (PSUIT_ID + 12)]`).
pub const SUIT_TEXT_BYTES: usize = SUIT_WARES * (SUIT_ID + 12);
/// The status method's buffer (`char out[8192]`).
pub const STATUS_BYTES: usize = 8192;

/// A living player can leave a suit or change ships.
pub const ALIVE: u32 = 0;
/// A dead player is waiting for the respawn delay to expire.
pub const DEAD: u32 = 1;
/// The mission script is building the new ship.
pub const CREATING: u32 = 2;

/// One slot's death state (C's pdeath_slot): written by the pass, and by the probe's calls for suit, ship and
/// range (both on X4's UI thread).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DeathSlot {
    /// PDEATH_ALIVE, _DEAD or _CREATING.
    pub state: c_uint,
    /// Deaths counted.
    pub deaths: c_uint,
    /// New ships counted.
    pub respawns: c_uint,
    /// The tick of the last death.
    pub dead_tick: u64,
    /// The tick of the new ship's step.
    pub create_tick: u64,
    /// The tick of the seat's step.
    pub seat_tick: u64,
    /// A ship's runtime id (C's `ship`).
    pub ship: u64,
    /// The tick of the suit's step.
    pub suit_tick: u64,
    /// The suit's runtime id (MD's answer).
    pub suit: u64,
    /// In its suit after a death.
    pub in_suit: c_int,
    /// The ship went while the slot was off its seat.
    pub lost: c_int,
    /// Such losses counted (an asset's loss, not a death).
    pub losses: c_uint,
    /// Through the airlock: 1 leaving (the suit asked for), 2 in its suit.
    pub out: c_uint,
    /// ...the ship it left.
    pub home: u64,
    /// Unused since X4's dock handlers run.
    pub ask: c_uint,
    /// `range` holds a distance.
    pub ranged: c_uint,
    /// In its suit: the probe's distance to the home ship.
    pub range: f64,
    /// In its suit: its last dock key or dock request, given to X4's handler.
    pub dock_tick: u64,
    /// X4 asked to put its player into a ship.
    pub arrive: c_uint,
    /// ...this room, or none.
    pub arrive_room: Address,
    /// Deaths it lived on from in its spacesuit where it died (the suit rule's stay bit).
    pub stays: c_uint,
    /// Out in its suit, its ship destroyed: the home cleared (no ship to return to).
    pub gone: c_uint,
    /// Scheduled suit death or /respawn tick (0: none), agreed across every client.
    pub suit_die_tick: u64,
    /// Skip spacesuit stay on this death: go straight to replacement ship respawn.
    pub no_stay: c_uint,
    /// X4 kill method for a scheduled suit death (15: suffocated; 0: default).
    pub suit_die_method: c_uint,
    /// 1: /respawn (prompt create_tick = tick); 0: normal respawn delay.
    pub suit_die_fast: c_uint,
}

impl DeathSlot {
    /// A slot with no record (C's zero).
    pub const ZERO: Self = Self {
        state: ALIVE,
        deaths: 0,
        respawns: 0,
        dead_tick: 0,
        create_tick: 0,
        seat_tick: 0,
        ship: 0,
        suit_tick: 0,
        suit: 0,
        in_suit: 0,
        lost: 0,
        losses: 0,
        out: 0,
        home: 0,
        ask: 0,
        ranged: 0,
        range: 0.0,
        dock_tick: 0,
        arrive: 0,
        arrive_room: Address::NULL,
        stays: 0,
        gone: 0,
        suit_die_tick: 0,
        no_stay: 0,
        suit_die_method: 0,
        suit_die_fast: 0,
    };
}

/// The last kill of a slot's ship as X4's KillEvent named it (C's pdeath_cause_t; the chat's death lines).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CauseRecord {
    /// The tick of the note.
    pub tick: u64,
    /// The ship the kill was of.
    pub ship: u64,
    /// The killer, as X4's event named it.
    pub killer: u64,
    /// X4's kill method.
    pub method: c_uint,
    /// Kills noted for the slot's ship.
    pub count: c_uint,
}

impl CauseRecord {
    /// No kill noted (C's zero).
    pub const ZERO: Self = Self { tick: 0, ship: 0, killer: 0, method: 0, count: 0 };
}
