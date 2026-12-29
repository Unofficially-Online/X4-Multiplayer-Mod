//! A save's window (C's areaj_window_at; at a save, and at a hot join): requests in it run at once and are answered
//! behind their own step (posts_apply::posts_settle), so no job is in flight at the save and no answer on its way.
use super::posts_apply;
use super::state::STATE;
use super::types::{JOB_FREE, WINDOW_BEFORE_TICKS};

/// A save at `save_tick`, armed at `now` (every client alike): requests from save_tick - WINDOW_BEFORE (or now +
/// 1) to save_tick run at once, and every job in flight is released at the window's start (C's areaj_window_at).
pub fn window_set(save_tick: u64, now: u64) {
    if STATE.defer_on.get() == 0 || save_tick == 0 || save_tick < now {
        return;
    }
    let mut to = save_tick;
    let before = WINDOW_BEFORE_TICKS;
    let mut from = if to > before { to - before } else { 1 };
    if from <= now {
        from = now.wrapping_add(1);
    }
    if STATE.window_to.get() != 0 && STATE.window_to.get() >= now {
        if STATE.window_from.get() < from {
            from = STATE.window_from.get();
        }
        if STATE.window_to.get() > to {
            to = STATE.window_to.get();
        }
    }
    STATE.window_from.set(from);
    STATE.window_to.set(to);
    for job in STATE.jobs.iter() {
        if posts_apply::state_read(job) != JOB_FREE && job.release.get() > from {
            job.release.set(from);
        }
    }
}
