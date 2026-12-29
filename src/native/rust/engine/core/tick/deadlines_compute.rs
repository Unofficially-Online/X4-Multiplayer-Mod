//! Pacing as pure deadline math in the performance counter's unit (C's gate_pace_slip, gate_pace_pay,
//! gate_pace_deadline, gate_pace_peek): step k of an origin is due at origin + k * freq / hz.
use core::ffi::c_uint;

use super::types::{
    PACE_CATCHUP_MS, PACE_LEAD_STEPS, PACE_OWED_MS, PACE_PAY_PART, PACE_SLIP_CUSHION_US, PaceState,
};

/// The counter ticks of the catch-up limit.
fn catchup(freq: i64) -> i64 {
    freq.wrapping_mul(PACE_CATCHUP_MS) / 1000
}

/// When step `step` of the origin is due.
fn due(pace: &PaceState, step: u64, freq: i64, hz: c_uint) -> i64 {
    pace.origin.wrapping_add((step as i64).wrapping_mul(freq) / i64::from(hz))
}

/// Late-input slip cushion in microseconds: 2 ms at 20..=83 Hz, scaled to `step_us / 6` at higher rates (~1.38 ms at 120 Hz).
pub fn slip_cushion_us(hz: c_uint) -> i64 {
    if hz == 0 {
        return PACE_SLIP_CUSHION_US;
    }
    let step_us = 1_000_000 / i64::from(hz);
    PACE_SLIP_CUSHION_US.min(step_us / 6)
}

/// The plan moves, and with it how long before their time the last inputs were there.
fn shift(pace: &mut PaceState, by: i64) {
    pace.origin = pace.origin.wrapping_add(by);
    pace.lead_low = pace.lead_low.wrapping_add(by);
    pace.lead_before = pace.lead_before.wrapping_add(by);
}

/// The most the clock may owe, in counter ticks.
fn owed_most(freq: i64) -> i64 {
    freq.wrapping_mul(PACE_OWED_MS) / 1000
}

/// The clock lost this much against real time and shall make it up.
fn owe(pace: &mut PaceState, behind: i64, freq: i64) {
    if pace.debt_on == 0 {
        return;
    }
    pace.debt = pace.debt.wrapping_add(behind);
    pace.debt_made = pace.debt_made.wrapping_add(1);
    if pace.debt > owed_most(freq) {
        pace.debt = owed_most(freq);
        pace.debt_dropped = pace.debt_dropped.wrapping_add(1);
    }
}

/// What the next step may pay at most of what is owed.
fn pay_most(pace: &PaceState, freq: i64, hz: c_uint) -> i64 {
    pace.debt.min(freq / i64::from(hz) / PACE_PAY_PART)
}

/// Inputs held after the next deadline move the origin once by the lateness plus a cushion (the clock takes
/// their phase); true when it moved. They come late when the connection's delay grew, and whenever another PC had a
/// slow step: what the clock lost is owed and paid back by the next steps.
pub fn slip(pace: &mut PaceState, inputs_at: i64, freq: i64, hz: c_uint) -> bool {
    if pace.origin == 0 || inputs_at == 0 || hz == 0 {
        return false;
    }
    let deadline = due(pace, pace.count.wrapping_add(1), freq, hz);
    if inputs_at <= deadline || inputs_at.wrapping_sub(deadline) > catchup(freq) {
        return false;
    }
    let cushion_us = slip_cushion_us(hz);
    let slip = inputs_at.wrapping_sub(deadline).wrapping_add(freq.wrapping_mul(cushion_us) / 1_000_000);
    shift(pace, slip);
    pace.slips = pace.slips.wrapping_add(1);
    pace.slipped = pace.slipped.wrapping_add(slip);
    owe(pace, slip, freq);
    true
}

/// The next step pays back a part of what the clock owes, before `deadline`: a twentieth of its length at most, and
/// only what its inputs and those of the last steps left over (`inputs_at`: held at a look after one that missed
/// them; 0: there at the first look, in time however late the look). So a connection that brings them no sooner, or
/// not evenly, leaves the debt open and the steps even. The part paid.
pub fn pay(pace: &mut PaceState, inputs_at: i64, now: i64, freq: i64, hz: c_uint) -> i64 {
    if pace.origin == 0 || hz == 0 {
        return 0;
    }
    let deadline = due(pace, pace.count.wrapping_add(1), freq, hz);
    pace.lead_steps = pace.lead_steps.wrapping_add(1);
    if pace.lead_steps.is_multiple_of(PACE_LEAD_STEPS) {
        pace.lead_before = pace.lead_low;
        pace.lead_low = i64::MAX / 4;
    }
    if inputs_at != 0 {
        let cushion = freq.wrapping_mul(slip_cushion_us(hz)) / 1_000_000;
        pace.lead_low = pace.lead_low.min(deadline.wrapping_sub(inputs_at).wrapping_sub(cushion));
    }
    let pay =
        pay_most(pace, freq, hz).min(pace.lead_low).min(pace.lead_before).min(deadline.wrapping_sub(now));
    if pay <= 0 {
        return 0;
    }
    shift(pace, -pay);
    pace.debt -= pay;
    pace.debt_paid = pace.debt_paid.wrapping_add(pay);
    pace.debt_steps = pace.debt_steps.wrapping_add(1);
    pay
}

