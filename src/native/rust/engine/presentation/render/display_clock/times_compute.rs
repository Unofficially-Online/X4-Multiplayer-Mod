//! The frame's display time (C's dclk_frame_enter / _leave): one slot 10 call on the MoveWorker (or a
//! presentation helper), before X4's render. The step's thread time advanced by the display offset, at most one
//! step either way, never back.
use core::sync::atomic::{AtomicU32, Ordering};

use x4::data::render;
use x4::{image, os};

use super::c_api;
use super::state::STATE;

/// The OS thread ID currently inside `enter()`..`leave()` (0 when outside slot 10).
static OWNER_THREAD: AtomicU32 = AtomicU32::new(0);

/// The OS thread ID that opened the current slot 10 display-clock frame (0 when closed).
pub fn owner_thread() -> u32 {
    OWNER_THREAD.load(Ordering::Acquire)
}

/// Pure check of whether an active display-clock frame matches the caller's thread and `step_time`.
fn frame_time_for(
    mode: i32,
    valid: i32,
    owner: u32,
    caller: u32,
    frame_t: f64,
    frame_d: f64,
    step_time: f64,
) -> Option<f64> {
    if mode == 0
        || valid == 0
        || owner == 0
        || owner != caller
        || frame_t != step_time
        || !frame_d.is_finite()
    {
        return None;
    }
    Some(frame_d)
}

/// This frame's monotonic display time when `display_clock` is active on this thread for `step_time`.
pub fn frame_time(step_time: f64) -> Option<f64> {
    let frame = &STATE.frame;
    frame_time_for(
        STATE.mode.get(),
        frame.valid.get(),
        owner_thread(),
        os::thread_id(),
        frame.t.get(),
        frame.d.get(),
        step_time,
    )
}

/// This frame's display time for the named draws, and the half of the render lists this call writes.
pub fn enter() {
    let frame = &STATE.frame;
    frame.valid.set(0);
    OWNER_THREAD.store(0, Ordering::Release);
    if STATE.mode.get() == 0 {
        return;
    }
    let now = c_api::thread_time_at();
    if now.is_null() || !now.load_plain::<f64>().is_finite() {
        return;
    }
    let t = now.load_plain::<f64>();
    let tick = c_api::stats_issued();
    let step_t = frame.step_t.get();
    if step_t < 0.0 || t < step_t - 1.0 || t - step_t > 1.0 {
        // A load, a jump.
        frame.step_t.set(t);
        frame.step_tick.set(tick);
        frame.dt.set(0.0);
        frame.last.set(-1.0);
    } else if t < step_t {
        // A thread time a little behind the last step's: the frame is held below.
    } else if tick != frame.step_tick.get() {
        // A step: what it advanced (0 paused).
        frame.dt.set(t - step_t);
        frame.step_t.set(t);
        frame.step_tick.set(tick);
    }
    let mut s = match STATE.offset_test.get() {
        Some(offset_test) => offset_test(),
        None => c_api::display_offset(),
    };
    if !s.is_finite() {
        s = 0.0;
    }
    // C's two compares on a finite s ('interpolate', the default motion, draws between the last two steps: s - 1).
    s = s.clamp(-1.0, 1.0);
    let mut d = t + s * frame.dt.get();
    if d > t + frame.dt.get() {
        d = t + frame.dt.get();
        frame.clamped.bump();
    }
    if d < t - frame.dt.get() {
        d = t - frame.dt.get();
        frame.clamped.bump();
    }
    let last = frame.last.get();
    if last >= 0.0 {
        if d < last {
            // Held: a drawn frame's time never goes back (back= counts the holds).
            frame.back.bump();
            d = last;
        }
        if d > last {
            frame.moved.bump();
        } else {
            frame.still.bump();
        }
    }
    frame.last.set(d);
    frame.t.set(t);
    frame.d.set(d);
    frame.s.set(s);
    OWNER_THREAD.store(os::thread_id(), Ordering::Release);
    frame.valid.set(1);
    frame.frames.bump();
    // The half this slot 10 call writes: the main thread draws it after its next flip.
    let mut index = 0i32;
    if c_api::sample_read_i32(image::address(render::global::READ_INDEX.rva), &mut index) {
        let half = ((index ^ 1) & 1) as usize;
        STATE.half_d.set_at(half, d);
        STATE.half_frame.set_at(half, frame.frames.get());
    }
}

/// After X4's render in slot 10: no display time until the next call.
pub fn leave() {
    STATE.frame.valid.set(0);
    OWNER_THREAD.store(0, Ordering::Release);
}

/// Frame display-time sharing checks, independent of X4 memory.
#[cfg(test)]
mod tests {
    use super::frame_time_for;

    /// Active slot 10 frame shares its monotonic display time only on the owning thread for matching step time.
    #[test]
    fn frame_time_requires_active_matching_owner() {
        assert_eq!(frame_time_for(1, 1, 42, 42, 100.0, 100.015, 100.0), Some(100.015));
        assert_eq!(frame_time_for(0, 1, 42, 42, 100.0, 100.015, 100.0), None);
        assert_eq!(frame_time_for(1, 0, 42, 42, 100.0, 100.015, 100.0), None);
        assert_eq!(frame_time_for(1, 1, 42, 99, 100.0, 100.015, 100.0), None);
        assert_eq!(frame_time_for(1, 1, 42, 42, 100.0, 100.015, 100.033), None);
        assert_eq!(frame_time_for(1, 1, 42, 42, 100.0, f64::NAN, 100.0), None);
    }
}
