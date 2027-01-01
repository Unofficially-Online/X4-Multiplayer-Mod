//! Render-only presentation, camera banks, motion clocks and display diagnostics.
mod attachments_follow;
mod banks_read;
mod best_clock;
mod blocks_apply;
mod c_api;
mod camera_apply;
mod camera_sample;
mod chain_compute;
mod clock_compute;
mod control_arm;
mod frame_draw;
mod frame_sample;
mod items_sample;
mod lua_export;
mod others_follow;
mod pace_measure;
mod pace_write;
mod pins_verify;
mod pose_compute;
mod samples_ring;
mod ship_follow;
mod state;
mod status_write;
mod types;
mod wide_sample;
mod wide_write;
mod x4_needs;

pub use blocks_apply::engines_block;
pub use frame_sample::step_point;
#[cfg(test)]
pub(crate) use samples_ring::switch as ring_switch;
pub use samples_ring::{fields as ring_fields, on as ring_on, selftest as ring_selftest};

/// The ring is on with extra frames on: the stage's picture must not run in the path wait (perf/picture/wait).
pub fn ring_defers() -> bool {
    samples_ring::on() && c_api::fps() != 0
}

/// The frame running now is a step frame: no extra (render-only) frame and no midstep frame is open (the same
/// test the ring's fixed point makes at slot 10's entry).
pub fn step_frame() -> bool {
    c_api::frame_open() == 0 && c_api::mid_open() == 0
}

/// The frame running now is a midstep frame: it lies in the hold before the next step.
pub fn in_hold() -> bool {
    c_api::mid_open() != 0
}

/// The display window is open now (any thread): its overlays are in the view caches (the picture tripwire).
pub fn window_open() -> bool {
    c_api::open() != 0
}

/// `object`'s view cache holds one of our private pose blocks now (the picture tripwire).
pub fn overlaid(object: x4::Address) -> bool {
    blocks_apply::overlaid(object)
}
