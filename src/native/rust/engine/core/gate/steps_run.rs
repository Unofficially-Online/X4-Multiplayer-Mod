//! The frame and the step: gate_original_once runs X4's FrameTick once (for an admitted step and for every
//! frame the gate does not hold), with the portable transport's count of native calls around it (claimed
//! against a stop under its lock, never held across FrameTick), the step watch's marks and the display
//! clock put back after the draw; gate_step is an admitted step from the permit on: the pace hold (a hot
//! joiner catching up runs unpaced), a tick rate's switch and test load, the load report, the sweep, the
//! spline phase's frame window, SETA and a parked host's picture, then FrameTick and the frame timing.
//! Every other module's state and call is C's, through imports; the timing counters stay C's (gate_timing.h).
use x4::c::{LargeInteger, Opaque};
use x4::os;

use super::answers_get::join_catching_up;
use super::c_api;
use super::rates_compute::frame_cost_compute;
use super::stops_finish;

/// X4's FrameTick (C's tick_fn).
pub type TickFn = Option<extern "C" fn(Opaque, u8)>;

/// The largest load report (C's buffer).
const LOAD_REPORT: usize = 176;

/// C's gate_original_once: X4's FrameTick once, counted as a native call while the portable wire is set up.
pub fn original_once(original: TickFn, frame: Opaque, loading: u8) {
    c_api::rmid_draw_due_c(1); // FrameTick flips the lists: a midstep picture still waiting is drawn first
    c_api::sclock_frame_c(); // the unpaused speech clock's start, right before tick 1's frame
    let counted = c_api::portable_counted_c() != 0;
    let mut claimed = false;
    if counted && c_api::portable_wire_enabled_c() != 0 {
        // Claimed against a stop without a lock held across FrameTick: its Lua callbacks may stop the gate.
        // The lock's calls are C's (a test interposes the release to let a stop win the next turn).
        c_api::portable_wire_lock_c();
        claimed = c_api::stats_active_c() != 0 && c_api::portable_finish_started_c() == 0;
        if claimed {
            c_api::portable_native_call_c();
        }
        c_api::portable_wire_unlock_c();
        if !claimed {
            c_api::portable_wire_restore_lock.with_shared(|| {
                if c_api::portable_restore_complete_c() == 0 {
                    c_api::portable_stage_unpublished_c();
                    c_api::portable_native_failure_c();
                }
            });
        }
    }
    if counted && !claimed {
        c_api::portable_native_call_c();
    }
    c_api::swatch_frame_c(loading); // X4's frame has the main thread
    if let Some(original) = original {
        original(frame, loading);
    }
    c_api::dclk_main_restore_c(); // the display clock's main-thread time and render delta back
    c_api::swatch_gate_c(loading);
    if counted {
        c_api::portable_native_return_c();
    }
}

/// A tick rate's switch for this step and its test load; false when the switch stopped the gate.
fn rate_step() -> bool {
    let frequency = os::performance_frequency();
    let reason = c_api::trate_step_c(c_api::issued(), frequency);
    if reason != 0 {
        stops_finish::finish(reason);
        return false;
    }
    c_api::trate_count_c();
    if c_api::trate_test_due_c(c_api::issued()) != 0 {
        // native_gate_tick_test_load: busy time on the main thread
        let begin = os::performance_counter();
        let mut now;
        loop {
            core::hint::spin_loop();
            now = os::performance_counter();
            if (now - begin) * 1000 >= i64::from(c_api::trate_test_ms.get()) * frequency {
                break;
            }
        }
        c_api::trate_test_steps.set(c_api::trate_test_steps.get().wrapping_add(1));
    }
    true
}

/// The load report of this step (a dynamic rate, not while catching up): noted, then sent on the wire.
fn load_report(permit: i64) {
    let frequency = os::performance_frequency();
    let idle_us =
        c_api::gate_pace_us_c().wrapping_add(c_api::ft_wait.get()).wrapping_add(c_api::rmid_last_mid_us_c());
    c_api::trate_load_note_c(permit, frequency, idle_us);
    let mut load = [0u8; LOAD_REPORT];
    let frame_us = frame_cost_compute();
    let n = c_api::trate_load_report_c(load.as_mut_ptr().cast(), LOAD_REPORT, permit, frequency, frame_us);
    if n > 0 {
        c_api::gate_wire_send_c(load.as_ptr().cast(), n as usize);
    }
}

/// C's gate_step: an admitted step from the permit on; `begin` is when the frame reached the gate.
pub fn step(original: TickFn, frame: Opaque, loading: u8, begin: i64) {
    let mut permit = os::performance_counter();
    c_api::ft_wait.set(c_api::elapsed_us_c(LargeInteger(begin), LargeInteger(permit)));
    // Paced to real time after the report left; a hot joiner catching up runs unpaced.
    if c_api::stats_active_c() != 0 {
        if join_catching_up() {
            c_api::pace_origin_clear_c();
        } else {
            c_api::pace_debt_note(c_api::issued());
            c_api::gate_pace_wait_c();
        }
    }
    // A rate entry for this step switches now: after the old rate's last hold, before any read of it.
    if c_api::stats_active_c() != 0 && c_api::trate_armed.get() != 0 && !rate_step() {
        original_once(original, frame, loading);
        return;
    }
    permit = os::performance_counter();
    c_api::itime_start_c();
    if c_api::rf_fps_c() != 0 {
        c_api::rf_last_start.set(permit);
    }
    c_api::rmid_step_begin_c(permit);
    if c_api::stats_active_c() != 0 && c_api::trate_armed.get() != 0 && !join_catching_up() {
        load_report(permit);
    }
    c_api::gsw_tick_c(); // crossings no step touched, handed to X4 at the step's start
    c_api::fpres_tick_c(); // the player character's owner is X4's at every step (checked)
    c_api::spline_frame_open_c(permit);
    if c_api::stats_active_c() != 0 {
        crate::perf::step_begin(c_api::issued());
        c_api::seta_step_c(c_api::issued()); // the speed of this step, before its FrameTick
    }
    if c_api::stats_active_c() != 0 {
        c_api::park_step_c(c_api::issued()); // a parked host: this step's picture or none
    }
    original_once(original, frame, loading);
    if c_api::stats_active_c() != 0 {
        crate::perf::step_breakdown::end_step();
        crate::perf::step_breakdown::record_phase_us(
            crate::perf::step_breakdown::Phase::Wait,
            c_api::ft_wait.get(),
        );
    }
    c_api::present_step_mark_c();
    c_api::spline_frame_close_c();
    let end = os::performance_counter();
    let frame_us = c_api::elapsed_us_c(LargeInteger(permit), LargeInteger(end));
    c_api::ft_frame.set(frame_us);
    c_api::ft_sum_wait.set(c_api::ft_sum_wait.get().wrapping_add(c_api::ft_wait.get()));
    c_api::ft_sum_frame.set(c_api::ft_sum_frame.get().wrapping_add(c_api::ft_frame.get()));
    c_api::ft_frames.set(c_api::ft_frames.get().wrapping_add(1));
    c_api::ft_last_end.set(end as u64);
}
