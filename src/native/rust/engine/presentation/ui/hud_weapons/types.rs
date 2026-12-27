//! Our own numbers: the call sites, the pins, the walk's depth, the player slots.

/// The redirected calls in the UI's five weapon readers (C: HUDW_SITES).
pub const SITES: usize = 9;
/// The pinned blocks (C: HUDW_PIN_COUNT).
pub const PIN_COUNT: usize = 5;
/// Parents followed up from the player to its occupied ship (C: HUDW_DEPTH, ours).
pub const SHIP_DEPTH: u32 = 16;
/// The player slots (pilot_slots' PILOT_SLOTS).
pub const PLAYER_SLOTS: u32 = 8;
/// The answer counters: primary and secondary (C: hudw_answered).
pub const TESTS: usize = 2;
/// The per-slot answer counters, slot 0 for a slot out of range (C: hudw_slots).
pub const SLOT_COUNTERS: usize = PLAYER_SLOTS as usize + 1;
