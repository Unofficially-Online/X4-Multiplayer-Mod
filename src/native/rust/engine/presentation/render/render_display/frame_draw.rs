//! Bracket the original move-worker draw, recording only frames with something to undo.
use x4::{CText, os};

use super::c_api::MotionOut;
use super::state::{account, bump, largest};
use super::types::{Frame, ROWS};
use super::{blocks_apply as blocks, c_api as c, camera_apply as camera, pins_verify};
use crate::perf::background::window::{self, Refusal};
use crate::perf::picture::tripwire;

/// Append to the diagnostic ring after the swaps and camera write succeed.
pub fn trace(frame: &Frame) {
    if c::rows_on.get() == 0 {
        return;
    }
    let row = c::trace((c::row_seq.get() % ROWS) as u32);
    let wall_ms = (c::file_time() / 10_000).saturating_sub(11_644_473_600_000);
    row.seq.set(c::row_seq.get());
    row.tick.set(c::issued());
    row.wall_ms.set(wall_ms);
    row.kind.set(c::render_frame.get() as u32);
    row.s.set(frame.offset);
    row.cam_rad.set(frame.camera.radians);
    row.cam_m.set(frame.camera.metres);
    row.disp_m.set(frame.distance);
    row.moved.set(frame.moved);
    row.swapped.set(frame.swapped);
    row.stale.set(frame.stale);
    row.table.set(frame.table);
    bump(&c::row_seq);
}

/// Close the predictor window even when a previous frame failed to leave.
fn ready() -> bool {
    let window = c::in_window.get();
    c::in_window.set(0);
    if window == 0 || c::armed.get() == 0 || c::active() == 0 || c::running() == 0 {
        return false;
    }
    if c::open() != 0 {
        bump(&c::nested);
        pins_verify::fail(CText::of(c"nested"));
        return false;
    }
    true
}

/// Make this thread the owner before any callback or block exchange.
fn begin() {
    c::swap_count.set(0);
    c::cam_open_count.set(0);
    c::eye_open.set(0);
    c::set_open_thread(os::thread_id());
    c::set_open(1);
    if tripwire::armed() {
        tripwire::window_opened(c::path_pass_open() != 0, c::synced_pass_running() != 0);
    }
}

/// Apply ordinary movement, explicit predictor poses and finally the camera.
fn draw(items: bool, moving: bool) -> Frame {
    let mut frame = Frame::default();
    begin();
    if items {
        blocks::items(c::s_world.get(), &c::ItemOut::for_frame(&mut frame));
    }
    blocks::overrides(|| frame.swapped = frame.swapped.wrapping_add(1));
    c::moved_last.set(u64::from(frame.moved));
    if moving || items || c::override_count.get() != 0 {
        let out = MotionOut::new(&mut frame.camera);
        frame.table = u32::from(camera::apply(c::s_camera.get(), moving, &out));
    }
    frame
}

/// A render-only frame that draws nothing of its own: counted by reason (X4MP_PICTURE_WINDOW's rows); false.
fn refuse(why: Refusal) -> bool {
    if c::render_frame.get() != 0 {
        window::refused(why);
    }
    false
}

/// Enter after the predictors and before the original move worker.
pub fn enter() -> bool {
    if !ready() {
        return refuse(Refusal::MidNotReady);
    }
    if c::prediction() != 0 {
        let shift = c::foot_shift();
        c::foot_frame(c::s_camera.get() + shift, c::s_time.get() + shift);
        c::walk_pose();
    }
    let items = c::motion_mode.get() != 0
        && c::items_valid.get() != 0
        && (c::s_world.get() != 0.0 || c::ahead_count() != 0);
    let camera = c::camera_mode.get() != 0 && (c::s_camera.get() != 0.0 || c::foot_leads() != 0);
    if !items && !camera && c::override_count.get() == 0 {
        return refuse(Refusal::MidNothing);
    }
    let start = os::performance_counter();
    let mut frame = draw(items, camera);
    if c::swap_count.get() == 0 && c::cam_open_count.get() == 0 {
        c::set_open(0);
        return refuse(Refusal::MidUnchanged);
    }
    bump(&c::frames);
    if c::render_frame.get() != 0 {
        bump(&c::render_frames);
        crate::perf::background::window::render_frame_drawn();
    } else {
        bump(&c::step_frames);
    }
    frame.offset = if items { c::s_world.get() } else { c::s_camera.get() };
    c::s_last.set(frame.offset);
    largest(&c::s_max, frame.offset.abs());
    trace(&frame);
    c::apply_us.set(c::us(os::performance_counter().wrapping_sub(start)));
    c::set_stage(CText::of(c"live"));
    true
}

/// Undo the camera before releasing its supporting blocks, including on unwind.
pub fn leave(entered: bool) {
    c::s_world.set(0.0);
    if !entered {
        return;
    }
    let start = os::performance_counter();
    camera::leave();
    blocks::restore();
    c::set_open(0);
    let end = os::performance_counter();
    let elapsed = c::us(end.wrapping_sub(start));
    c::apply_us.set(c::apply_us.get().wrapping_add(elapsed));
    account(&c::apply_us_sum, &c::apply_us_max, c::apply_us.get());
}
