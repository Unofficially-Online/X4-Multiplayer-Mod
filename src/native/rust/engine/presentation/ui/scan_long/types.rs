//! The module's numbers and its slot record: the full-power window, the start of "no charge", the slots, the
//! status text's sizes and the constants of the duration's draw (our own hash, not X4's).

/// Seconds at full power before a charge is lost (C: SCL_FULL; X4's constant_lrs_full_seconds, checked equal
/// at arming); a release decides full for this plus the input delay.
pub const FULL_SECONDS: f64 = 0.2;
/// The start while no charge runs or after it was lost, as X4 keeps its own (C's -1.0).
pub const NO_START: f64 = -1.0;
/// Above this a start counts as running (C's `start > -0.9999`).
pub const NO_START_ABOVE: f64 = -0.9999;
/// Where the object behind LRS_DEFAULTS keeps the scanner macro of a ship that carries none.
pub const DEFAULT_SCANNER_OFFSET: usize = 0x18f0;
/// Where a scanner's defaults keep the charge's sound.
pub const CHARGE_SOUND_OFFSET: usize = 0x140;
/// The player slots (pilot_slots' PILOT_SLOTS).
pub const PLAYER_SLOTS: u32 = 8;
/// The room one slot's text in the status row stays inside (C: 48).
pub const SLOT_TEXT_BYTES: usize = 48;
/// Bytes of the status row's slots text (C: PILOT_SLOTS * 48 + 2).
pub const SLOTS_TEXT_BYTES: usize = PLAYER_SLOTS as usize * SLOT_TEXT_BYTES + 2;

/// The draw's start value (FNV-1a's 64-bit offset basis).
pub const DRAW_BASIS: u64 = 14695981039346656037;
/// The draw's per-byte multiplier (FNV-1a's 64-bit prime).
pub const DRAW_PRIME: u64 = 1099511628211;
/// The draw's first finishing multiplier (a 64-bit mixer's).
pub const DRAW_MIX_A: u64 = 18397679294719823053;
/// The draw's second finishing multiplier.
pub const DRAW_MIX_B: u64 = 14181476777654086739;
/// The bits of the draw that pick the duration (24 of them).
pub const DRAW_BITS: u32 = 24;
/// Where those bits start.
pub const DRAW_SHIFT: u32 = 40;

/// One slot's charge (C's scl_slot_t; the tests read it by name).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Slot {
    /// A charge runs (1) or not (0).
    pub charging: u8,
    /// The secondary trigger was down at the slot's last step (1) or not (0).
    pub held: u8,
    /// The press's capture time in game seconds; NO_START once the charge was lost.
    pub start: f64,
    /// The charge's drawn duration in seconds.
    pub duration: f32,
}

impl Slot {
    /// A slot with no charge (C's memset to 0).
    pub const EMPTY: Self = Self { charging: 0, held: 0, start: 0.0, duration: 0.0 };
}
