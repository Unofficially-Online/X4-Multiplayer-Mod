//! The arming (Lua, before the first admitted tick, after gate.pilot_stock and gate.pilot_present) and the replay's
//! stop with its reason (C's ui_replay/install.h and sites.h's uirep_fail).
use x4::{Address, CText, Row};

use super::c_api;
use super::pins_verify::pins;
use super::queue_run;
use super::state::STATE;
use super::types::{PILOT_SLOTS, RING, Staged, family};

/// The replay stops: stage "failed", the first reason kept; always false (C's uirep_fail).
pub fn fail(why: CText) -> bool {
    STATE.stage_name.set(CText::of(c"failed"));
    if STATE.why.get().is(c"-") {
        STATE.why.set(why);
    }
    c_api::set_failed(true);
    false
}

/// The arming refused, with its reason; always false (C's uirep_refuse).
pub fn refuse(why: CText) -> bool {
    STATE.install.arm_why.set(why);
    false
}

/// Slot `slot`'s player: P_1 for slot 1, slot k's P_k up to the last slot, else none (C's uirep_slot_player).
pub fn player_of(slot: u32) -> Address {
    if slot == 1 {
        return c_api::p1_player();
    }
    if slot as usize <= PILOT_SLOTS {
        return c_api::slot_player(slot);
    }
    Address::NULL
}

/// The arming with `families` once its prerequisites hold: the stock capture of every slot, the present module;
/// an armed replay accepts only the same families again (C's uirep_arm_using).
pub fn arm_using(families: u32) -> bool {
    if c_api::armed() {
        return c_api::families() == families || refuse(CText::of(c"rerun"));
    }
    if families == 0 || families & !family::ALL != 0 {
        return refuse(CText::of(c"families"));
    }
    // Missiles fly at the slot's soft target: only the target family makes it the same on every client.
    if families & family::MISSILES != 0 && families & family::TARGET == 0 {
        return refuse(CText::of(c"missiles_need_target"));
    }
    if !c_api::native_stock() || !c_api::capturing() {
        return refuse(CText::of(c"needs_stock"));
    }
    let count = c_api::slot_count();
    let every_slot = 1u32.wrapping_shl(count).wrapping_sub(1);
    if count < 1 || c_api::slot_mask() != every_slot || (count >= 2 && !c_api::slots_armed()) {
        return refuse(CText::of(c"needs_all_stock_slots"));
    }
    if !c_api::present_armed() {
        return refuse(CText::of(c"needs_present"));
    }
    c_api::set_families(families);
    c_api::set_failed(false);
    STATE.stopped.set(0);
    STATE.stage_name.set(CText::of(c"armed"));
    STATE.why.set(CText::of(c"-"));
    STATE.restored.set(1);
    STATE.installed.set(0);
    STATE.install.arm_why.set(CText::of(c"-"));
    STATE.ring.set([[Staged::EMPTY; RING]; PILOT_SLOTS]);
    STATE.queue_head.set(0);
    STATE.queue_count.set(0);
    STATE.refusal_head.set(0);
    STATE.refusal_tail.set(0);
    STATE.frame_tick.set(0);
    STATE.results_tick.set(0);
    queue_run::reset();
    c_api::set_armed(true);
    true
}

/// gate.ui_replay(families): before the first tick, on the UI thread, the pins first, then X4's functions (C's
/// uirep_arm).
pub fn arm(families: u32) -> bool {
    if c_api::armed() {
        return arm_using(families);
    }
    if c_api::stats_issued() != 0 {
        return refuse(CText::of(c"after_first_tick"));
    }
    if x4::os::thread_id() != c_api::ui_thread() {
        return refuse(CText::of(c"thread"));
    }
    if !pins() {
        let rva = c_api::pin_failed_rva();
        STATE.install.pin_why.with_mut(|why| {
            Row::begin(why).append_text("pins_ui_replay:").append_hex(rva);
        });
        return refuse(c_api::pin_why_text());
    }
    c_api::use_image();
    if !arm_using(families) {
        return false;
    }
    if !super::ui_half::install() {
        c_api::set_armed(false);
        return refuse(CText::of(c"ui_half"));
    }
    crate::perf::pipe_copy::arm();
    crate::perf::env_pool::arm();
    true
}
