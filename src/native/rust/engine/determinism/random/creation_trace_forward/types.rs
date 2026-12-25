//! The generator signature, slot and stack walk limits.
use x4::c::c_uint;

/// The first thunk slot of the creation calls (C's CREATION_THUNK_FIRST): Generate's.
pub const THUNK_FIRST: u32 = 3072;
/// StationGenerator::Generate thunk slot (C's CREATION_THUNK_STATION).
pub const THUNK_STATION: u32 = 3136;
/// StationGenerator::ApplyLoadout thunk slot (C's CREATION_THUNK_STATION_LOADOUT).
pub const THUNK_STATION_LOADOUT: u32 = 3200;
/// GodProductionEntry::Spawn thunk slot (C's CREATION_THUNK_GOD_PROD).
pub const THUNK_GOD_PROD: u32 = 3264;
/// GodStationEntry::Spawn thunk slot (C's CREATION_THUNK_GOD_STATION).
pub const THUNK_GOD_STATION: u32 = 3392;

/// The frames the Generate hook walks for its spawn chain (C's `void *frames[16]`).
pub const CHAIN_FRAMES: usize = 16;
/// The image frames above the call site kept in the spawn scope (C's spawn.chain[4]).
pub const CHAIN_KEPT: u32 = 4;
/// Words of our room for C's spawn_rng_scope (C's 96 bytes; the record is the neighbour's, its layout unknown
/// here).
pub const SPAWN_SCOPE_WORDS: usize = 32;

/// X4's ShipGenerator::Generate (C's creation_generate_fn): ten arguments, the ship's handle.
pub type GenerateFn = extern "C" fn(usize, usize, usize, usize, u8, usize, usize, c_uint, u8, u8) -> usize;
/// X4's StationGenerator::Generate (C's creation_station_generate_fn): ten arguments, arg 8 = RNG state.
pub type StationGenerateFn =
    extern "C" fn(usize, usize, usize, usize, usize, usize, usize, usize, usize, c_uint) -> usize;
/// X4's StationGenerator::ApplyLoadout (C's creation_station_loadout_fn): five arguments, arg 5 = RNG state.
pub type StationLoadoutFn = extern "C" fn(usize, usize, usize, usize, usize) -> usize;
