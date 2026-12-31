//! Layouts shared with the C tests and the claim codec, plus constants checked by the bridge.
use x4::{Address, Cell};

use super::super::hit_claims::Claim;

/// Entries addressed by runtime ID.
pub const TABLE: usize = 131_072;
/// Entries looked at from the home, plus those an entry has ever needed beyond them (`FAR`).
pub const PROBES: usize = 64;
/// Shooter buckets, reset on a tick change.
pub const ORDINALS: usize = 1024;
/// Age from which an entry whose shot is gone is reused before the younger ones.
pub const EVICT_TICKS: u64 = 1800;
/// Maximum unsent claims from this owner.
pub const QUEUE: usize = 256;
/// The text of a tick's hits: 41 bytes, then at most 47 for each of `STAGED_MAX`. Without room the tick has no receipt.
pub const RECEIPT_BYTES: usize = 20_480;
/// Maximum parent walk depth.
pub const DEPTH: usize = 16;
/// Maximum local evaluation range in metres before extending it by the ray.
pub const RANGE: f32 = 2000.0;
/// Spatial limit used for target validation.
pub const RADIUS_MM: i64 = 1_500_000;
/// A stable projectile key was assigned.
pub const KEYED: u32 = 1;
/// Beam geometry uses X4's own handling.
pub const BEAM: u32 = 2;
/// More than one hit is possible.
pub const PIERCE: u32 = 4;
/// Missing shooter or unreadable creation facts.
pub const UNMAPPED: u32 = 8;
/// Owner-local suppression of repeat claims.
pub const CLAIMED: u32 = 16;
/// The pilot input array capacity.
pub const PILOTS: u32 = 8;
/// Pilot input source carrying the claims section.
pub const WIRE: u32 = 2;

/// A C-owned projectile identity written on the simulation thread.
#[repr(C)]
pub struct Entry {
    /// Object whose header the cast read.
    pub object: Cell<Address>,
    /// Runtime ID guarding pointer reuse.
    pub runtime: Cell<u64>,
    /// Key shared with the other clients.
    pub key: Cell<u64>,
    /// Portable shooter identity.
    pub shooter: Cell<u64>,
    /// Tick of the first cast.
    pub tick: Cell<u64>,
    /// First-cast index for this shooter in that tick.
    pub ordinal: Cell<u32>,
    /// Classification and owner-local claim bits.
    pub flags: Cell<u32>,
    /// Present pilot slot containing the shooter, zero otherwise.
    pub shooter_slot: Cell<u32>,
}

/// Counter for one shooter within the current tick.
#[repr(C)]
pub struct Ordinal {
    /// Zero denotes an empty bucket.
    pub shooter: Cell<u64>,
    /// Next zero-based ordinal.
    pub count: Cell<u32>,
}

/// A pilot's displayed pose, in the same precision as prediction.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Pose {
    /// Translation in the zone.
    pub p: [f64; 3],
    /// Three local axes in the parent frame.
    pub r: [f64; 9],
}

/// Frame-thread cache of this client's slot ship, including negative lookups.
#[repr(C)]
pub struct Owner {
    /// Tick being evaluated.
    pub tick: Cell<u64>,
    /// Stored bank is valid.
    pub valid: Cell<i32>,
    /// Previous display pose available.
    pub moved: Cell<i32>,
    /// Owner's slot ship.
    pub own: Cell<Address>,
    /// Pose and motion bank in simulation coordinates.
    pub body: Cell<[f32; 24]>,
    /// The pose seen by this player.
    pub display: Cell<Pose>,
}

/// One local candidate waiting for the next available section budget.
#[repr(C)]
pub struct Candidate {
    /// Portable payload.
    pub claim: Cell<Claim>,
    /// Local object for diagnostics.
    pub bullet: Cell<Address>,
    /// Full observation tick before wire truncation.
    pub observe: Cell<u64>,
}

/// The private callback context for one resolution, reset for each projectile and target.
pub struct Context {
    /// Projectile accepted by the first world lookup.
    pub bullet: Cell<Address>,
    /// Target accepted by the second world lookup.
    pub target: Cell<Address>,
    /// Projectile's parent, compared with the target's parent.
    pub zone: Cell<Address>,
    /// Current resolution tick.
    pub tick: u64,
    /// Unit direction used for the local hit normal.
    pub forward: Cell<[f32; 3]>,
    /// Clock value sampled once for the resolution.
    pub now: f64,
}
