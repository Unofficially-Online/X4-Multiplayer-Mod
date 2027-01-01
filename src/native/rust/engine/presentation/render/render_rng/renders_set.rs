//! The render step on its own word (C's render_rng_execute, render_rng_move): X4's Move of GameRender (VBI slot 10)
//! runs with the private word in place of the simulation's; every display module enters in order around it and
//! leaves in reverse, also when an exception unwinds; then the draws and the universe IDs it made are counted.
use core::cell::Cell as LocalCell;

use x4::c::{Opaque, Word};
use x4::data::{thread_state, universe_id, universe_id_map};
use x4::guard::{self, Flow};
use x4::{Address, CText, Ordering, gate, image, os, tls};

use super::c_api::{self, MoveFn};
use super::state::{IN_SLOT, SLOT_THREAD, STATE};
use super::steps_count::distance;
use super::types::{Mode, UNKNOWN_STEPS};
use crate::perf::v3_faction_picture;

/// The frame counters start again at a new tick.
pub(super) fn frame_note() {
    if gate::tick() != STATE.frame.get() {
        STATE.frame.set(gate::tick());
        STATE.frame_calls.set(0);
        STATE.frame_steps.set(0);
        STATE.frame_ids.set(0);
    }
}

/// The display modules' leaves in reverse order of their enters (C's __finally, before the word comes back).
struct Entered {
    /// predict_present_enter's answer.
    presented: i32,
    /// rdisp_enter's answer.
    displayed: i32,
    /// rdisp_follow_enter's answer.
    followed: i32,
    /// rdisp_others_enter's answer.
    others: i32,
    /// rshot_enter's answer.
    shots: i32,
    /// rfoot_enter's answer.
    foot: i32,
    /// rradar_enter's answer.
    radar: i32,
    /// paimp_enter's answer.
    aimed: i32,
    /// scl_ring_enter's answer.
    ring: i32,
}

/// Every display module's sample, then their enters in C's order.
fn modules_enter() -> Entered {
    c_api::display_sample();
    c_api::smooth_sample();
    c_api::shots_sample();
    c_api::foot_sample();
    let presented = c_api::present_enter();
    let displayed = c_api::display_enter();
    let followed = c_api::follow_enter(displayed);
    let others = c_api::others_enter();
    let shots = c_api::shots_enter();
    let foot = c_api::foot_enter();
    let radar = c_api::radar_enter();
    let aimed = c_api::aim_enter();
    // native_gate_display_clock: this frame's display time for the named draws.
    c_api::display_clock_enter();
    let ring = c_api::ring_enter();
    Entered { presented, displayed, followed, others, shots, foot, radar, aimed, ring }
}

/// X4MP_PICTURE=4: X4's call inside display scopes; modes 3..=6 acquire SCOPE via window::job_scope_take.
/// For Client 2 (`pres = Some`), skips drawing if SCOPE timed out so we never draw an un-scoped P1 view.
pub(super) fn scoped(pres: Option<(crate::perf::pres_hooks::PresBinding, u32)>, body: impl FnOnce()) -> bool {
    use crate::perf::background::window;
    let owner = window::job_scope_take();
    if owner == Some(false) {
        if pres.is_some() {
            return false;
        }
        body();
        return true;
    }
    let entered = modules_enter();
    SLOT_THREAD.store(os::thread_id(), Ordering::Release);
    IN_SLOT.swap(1, Ordering::SeqCst);
    guard::finally(
        || match pres {
            Some((binding, bank)) => {
                crate::perf::pres_hooks::with_helper_scope(binding, bank, body).is_some()
            }
            None => {
                body();
                true
            }
        },
        || {
            IN_SLOT.swap(0, Ordering::SeqCst);
            SLOT_THREAD.store(0, Ordering::Release);
            modules_leave(&entered);
            if owner == Some(true) {
                window::job_scope_give();
            }
        },
    )
}

/// Every display module's leave, in reverse.
fn modules_leave(entered: &Entered) {
    c_api::ring_leave(entered.ring);
    c_api::display_clock_leave();
    c_api::aim_leave(entered.aimed);
    c_api::radar_leave(entered.radar);
    c_api::foot_leave(entered.foot);
    c_api::shots_leave(entered.shots);
    c_api::others_leave(entered.others);
    c_api::follow_leave(entered.followed);
    c_api::display_leave(entered.displayed);
    c_api::present_leave(entered.presented);
}

