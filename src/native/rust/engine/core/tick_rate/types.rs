//! The entry record and the module's constants (C's core/tick_rate/types.h).
use core::ffi::c_uint;

/// The stop reason of every entry error (TRATE_STOP_REASON).
pub const STOP_REASON: c_uint = 232;
/// Entries kept to check older permits' copies (TRATE_RING).
pub const RING: usize = 8;
/// The relay announces a step at least this far past the newest permit (TRATE_LEAD; the relay's rule).
pub const LEAD: c_uint = 36;
/// A load report twice a second, in microseconds (TRATE_LOAD_US).
pub const LOAD_US: c_uint = 500_000;
/// A step period over this many microseconds is a stall, not load (TRATE_STALL_US).
pub const STALL_US: c_uint = 1_000_000;
/// The test load's longest hold per step in milliseconds (TRATE_TEST_MS_MAX).
pub const TEST_MS_MAX: c_uint = 200;

/// One step-rate change: from step `start` on, `hz` steps per second (C's trate_entry).
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Entry {
    /// The entry's number, 1 for the first (0: none).
    pub epoch: u64,
    /// The first step it applies to.
    pub start: u64,
    /// The step rate in steps per second.
    pub hz: c_uint,
}

impl Entry {
    /// No entry (C's zeroed record).
    pub const EMPTY: Entry = Entry { epoch: 0, start: 0, hz: 0 };
}
