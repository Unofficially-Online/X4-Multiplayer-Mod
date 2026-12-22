//! The MoveWorker side of a render-only frame and slot 10's times (C's rf_path_release, rf_worker_end,
//! rf_slot10_done).

use x4::c::Opaque;
use crate::win_ffi::c_long;
use x4::data::pathing_manager;
use x4::{CText, image, os};

use super::c_api;
use super::clock_read::{qpc, us};
use super::failure_note::fail;
use super::state::STATE;
use super::types::{QUIT_PAID, QUIT_PAY_FAILED, QUIT_UNOWED, STOP_REASON};

/// The pathing kick of a render-only frame (the path_release hook, X4's frame thread): no pass, no join, none of
/// the per-step work. True when it was that kick.
pub fn path_release(semaphore: Opaque, count: c_long, previous_asked: bool) -> bool {
    // Anything else stops the session (false: the caller then releases the semaphore as asked).
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if os::thread_id() != c_api::ui_thread()
        || manager.is_null()
        || count != 1
        || previous_asked
        || semaphore.value() != manager.offset(pathing_manager::START_SEMAPHORE).load_plain::<usize>()
    {
        fail(CText::of(c"pathing_kick"));
        c_api::finish(STOP_REASON);
        return false;
    }
    STATE.mw_started.set(qpc());
    STATE.mw_frames.bump();
    true
}

/// The MoveWorker back in its frame-start wait (mt_wait): the render-only frame's own time.
pub fn worker_end() {
    if STATE.mw_started.get() == 0 {
        return;
    }
    STATE.mw_us.set(us(qpc().wrapping_sub(STATE.mw_started.get())));
    STATE.mw_started.set(0);
}

/// Slot 10's duration (the render RNG wrapper): in a render-only frame, or in the step's frame.
pub fn slot10_done(ticks: i64) {
    let us = us(ticks);
    if c_api::frame_open_read() != 0 {
        STATE.slot10_r_us.set(us);
        STATE.slot10_r_calls.bump();
    } else {
        STATE.slot10_step_us.set(us);
    }
}

/// X4's pathing manager while it says 'released', not joined (a render-only frame's kick released no pass: at
/// X4's quit, once the world's teardown has begun, nothing else can be in flight); else None.
fn owed_manager() -> Option<x4::Address> {
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    if manager.is_null() {
        return None;
    }
    let state = manager.offset(pathing_manager::WORKER_THREAD_STATE).load_plain::<i32>();
    let waited = manager.offset(pathing_manager::WAITED).load_plain::<u8>();
    (waited == 0 && (1..=2).contains(&state)).then_some(manager)
}

/// True while X4's pathing manager waits for a pass it was told was released (read only; C's rf_quit_owed).
pub fn quit_owed() -> bool {
    owed_manager().is_some()
}

/// X4's quit (main thread, mass traffic's shutdown wait, the teardown under way): a render-only frame's kick
/// released no pass, so the MoveWorker's world teardown would wait for its join for ever
pub fn quit_pay() -> i32 {
    // (PathingManager::WaitAndSwapBuffers: 'released', not joined). Its done token is given once, as the pass would
    // have: QUIT_PAID; QUIT_UNOWED when X4's manager is not in that state; QUIT_PAY_FAILED when the release failed
    // (C's rf_quit_pay).
    let Some(manager) = owed_manager() else {
        return QUIT_UNOWED;
    };
    let done = Opaque::of_value(manager.offset(pathing_manager::DONE_SEMAPHORE).load_plain::<usize>());
    let mut prior: c_long = 0;
    if c_api::release_semaphore(done, 1, &mut prior) == 0 { QUIT_PAY_FAILED } else { QUIT_PAID }
}
