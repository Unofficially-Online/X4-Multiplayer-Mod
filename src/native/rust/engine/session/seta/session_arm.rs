//! Arm, check, restore: the session's rule set before the first tick, the sites checked every tick, X4's bytes
//! and a speed the gate wrote given back at the stop. The sites themselves are the kept C part (seta/c_kept.h).
use x4::{CText, Ordering, data, gate, image};

use super::c_api;
use super::c_api::PILOT_SLOTS;
use super::fail;
use super::speed_compute::word_write;
use super::state::STATE;
use super::types::{Cause, Rule, SITES};

/// Every value of the session back to its start: normal speed, no votes, no cancel, counters zero (seta_reset).
pub fn reset() {
    let boundary = &STATE.boundary;
    boundary.speed.set(1.0);
    boundary.written.set(1.0);
    boundary.ramp_from.set(1.0);
    boundary.ramp_to.set(1.0);
    boundary.ramp_start_tick.set(0);
    boundary.ramp_ticks.set(0);
    boundary.engaged.set(0);
    boundary.present_seen.set(0);
    boundary.present_mask.set(0);
    boundary.request_mask.set(0);
    boundary.veto.set(0);
    STATE.cancel_mask.store(0, Ordering::SeqCst);
    STATE.charged.set(0);
    STATE.last_slot.store(0, Ordering::SeqCst);
    STATE.last_reason.store(0, Ordering::SeqCst);
    STATE.last_tick.store(0, Ordering::SeqCst);
    STATE.clear.set(0);
    STATE.cause.set(Cause::NONE);
    STATE.cause_mask.set(0);
    STATE.cause_tick.set(0);
    STATE.clears.set(0);
    STATE.skip.set(0);
    STATE.told_ends.store(0, Ordering::SeqCst);
    let own = &STATE.own;
    own.reason.set(0);
    own.wanted.set(0);
    own.held.set(0);
    own.vote.set(0);
    STATE.book.set(0);
    STATE.book_off.set(0);
    for counter in [
        &own.asked_tick,
        &own.asks,
        &own.told,
        &own.stale,
        &own.kept,
        &own.ended,
        &own.vote_asked_tick,
        &own.votes,
    ] {
        counter.set(0);
    }
    for counter in [
        &boundary.steps,
        &boundary.fast_steps,
        &boundary.engages,
        &boundary.drops,
        &boundary.forced,
        &boundary.ramps,
    ] {
        counter.set(0);
    }
    boundary.game_fast_seconds.set(0.0);
    let calls = &STATE.calls;
    for counter in [
        &calls.frames,
        &calls.checks,
        &calls.interrupts,
        &calls.x4_cancels,
        &calls.enters,
        &calls.leaves,
        &calls.refused,
        &calls.conditions_faults,
        &calls.md_asks,
    ] {
        counter.store(0, Ordering::SeqCst);
    }
    STATE.failures.store(0, Ordering::SeqCst);
    c_api::set_step_speed(1.0);
}

/// Refuses the arming: `why` noted, false.
fn refuse(why: CText) -> bool {
    STATE.why.set(why);
    false
}

/// gate.seta(rule, skip): after the stock slots and the UI replay, before the first tick, on the frame thread
/// (seta_arm).
pub fn arm(rule: Rule, skip: u32) -> bool {
    if rule < Rule::ALL || rule > Rule::OFF || skip >> PILOT_SLOTS != 0 {
        return refuse(CText::of(c"rule"));
    }
    if c_api::armed() != 0 {
        // an identical re-arm after a loading-UI reload
        return gate::active() && rule == STATE.rule.get() && skip == STATE.skip.get();
    }
    if !gate::active() || gate::tick() != 0 || !gate::on_frame_thread() {
        return refuse(CText::of(c"late_or_thread"));
    }
    // (X4's activity stop comes with the UI replay's hooks at their install, after the arming)
    if c_api::stock_and_travel() == 0 {
        return refuse(CText::of(c"needs_stock_and_travel"));
    }
    if c_api::portable_wire_enabled() != 0 {
        return refuse(CText::of(c"transport"));
    }
    let speed = image::load_value::<f64>(&data::timer_base::global::SPEED);
    if speed != 1.0 || image::load_value::<u8>(&data::timer_base::global::REDUCED_SPEED_ACTIVE) != 0 {
        return refuse(CText::of(c"speed_not_normal"));
    }
    if c_api::pins() == 0 {
        return refuse(CText::of(c"pins"));
    }
    reset();
    STATE.rule.set(rule);
    STATE.skip.set(skip);
    STATE.why.set(CText::of(c"armed"));
    if c_api::install() == 0 {
        return false;
    }
    c_api::set_armed(1);
    STATE.restored.set(0);
    STATE.why.set(CText::of(c"-"));
    true
}

/// Main thread, every gate tick: no failure, every site still ours, reduced speed mode off; false stops the gate
/// with reason 243 (seta_check).
pub fn check() -> bool {
    if c_api::armed() == 0 {
        return true;
    }
    if STATE.failures.load(Ordering::SeqCst) != 0 {
        return false;
    }
    for site in 0..SITES {
        if c_api::site_patched(site) == 0 || c_api::site_ours(site) == 0 {
            return fail(CText::of(c"site_lost"));
        }
    }
    if image::load_value::<u8>(&data::timer_base::global::REDUCED_SPEED_ACTIVE) != 0 {
        return fail(CText::of(c"reduced_speed"));
    }
    true
}

/// At the gate's stop: X4's bytes back; a speed the gate wrote goes back to normal, the client plays on alone
/// (seta_restore).
pub fn restore() {
    if c_api::armed() == 0 && c_api::page_made() == 0 {
        return;
    }
    c_api::unpatch();
    let speed = image::load_value::<f64>(&data::timer_base::global::SPEED);
    if c_api::armed() != 0 && speed == STATE.boundary.written.get() && speed != 1.0 {
        word_write(1.0);
    }
    c_api::set_armed(0);
    STATE.restored.set(1);
    c_api::set_step_speed(1.0);
}
