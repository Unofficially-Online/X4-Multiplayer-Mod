//! The reload branch's two 8-byte words as 9.00 has them (C's UIRH_ORIGINAL_900, UIRH_PATCHED_900 in
//! ui_reload_hold/types.h); `branch_swap` answers the running build's.

/// X4's bytes at the branch: `74 0e | e8 d8 34 0b 00 | c6` (je 9fe771; call ab1c40; mov byte ...).
pub const ORIGINAL_900: u64 = 0xc600_0b34_d8e8_0e74;
/// Ours: `eb 0e` (jmp 9fe771) in place of the je, the rest as X4's.
pub const PATCHED_900: u64 = 0xc600_0b34_d8e8_0eeb;
