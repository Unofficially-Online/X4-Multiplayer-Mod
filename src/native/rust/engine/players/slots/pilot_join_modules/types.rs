//! The records handled directly in Rust. The enclosing m5 and its opaque neighbour records stay in C.
use x4::Address;

use crate::determinism::physics::hit_claims;
pub use crate::determinism::physics::hit_claims::{CONSUMED_CAP, RING as HIT_RING_SIZE, STAGED_MAX};

/// Version with pending starts, player 1's two windows for another vehicle, whether they fly a spacesuit, the name of
/// the order a create of the queue made, and who fell out of the game before.
pub const VERSION: u32 = 7;
/// Players in the tables, indexed from zero.
pub const SLOTS: usize = 8;
/// Maximum leased guns per player.
pub const GUNS: usize = 16;
/// Bytes of the two held-key banks.
pub const HELD_BYTES: usize = 2 * 512;
/// Slot one's ordinary seated state.
pub const SEATED: u32 = 0;
/// Slot one walking.
pub const WALKING: u32 = 2;
/// Slot 1 in the pilot's seat of a docked ship (pilot_foot's PFOOT_DOCKED).
pub const DOCKED: u32 = 3;
/// Slot one seated at another post.
pub const AT_POST: u32 = 4;
/// The last supported pending start.
pub const START_TRAVEL: u32 = 3;
/// Post name bytes before the terminator.
pub const POST_MAX: usize = 40;
/// UI replay entries per slot.
pub const UI_RING_SIZE: usize = 64;
/// Payload capacity of one UI replay entry.
pub const SECTION_MAX: usize = 236;
/// Bytes before the claims in an hr entry, including four zero bytes after the count.
pub const HIT_HEADER: usize = 16;
/// Bytes per staged claim, including the two padding spans of the embedded claim.
pub const HIT_BYTES: usize = size_of::<hit_claims::Staged>();
/// One ring row at its full capacity.
pub const HIT_ROW: usize = STAGED_MAX * HIT_BYTES;

/// The lease on the wire (pjoin_fire_tx). Object and controller addresses never travel.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Lease {
    /// Whether the slot holds a lease.
    pub leased: u32,
    /// Guns in use.
    pub count: u32,
    /// Empty group indicator.
    pub empty: u32,
    /// Active group index.
    pub group: i32,
    /// Gun identities.
    pub runtime: [u64; GUNS],
    /// Last trigger values.
    pub flag: [u8; GUNS],
    /// Guns whose controller belongs to the simulation.
    pub foreign: [u8; GUNS],
}

/// A gun after lookup on the joining client (pfire_gun).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Gun {
    /// The joining client's gun.
    pub object: Address,
    /// Its verified controller.
    pub controller: Address,
    /// The session's gun ID.
    pub runtime: u64,
    /// Last trigger value.
    pub flag: u8,
    /// Always clear for accepted leases.
    pub foreign: u8,
    /// C clears the entire slot before binding its guns.
    pub pad: [u8; 6],
}

impl Gun {
    /// A cleared lease entry.
    pub const ZERO: Self = Self {
        object: Address::NULL,
        controller: Address::NULL,
        runtime: 0,
        flag: 0,
        foreign: 0,
        pad: [0; 6],
    };
}

/// A local slot (pfire_slot). Its count precedes the lease flag, unlike the wire record.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FireSlot {
    /// Guns in use.
    pub count: u32,
    /// Lease flag.
    pub leased: u32,
    /// Empty group indicator.
    pub empty: u32,
    /// Active group index.
    pub group: i32,
    /// The guns with their local addresses.
    pub guns: [Gun; GUNS],
}

impl FireSlot {
    /// The state before the first lease check.
    pub const ZERO: Self = Self { count: 0, leased: 0, empty: 0, group: 0, guns: [Gun::ZERO; GUNS] };
}

/// A staged UI replay section (uirep_staged), transmitted whole.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UiEntry {
    /// Apply tick.
    pub tick: u64,
    /// Nonzero for an occupied entry.
    pub present: u32,
    /// Bytes used in the payload.
    pub length: u32,
    /// The section, including any unused bytes.
    pub bytes: [u8; SECTION_MAX],
    /// Tail padding also carried by the wire.
    pub pad: [u8; 4],
}

impl UiEntry {
    /// The empty entry after reset.
    pub const ZERO: Self = Self { tick: 0, present: 0, length: 0, bytes: [0; SECTION_MAX], pad: [0; 4] };
}
