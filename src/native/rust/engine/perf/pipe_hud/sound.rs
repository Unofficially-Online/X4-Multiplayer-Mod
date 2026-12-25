//! X4's sound update (VBI slot 9) walks and trims the tree of voices without a lock, and X4's UI starts and stops
//! voices: the two never run at once. On clients 2 and up pilot_present's own entry opens the presentation scope there,
//! which waits for the helper; client 1 has no such entry, so perf/background/sound_entry.rs has its table entry.
//! `X4MP_PIPE_HUD_SOUND=beside` leaves the order out (a measurement of what it costs, not for play).
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use crate::perf::background::sound_entry;
use crate::perf::switches;

/// Not read yet.
const UNREAD: u32 = u32::MAX;
/// 1: the measurement without the order.
static BESIDE: AtomicU32 = AtomicU32::new(UNREAD);
/// Sound updates that found the UI helper still running.
static WAITED: AtomicU64 = AtomicU64::new(0);

/// The switch, read once.
fn beside() -> bool {
    let known = BESIDE.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 8];
    let read = switches::setting(c"X4MP_PIPE_HUD_SOUND", &mut text) != 0;
    BESIDE.store(u32::from(read), Relaxed);
    read
}

/// The sound update is about to run (client 1): the UI helper has ended first.
pub(crate) fn before() {
    if !beside() {
        WAITED.fetch_add(u64::from(super::wait_here()), Relaxed);
    }
}

/// MoveWorker, before a UI move is handed over: the order holds in this step. False: keep the UI move here.
pub(super) fn ordered() -> bool {
    beside() || sound_entry::joins()
}

/// The counter's place in the row.
pub(super) fn waited() -> &'static AtomicU64 {
    &WAITED
}
