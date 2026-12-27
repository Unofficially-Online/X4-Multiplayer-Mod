//! Pilot start's own constants and the records it shares with pilot_slots (pstart_slot) and X4 (the PosRot).

/// Ticks into the start window before a foot start runs: the walking hook is live by then (PSTART_LAG).
pub const LAG_TICKS: u64 = 2;
/// The longest post name pilot_slots keeps (PSLOT_POST_NAME_MAX).
pub const POST_NAME_MAX: usize = 40;
/// The largest size of a saved coordinate the Lua method accepts.
pub const POSITION_LIMIT: f64 = 100000.0;
/// The largest component of the saved forward axis the Lua method accepts.
pub const AXIS_LIMIT: f64 = 1.0;
/// A player's activity "travel" (ui_replay's UIREP_ACTIVITY_TRAVEL).
pub const ACTIVITY_TRAVEL: i32 = 1;
/// pdeath_slot.out of a slot out in its suit (pilot_death's "2 in its suit").
pub const OUT_IN_SUIT: u32 = 2;

x4::c_enum! {
    /// What a pending start is (pilot_slots' PSTART_* kinds).
    pub StartKind: u32 {
        /// No start pending.
        NONE = 0,
        /// On foot in the saved room, at the saved place (and post).
        FOOT = 1,
        /// Out in its suit, with the saved ship as home.
        SUIT = 2,
        /// At its helm in travel mode: nothing but the kind.
        TRAVEL = 3,
    }
}

/// A pending start of a continued session's slot (C: pilot_slots' pstart_slot).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Start {
    /// What the start is.
    pub kind: StartKind,
    /// C's padding after the kind.
    pub pad: u32,
    /// The saved ID of the room (foot) or of the ship the suit left (suit; 0 none).
    pub id: u64,
    /// x, y, z in the room, then the x and z of the forward axis.
    pub place: [f32; 5],
    /// The post's name aboard the ship there, NUL-ended ("" none).
    pub post: [u8; POST_NAME_MAX + 1],
    /// C's tail padding.
    pub tail: [u8; 3],
}

impl Start {
    /// An empty start of `kind` (C's `{kind, 0, {0}, {0}}`).
    pub const fn of(kind: StartKind) -> Self {
        Self { kind, pad: 0, id: 0, place: [0.0; 5], post: [0; POST_NAME_MAX + 1], tail: [0; 3] }
    }
}

/// X4's PosRot: the position, then the rows right, up, forward (16 floats, 16-byte aligned as C's local).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default)]
pub struct PosRot(pub [f32; 16]);
