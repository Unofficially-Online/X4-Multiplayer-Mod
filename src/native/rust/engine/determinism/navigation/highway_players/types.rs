//! Highway players' limits, kinds and records (C: determinism/navigation/highway_players/types.h).
use x4::Address;

/// The gate stop asked for when a site changed under us.
pub const STOP_REASON: u32 = 237;
/// Parents walked up from an object to find its highway.
pub const DEPTH: u32 = 12;
/// Highways whose first player 2..N ship is recorded.
pub const RECORDS: usize = 16;
/// The site at which HighwayScene slot 684 asks who rides (the kept C table hwp_sites).
pub const SITE_IN_SCENE: u32 = 1;
/// X4's level of a highway from which on it has a scene.
pub const SCENE_LEVEL: i32 = 8;
/// The calls counted per kind (camera, ship, ID).
pub const KINDS: usize = 3;

/// What a site asks (the kept C table hwp_sites' `kind`).
pub mod kind {
    /// The camera anchor's controllable, through an out pointer.
    pub const CAMERA: u32 = 0;
    /// X4's player's ship, through an out pointer.
    pub const SHIP: u32 = 1;
    /// X4's player's runtime ID, returned.
    pub const ID: u32 = 2;
}

/// What a site's context register holds (the kept C table hwp_sites' `ctx`).
pub mod context {
    /// An object inside a highway (its scene, a booster).
    pub const OBJECT: u32 = 0;
    /// A movement controller: its owner is the object.
    pub const CONTROLLER: u32 = 1;
    /// A ship entering the highway (the highway in r9).
    pub const ADD: u32 = 2;
    /// A ship leaving the highway (the highway in r9).
    pub const REMOVE: u32 = 3;
    /// A ship's runtime ID (the ID kind).
    pub const ID: u32 = 4;
}

/// A highway's record of its first player 2..N ship (C's hwp_record): the ship's ID tells it still lives.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Record {
    /// The highway, NULL: a free entry.
    pub highway: Address,
    /// Its recorded player ship.
    pub ship: Address,
    /// The ship's runtime ID when recorded.
    pub id: u64,
}

impl Record {
    /// A free entry (C's memset).
    pub const ZERO: Record = Record { highway: Address::NULL, ship: Address::NULL, id: 0 };
}
