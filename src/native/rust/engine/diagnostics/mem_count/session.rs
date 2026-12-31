//! Session-only owners and workers join the C ledger, even when allocated or started entirely in Rust.
use x4::c::CellStruct;
use x4::crt::CBlock;
use x4::mem::Plain;
use x4::thread::{self, Entry, Handle};
use x4::{Address, Cell, GrowCells, OwnCells, OwnTable, RunTable};

use super::c_api;

/// A transparent, non-null virtual allocation. C clears its static Option to NULL at the final release.
pub(crate) trait Region: Copy {}
impl<T: Plain> Region for RunTable<T> {}
impl<T: Plain, const N: usize> Region for OwnTable<T, N> {}
impl<T: CellStruct, const N: usize> Region for OwnCells<T, N> {}
impl<T: CellStruct, const N: usize> Region for GrowCells<T, N> {}

/// Register the slot, so growing the buffer or swapping two tables leaves the current pointer releasable.
pub(crate) fn buffer<T: Region>(slot: &'static Cell<Option<T>>) {
    c_api::keep(slot.as_ptr().cast(), 0);
}

/// The reverse index uses the C heap and must go through the counting free wrapper.
pub(crate) fn heap<T: Plain>(slot: &'static Cell<Option<CBlock<T>>>) {
    c_api::keep(slot.as_ptr().cast(), 1);
}

/// Keep a duplicate before the caller can close its handle. A failed duplicate blocks release.
pub(crate) fn start(stack: usize, entry: Entry, arg: Address, flags: u32) -> Option<Handle> {
    let started = thread::start(stack, entry, arg, flags);
    if let Some(thread) = started {
        c_api::track(thread.raw());
    }
    started
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C reads and clears one pointer in each registered slot.
    #[test]
    fn session_slots_are_pointer_sized() {
        let pointer = size_of::<*mut u8>();
        assert_eq!(size_of::<Cell<Option<OwnTable<u8, 4>>>>(), pointer);
        assert_eq!(size_of::<Cell<Option<RunTable<u32>>>>(), pointer);
        assert_eq!(size_of::<Cell<Option<CBlock<u64>>>>(), pointer);
    }
}
