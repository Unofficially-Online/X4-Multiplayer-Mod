//! Counter conversion entry points and reads of the gate's own frame, pacing and hash counters.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::Row;
use x4::c::*;

use super::{intervals_compute, status_write};

/// A zero capacity permits NULL. The C formatter needs a writable buffer otherwise.
fn status(out: *mut c_char, capacity: usize) -> c_int {
    assert!(!out.is_null() || capacity == 0, "frame_timing_status: out");
    status_write::write(&mut Row::begin_c(out, capacity))
}

x4::c_api! {
    module "core/gate_timing" prefix x4gatetiming;
    functions {
        fn ft_us(a: LargeInteger, b: LargeInteger) -> u64 = intervals_compute::elapsed(a.0, b.0);
        fn ft_us_count(count: i64) -> u64 = intervals_compute::count(count);
        fn frame_timing_status(out: *mut c_char, capacity: usize) -> c_int = status(out, capacity);
    }
    imports {
        fn frames() -> u64 = "ft_frames";
        fn wait() -> u64 = "ft_wait";
        fn frame() -> u64 = "ft_frame";
        fn outside() -> u64 = "ft_outside";
        fn sum_wait() -> u64 = "ft_sum_wait";
        fn sum_frame() -> u64 = "ft_sum_frame";
        fn sum_outside() -> u64 = "ft_sum_outside";
        fn pre() -> u64 = "ft_pre";
        fn created() -> u64 = "ft_created";
        fn join() -> u64 = "ft_join";
        fn sum_pre() -> u64 = "ft_sum_pre";
        fn reads() -> u64 = "ft_reads";
        fn pace_us() -> u64 = "gate_pace_us";
        fn sum_pace_us() -> u64 = "gate_pace_sum_us";
        fn slips() -> u64 = "gate_pace.slips";
        fn slipped() -> i64 = "gate_pace.slipped";
        fn rebases() -> u64 = "gate_pace.rebases";
        fn sim_us() -> u64 = "gate_sim_us";
        fn checks() -> u64 = "ft_checks";
        fn capture() -> u64 = "ft_capture";
        fn sum_checks() -> u64 = "ft_sum_checks";
        fn sum_capture() -> u64 = "ft_sum_capture";
        fn hash_calls() -> i64 = "hash_calls";
        fn hash_kept() -> i64 = "hash_kept_hits";
        fn hash_hashed() -> i64 = "hash_hashed";
        fn hash_full() -> i64 = "hash_kept_full";
        fn pin_stride() -> c_uint = "pin_stride";
        fn pin_full() -> i64 = "pin_stride_full";
        fn pin_skipped() -> i64 = "pin_stride_skipped";
        fn pin_gap() -> i64 = "pin_stride_gap";
    }
}
