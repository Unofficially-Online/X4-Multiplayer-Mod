//! The slots' numbers the Rust parts use (C's names in pilot_slots/types.h; c_api.rs checks them against C).

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const PLAYER_SLOTS: u32 = 8;
/// The steps that build P_k whose runtime IDs a joiner replays: construct (take-2), seat and body
/// connect (take-1) (C's PJOIN_STEPS).
pub const STEPS: u32 = 3;
/// Runtime IDs of one step at most (C's PJOIN_TOOK_MAX).
pub const TOOK_MAX: usize = 32;
/// The construction's step: P_k from X4's factory at take-2 (C's PJOIN_CONSTRUCT).
pub const STEP_CONSTRUCT: u32 = 0;
/// The seat's step: slot k seated at take-1 (C's PJOIN_SEAT).
pub const STEP_SEAT: u32 = 1;
/// Slots of the PlayerController vtable (PSLOT_VT_SLOTS): the getters' counters of the status row.
pub const VT_SLOTS: u32 = 71;
/// The UI listeners of one flight control event class noted at most (PHUD_LISTENERS).
pub const HUD_LISTENERS: u32 = 8;
/// The HUD's last deliveries kept (PHUD_RECENT).
pub const HUD_RECENT: u32 = 4;
/// The longest name of a control post (PSLOT_POST_NAME_MAX).
pub const POST_NAME_MAX: usize = 40;
/// Controllers kept per slot after their ships died (PSLOT_RETIRED).
pub const RETIRED: u32 = 8;
/// The thunks' ring of callers outside the scope (PSLOT_CALLER_RING; a power of two).
pub const CALLER_RING: u32 = 1024;
/// The callers' table: (slot, caller) pairs counted at most (PSLOT_CALLER_TABLE).
pub const CALLER_TABLE: u32 = 256;
