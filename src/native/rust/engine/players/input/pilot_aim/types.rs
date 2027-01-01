//! Pilot aim's own numbers and records: the fold's domain, the edges, the paths an aim takes, the records the
//! tests and pilot_aim_present share with C (the lock of a leased gun, the track's last sample, an edge row).
use x4::Address;
use x4::c::Opaque;

/// pilot_slots' PILOT_SLOTS: the slots a session has at most (compared with C).
pub const SLOTS: usize = 8;
/// pilot_fire's PFIRE_GUNS: a slot's leased guns at most (compared with C).
pub const GUNS: usize = 16;
/// The vtable entries we take (PAIM_ENTRIES: the kept C table's length).
pub const ENTRIES: usize = 9;
/// The fold's domain word "PAIM_RCP" (PAIM_FOLD_DOMAIN).
pub const FOLD_DOMAIN: u64 = 0x5041_494d_5f52_4350;
/// A cone test nearer than this to the cone's edge is kept with its inputs (PAIM_EDGE).
pub const EDGE: f32 = 0.003;
/// The status row's last few edges (PAIM_EDGES).
pub const EDGES: usize = 6;
/// X4's term added to each squared length before the root (PAIM_EPSILON, at 0x7e8953).
pub const EPSILON: f32 = 1e-27;
/// Slot 34 says locked when the aim locked at this tick or the one before (PAIM_LOCK_FRESH).
pub const LOCK_FRESH: u64 = 2;
/// X4's +0xac without a target: the root of FLT_MAX (PAIM_DOT_FAR).
pub const DOT_FAR: f32 = 1.844_674_3e19;
/// The status text's buffer (lua_pilot_aim_status's `out[3072]`): with all its lists full the row has about 2,300 bytes.
pub const STATUS_TEXT_BYTES: usize = 3072;

/// pilot_stock's PAIM_STEER_MANUAL: the record's manual aim bit (compared with C).
pub const STEER_MANUAL: u8 = 2;
/// pilot_stock's PAIM_STEER_ASSIST: the record's aim assist bit (compared with C).
pub const STEER_ASSIST: u8 = 4;

/// The paths an aim takes, folded with it (C's PAIM_PATH_* values).
pub mod path {
    /// X4's own aim (no record, no target, not finite).
    pub const REST: u32 = 0;
    /// The aim assist's lock without manual aim.
    pub const LOCK: u32 = 1;
    /// A manual point inside the cone: the lock.
    pub const CONE_HIT: u32 = 2;
    /// A manual point outside the cone with the assist on.
    pub const CONE_MISS: u32 = 3;
    /// A manual point.
    pub const POINT: u32 = 4;
}

/// One leased gun's last aim for slot 34 (C: paim_lock_state).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LockState {
    /// The controller that aimed.
    pub controller: Opaque,
    /// The tick of that aim.
    pub tick: u64,
    /// 1 when that aim locked.
    pub locked: u8,
    /// C's tail padding.
    pub pad: [u8; 7],
}

impl LockState {
    /// All zero (a static's initial value, paim_arm's memset).
    pub const ZERO: Self = Self { controller: Opaque::NULL, tick: 0, locked: 0, pad: [0; 7] };
}

/// The track's last sample (C: paim_track_state).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TrackState {
    /// The capture tick (stats.issued); 0 none.
    pub tick: u64,
    /// The slot sampled.
    pub slot: u32,
    /// C's padding before the pointers.
    pub pad: u32,
    /// The slot's target then.
    pub target: Opaque,
    /// The player's zone then.
    pub zone: Opaque,
    /// The slot's ship then.
    pub ship: Opaque,
    /// The ship's position in the zone.
    pub own: [f32; 3],
    /// The target's position in the zone.
    pub at: [f32; 3],
}

impl TrackState {
    /// All zero (a static's initial value).
    pub const ZERO: Self = Self {
        tick: 0,
        slot: 0,
        pad: 0,
        target: Opaque::NULL,
        zone: Opaque::NULL,
        ship: Opaque::NULL,
        own: [0.0; 3],
        at: [0.0; 3],
    };
}

/// One cone test near the cone's edge (C: paim_edge_row).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EdgeRow {
    /// The tick.
    pub tick: u64,
    /// The slot.
    pub slot: u32,
    /// The gun's index in the slot's lease.
    pub gun: u32,
    /// The cosine minus the cone.
    pub off: f32,
    /// The origin P_k (the slot's player).
    pub origin: [f32; 3],
    /// The target's aim point.
    pub at: [f32; 3],
    /// C's tail padding.
    pub pad: u32,
}

impl EdgeRow {
    /// All zero (a static's initial value).
    pub const ZERO: Self =
        Self { tick: 0, slot: 0, gun: 0, off: 0.0, origin: [0.0; 3], at: [0.0; 3], pad: 0 };
}

/// One call of the aim (Mindless slot 21) as X4 makes it: its thirteen arguments.
#[derive(Clone, Copy)]
pub struct AimCall {
    /// The controller (this).
    pub controller: Address,
    /// The first aim point out (16 bytes).
    pub first: Address,
    /// The second aim point out (16 bytes).
    pub second: Address,
    /// The frame asked in.
    pub space: Address,
    /// The weapon X4 passes (may be NULL).
    pub weapon: Address,
    /// The transform X4 passes.
    pub transform: Address,
    /// X4's a7.
    pub a7: f32,
    /// X4's a8.
    pub a8: f32,
    /// X4's a9.
    pub a9: u8,
    /// X4's a10 (the lead's evasion: our lock passes 0 as X4's player does).
    pub a10: u8,
    /// X4's a11.
    pub a11: u8,
    /// X4's a12 (U::Weapon's +0x1f50 answer).
    pub a12: u8,
    /// X4's a13.
    pub a13: u8,
}
