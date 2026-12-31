//! One render-only frame on the main thread, its checks afterwards, and the wait for its start (C's rf_render,
//! rf_after_frame, rf_poll).
use core::ffi::c_uint;

use x4::data::{frame_tick, timer, timer_base};
use x4::net::{self, TimeValue};
use x4::{CText, image};

use super::c_api::{self, TickFn};
use super::clock_read::{qpc, us};
use super::failure_note::fail;
use super::gap_close::{dt_back, dt_zero_set};
use super::passes_hold;
use super::state::STATE;
use super::table_mask;
use super::types::{STARTED, STOP_REASON};
use crate::perf::sector_owner::in_wait;

/// The busy-wait bound of the pace (core/tick.h's GATE_PACE_SPIN_US).
pub const PACE_SPIN_US: u64 = 1000;

/// One render-only frame: the gap opened (masked table, held passes) if not yet, dt 0 for this FrameTick only.
/// STARTED, or the stop reason.
pub fn render(
    original: Option<TickFn>,
    frame: x4::c::Opaque,
    loading: u8,
    late: bool,
    lateness: i64,
) -> c_uint {
    if STATE.gap.get() == 0 {
        STATE.gap_frames.set(0);
        if !table_mask::apply() {
            table_mask::restore();
            return STOP_REASON;
        }
        passes_hold::hold();
        STATE.gap.set(1);
        STATE.stage.set(CText::of(c"gap"));
    }
    if !dt_zero_set() {
        return STOP_REASON;
    }
    if late {
        STATE.late.bump();
        let late_us = us(lateness);
        if late_us > STATE.late_us_max.get() {
            STATE.late_us_max.set(late_us);
        }
    }
    let start = qpc();
    STATE.last_start.set(start);
    STATE.frame_start.set(start);
    if STATE.gap_frames.get() == 0 {
        // The step's picture is presented by this FrameTick.
        STATE.gap_first.set(start);
    }
    c_api::frame_open_swap(1);
    c_api::original_once(original, frame, loading);
    c_api::midstep_present_mark_render();
    let done = qpc();
    STATE.main_us.set(us(done.wrapping_sub(STATE.frame_start.get())));
    STATE.main_sum_us.set(STATE.main_sum_us.get().wrapping_add(STATE.main_us.get()));
    if !dt_back() {
        return STOP_REASON;
    }
    STATE.frames.bump();
    STATE.gap_frames.bump();
    STARTED
}

/// The frame just run was render-only: its period and estimate, then nothing moved (the times, the dt word, the
/// mask).
pub fn after_frame() -> bool {
    c_api::frame_open_swap(0);
    let now = qpc();
    let period = now.wrapping_sub(STATE.frame_start.get());
    STATE.period_us.set(us(period));
    STATE.period_sum_us.set(STATE.period_sum_us.get().wrapping_add(STATE.period_us.get()));
    if STATE.period_us.get() > STATE.period_max_us.get() {
        STATE.period_max_us.set(STATE.period_us.get());
    }
    // A frame that hung (a load, another window) counts as three of the usual ones, so one long frame cannot
    // push the estimate past every gap for good.
    let e = STATE.estimate.get();
    STATE.estimate.set(if e != 0 {
        let counted = if period > e.wrapping_mul(3) { e.wrapping_mul(3) } else { period };
        e.wrapping_mul(7).wrapping_add(counted) / 8
    } else {
        period
    });
    let game = image::load_value::<u64>(&timer::global::GAME_TIME);
    let real = image::load_value::<u64>(&timer::global::REAL_TIME);
    let unpaused = image::load_value::<u64>(&timer_base::global::UNPAUSED_REAL_TIME);
    if game != STATE.game_bits.get() || real != STATE.real_bits.get() || unpaused != STATE.unpaused_bits.get()
    {
        return fail(CText::of(c"time_moved"));
    }
    if image::load_value::<u64>(&frame_tick::global::MOVIE_CAPTURE_FRAME_TIME) != c_api::fixed_dt_bits() {
        return fail(CText::of(c"dt_word"));
    }
    if !table_mask::intact() {
        return fail(CText::of(c"table_changed"));
    }
    true
}

/// The socket until `at` (or the first datagram), without busy waiting longer than a spin. An owner of sectors reads a portion
/// of one instead when it fits (perf/sector_owner/in_wait).
pub fn poll(at: i64) {
    let left = at.wrapping_sub(qpc());
    if left <= 0 {
        return;
    }
    let mut wait_us = us(left);
    if wait_us <= PACE_SPIN_US {
        core::hint::spin_loop();
        return;
    }
    if in_wait::read(wait_us) {
        return;
    }
    wait_us -= PACE_SPIN_US / 2;
    let wait =
        TimeValue { seconds: (wait_us / 1_000_000) as i32, microseconds: (wait_us % 1_000_000) as i32 };
    net::wait_readable(0, &[c_api::relay_socket()], &wait);
}