/// The time to hold until, or 0: the first frame sets the origin; a frame past the catch-up limit sets it
/// again.
pub fn deadline(pace: &mut PaceState, now: i64, freq: i64, hz: c_uint) -> i64 {
    if pace.origin == 0 {
        pace.origin = now;
        pace.count = 0;
        pace.debt = 0;
        return 0;
    }
    pace.count = pace.count.wrapping_add(1);
    let deadline = due(pace, pace.count, freq, hz);
    let behind = now.wrapping_sub(deadline);
    if behind > catchup(freq) {
        if behind > owed_most(freq) {
            pace.debt = 0; // a stop of the session: nothing to make up
        } else {
            owe(pace, behind, freq);
        }
        shift(pace, behind);
        pace.origin = now;
        pace.count = 0;
        pace.rebases = pace.rebases.wrapping_add(1);
        return 0;
    }
    if now >= deadline {
        return 0;
    }
    pace.holds = pace.holds.wrapping_add(1);
    deadline
}

/// The deadline the next `deadline` call would hold until, without taking it; 0 when it holds nothing.
pub fn peek(pace: &PaceState, now: i64, freq: i64, hz: c_uint) -> i64 {
    if pace.origin == 0 || hz == 0 {
        return 0;
    }
    let deadline = due(pace, pace.count.wrapping_add(1), freq, hz);
    if now.wrapping_sub(deadline) > catchup(freq) {
        return 0;
    }
    if pace.debt > 0 && deadline > now {
        return deadline.wrapping_sub(pay_most(pace, freq, hz).min(deadline.wrapping_sub(now)));
    }
    deadline
}

/// Two slips add up; steps pay 5 % of their length once no late inputs are among the last ones, and only what the
/// inputs leave over.
#[test]
fn what_the_clock_lost_is_paid_back_slowly() {
    let far = i64::MAX / 4;
    let mut pace = PaceState { debt_on: 1, lead_low: far, lead_before: far, ..PaceState::default() };
    let freq = 3_000_000; // 100,000 a step at 30 Hz, 3,000 a millisecond, 6,000 the cushion
    assert_eq!(deadline(&mut pace, 5_000, freq, 30), 0);
    assert!(slip(&mut pace, 135_000, freq, 30));
    assert_eq!((pace.debt, pace.origin), (36_000, 41_000));
    assert_eq!(pay(&mut pace, 135_000, 135_000, freq, 30), 0);
    assert_eq!(deadline(&mut pace, 135_000, freq, 30), 141_000);
    assert!(slip(&mut pace, 242_000, freq, 30));
    assert_eq!((pace.debt, pace.debt_made, pace.debt_dropped), (43_000, 2, 0));
    assert_eq!(pay(&mut pace, 242_000, 242_000, freq, 30), 0);
    assert_eq!(deadline(&mut pace, 242_000, freq, 30), 248_000);
    for step in 3..16 {
        let due = 48_000 + step * 100_000;
        assert_eq!(pay(&mut pace, 0, due - 60_000, freq, 30), 0, "{step}");
        assert_eq!(deadline(&mut pace, due - 60_000, freq, 30), due);
    }
    assert_eq!(pay(&mut pace, 0, 1_600_000, freq, 30), 5_000);
    assert_eq!(deadline(&mut pace, 1_600_000, freq, 30), 1_643_000);
    assert_eq!(pay(&mut pace, 1_735_000, 1_735_000, freq, 30), 2_000); // there 8,000 before
    assert_eq!(deadline(&mut pace, 1_735_000, freq, 30), 1_741_000);
    assert_eq!((pace.debt, pace.debt_paid, pace.debt_steps), (36_000, 7_000, 2));
    assert_eq!(peek(&pace, 1_800_000, freq, 30), 1_836_000);
    assert_eq!(peek(&pace, 1_839_000, freq, 30), 1_839_000);
}

/// A long step is owed as a whole, two seconds at most; a stop of the session is not; without the debt nothing is.
#[test]
fn a_long_step_is_owed_and_a_stop_is_not() {
    let freq = 1_000_000;
    let mut pace = PaceState { debt_on: 1, ..PaceState::default() };
    assert_eq!(deadline(&mut pace, 1_000, freq, 25), 0);
    assert_eq!(deadline(&mut pace, 1_341_000, freq, 25), 0); // 1.3 s behind
    assert_eq!((pace.debt, pace.rebases, pace.debt_dropped), (1_300_000, 1, 0));
    assert_eq!(deadline(&mut pace, 2_681_000, freq, 25), 0);
    assert_eq!((pace.debt, pace.rebases, pace.debt_dropped), (2_000_000, 2, 1));
    assert_eq!(deadline(&mut pace, 9_000_000, freq, 25), 0);
    assert_eq!((pace.debt, pace.rebases), (0, 3));
    let mut off = PaceState::default();
    assert_eq!(deadline(&mut off, 1_000, freq, 25), 0);
    assert_eq!(deadline(&mut off, 1_341_000, freq, 25), 0);
    assert_eq!((off.debt, off.debt_made, pay(&mut off, 0, 1_341_000, freq, 25)), (0, 0, 0));
}

/// The slip cushion stays 2.0 ms at 30-60 Hz and tightens to step_us / 6 (~1.38 ms) at 120 Hz.
#[test]
fn slip_cushion_scales_above_83hz() {
    assert_eq!(slip_cushion_us(20), PACE_SLIP_CUSHION_US);
    assert_eq!(slip_cushion_us(30), PACE_SLIP_CUSHION_US);
    assert_eq!(slip_cushion_us(60), PACE_SLIP_CUSHION_US);
    assert_eq!(slip_cushion_us(90), 1851);
    assert_eq!(slip_cushion_us(120), 1388);
    let mut pace = PaceState::default();
    let freq = 1_000_000;
    assert_eq!(deadline(&mut pace, 10_000, freq, 120), 0);
    // Step 1 deadline is 10_000 + 8_333 = 18_333; inputs arriving at 19_000 are 667 us late.
    assert!(slip(&mut pace, 19_000, freq, 120));
    assert_eq!(pace.slipped, 667 + 1388);
    assert_eq!(pace.origin, 10_000 + 667 + 1388);
}
