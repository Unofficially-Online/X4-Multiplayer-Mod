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
/// Default HUD holo-map step stride (2 = 30 Hz HUD radar @ 60 Hz steps).
pub const DEFAULT_HUD_STRIDE: u64 = 2;
/// Maximum accepted `X4MP_HOLO_HUD_STRIDE` / `X4MP_HOLO_MAP_STRIDE` value.
pub const MAX_HUD_STRIDE: u64 = 16;
/// `X4MP_HOLO_MAP_STRIDE=0`: legacy behavior (mode 1 keeps every map draw via `map_kept`, mode 2 uses stride 1).
pub const MAP_STRIDE_LEGACY: u64 = 0;
/// `X4MP_HOLO_MAP_STRIDE=auto` (default): adaptive map holo-map stride (2 normally, 3 under load, >= 20 Hz floor).
pub const MAP_STRIDE_AUTO: u64 = u64::MAX;
/// Base adaptive map holo-map step stride (2 = 30 Hz map refresh @ 60 Hz steps, cutting `k1` CPU in half).
pub const DEFAULT_MAP_STRIDE: u64 = 2;
/// Heavy-load adaptive map holo-map step stride (3 = 20 Hz @ 60 Hz steps, bounded by `FLOOR_MS`).
pub const HEAVY_MAP_STRIDE: u64 = 3;
/// Step interval threshold in microseconds corresponding to < 55 Hz (`1_000_000 / 55`).
pub const SLOW_STEP_US: u64 = 18_182;
/// Map draw cost threshold (us) to escalate to `HEAVY_MAP_STRIDE` when sim rate is below 55 Hz.
pub const HEAVY_DRAW_WITH_SLOW_STEP_US: u64 = 1_000;
/// Map draw cost threshold (us) to escalate to `HEAVY_MAP_STRIDE` even before sim rate drops.
pub const HEAVY_DRAW_ALWAYS_US: u64 = 3_000;
/// Upper bound on single-step interval (us) accepted by the tick-rate EWMA (ignores pauses/loading).
pub const MAX_STEP_SAMPLE_US: u64 = 250_000;
/// Holo maps tracked at once (the HUD has two or three; a menu adds one).
pub const MAPS: usize = 8;
/// Behaviour kinds counted apart (by their vtable's 9.00 RVA).
pub const KINDS: usize = 4;
