//! Arming (gate.missions_per_player(1), the probe, before the first tick, once): the constructor's hook, then every
//! state the module keeps between frames reset in the C's order, armed last.
use x4::{Address, AtomicI64, Ordering};

use super::c_api;
use super::hooks_install::hook_install;
use super::state::STATE;

/// C's `counter = 0` on interlocked counters.
fn zero(counters: &[&AtomicI64]) {
    for counter in counters {
        counter.store(0, Ordering::SeqCst);
    }
}

/// Install the constructor's hook and reset every state; true armed (mpp_arm).
pub fn arm() -> bool {
    if c_api::armed() != 0 {
        return true;
    }
    if c_api::issued() != 0 {
        return false; // before the first tick, as every module the probe arms
    }
    if !hook_install() {
        return false;
    }
    let c = &STATE.counts;
    STATE.count.set(0);
    STATE.active.fill(0);
    STATE.course.fill(0);
    STATE.course_base.fill(0);
    STATE.active_open.set(0);
    STATE.order_open.set(0);
    STATE.active_pres.set(0);
    STATE.active_presented.set(0);
    STATE.a1_guidance.set(0);
    STATE.a1_known.set(0);
    STATE.a1_open.set(0);
    STATE.a1_left.set(0);
    STATE.a1_put.set(0);
    zero(&[&c.pays, &c.pay_in, &c.pay_out]);
    STATE.hold_until.set(0);
    zero(&[&c.held, &c.held_first]);
    zero(&[&c.ties, &c.tie_passes, &c.tie_left, &c.tie_over]);
    zero(&[&c.leaks, &c.leak_claims, &c.leak_none]);
    STATE.mod_count.set(0);
    STATE.mod_rows.set(0);
    STATE.mod_said.set(0);
    zero(&[&c.mod_object, &c.mod_param, &c.mod_scoped, &c.mod_held]);
    zero(&[&c.a1_moved, &c.a1_outside, &c.a1_swaps, &c.a1_frames]);
    zero(&[&c.active_repaired, &c.active_refused, &c.active_courses]);
    STATE.changes.reset();
    STATE.depth.set(0);
    STATE.depth1.set(0);
    STATE.generating.set(0);
    STATE.gen1_depth.set(0);
    zero(&[&c.gen1_claims, &c.gen1_frames]);
    STATE.expect_count.set(0);
    STATE.expect_seq.set(0);
    zero(&[&c.expect_pushed, &c.expect_claimed, &c.expect_dropped, &c.remove_notify_held]);
    STATE.story_slot.set(0);
    STATE.story_key.set(0);
    STATE.story_missed.set(0);
    STATE.first_count.set(0);
    STATE.first_trees.set(0);
    zero(&[&c.first_tree_frames]);
    zero(&[&c.switch_back_fails, &c.switch_refused, &c.switched]);
    STATE.switch_rows_read.set(0);
    STATE.switch_rows_written.set(0);
    STATE.tree_first.set(0);
    STATE.shown_depth.set(0);
    STATE.shown_slot.set(0);
    STATE.shown_count.set(0);
    STATE.talks.reset();
    zero(&[&c.shown_frames, &c.talks_made, &c.talk_frames]);
    STATE.first_scripts.fill(0);
    STATE.first_not.fill(0);
    STATE.notice_depth.set(0);
    STATE.notice_open.set(0);
    zero(&[&c.notice_forwarded, &c.notice_claims, &c.notice_frames]);
    STATE.notice_scripts.fill(0);
    STATE.notice_not.fill(0);
    zero(&[&c.ai_scrapped]);
    zero(&[&c.ai_aboard, &c.ai_refused, &c.ai_conflicts, &c.ai_inside, &c.ai_entered, &c.ai_frames]);
    zero(&[&c.ai_show1_frames, &c.ai_show_frames, &c.ai_company, &c.ai_company_thread]);
    STATE.companies_step.set(0); // the companies are read again at the next frame
    STATE.ai_show_depth.fill(0);
    super::commands::reset();
    STATE.cmd_show_depth.fill(0);
    STATE.once_count.set(0);
    STATE.place_slot.set(0);
    STATE.place_cue.set(Address::NULL);
    zero(&[&c.place_denials, &c.place_released, &c.place_claims, &c.place_frames]);
    STATE.tree_top.set(0);
    STATE.tree_roots.set(0);
    STATE.tree_slot.set(0);
    zero(&[&c.tree_full, &c.tree_claims, &c.tree_watched, &c.place1_frames]);
    zero(&[&c.notice_param, &c.notice_scoped, &c.notice_other, &c.notice_deeds1, &c.camera_frames]);
    STATE.camera_by.set(0);
    STATE.place_scripts_denied.fill(0);
    STATE.place_scripts_allowed.fill(0);
    c_api::word_hooks_set(1);
    c_api::set_armed(1);
    true
}
