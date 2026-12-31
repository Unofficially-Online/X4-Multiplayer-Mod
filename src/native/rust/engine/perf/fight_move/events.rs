//! The one place that touches `perf::pipe_events` (state\pipeline\EVENTS-API.md, part A).
use crate::perf::pipe_events;

/// Frame thread, before the first job: from now on what the participants post, cancel, listen to or release is queued.
/// False: the event sites are not ours (X4MP_PIPE_EVENTS off or refused), the walk stays serial.
pub(super) fn open() -> bool {
    pipe_events::section_open()
}

/// On every thread that takes ships, around all of them.
pub(super) fn participant(body: impl FnOnce()) {
    pipe_events::participant(body);
}

/// This thread now runs walk item `i`.
pub(super) fn item(i: usize) {
    pipe_events::item(i);
}

/// Frame thread, after the last participant has left and the listed calls have run: apply the queues in walk order.
pub(super) fn close() {
    pipe_events::section_close(super::owned::sector() == 0);
}

/// This thread is inside the event lock (only the owner can read its own number there).
pub(super) fn lock_held() -> bool {
    pipe_events::lock_held()
}

/// `body` under the one recursive event lock (called inside an open section only).
pub(super) fn locked<T: Copy + Default>(body: impl FnOnce() -> T) -> T {
    pipe_events::locked(body)
}
