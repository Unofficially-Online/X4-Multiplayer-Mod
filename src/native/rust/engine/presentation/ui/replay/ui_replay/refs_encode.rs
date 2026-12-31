//! A component on the wire: its runtime ID and a check of its portable ID (C's ui_replay/capture.h).
use x4::lockstep;

use super::c_api;
use super::types::REF;
use crate::perf::sector_owner;

/// The check of `runtime`'s portable ID: its mix with the low bit set, 0 when it has none (C's uirep_check_of).
pub fn check_of(runtime: u64) -> u32 {
    let portable = c_api::portable_of(runtime);
    if portable != 0 { lockstep::mix(portable) as u32 | 1 } else { 0 }
}

/// In place of a check, which is odd or 0: another PC may not have the object (perf/sector_owner), so the reference is
/// gone on every PC, the sender's too. Said by the bytes alone, so that no PC finds otherwise.
pub const NAMELESS: u32 = 2;

/// Write `runtime` and its check, little-endian, into a reference's 12 bytes (C's uirep_put_ref).
pub fn put_ref(out: &mut [u8; REF], runtime: u64) {
    let check = if sector_owner::nameless(runtime) { NAMELESS } else { check_of(runtime) };
    out[..8].copy_from_slice(&runtime.to_le_bytes());
    out[8..].copy_from_slice(&check.to_le_bytes());
}

/// Read a reference's runtime ID and check (C's uirep_get_ref).
pub fn get_ref(bytes: &[u8; REF]) -> (u64, u32) {
    let mut runtime = [0u8; 8];
    let mut check = [0u8; 4];
    runtime.copy_from_slice(&bytes[..8]);
    check.copy_from_slice(&bytes[8..]);
    (u64::from_le_bytes(runtime), u32::from_le_bytes(check))
}

#[cfg(test)]
mod tests {
    use super::super::natives_apply::{Resolved, resolve};
    use super::{NAMELESS, REF, get_ref};

    /// A thing another PC may not have: the bytes say so, and every PC finds nothing under them, whatever has the
    /// number there. No check of an object can be taken for it: those are odd.
    #[test]
    fn a_nameless_thing_is_gone_everywhere() {
        let mut bytes = [0u8; REF];
        bytes[..8].copy_from_slice(&0x000f_0042_u64.to_le_bytes());
        bytes[8..].copy_from_slice(&NAMELESS.to_le_bytes());
        assert_eq!(get_ref(&bytes), (0x000f_0042, NAMELESS));
        let (resolved, runtime, object) = resolve(&bytes);
        assert!(matches!(resolved, Resolved::Gone) && runtime == 0x000f_0042 && object.is_null());
        assert_eq!((NAMELESS & 1, NAMELESS == 0), (0, false));
    }
}
