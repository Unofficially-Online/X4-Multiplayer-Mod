//! What the C unit sees of deflate while C code still reads it (tools/dev/rust_shell.py), and what deflate takes
//! from C: the C heap (the output buffer is C's, its caller frees it; the chunk's work arrays as C allocates them)
//! and the code-length order table tests share. The thread pool and the gzip frame are the kept C part
//! (deflate/c_kept.h).
use x4::Address;
use x4::c::*;

use super::state::STATE;
use super::types::{BLOCK_SYMS, CHAIN, GOOD, HASH_BITS, LAZY, MAX, MIN, NICE, Out, THREADS_MAX, WINDOW};
use super::{chunks_encode, crc_compute};

/// A chunk's work arrays, from the C heap in C's order (hash heads and links zeroed; the two symbol arrays).
pub struct Scratch {
    /// The chain heads (C's head, 1 << HASH_BITS words, calloc).
    head: *mut u32,
    /// The chain links (C's prev, WINDOW words, calloc).
    prev: *mut u32,
    /// The symbols' literal or length (C's sl, malloc).
    literals: *mut u16,
    /// The symbols' distance, 0 for a literal (C's sd, malloc).
    distances: *mut u16,
}

impl Scratch {
    /// The four arrays allocated (each NULL when its allocation failed).
    pub fn allocate() -> Self {
        let head = words_zeroed_c(1 << HASH_BITS);
        let prev = words_zeroed_c(WINDOW);
        let literals = halves_c(BLOCK_SYMS);
        let distances = halves_c(BLOCK_SYMS);
        Self { head, prev, literals, distances }
    }

    /// All four arrays were allocated.
    pub fn complete(&self) -> bool {
        !self.head.is_null() && !self.prev.is_null() && !self.literals.is_null() && !self.distances.is_null()
    }

    /// The four arrays: heads, links, literals, distances.
    pub fn parts(&mut self) -> (&mut [u32], &mut [u32], &mut [u16], &mut [u16]) {
        (
            slice_mut(self.head, 1 << HASH_BITS),
            slice_mut(self.prev, WINDOW),
            slice_mut(self.literals, BLOCK_SYMS),
            slice_mut(self.distances, BLOCK_SYMS),
        )
    }

    /// The four arrays given back to the C heap (C's free, NULL too).
    pub fn free(self) {
        free_c(self.head.cast());
        free_c(self.prev.cast());
        free_c(self.literals.cast());
        free_c(self.distances.cast());
    }
}

/// `bytes` at the end of `out`'s data; the caller reserved room (C's memcpy at data + size, size += n).
pub fn put_bytes(out: &mut Out, bytes: &[u8]) {
    let end = out.size + bytes.len();
    slice_mut(out.data.as_c(), out.cap)[out.size..end].copy_from_slice(bytes);
    out.size = end;
}

/// `out`'s data grown to `cap` bytes (C's realloc); false when the C heap refused (the data stays).
pub fn buffer_grow(out: &mut Out, cap: usize) -> bool {
    let grown = realloc_c(out.data, cap);
    if grown.is_null() {
        return false;
    }
    out.data = grown;
    out.cap = cap;
    true
}

/// The code-length code's order (C's gzd_cl_order[k], the table the tests' reader shares).
pub fn code_length_order(k: usize) -> usize {
    usize::from(code_length_order_c(k as c_uint))
}

x4::c_api! {
    module "session/join/deflate" prefix x4gzd;
    state {
        gzd_chunk_bytes: usize = STATE.chunk_bytes;
    }
    functions {
        fn gzd_chunk(input: *const u8, n: usize, last: c_int, o: &mut Out) -> c_int =
            flag(chunks_encode::encode_chunk(slice(input, n), is(last), o));
        fn gzd_crc_init() = crc_compute::compute_table();
        fn gzd_crc(crc: u32, p: *const u8, n: usize) -> u32 = crc_compute::compute_crc(crc, slice(p, n));
    }
    imports {
        fn realloc_c(data: Address, size: usize) -> Address = "realloc(data, size)";
        fn words_zeroed_c(count: usize) -> *mut u32 = "calloc(count, 4)";
        fn halves_c(count: usize) -> *mut u16 = "malloc(count * 2u)";
        fn free_c(p: *mut void) = "free(p)";
        fn code_length_order_c(k: c_uint) -> u8 = "gzd_cl_order[k]";
    }
    constants {
        GZD_WINDOW = WINDOW;
        GZD_HASH_BITS = HASH_BITS;
        GZD_CHAIN = CHAIN;
        GZD_NICE = NICE;
        GZD_LAZY = LAZY;
        GZD_GOOD = GOOD;
        GZD_MIN = MIN;
        GZD_MAX = MAX;
        GZD_BLOCK_SYMS = BLOCK_SYMS;
        GZD_THREADS_MAX = THREADS_MAX;
    }
    layouts {
        type gzd_out = Out {
            data: data, size: size, cap: cap, bits: bits, nbits: nbits, failed: failed, depth: depth, pad: pad
        };
    }
    c_includes {
        "session/join/deflate/c_kept.h";
    }
}
