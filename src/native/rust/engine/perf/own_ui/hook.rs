//! Entry hook adapter for `PlayerController::GetTransform`: delegates ownership to `perf/pose_guard`
//! so `bank_writer`, `picture/events_lock`, and `own_ui` share one jump without conflicting.
use crate::perf::pose_guard;

/// Ensure the shared `GetTransform` hook is installed (fails closed if unmapped or foreign bytes).
pub(super) fn install() -> bool {
    pose_guard::ensure()
}

/// True while the shared `GetTransform` jump is in place.
pub(super) fn installed() -> bool {
    pose_guard::installed()
}

/// Call X4's original `GetTransform` through the shared trampoline (for frame-thread prefetch).
pub(super) fn call_original(controller: usize, out: *mut u32, time: f64, flag: usize) {
    pose_guard::call_original(controller, out, time, flag);
}
