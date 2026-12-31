//! Step one: the walk's sorted list, made in the wait for the pathing pass (C: pstamp_cursor, pstamp_drop, pstamp_list,
//! pstamp_identities_same, pstamp_before_release, pstamp_wait).
use x4::thread::{Handle, WAIT_FAILED, WAIT_SIGNALLED, wait_any};
use x4::{Address, Ordering};

use super::c_api;
use super::state::{STATE, stage};

/// Microseconds since `from` (a performance counter value), as path_determinism measures them.
pub fn us_since(from: i64) -> u64 {
    let to = x4::os::performance_counter();
    c_api::elapsed_us(from, to)
}

/// The cursor the pathing pass left in `batch` (NULL: the batch's own), from path_parallel's laid-out jobs.
pub fn cursor_after(batch: Address) -> Address {
    let batches = c_api::ppar_pass_batches();
    for b in 0..batches {
        if c_api::ppar_job_batch(b) == batch {
            return c_api::ppar_job_cursor_after(b);
        }
    }
    Address::NULL
}

/// The list is not used: the whole walk counts its members again, so path_det's counters go back.
pub fn drop_list() {
    if STATE.step.listed.is_set() {
        c_api::set_path_det_unmapped(STATE.step.unmapped_before.get());
        c_api::set_path_det_created(STATE.step.created_before.get());
    }
    STATE.step.listed.set(false);
}

/// Make the walk's list through path_det_collect with the pass's cursors; a list it refuses is dropped.
pub fn make_list(manager: Address, nav_vtable: Address) {
    let t0 = x4::os::performance_counter();
    STATE.step.unmapped_before.set(c_api::path_det_unmapped());
    STATE.step.created_before.set(c_api::path_det_created());
    c_api::cursor_after_attach();
    // C passes &pstamp_count and &pstamp_skipped: what path_det_collect leaves unwritten keeps its value.
    let mut count = STATE.step.count.get();
    let mut skipped = STATE.step.skipped.get();
    let made = c_api::path_det_collect(manager, nav_vtable, &mut count, &mut skipped);
    STATE.step.count.set(count);
    STATE.step.skipped.set(skipped);
    c_api::cursor_after_detach();
    STATE.step.listed.set(true);
    if made != 1 {
        drop_list();
        stage(if made != 0 { c"duplicate" } else { c"list" }); // the whole walk answers for it
    } else {
        STATE.counts.lists.bump();
    }
    let list_us = us_since(t0);
    STATE.timings.list_us.set(list_us);
    STATE.timings.sum_list_us.set(STATE.timings.sum_list_us.get().wrapping_add(list_us));
    let sort_us = c_api::path_det_sort_us();
    c_api::set_path_det_collect_us(list_us.saturating_sub(sort_us));
}

/// The identity tables path_determinism keyed the list by are still the world's.
pub fn identities_same() -> bool {
    c_api::path_det_id_table_is_world() != 0
        && c_api::path_det_id_count() == c_api::world_identity_count()
        && c_api::path_det_id_created() == c_api::world_identity_generation()
}

/// path_release before the release: last step's signal is gone. First the traffic's targets that were written before the
/// step's orders turned their craft's numbers.
pub fn before_release() {
    c_api::traffic_settle();
    crate::perf::pipe_far::lists::before_release();
    crate::perf::sector_owner::paused::before_pass();
    STATE.step.listed.set(false);
    STATE.step.open.set(false);
    STATE.step.recorded.set(false);
    if STATE.switches.mode.load(Ordering::Relaxed) != 0
        && let Some(event) = c_api::ppar_lists_event()
    {
        event.reset();
    }
}

/// path_release's wait for the pass (its semaphore `done`), the list made on the way when path_parallel signals
/// that the batches are laid out (C's pstamp_wait); Windows' answers as C's waits give them.
pub fn wait(manager: Address, nav_vtable: Address, done: Option<Handle>, ms: u32) -> u32 {
    // C's WaitForSingleObject(done, ms): a NULL handle answers WAIT_FAILED.
    let wait_done = |ms: u32| done.map_or(WAIT_FAILED, |handle| handle.wait(ms));
    let lists = c_api::ppar_lists_event();
    let (Some(lists), true) = (
        lists,
        STATE.switches.mode.load(Ordering::Relaxed) != 0
            && c_api::path_det_mask() & c_api::PATH_DET_REFRESH_MASK != 0
            && c_api::path_det_early_every() == 0
            && c_api::stats_active() != 0,
    ) else {
        return wait_done(ms);
    };
    let Some(done_handle) = done else {
        // C hands WaitForMultipleObjects a NULL handle: Windows refuses the wait.
        return WAIT_FAILED;
    };
    let first = wait_any(&[lists, done_handle], ms);
    if first == WAIT_SIGNALLED + 1 {
        // The pass is over and laid out nothing.
        STATE.counts.inline.set(STATE.counts.inline.get() + 1);
        return WAIT_SIGNALLED;
    }
    if first != WAIT_SIGNALLED {
        return first;
    }
    make_list(manager, nav_vtable);
    wait_done(ms)
}
