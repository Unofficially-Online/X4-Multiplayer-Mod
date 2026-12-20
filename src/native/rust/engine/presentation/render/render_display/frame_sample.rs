//! Open the display window for the move worker and sample only on simulation steps.
use x4::{image, os};

use super::state::{account, bump};
use super::types::{AUTO, BEST, INTERPOLATE, MID, RENDER, SMOOTH, STEADY, STEP};
use super::{c_api as c, camera_sample as camera, clock_compute as clock, items_sample};
use super::{pace_measure as pace, samples_ring as ring, wide_sample, x4_needs as x};

/// Expose the world offset throughout slot 10, including stationary frames where no pose block swapped.
pub fn offset() -> f64 {
    c::s_world.get()
}

/// Midstep takes precedence over an ordinary render frame.
fn kind() -> i32 {
    if c::mid_open() != 0 {
        MID
    } else if c::render_frame.get() != 0 {
        RENDER
    } else {
        STEP
    }
}

/// Offset when the ordinary render clock is leading.
fn ordinary(kind: i32) -> f64 {
    if c::render_frame.get() == 0 {
        0.0
    } else if kind == MID {
        c::mid_offset()
    } else {
        clock::offset()
    }
}

/// Include the measured lateness of this particular kind of presentation.
fn smooth(estimate: i64, kind: i32, step: i64) -> f64 {
    let adjusted = estimate.wrapping_add(pace::late(kind));
    clock::smooth(adjusted, c::issued(), step, c::period())
}

/// Keep the smooth clock current even when the automatic clock is following the render offset.
fn automatic(estimate: i64, kind: i32, step: i64) {
    bump(&c::auto_frames);
    if clock::behind(c::mean_us() as u64, c::tick_hz()) != 0 {
        c::s_time.set(smooth(estimate, kind, step));
        bump(&c::auto_smooth_frames);
    } else {
        c::s_time.set(ordinary(kind));
        clock::follow(estimate.wrapping_add(pace::late(kind)), c::issued(), c::s_time.get());
    }
}

/// Reuse a smooth estimate when the display already sampled one for this frame.
fn walking_present(mode: i32, estimate: i64, sample: impl FnOnce() -> i64) -> i64 {
    if matches!(mode, SMOOTH | AUTO | BEST) { estimate } else { sample() }
}

/// Compute both presentation times before handing the draw to the pacing queue.
fn presentation() {
    let present = clock::present(false);
    let step = clock::tick();
    let kind = kind();
    let mut estimate = present;
    let mut alternatives = None;
    match c::clock_mode.get() {
        STEADY => c::s_time.set(clock::steady(present, c::issued(), step)),
        SMOOTH => {
            estimate = clock::present(true);
            c::s_time.set(smooth(estimate, kind, step));
        }
        BEST => {
            let gap = ordinary(kind);
            estimate = clock::present(true);
            let adjusted = estimate.wrapping_add(pace::late(kind));
            let (s, times) = super::best_clock::draw(adjusted, c::issued(), step, gap);
            c::s_time.set(s);
            alternatives = Some(times);
        }
        AUTO => {
            estimate = clock::present(true);
            automatic(estimate, kind, step);
        }
        _ if c::render_frame.get() != 0 => c::s_time.set(ordinary(kind)),
        _ => {}
    }
    if c::walk_armed() != 0 {
        let at = walking_present(c::clock_mode.get(), estimate, || clock::present(true));
        c::walk_clock(c::issued(), c::s_time.get(), at.wrapping_add(pace::late(kind)), clock::unit(step));
        c::set_foot_shift(c::walk_shift());
    }
    clock::judder(present, c::issued(), c::s_time.get(), step);
    pace::drawn(c::issued() as f64 + c::s_time.get(), kind, estimate, alternatives);
}

/// The camera and moving items select interpolation independently.
fn displacement(mode: i32) -> f64 {
    if mode == INTERPOLATE { c::s_time.get() - 1.0 } else { c::s_time.get() }
}

/// Drop both histories if the cache bank is unavailable.
fn reset() {
    camera::reset();
    items_sample::reset();
}

/// Take the step sample, then let nearby ships consume the finished item generation; false: the camera's sample
/// failed and both histories were dropped.
fn step_sample(bank: u32) -> bool {
    let start = os::performance_counter();
    c::selected_bank.set(bank);
    bump(&c::samples);
    let ok = camera::sample(bank);
    if !ok {
        bump(&c::sample_fail);
        reset();
    } else if c::motion_mode.get() != 0 {
        wide_sample::sample(bank);
        if c::items_valid.get() != 0 {
            c::ahead_step();
        }
    }
    c::sample_us.set(c::us(os::performance_counter().wrapping_sub(start)));
    account(&c::sample_us_sum, &c::sample_us_max, c::sample_us.get());
    c::last_tick.set(c::issued());
    ok
}

/// Start the move worker's display window before the predictors enter.
pub fn sample() {
    c::in_window.set(0);
    c::override_count.set(0);
    c::s_camera.set(0.0);
    c::s_world.set(0.0);
    c::s_time.set(0.0);
    c::set_foot_shift(0.0);
    if c::running() == 0 || c::fps() == 0 {
        return;
    }
    c::render_frame.set(i32::from(c::frame_open() != 0));
    presentation();
    c::s_world.set(displacement(c::motion_mode.get()));
    c::s_camera.set(displacement(c::camera_mode.get()));
    c::in_window.set(1);
    if ring::on() {
        // The ring: never sample here (a helper's or midstep's call cannot shift the history); draw for the
        // present time from the newest sample.
        let shift = ring::shift(c::issued(), c::s_time.get());
        c::s_world.set(c::s_world.get() + shift);
        c::s_camera.set(c::s_camera.get() + shift);
        return;
    }
    if c::armed.get() == 0 || c::active() == 0 || c::render_frame.get() != 0 {
        return;
    }
    sample_bank();
}

/// The step's sample from the MoveWorker's read bank (the bank slot 3 just wrote); false when the histories were
/// dropped.
fn sample_bank() -> bool {
    if c::ready() == 0 {
        reset();
        return false;
    }
    match c::bank_at(image::address(x::VIEW_INDEX)) {
        Some(bank @ 0..=1) => step_sample(bank),
        _ => {
            reset();
            false
        }
    }
}

/// The ring's fixed point (render_rng: slot 10's entry, before the stage's early picture may consume the call):
/// the step's sample once a step, on the MoveWorker, outside every foreign scope.
pub fn step_point() {
    if !ring::on() || c::running() == 0 || c::fps() == 0 || c::armed.get() == 0 || c::active() == 0 {
        return;
    }
    let at = ring::Point {
        tick: c::issued(),
        frame_thread: x4::gate::on_frame_thread(),
        midstep: c::mid_open() != 0,
        extra: c::frame_open() != 0,
        scope_slot: c::scope_slot(),
        presenting: c::presenting() != 0,
        own: c::capture_slot().max(1),
    };
    if ring::point(&at) == ring::Take::Sample {
        ring::taken(at.tick, sample_bank());
    }
}

/// The walking view must sample a smooth presentation at most once per draw.
#[cfg(test)]
mod tests {
    use super::*;

    /// Steady and ordinary presentation need a separate estimate for the eye.
    #[test]
    fn walk_reuses_display_estimate_only_for_smooth_modes() {
        for mode in [SMOOTH, AUTO, BEST] {
            assert_eq!(walking_present(mode, 7, || panic!("second estimate")), 7);
        }
        assert_eq!(walking_present(STEADY, 7, || 12), 12);
        assert_eq!(walking_present(0, 7, || 12), 12);
    }
}
