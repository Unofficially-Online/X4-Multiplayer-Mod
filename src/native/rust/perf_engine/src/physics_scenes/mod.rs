//! Phase 3c (`perf/physics_scenes`): rule-based multi-player physics scene ownership, deterministic `BodyId`
//! assignment, and canonical parallel sector-scene / contact scheduling.
//! Switch `X4MP_OWN_PHYS_SCENES`: 0 off (default) | 1 verify | 2 rule-based parallel. Fields `physc_*`.
pub mod live_bridge;
pub mod membership;
pub mod scheduler;

#[cfg(test)]
mod tests;

use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

/// Environment switch key (`0` off default, `1` verify, `2` rule-based parallel).
const SWITCH: &CStr = c"X4MP_OWN_PHYS_SCENES";
/// Sentinel indicating `MODE` has not yet been read from the environment.
const UNREAD: u32 = u32::MAX;

/// Cached `X4MP_OWN_PHYS_SCENES` mode.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Number of physics scene passes recorded.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// Cumulative active sector scenes stepped.
static SCENES_STEPPED: AtomicU64 = AtomicU64::new(0);
/// Cumulative rigid bodies admitted or re-parented.
static BODIES_ADMITTED: AtomicU64 = AtomicU64::new(0);
/// Cumulative wrong-scene bodies flagged by verification.
static BAD_SCENE: AtomicU64 = AtomicU64::new(0);
/// Cumulative contacts canonically sorted.
static CONTACTS_SORTED: AtomicU64 = AtomicU64::new(0);
/// Most recent combined canonical scene membership digest.
static LAST_DIGEST: AtomicU64 = AtomicU64::new(0);

/// Decode a switch setting of length `k` and first byte `first` (`unset` when `k == 0`).
pub(crate) fn mode_of(k: u32, first: u8, max: u8, unset: u32) -> u32 {
    let digit = first.wrapping_sub(b'0');
    match k {
        0 => unset,
        1 if digit <= max => u32::from(digit),
        _ => 0,
    }
}

/// Active `X4MP_OWN_PHYS_SCENES` mode: 0 off (default), 1 verify, 2 rule-based parallel.
pub fn mode() -> u32 {
    match MODE.load(Acquire) {
        UNREAD => {
            let mut text = [0u8; 4];
            let k = crate::switches::setting(SWITCH, &mut text);
            let m = mode_of(k, text[0], 2, 0);
            MODE.store(m, Release);
            m
        }
        m => m,
    }
}

/// Record telemetry from one physics scene pass.
pub fn record_step(scenes: u64, admitted: u64, bad_scene: u64, contacts: u64, digest: u64) {
    STEPS.fetch_add(1, Relaxed);
    SCENES_STEPPED.fetch_add(scenes, Relaxed);
    BODIES_ADMITTED.fetch_add(admitted, Relaxed);
    BAD_SCENE.fetch_add(bad_scene, Relaxed);
    CONTACTS_SORTED.fetch_add(contacts, Relaxed);
    LAST_DIGEST.store(digest, Relaxed);
}

/// Restore any runtime hook state at gate shutdown (always succeeds for rule-based state).
pub fn restore() -> bool {
    true
}

/// Emit `physc_*` telemetry fields into the perf status row once the switch has been read.
pub fn fields(row: &mut Row<'_>) {
    let m = MODE.load(Relaxed);
    if m == UNREAD {
        return;
    }
    row.u64("physc_mode", u64::from(m));
    row.u64("physc_steps", STEPS.load(Relaxed));
    row.u64("physc_scenes", SCENES_STEPPED.load(Relaxed));
    row.u64("physc_bodies", BODIES_ADMITTED.load(Relaxed));
    row.u64("physc_bad_scene", BAD_SCENE.load(Relaxed));
    row.u64("physc_contacts", CONTACTS_SORTED.load(Relaxed));
    row.hex64("physc_digest", LAST_DIGEST.load(Relaxed));
    live_bridge::fields(row);
}
