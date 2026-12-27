//! Packed AutoIDMap fields for orders and accounts. The table is held under its own critical section.

/// Pointers to the allocated banks.
pub const BANKS: u32 = 8;
/// Maximum capacity of a single bank. The final bank has one fewer usable slot.
pub const BANK_SLOTS: u32 = 0x8000;
/// Bank storage on the pinned build.
pub const BANK_BYTES: usize = 0x55560;
/// Generation assigned to each unused slot of a bank with a live one: a handle of generation zero names nothing, so
/// handle one remains the empty account while the first account is gone. A bank without a live slot begins at zero.
pub const GENERATION: u32 = 1;
/// Insert count since the last reset.
pub const INSERTS: usize = 0x38;
/// Entries in use.
pub const LIVE: usize = 0x40;
/// Available entries.
pub const FREE: usize = 0x44;
/// High-water mark for live entries.
pub const PEAK: usize = 0x48;
/// The allocator's generation counter.
pub const MAP_GENERATION: usize = 0x4c;
/// One-based head of the free list.
pub const HEAD: usize = 0x50;
/// One-based tail of the free list.
pub const TAIL: usize = 0x54;
/// Start of the bank pointer array.
pub const BANK_ARRAY: usize = 0x58;
/// Stride for each group of three handles.
pub const GROUP_BYTES: usize = 0x20;
/// Two packed generation words per group.
pub const GROUP_GENERATIONS: usize = 0x18;
/// The three usage nibbles share a word with the last generation.
pub const GROUP_FLAGS: usize = 0x1c;
/// Generation bits begin after the packed slot number.
pub const SLOT_BITS: u32 = 18;
