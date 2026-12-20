//! The module's numbers: modes, the floor and the table sizes.

/// Mode 0: off; mode 1 (any other value below MODE_ALL): skip in-between frames for holo maps whose camera is
/// not a map menu's (mode 0: X4 prepares every holo map in every frame).
pub const MODE_OFF: u32 = 0;
/// Mode 2: skip in-between frames for every holo map.
pub const MODE_ALL: u32 = 2;
/// The arm row's flags: the mode in the low two bits.
pub const MODE_MASK: u32 = 3;
/// Each holo map is prepared at least this often (ms), whatever the steps do.
pub const FLOOR_MS: i64 = 50;
/// Default HUD holo-map step stride (2 = 30 Hz HUD radar @ 60 Hz steps; fullscreen map stays stride 1).
pub const DEFAULT_HUD_STRIDE: u64 = 2;
/// Maximum accepted `X4MP_HOLO_HUD_STRIDE` value.
pub const MAX_HUD_STRIDE: u64 = 16;
/// Holo maps tracked at once (the HUD has two or three; a menu adds one).
pub const MAPS: usize = 8;
/// Behaviour kinds counted apart (by their vtable's 9.00 RVA).
pub const KINDS: usize = 4;
