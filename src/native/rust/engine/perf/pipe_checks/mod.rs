//! Our own mod's cost per step made smaller with the same results (X4MP_PIPE_CHECKS: 0 or unset off, 1 both ways
//! computed and compared, 2 on; X4MP_PIPE_CHECKS_PARTS: a bit per part, unset all).
//!
//! Part 1 (`SITES`) is C: core/gate/owned_turns.h, the patched places compared in turns.
//! Part 2 (`HASH`): the SHA-256 of the census, the records and the digests by the CPU's own instructions
//! (x4::crypto's block function): the same bytes hashed at the same step, the same result.
//! Part 4 (`READS`): X4's memory read by plain loads under the guard's handler (x4::guard_small), up to 64 bytes and
//! outside the image's code; the C gate sets it (owned_turns.h), whose reads take the same way.
//! Part 8 is C: the motion digest asks its next objects into the cache (x4/diagnostics/motion_controller.h).
//! Part 16 is Lua: the UI replay's looks for menus to wrap every 15 steps (native_gate_ui_replay_core.lua S.light).
//! Part 32 (`MOTION`): the step's motion part made on a thread beside the frame thread (x4::ahead; C:
//! diagnostics/lua/motion_beside.h) while the probe runs its module rows, waited for at the part's own place.
//! Part 64 (`CENSUS`): the spread census's part of a step the same way (census.rs), waited for before the report.
//!
//! X4MP_AB with X4MP_AB_OF=pipe_checks turns all of it but part 16 off and on between two steps.
pub(crate) mod census;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Row, ahead};

use super::ab::{self, Change};
use super::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_PIPE_CHECKS";
/// The parts it switches.
const PARTS: &CStr = c"X4MP_PIPE_CHECKS_PARTS";
/// Part 2: the hashing.
pub(crate) const HASH: u32 = 2;
/// Part 32: the motion part on its lane.
const MOTION: u32 = 32;
/// Part 64: the census's part on its lane (nothing to compare it with under 1: a cycle has one set of rows).
const CENSUS: u32 = 64;

/// The parts that are on or compared, as `mode << 8 | parts`; `UNREAD` before the first step.
static STATE: AtomicU32 = AtomicU32::new(UNREAD);
/// `STATE` before the switch was read.
const UNREAD: u32 = u32::MAX;
/// Whether the parts ran in the step before (`ab`): 0 off, 1 on, `UNREAD` before the first step.
static LIVE: AtomicU32 = AtomicU32::new(UNREAD);
/// Steps with the parts on.
static STEPS: AtomicU64 = AtomicU64::new(0);

/// The number at the start of an environment value: decimal, or hexadecimal after 0x; None when there is none.
fn number(text: &[u8]) -> Option<u32> {
    let (digits, radix) = match text {
        [b'0', b'x' | b'X', rest @ ..] => (rest, 16),
        _ => (text, 10),
    };
    let mut value = 0u32;
    if digits.is_empty() {
        return None;
    }
    for &b in digits {
        value = value.checked_mul(radix)?.checked_add(char::from(b).to_digit(radix)?)?;
    }
    Some(value)
}

/// `STATE` from the two settings.
pub(crate) fn state_of(switch: &[u8], parts: &[u8]) -> u32 {
    let mode = match switch {
        b"1" => 1,
        b"2" => 2,
        _ => return 0,
    };
    let parts = if parts.is_empty() { 0xff } else { number(parts).unwrap_or(0) & 0xff };
    if parts == 0 { 0 } else { mode << 8 | parts }
}

/// The settings, read once.
fn state() -> u32 {
    let known = STATE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let (mut switch, mut parts) = ([0u8; 8], [0u8; 8]);
    let used = switches::setting(SWITCH, &mut switch) as usize;
    let parts_used = switches::setting(PARTS, &mut parts) as usize;
    let read = state_of(&switch[..used], &parts[..parts_used]);
    STATE.store(read, Relaxed);
    read
}

/// A part's mode: 0 off, 1 compared, 2 on.
pub(crate) fn mode(part: u32) -> u32 {
    let state = state();
    if state & part != 0 { state >> 8 } else { 0 }
}

