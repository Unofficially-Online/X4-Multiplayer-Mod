//! Cumulative publication diagnostics. Every timer is around a whole pass.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::geometry::{Raw, Sample};

/// Actual input bytes, excluding the packet header.
static BYTES: AtomicU64 = AtomicU64::new(0);
/// Number of same-zone poses copied.
static OBJECTS: AtomicU64 = AtomicU64::new(0);
/// Inputs outside the camera's zone or without an identity.
static OUTSIDE: AtomicU64 = AtomicU64::new(0);
/// Time spent copying successful captures.
pub(super) static COPY_NS: AtomicU64 = AtomicU64::new(0);
/// Previously prepared transforms and HUD rays reused by the helpers.
pub(super) static REUSED: AtomicU64 = AtomicU64::new(0);
/// Steps without a complete local camera sample.
pub(super) static MISSED: AtomicU64 = AtomicU64::new(0);
/// Different generations seen by the main thread.
pub(super) static RECEIVED: AtomicU64 = AtomicU64::new(0);
/// Invalid results or failed comparisons permanently disable the source.
pub(super) static MISMATCH: AtomicU64 = AtomicU64::new(0);

/// One accounting update per successful capture.
pub(super) fn capture(count: usize, outside: usize) {
    OBJECTS.fetch_add(count as u64, Relaxed);
    BYTES.fetch_add((size_of::<Raw>() + count * size_of::<Sample>()) as u64, Relaxed);
    OUTSIDE.fetch_add(outside as u64, Relaxed);
}

/// Never publish again after a disagreement.
pub(super) fn healthy() -> bool {
    MISMATCH.load(Relaxed) == 0
}

/// Append only to PIC-PREP. Acted counts publications, BG-FRAME counts jobs and CPU.
pub(crate) fn fields(row: &mut Row<'_>) {
    crate::presentation::render::render_rng::early::fields(row);
    row.u64("mode", u64::from(super::mode_now()));
    row.u64("objects", OBJECTS.load(Relaxed));
    row.u64("copy_ns", COPY_NS.load(Relaxed));
    row.u64("miss", MISSED.load(Relaxed));
    row.u64("read", RECEIVED.load(Relaxed));
    for (key, value) in [
        ("bytes", BYTES.load(Relaxed)),
        ("outside", OUTSIDE.load(Relaxed)),
        ("reuse", REUSED.load(Relaxed)),
        ("mismatch", MISMATCH.load(Relaxed)),
    ] {
        if value != 0 {
            row.u64(key, value);
        }
    }
    super::wait::fields(row);
    super::events_lock::fields(row);
    super::tripwire::fields(row);
    crate::presentation::render::render_display::ring_fields(row);
}
