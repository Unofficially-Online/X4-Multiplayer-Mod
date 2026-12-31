//! The sum behind a package that goes from one PC of a running game to the others and is read in the same steps: a
//! sector's or a ship's state (session/own_snap). A join's package keeps its SHA-256, one over each of its hundred
//! sections, one over the text of those and one over all: for a ship of some kilobytes that is most of the work, at its
//! teller and at each hearer. Here one sum over all bytes finds a damaged package; it does not stop a forger, and need
//! not: `package_write.h` (session/join/join) puts it behind such a package and `package_read.h` asks for it. Four words
//! are taken in at a time; each step can be turned back, so that one changed word always gives another sum, and any other
//! damage all but one time in 2^128.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::events::count;
use super::less;

/// Packages this PC made with such a sum,
static MADE: AtomicU64 = AtomicU64::new(0);
/// and those it read whole, another PC's or its own.
static HELD: AtomicU64 = AtomicU64::new(0);

/// The bytes of a sum.
pub(crate) const SUM_BYTES: usize = 16;

/// The bytes taken in at once.
const BLOCK: usize = 32;

/// What the four words begin with: they are not alike, so that words that change places give another sum.
const FIRST: [u64; 4] =
    [0x243f_6a88_85a3_08d3, 0x1319_8a2e_0370_7344, 0xa409_3822_299f_31d0, 0x082e_fa98_ec4e_6c89];

/// An odd number, so that a product with it can be turned back.
const ODD: u64 = 0x9e37_79b9_7f4a_7c15;

/// Stir `x`; each has its own result.
const fn stir(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Take the bytes of one block into `words`.
#[inline]
fn take(words: &mut [u64; 4], block: &[u8; BLOCK]) {
    for (word, bytes) in words.iter_mut().zip(block.as_chunks::<8>().0) {
        *word = (*word ^ u64::from_le_bytes(*bytes)).wrapping_mul(ODD).rotate_left(29);
    }
}

/// The sum of `data`.
pub(crate) fn sum(data: &[u8]) -> [u8; SUM_BYTES] {
    let mut words = FIRST;
    let (blocks, rest) = data.as_chunks::<BLOCK>();
    blocks.iter().for_each(|block| take(&mut words, block));
    let mut last = [0u8; BLOCK];
    last[..rest.len()].copy_from_slice(rest);
    take(&mut words, &last);
    let length = data.len() as u64;
    let one = words.iter().fold(stir(length ^ FIRST[0]), |all, word| stir(all ^ word));
    let two =
        words.iter().rev().fold(stir(length ^ FIRST[3]), |all, word| stir(all ^ word).wrapping_add(ODD));
    let mut out = [0u8; SUM_BYTES];
    out[..8].copy_from_slice(&one.to_le_bytes());
    out[8..].copy_from_slice(&two.to_le_bytes());
    out
}

/// The sum for a package that is being made; counted.
pub(crate) fn made(data: &[u8]) -> [u8; SUM_BYTES] {
    count(&MADE);
    sum(data)
}

/// Whether `own` is the sum of `data`, a package that is being read; counted when it is.
pub(crate) fn holds(data: &[u8], own: &[u8]) -> bool {
    let is_whole = sum(data) == own;
    if is_whole {
        count(&HELD);
    }
    is_whole
}

/// Another session begins.
pub(super) fn forget() {
    MADE.store(0, Relaxed);
    HELD.store(0, Relaxed);
}

/// Add this file's counters to `less`'s row: each PC's own.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ls_sums_made", MADE.load(Relaxed)).u64("sown_ls_sums_read", HELD.load(Relaxed));
}

/// What C asks (session/join/join: package_write.h, package_read.h).
mod to_c {
    use x4::c::{slice, slice_mut};

    use super::SUM_BYTES;

    x4::c_api_function! { [] x4sown one_sum_on() -> i32 = i32::from(super::less::has_quick_sums()) }
    x4::c_api_function! { [] x4sown one_sum_made(data: *const u8, length: usize, out: *mut u8) =
    slice_mut(out, SUM_BYTES).copy_from_slice(&super::made(slice(data, length))) }
    x4::c_api_function! { [] x4sown one_sum_holds(data: *const u8, length: usize, own: *const u8) -> i32 =
    i32::from(super::holds(slice(data, length), slice(own, SUM_BYTES))) }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::sum;

    /// Bytes that look like nothing.
    fn bytes(count: usize) -> Vec<u8> {
        (0..count).map(|i| (super::stir(i as u64 + 1) >> 13) as u8).collect()
    }

    /// One changed bit anywhere is found, in both halves of the sum, whatever the length is.
    #[test]
    fn a_changed_byte_is_found() {
        for count in [1, 7, 8, 31, 32, 33, 64, 200] {
            let mut own = bytes(count);
            let whole = sum(&own);
            for at in 0..count {
                for bit in 0..8 {
                    own[at] ^= 1 << bit;
                    let other = sum(&own);
                    assert!(other[..8] != whole[..8] && other[8..] != whole[8..], "{count} {at} {bit}");
                    own[at] ^= 1 << bit;
                }
            }
            assert_eq!(sum(&own), whole);
        }
    }

    /// A package cut short, one with zeros behind it and one whose parts changed places are found.
    #[test]
    fn a_package_of_another_shape_is_found() {
        let own = bytes(320);
        let whole = sum(&own);
        assert!((0..own.len()).all(|end| sum(&own[..end]) != whole));
        let mut longer = own.clone();
        for _ in 0..70 {
            longer.push(0);
            assert_ne!(sum(&longer), whole);
        }
        assert_ne!(sum(&[0; 32]), sum(&[0; 64]));
        assert_ne!(sum(&[]), sum(&[0]));
        for (a, b) in (0..40).flat_map(|a| (0..a).map(move |b| (a, b))) {
            let mut other = own.clone();
            (0..8).for_each(|i| other.swap(a * 8 + i, b * 8 + i));
            assert_ne!(sum(&other), whole, "words {a} and {b}");
        }
    }
}
