//! Event lock bridge for `X4MP_UI_THREAD=4..=6` and `X4MP_OWN_UI=2` listener tables:
//! delegates to `perf/picture/events_lock` so `PostEvent` and `DeliverEvent` are hooked once
//! and serialized under a single recursive lock shared by both the picture pool and UI helper.
use crate::perf::picture::events_lock;

/// Both event sites ours and intact. Called on the MoveWorker before a guarded launch.
pub(crate) fn ready() -> bool {
    events_lock::ready()
}

/// Contention on for the life of one UI helper job.
pub(crate) fn arm(on: bool) {
    events_lock::arm_ui(on);
}

/// Release the UI helper's bit and restore event sites when no other user remains active.
pub(super) fn restore() -> bool {
    events_lock::restore_ui()
}

/// Run one of own_ui's listener-table calls under the shared recursive lock while any job is in flight.
#[allow(dead_code)] // no caller at present
pub(crate) fn guarded<T: Copy + Default>(body: impl FnOnce() -> T) -> (T, bool) {
    events_lock::guarded(body)
}
