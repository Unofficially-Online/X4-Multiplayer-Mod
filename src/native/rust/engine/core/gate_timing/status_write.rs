//! The FRAME_TIMING fields in the probe's original order, with signed hash counters.
use x4::Row;

use super::{c_api, intervals_compute};

/// Return the row's length only when the complete text and its NUL fit.
pub fn write(row: &mut Row<'_>) -> i32 {
    row.u64("frames", c_api::frames())
        .u64("wait_us", c_api::wait())
        .u64("frame_us", c_api::frame())
        .u64("outside_us", c_api::outside())
        .u64("sum_wait_us", c_api::sum_wait())
        .u64("sum_frame_us", c_api::sum_frame())
        .u64("sum_outside_us", c_api::sum_outside())
        .u64("pre_us", c_api::pre())
        .u64("created_us", c_api::created())
        .u64("join_us", c_api::join())
        .u64("sum_pre_us", c_api::sum_pre())
        .u64("reads", c_api::reads())
        .u64("pace_us", c_api::pace_us())
        .u64("sum_pace_us", c_api::sum_pace_us())
        .u64("pace_slips", c_api::slips())
        .u64("pace_slipped_us", intervals_compute::count(c_api::slipped()))
        .u64("pace_rebases", c_api::rebases())
        .u64("sim_us", c_api::sim_us())
        .u64("checks_us", c_api::checks())
        .u64("capture_us", c_api::capture())
        .u64("sum_checks_us", c_api::sum_checks())
        .u64("sum_capture_us", c_api::sum_capture())
        .i64("hash_calls", c_api::hash_calls())
        .i64("hash_kept", c_api::hash_kept())
        .i64("hash_hashed", c_api::hash_hashed())
        .i64("hash_full", c_api::hash_full());
    // Cut 3's tail (core/gate pins, X4MP_PIN_STRIDE), once it ran.
    if c_api::pin_full() != 0 || c_api::pin_stride() != 0 {
        row.u64("pin_stride", u64::from(c_api::pin_stride()))
            .i64("pin_full", c_api::pin_full())
            .i64("pin_skipped", c_api::pin_skipped())
            .i64("pin_gap", c_api::pin_gap());
    }
    row.end()
}
