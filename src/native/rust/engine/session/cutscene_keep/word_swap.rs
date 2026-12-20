//! Atomic 8-byte compare-and-swap at `CutsceneManager::destroy`'s map-clear site (C's `ckeep_swap`).
use x4::{Address, patch};

/// Atomically swap the 8 bytes at `site` from `expected` to `value` with writable protection and icache flush.
pub fn swap(site: Address, expected: u64, value: u64) -> bool {
    if site.is_null() {
        return false;
    }
    patch::swap_code::<u64>(site, expected, value)
}
