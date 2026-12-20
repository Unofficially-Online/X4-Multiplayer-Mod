//! Short waits on a high-resolution timer where Windows has one (C's gate_pace_nap and gate_wait_pause).
use x4::{os, thread};

use super::c_api::{timer_of, timer_word};
use super::state::{STATE, WAIT_TIMER, WAIT_TIMER_TRIED, frequency};
use super::types::{PACE_SPIN_US, WAIT_NAP_US, WAIT_SPIN_US, WAIT_YIELD_US};

/// Pause instructions before a short pause yields.
const YIELD_SPINS: u32 = 64;

/// The longest wait for the pace nap's timer, in milliseconds.
const NAP_WAIT_MS: u32 = 100;

/// The longest wait for a pause's timer, in milliseconds.
const PAUSE_WAIT_MS: u32 = 10;

/// Below this a pace nap without a timer yields instead of sleeping, in microseconds.
const NAP_SLEEP_US: i64 = 20000;

/// One nap of the pace hold, `left_us` before the deadline: spin the last stretch, else the timer up to the
/// stretch, else a short Sleep only when it cannot overshoot much (the main thread).
pub fn nap(left_us: i64) {
    if STATE.nap_tried.get() == 0 {
        STATE.nap_tried.set(1);
        STATE.nap_timer.set(thread::waitable_timer_create(true));
    }
    if left_us <= PACE_SPIN_US {
        thread::yield_processor();
        return;
    }
    if let Some(timer) = STATE.nap_timer.get()
        && timer.set_timer_relative(left_us.wrapping_sub(PACE_SPIN_US).wrapping_mul(-10))
    {
        timer.wait(NAP_WAIT_MS);
        return;
    }
    if left_us > NAP_SLEEP_US {
        thread::sleep(1);
    } else {
        thread::switch_to_thread();
    }
}

/// Between two looks at another thread's ready flag, `since` the wait began: pause and yield, then short naps
/// on this thread's high-resolution timer, then Sleep(1).
pub fn pause(since: i64) {
    let now = os::performance_counter();
    let frequency = frequency();
    let us = if frequency != 0 {
        now.wrapping_sub(since).wrapping_mul(1_000_000) / frequency
    } else {
        WAIT_SPIN_US
    };
    if us < WAIT_YIELD_US {
        for _ in 0..YIELD_SPINS {
            thread::yield_processor();
        }
        thread::switch_to_thread();
        return;
    }
    if us < WAIT_SPIN_US {
        if WAIT_TIMER_TRIED.get() == 0 {
            WAIT_TIMER_TRIED.set(1);
            WAIT_TIMER.set(timer_word(thread::waitable_timer_create(true)));
        }
        if let Some(timer) = timer_of(WAIT_TIMER.get())
            && timer.set_timer_relative(-WAIT_NAP_US * 10)
        {
            timer.wait(PAUSE_WAIT_MS);
            return;
        }
        thread::switch_to_thread();
        return;
    }
    thread::sleep(1);
}
