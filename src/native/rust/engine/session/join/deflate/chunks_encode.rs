//! One chunk: LZ77 with zlib's lazy step over its own window, cut into blocks; a chunk other than the last ends on an
//! empty stored block, the last one is aligned.
use super::bits_write::{reserve, write_align, write_bits};
use super::blocks_write::write_block;
use super::c_api::{Scratch, put_bytes};
use super::matches_find::Chains;
use super::types::{BLOCK_SYMS, CHAIN, GOOD, LAZY, MIN, Out};

/// The end of a non-last chunk's empty stored block: LEN 0 and NLEN.
const STORED_EMPTY: [u8; 4] = [0x00, 0x00, 0xff, 0xff];

/// `input` compressed into `out`, the stream's last chunk when `last`; false when memory ran out (C's gzd_chunk).
pub fn encode_chunk(input: &[u8], last: bool, out: &mut Out) -> bool {
    let mut scratch = Scratch::allocate();
    let mut ok = scratch.complete();
    if ok {
        ok = encode_symbols(input, last, out, &mut scratch);
    }
    if ok && !last {
        ok = reserve(out, 16);
        if ok {
            write_bits(out, 0, 3);
            write_align(out);
            put_bytes(out, &STORED_EMPTY);
        }
    }
    if ok && last {
        ok = reserve(out, 16);
        if ok {
            write_align(out);
        }
    }
    scratch.free();
    ok && out.failed == 0
}

/// The chunk's symbols, a block written at every BLOCK_SYMS and the rest at the end (the lazy step: a match held at
/// i-1 is taken unless the match at i is longer).
fn encode_symbols(input: &[u8], last: bool, out: &mut Out, scratch: &mut Scratch) -> bool {
    let (head, prev, literals, distances) = scratch.parts();
    let mut chains = Chains { head, prev };
    let n = input.len();
    let mut ok = true;
    let mut held = false;
    let mut symbols = 0;
    let mut held_length = 0u32;
    let mut held_distance = 0u32;
    let mut i = 0usize;
    let min = MIN as usize;
    let depth = if out.depth == 0 { CHAIN } else { out.depth };
    while ok && i < n {
        let mut length = 0;
        let mut distance = 0;
        if i + min <= n {
            if held && held_length >= LAZY {
                // long enough: no search at i
                chains.insert(input, i);
            } else {
                let chain = if held && held_length >= GOOD { depth / 4 } else { depth };
                let beat = if held && held_length >= MIN { held_length } else { MIN - 1 };
                (length, distance) = chains.find_match(input, i, chain, beat);
            }
        }
        if held && held_length >= MIN && length <= held_length {
            literals[symbols] = held_length as u16;
            distances[symbols] = held_distance as u16;
            symbols += 1;
            let end = i - 1 + held_length as usize;
            let mut k = i + 1;
            while k < end && k + min <= n {
                chains.insert(input, k);
                k += 1;
            }
            i = end;
            held = false;
        } else {
            if held {
                // i-1 a literal
                literals[symbols] = u16::from(input[i - 1]);
                distances[symbols] = 0;
                symbols += 1;
            }
            held = true;
            held_length = length;
            held_distance = distance;
            i += 1;
        }
        if symbols == BLOCK_SYMS {
            ok = write_block(out, &literals[..symbols], &distances[..symbols], false);
            symbols = 0;
        }
    }
    if ok && held {
        // the last byte (no match of four bytes starts there)
        literals[symbols] = u16::from(input[n - 1]);
        distances[symbols] = 0;
        symbols += 1;
        if symbols == BLOCK_SYMS {
            ok = write_block(out, &literals[..symbols], &distances[..symbols], false);
            symbols = 0;
        }
    }
    if ok && (symbols != 0 || last) {
        ok = write_block(out, &literals[..symbols], &distances[..symbols], last);
    }
    ok
}
