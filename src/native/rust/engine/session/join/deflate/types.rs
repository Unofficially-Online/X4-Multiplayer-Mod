//! The writer's limits and its output record.
use x4::Address;

/// Bytes of a chunk's window (C's GZD_WINDOW).
pub const WINDOW: usize = 32768;
/// Bits of the hash of four bytes (C's GZD_HASH_BITS).
pub const HASH_BITS: u32 = 16;
/// Chain positions tried at most; a quarter after a held match of GOOD (C's GZD_CHAIN).
pub const CHAIN: u32 = 64;
/// A match this long ends the search (C's GZD_NICE).
pub const NICE: u32 = 128;
/// A held match this long is taken without a search at the next position (C's GZD_LAZY).
pub const LAZY: u32 = 16;
/// A held match this long shortens the next search (C's GZD_GOOD).
pub const GOOD: u32 = 8;
/// The shortest match (C's GZD_MIN).
pub const MIN: u32 = 4;
/// The longest match (C's GZD_MAX).
pub const MAX: u32 = 258;
/// Symbols of one block (C's GZD_BLOCK_SYMS).
pub const BLOCK_SYMS: usize = 32768;
/// Worker threads at most (C's GZD_THREADS_MAX; the pool is kept C).
pub const THREADS_MAX: u32 = 16;
/// The bytes of a chunk at the start (C's gzd_chunk_bytes initial value; tests make it small).
pub const CHUNK_BYTES: usize = 4 << 20;

/// A growing output buffer and its bit writer (C's gzd_out; its data malloc'd, the caller frees it).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Out {
    /// The bytes (C's realloc'd buffer).
    pub data: Address,
    /// Bytes written.
    pub size: usize,
    /// Bytes the buffer holds.
    pub cap: usize,
    /// Bits not yet written, least significant first.
    pub bits: u64,
    /// How many of them.
    pub nbits: u32,
    /// 1 once a reserve failed (sticky).
    pub failed: i32,
    /// Chain positions tried at most, set before the first chunk; 0: CHAIN.
    pub depth: u32,
    /// Not used: the record's size as C has it.
    pub pad: u32,
}
x4::plain_struct!(Out { data, size, cap, bits, nbits, failed, depth, pad });
