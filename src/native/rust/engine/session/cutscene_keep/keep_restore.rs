//! Tick check and gate stop for `session/cutscene_keep` (`cutscene_keep_stop_due`, `cutscene_keep_restore`).
use core::ffi::c_int;

/// `cutscene_keep` never requests a session stop: always returns 0.
pub fn stop_due() -> c_int {
    0
}

/// Gate stop no-op: the jump stays armed for subsequent loads in the same X4 process.
pub fn restore() {
    // Intentionally kept: resyncs/reloads in the same process reuse the movie-length cache,
    // and unpatching would race CutsceneManager teardown on background threads.
}
