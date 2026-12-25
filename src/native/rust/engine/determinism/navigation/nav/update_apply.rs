//! The wrapper X4 calls through the swapped vtable entry: X4's update of a fixture ship run on a keyed word,
//! with its first refresh made due; other ships through actor_all or X4's own update (C's nav_move, nav_execute).
use x4::c::{Opaque, Word};
use x4::data::navigation_controller;
use x4::guard::{self, Flow};
use x4::{Address, Ordering, gate, os, tls};

use super::actor_find::actor_find;
use super::c_api;
use super::state::STATE;
use super::types::{CadenceSample, DOMAIN, NavFn, SampleCells};
use crate::perf::fight_move::later::{Kind, later};
use crate::perf::v3_register::slots;

/// X4's own navigation upkeep.
fn x4_update() -> NavFn {
    navigation_controller::proposed::function::UPDATE.as_c_fn::<NavFn>()
}

/// An admitted frame on the UI thread (C's `stats.active && boot_phase == 3 && GetCurrentThreadId() == ui_thread`).
fn in_frame() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::on_frame_thread()
}

/// One more failure counted by the UI thread (C's plain `++nav_failures`).
fn failure_count() {
    STATE.failures.store(STATE.failures.load(Ordering::Relaxed).wrapping_add(1), Ordering::Relaxed);
}

/// The hook: X4's upkeep of the controller `object` at game time `time` (C's nav_move).
pub fn move_apply(object: Opaque, time: f64) {
    if later(Kind::Flight, object.value(), time.to_bits()) {
        return;
    }
    let controller = Address::new(object.value());
    let before = slots::before_move(controller);
    upkeep(object, controller, time);
    slots::after_move(controller, before);
}

/// X4's upkeep of `controller` (`object`), keyed for a fixture ship and by actor_all for the others.
fn upkeep(object: Opaque, controller: Address, time: f64) {
    let original = x4_update();
    let actor = if in_frame() { actor_find(controller) } else { 0 };
    let mut cadence = CadenceSample::default();
    if in_frame() {
        c_api::cadence_enter(controller, time, &mut cadence);
    }
    if actor == 0 {
        if in_frame() && c_api::actor_all_on() {
            c_api::actor_all_nav_execute(controller, time);
        } else {
            original(object, time);
        }
        c_api::cadence_leave(controller, &cadence, 1, 0);
        return;
    }
    let sample = &STATE.samples[actor as usize - 1];
    if !time.is_finite() {
        failure_count();
        original(object, time);
        c_api::cadence_leave(controller, &cadence, 0, actor);
        return;
    }
    if sample.tick.get() != gate::tick() {
        sample.tick.set(gate::tick());
        sample.calls.set(0);
    }
    sample.calls.bump();
    STATE.calls.bump();
    sample.time.set(time.to_bits());
    let rng = Word::<u64>::at(tls::random_word_address());
    if rng.is_none() {
        failure_count();
    }
    execute(original, sample, actor, rng, object, time);
    c_api::cadence_leave(controller, &cadence, 0, actor);
    c_api::snapshot_nav_observe(actor);
}

/// X4's update of fixture ship `actor` on its keyed word, its first refresh made due, the deadlines and words
/// around it recorded in `sample`; the thread's word put back after, also when X4 throws (C's nav_execute).
pub fn execute(
    original: NavFn,
    sample: &SampleCells,
    actor: u32,
    rng: Option<Word<u64>>,
    object: Opaque,
    time: f64,
) {
    let due = Address::new(object.value()).offset(navigation_controller::PARAMS_DUE);
    let saved = rng.map_or(0, Word::get);
    sample.deadline_before.set(due.load_plain::<u64>());
    sample.initialized.set(0);
    let slot = actor as usize - 1;
    if STATE.initial_refresh.get() != 0 && STATE.initialized.at(slot) == 0 {
        due.store_plain::<f64>(time - c_api::step_dt());
        STATE.initialized.set_at(slot, 1);
        STATE.inits.bump();
        sample.initialized.set(1);
    }
    let restore_rng = STATE.seeded.get() != 0 && rng.is_some();
    guard::finally_flow(
        || {
            if restore_rng && let Some(word) = rng {
                word.set(c_api::actor_seed(DOMAIN, gate::tick(), actor, sample.calls.get()));
            }
            sample.rng_before.set(rng.map_or(0, Word::get));
            original(object, time);
            sample.rng_after.set(rng.map_or(0, Word::get));
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            if restore_rng && let Some(word) = rng {
                word.set(saved);
            }
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
            os::set_last_error(error);
        },
    );
    sample.deadline_after.set(due.load_plain::<u64>());
}