/// One wrapped call of slot 10: `original(object)` inside the presentation scope with `word` (the caller's X4 word)
/// holding the private word when split; `inserts` is the AutoIDMap's insert count (None: no map).
pub fn execute(original: Option<MoveFn>, object: Opaque, word: Word<u64>, inserts: Option<Word<u64>>) {
    let split = STATE.mode.get() == Mode::SPLIT;
    let caller = word.get();
    let start = if split { STATE.word.get() } else { caller };
    let ids = inserts.map_or(0, Word::get);
    let after = LocalCell::new(start);
    frame_note();
    STATE.entry.set(caller);
    STATE.calls.bump();
    STATE.frame_calls.bump();
    // Slot 10's time (gate.render_split).
    let slot_begin = os::performance_counter();
    let entered = modules_enter();
    guard::finally_flow(
        || {
            if split {
                word.set(start);
            }
            SLOT_THREAD.store(os::thread_id(), Ordering::Release);
            IN_SLOT.swap(1, Ordering::SeqCst);
            c_api::present_render_call(original, object);
            c_api::foot_frame();
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            IN_SLOT.swap(0, Ordering::SeqCst);
            SLOT_THREAD.store(0, Ordering::Release);
            modules_leave(&entered);
            after.set(word.get());
            if split {
                STATE.word.set(after.get());
                word.set(caller);
            }
            STATE.exit.set(word.get());
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
                STATE.stage.set(CText::of(c"exception"));
            }
            os::set_last_error(error);
        },
    );
    let slot_end = os::performance_counter();
    c_api::slot10_done(slot_end.wrapping_sub(slot_begin));
    counts_add(start, after.get(), ids, inserts);
    STATE.stage.set(CText::of(c"done"));
}

/// The call's generator steps and the IDs it made, into the totals and the frame's.
pub(super) fn counts_add(start: u64, after: u64, ids: u64, inserts: Option<Word<u64>>) {
    let steps = distance(start, after);
    if steps == UNKNOWN_STEPS {
        STATE.unknown.bump();
    } else {
        STATE.steps.set(STATE.steps.get().wrapping_add(steps));
        STATE.frame_steps.set(STATE.frame_steps.get().wrapping_add(steps));
    }
    if let Some(inserts) = inserts {
        let added = inserts.get().wrapping_sub(ids);
        STATE.ids.set(STATE.ids.get().wrapping_add(added));
        STATE.frame_ids.set(STATE.frame_ids.get().wrapping_add(added));
    }
}

/// X4's Move of GameRender, which our entry replaces.
pub fn x4_move() -> Address {
    image::address(x4::data::game_render::function::MOVE.rva)
}

/// X4's Move of GameRender through its vtable entry while ours (C's render_rng_move): wrapped on X4's frame thread
/// (its view selector 1), the original alone when disarmed or on another thread.
pub fn move_wrapped(object: Opaque) {
    let original = x4_move().as_c_fn::<MoveFn>();
    if STATE.active.load(Ordering::SeqCst) == 0 {
        original.expect("RENDER_RNG_MOVE")(object);
        return;
    }
    let block = tls::x4_block();
    if block.is_null() || block.offset(thread_state::VIEW_SELECTOR).load_plain::<u32>() != 1 {
        STATE.foreign.bump();
        original.expect("RENDER_RNG_MOVE")(object);
        return;
    }
    let word = Word::at(block.offset(thread_state::RNG_STATE)).expect("the frame thread's word");
    c_api::ui_frame(word);
    let slot10_start = os::performance_counter();
    // X4MP_PATH_EARLY=3: the radar's search beside the menus is home before anything of the picture.
    crate::perf::pipe_path::early::picture_begins();
    // X4MP_PICTURE_WINDOW=4..=6: the window's job joined first, so the sample below reads the bank put back.
    crate::perf::background::window::before_sample();
    // X4MP_PICTURE_RING: the step's display sample, once a step, before the stage's early picture can consume it.
    crate::presentation::render::render_display::step_point();
    // X4MP_PICTURE_WINDOW: the presentation window's fence; its receipt is this frame's only.
    crate::perf::background::window::slot10();
    if super::early::consume(object, word) {
        if v3_faction_picture::maps::due() {
            // The map scenes of a player with an own company, in the scopes of an ordinary slot 10 (the HUD boxes too).
            execute(Some(v3_faction_picture::maps::draw), object, word, None);
        }
        let slot10_end = os::performance_counter();
        if slot10_end >= slot10_start {
            crate::perf::step_breakdown::record_picture((slot10_end - slot10_start) as u64);
        }
        crate::perf::step_parts::picture_ends();
        return;
    }
    let map = Address::new(image::load_value::<usize>(&universe_id::global::MAP));
    let inserts =
        if map.is_null() { None } else { Word::at(map.offset(universe_id_map::proposed::INSERT_COUNT)) };
    execute(original, object, word, inserts);
    crate::perf::step_parts::picture_ends();
}
