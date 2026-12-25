//! The join pctl line's sizes.

/// The controller words the line carries (C's PJOIN_PCTL_WORDS, pilot_join's table of offsets).
pub const WORDS: usize = 114;
/// Bytes of "v1|<16 hex>|" before the words.
pub const HEAD_CHARS: usize = 3 + 16 + 1;
/// Characters of a whole line (C's 3 + 16 + 1 + 16 * PJOIN_PCTL_WORDS).
pub const LINE_CHARS: usize = HEAD_CHARS + 16 * WORDS;
/// Bytes of the received line's copy and of the Lua state method's buffer (C's 64 + 16 * PJOIN_PCTL_WORDS).
pub const TEXT_BYTES: usize = 64 + 16 * WORDS;
/// The least capacity the saver writes into (C's 32 + 16 * PJOIN_PCTL_WORDS).
pub const STATE_CAPACITY_MIN: usize = 32 + 16 * WORDS;
