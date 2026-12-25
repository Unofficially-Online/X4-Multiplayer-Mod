//! The per-tick receipt's |V part and the SETA status row, written as C's snprintf calls wrote them.
use x4::{Ordering, Row};

use super::c_api;
use super::own_tell;
use super::state::STATE;
use super::types::RULE_NAMES;

/// The receipt's part: |V<rule>.<running>.<held mask>.<non-voting mask> (seta_frame_text; armed only). A client
/// that armed another rule or skip mask differs at the first tick.
pub fn frame_text(row: &mut Row) {
    row.append_text("|V").append_int(STATE.rule.get().value()).append_text(".");
    row.append_int(STATE.boundary.engaged.get()).append_text(".");
    row.append_hex(STATE.boundary.veto.get()).append_text(".").append_hex(STATE.skip.get());
}

/// The SETA row: rule, speed, votes, ramp, counters, the last interruption and cancel, why (seta_status).
pub fn status(row: &mut Row) {
    let boundary = &STATE.boundary;
    let calls = &STATE.calls;
    let rule = STATE.rule.get().value();
    let name = RULE_NAMES[if (1..=4).contains(&rule) { rule as usize } else { 0 }];
    row.append_text("armed=").append_int(c_api::armed());
    row.append_text(" rule=").append_chars(name.to_bytes());
    row.append_text(" skip=0x").append_hex(STATE.skip.get());
    row.append_text(" speed=").append_fixed(boundary.speed.get(), 4);
    row.append_text(" engaged=").append_int(boundary.engaged.get());
    row.append_text(" present=0x").append_hex(boundary.present_mask.get());
    row.append_text(" requests=0x").append_hex(boundary.request_mask.get());
    row.append_text(" veto=0x").append_hex(boundary.veto.get());
    row.append_text(" ramp=").append_u64(boundary.ramp_ticks.get());
    row.append_text(" steps=").append_u64(boundary.steps.get());
    row.append_text(" fast=").append_u64(boundary.fast_steps.get());
    row.append_text(" game_fast=").append_fixed(boundary.game_fast_seconds.get(), 1);
    row.append_text(" engages=").append_u64(boundary.engages.get());
    row.append_text(" drops=").append_u64(boundary.drops.get());
    row.append_text(" forced=").append_u64(boundary.forced.get());
    row.append_text(" interrupts=").append_i64(calls.interrupts.load(Ordering::SeqCst));
    row.append_text(" x4_cancels=").append_i64(calls.x4_cancels.load(Ordering::SeqCst));
    row.append_text(" last=").append_int(STATE.last_slot.load(Ordering::SeqCst));
    row.append_text(":").append_int(STATE.last_reason.load(Ordering::SeqCst));
    row.append_text("@").append_i64(STATE.last_tick.load(Ordering::SeqCst));
    row.append_text(" frames=").append_i64(calls.frames.load(Ordering::SeqCst));
    row.append_text(" checks=").append_i64(calls.checks.load(Ordering::SeqCst));
    row.append_text(" enters=").append_i64(calls.enters.load(Ordering::SeqCst));
    row.append_text(" leaves=").append_i64(calls.leaves.load(Ordering::SeqCst));
    row.append_text(" refused=").append_i64(calls.refused.load(Ordering::SeqCst));
    row.append_text(" md_asks=").append_i64(calls.md_asks.load(Ordering::SeqCst));
    row.append_text(" cond_faults=").append_i64(calls.conditions_faults.load(Ordering::SeqCst));
    row.append_text(" clears=").append_u64(STATE.clears.get());
    row.append_text(" cause=").append_int(STATE.cause.get().value());
    row.append_text(":0x").append_hex(STATE.cause_mask.get());
    row.append_text("@").append_u64(STATE.cause_tick.get());
    if own_tell::is_loading() {
        let own = &STATE.own;
        row.append_text(" own=").append_int(own.reason.get());
        row.append_text(" asks=").append_u64(own.asks.get());
        row.append_text(" told=").append_u64(own.told.get());
        row.append_text(" stale=").append_u64(own.stale.get());
        row.append_text(" kept=").append_u64(own.kept.get());
        row.append_text(" ended=").append_u64(own.ended.get());
        row.append_text(" book=0x").append_hex(STATE.book.get());
        row.append_text(" votes=").append_u64(own.votes.get());
    }
    row.append_text(" restored=").append_int(STATE.restored.get());
    row.append_text(" why=").append_ctext(STATE.why.get());
    row.append_text(" failures=").append_i64(STATE.failures.load(Ordering::SeqCst));
}
