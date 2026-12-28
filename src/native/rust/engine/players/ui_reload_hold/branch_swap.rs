//! The branch's word swapped by one compare-and-swap (C's uirh_swap).
use x4::data::universe;
use x4::{image, patch};

use super::state::STATE;
use super::types::{ORIGINAL_900, PATCHED_900};

/// Where the call's rel32 sits in the word.
const REL_AT: usize = 3;
/// The end of the call (its rel32 counts from there), as a 9.00 RVA.
const CALL_END: u32 = universe::proposed::site::FRAME_UPDATE_RELOAD_BRANCH.rva + 7;

/// The word with the running build's distance to the same function in the call (C's uirh_word).
fn here(word: u64) -> u64 {
    let mut bytes = word.to_le_bytes();
    let rel900 = i32::from_le_bytes(core::array::from_fn(|i| bytes[REL_AT + i]));
    let target = CALL_END.wrapping_add_signed(rel900);
    let rel = (image::rva(target) as i64 - image::rva(CALL_END) as i64) as i32;
    bytes[REL_AT..REL_AT + 4].copy_from_slice(&rel.to_le_bytes());
    u64::from_le_bytes(bytes)
}

/// X4's word at the branch in the running build (UIRH_ORIGINAL).
pub fn original() -> u64 {
    here(ORIGINAL_900)
}

/// Ours there (UIRH_PATCHED).
pub fn patched() -> u64 {
    here(PATCHED_900)
}

/// The 8 bytes at the site from `expected` to `value` (patch::swap_code: writable, one compare-and-swap, flushed):
/// false without a site, when the protection change is refused, or when the word did not hold `expected`.
pub fn swap(expected: u64, value: u64) -> bool {
    let site = STATE.site.get();
    if site.is_null() {
        return false;
    }
    patch::swap_code::<u64>(site, expected, value)
}
