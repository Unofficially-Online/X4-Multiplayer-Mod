//! Guarded return checks and cache readers. The C learner publishes the address last.
use core::ffi::c_void;

use ::x4::c::{put, slice};

use super::c_api::{self, Entry, Fast};

/// Number of recipes in the shared cache.
pub const SLOTS: u32 = 8192;
/// Maximum number of adjacent candidates.
pub const PROBES: u32 = 4;
/// Nonvolatile registers recorded in the Windows context.
pub const REGISTERS: u32 = 8;

/// One seven-byte read, followed by either the direct target comparison or the indirect forms.
pub fn plausible(entry: *const Entry, rip: u64) -> bool {
    let mut bytes = [0; 7];
    if c_api::read(rip.wrapping_sub(7) as usize, &mut bytes).is_none() {
        return false;
    }
    let [a, b, c, d, e, f, g] = bytes;
    if c == 0xe8 {
        let displacement = i32::from_le_bytes([d, e, f, g]);
        let target = rip.wrapping_add_signed(i64::from(displacement));
        return target == c_api::target(entry) as u64;
    }
    // The register test already includes the same form with a 0x41 prefix.
    (b == 0xff && c == 0x15)
        || (f == 0xff && g & 0xf8 == 0xd0)
        || (e == 0xff && f & 0xf8 == 0x50)
        || (b == 0xff && c & 0xf8 == 0x90)
        || (d == 0xff && e == 0x54)
        || (a == 0xff && b == 0x94)
}

/// Index in the same register order used by the C context reader.
pub fn register(reg: u32) -> i32 {
    (0..REGISTERS).find(|&i| c_api::register(i) == reg).map_or(-1, |i| i as i32)
}

/// The low cache bits of the high product, followed by a linear probe.
pub fn slot(rip: u64, probe: u32) -> *mut Fast {
    let first = (rip.wrapping_mul(0x9e3779b97f4a7c15) >> 40) as u32;
    c_api::fast_at(first.wrapping_add(probe) & (SLOTS - 1))
}

/// Verify the copied record against the sequence and generation before publishing its address.
pub fn find(rip: u64, epoch: i32, out: *mut Fast, found: *mut *mut Fast) -> i32 {
    for probe in 0..PROBES {
        let candidate = slot(rip, probe);
        let seq = c_api::sequence(candidate);
        if seq & 1 != 0 {
            continue;
        }
        let cand_rip = c_api::rip(candidate);
        if cand_rip != rip {
            if cand_rip == 0 {
                return 0;
            }
            continue;
        }
        c_api::copy_recipe(out, candidate);
        if c_api::sequence(candidate) != seq || c_api::rip(out) != rip || c_api::epoch(out) != epoch {
            continue;
        }
        put(found, candidate);
        return 1;
    }
    0
}

/// Sum the low word of each frame only when capture has a hash output.
pub fn hash(frames: *mut *mut c_void, count: u16) -> u32 {
    slice(frames, count as usize).iter().fold(0u32, |sum, &frame| sum.wrapping_add(frame as usize as u32))
}

#[cfg(all(test, debug_assertions))]
mod tests {
    /// Verify `EXTRA_FAST` overflow/fp_rel/multi-guard_delta cache, `PINNED` DLLs, and live Windows terminal-frame learning.
    #[test]
    fn unwind_extra_cache_and_live_terminal_frame_verified() {
        ::x4::stack::self_test_unwind_cache();
    }
}