/// A step begins (frame thread): the parts on or off for the whole step.
pub(crate) fn step_begin() {
    if state() == 0 {
        return;
    }
    let live = u32::from(ab::on(Change::PipeChecks));
    STEPS.fetch_add(u64::from(live), Relaxed);
    if LIVE.swap(live, Relaxed) != live {
        x4::crypto::sha256_block_mode(if live != 0 { mode(HASH) } else { 0 });
        x4::guard_small::live(live != 0);
        let lane = |on: bool, at: usize| u32::from(live != 0 && on) << at;
        let motion = lane(mode(MOTION) != 0, ahead::MOTION) | lane(mode(MOTION) == 2, ahead::MOTION_TWO);
        let sends = lane(true, ahead::SENDS); // asked for by X4MP_V3_PROBE alone
        ahead::allow(motion | lane(mode(CENSUS) == 2, ahead::CENSUS) | sends);
    }
}

/// The status row's fields, only with the switch set: the mode and parts, the steps they ran in, the blocks the CPU's
/// instructions hashed and the calls that differed from the plain function (mode 1), the small reads compared and
/// those that differed (mode 1), and the direct reads that found freed memory.
pub(crate) fn fields(row: &mut Row<'_>) {
    let state = state();
    if state == 0 {
        return;
    }
    let (blocks, differ) = x4::crypto::sha256_block_counts();
    let (compared, reads_differ, faults) = x4::guard_small::counts();
    row.uint("pchk_mode", state >> 8).uint("pchk_parts", state & 0xff).u64("pchk_steps", STEPS.load(Relaxed));
    row.u64("pchk_hash_blocks", blocks).u64("pchk_hash_differ", differ);
    row.u64("pchk_reads_compared", compared).u64("pchk_reads_differ", reads_differ);
    row.u64("pchk_read_faults", faults);
    let lanes = [
        ("pchk_motion", ahead::MOTION),
        ("pchk_census", ahead::CENSUS),
        ("pchk_motion_two", ahead::MOTION_TWO),
        ("pchk_sends", ahead::SENDS),
    ];
    for (name, at) in lanes {
        // beside, taken back, us worked, us waited, differing
        let [beside, taken, worked, waited, differ] = ahead::counts(at);
        row.u64(name, beside);
        for count in [taken, worked, waited, differ] {
            row.append_text("/").append_u64(count);
        }
    }
}

#[cfg(test)]
mod tests {
    use x4::crypto::{Sha256Algorithm, sha256_block_counts, sha256_block_mode};

    use super::{number, state_of};

    #[test]
    fn settings() {
        assert_eq!(number(b"12"), Some(12));
        assert_eq!(number(b"0x1F"), Some(31));
        assert_eq!(number(b""), None);
        assert_eq!(number(b"2x"), None);
        assert_eq!(state_of(b"", b""), 0);
        assert_eq!(state_of(b"0", b"7"), 0);
        assert_eq!(state_of(b"2", b""), 0x2ff);
        assert_eq!(state_of(b"1", b"6"), 0x106);
        assert_eq!(state_of(b"2", b"no"), 0);
        assert_eq!(state_of(b"on", b""), 0);
    }

    /// Every length around the block edges, whole and split: the CPU's instructions give the plain digest.
    #[test]
    fn hashes_equal_in_every_mode() {
        let mut data = [0u8; 700];
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        for b in &mut data {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x as u8;
        }
        let hash = Sha256Algorithm::open().and_then(Sha256Algorithm::create_hash).expect("hash");
        let digest = |mode: u32, len: usize, split: usize| {
            sha256_block_mode(mode);
            let mut out = [0u8; 32];
            assert!(hash.update(&data[..split]) && hash.update(&data[split..len]) && hash.finish(&mut out));
            sha256_block_mode(0);
            out
        };
        for len in 0..data.len() {
            for split in [0, len / 3, len] {
                let plain = digest(0, len, split);
                assert_eq!(plain, digest(1, len, split), "{len}");
                assert_eq!(plain, digest(2, len, split), "{len}");
            }
        }
        assert_eq!(sha256_block_counts().1, 0);
        assert!(hash.destroy());
    }
}
