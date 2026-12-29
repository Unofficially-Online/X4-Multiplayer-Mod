//! The Moves X4 calls through our vtable entries (C's ship_move, ship_execute, ship_ml_fixture_of, ship_ml_move): a
//! fixture ship's Move on its keyed word; any other ship in actor_all's scope in an admitted frame on the UI thread,
//! else X4's own Move.
use x4::c::{Opaque, Word};
use x4::data::{component, ship};
use x4::guard::{self, Flow};
use x4::{Address, Ordering, gate, os, tls};

use super::c_api;
use super::state::STATE;
use super::types::{ACTOR_CAPACITY, DOMAIN, MoveFn, PHASE_ADMITTED, SampleCells};
use crate::perf::fight_move::batch::{self, What};
use crate::perf::fight_move::stations;

/// X4's own Move of a ship.
pub fn x4_move() -> MoveFn {
    ship::function::MOVE.as_c_fn::<MoveFn>()
}

/// An admitted frame on the UI thread.
fn in_frame() -> bool {
    gate::active() && gate::boot_phase() == PHASE_ADMITTED && gate::on_frame_thread()
}

/// The fixture slot (0-based) whose component is `this` with the runtime ID it was filled with.
fn fixture_slot(this: Opaque) -> Option<usize> {
    let object = Address::new(this.value());
    (0..ACTOR_CAPACITY).find(|&i| {
        c_api::actor_component(i as u32) == object
            && object.offset(component::RUNTIME_ID.offset).load_plain::<u64>() == c_api::actor_id(i as u32)
    })
}

/// One more failure counted by the UI thread (C's plain `++ship_failures`).
fn failure_count() {
    STATE.failures.store(STATE.failures.load(Ordering::Relaxed).wrapping_add(1), Ordering::Relaxed);
}

/// The small and extra-large hook: a fixture ship keyed here; any other in actor_all's scope or as X4's.
pub fn move_apply(this: Opaque) {
    if stations::leaving(this) {
        return;
    }
    let original = x4_move();
    let gated = in_frame();
    let slot = if gated { fixture_slot(this) } else { None };
    let Some(slot) = slot else {
        if gated && batch::collect(this, What::Ship) {
            return;
        }
        if gated && c_api::actor_all_on() {
            c_api::actor_all_ship_execute(original, this);
        } else {
            original(this);
        }
        return;
    };
    let sample = &STATE.samples[slot];
    if sample.tick.get() != gate::tick() {
        sample.tick.set(gate::tick());
        sample.calls.set(0);
    }
    sample.calls.bump();
    STATE.calls.bump();
    let rng = Word::<u64>::at(tls::random_word_address());
    if rng.is_none() {
        failure_count();
    }
    execute(original, sample, slot as u32 + 1, rng, this);
}

/// X4's Move with fixture ship `actor`'s keyed word; the caller's word comes back even when Move unwinds.
pub fn execute(original: MoveFn, sample: &SampleCells, actor: u32, rng: Option<Word<u64>>, this: Opaque) {
    let saved = rng.map_or(0, Word::get);
    let restore_rng = STATE.seeded.get() != 0 && rng.is_some();
    c_api::ship_depth_enter();
    guard::finally_flow(
        || {
            if restore_rng && let Some(word) = rng {
                word.set(c_api::actor_seed(DOMAIN, gate::tick(), actor, sample.calls.get()));
            }
            sample.rng_before.set(rng.map_or(0, Word::get));
            original(this);
            sample.rng_after.set(rng.map_or(0, Word::get));
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            c_api::ship_depth_leave();
            if restore_rng && let Some(word) = rng {
                word.set(saved);
            }
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
            os::set_last_error(error);
        },
    );
}

/// `this` is a fixture actor's component with its runtime ID (C's ship_ml_fixture_of).
fn ml_fixture_of(this: Opaque) -> bool {
    fixture_slot(this).is_some()
}

/// The medium and large hook: a fixture actor's Move as X4's; any other in actor_all's scope in an admitted frame
/// on the UI thread; else X4's.
pub fn ml_move_apply(this: Opaque) {
    if stations::leaving(this) {
        return;
    }
    let original = STATE.ml_original_test.get().unwrap_or_else(x4_move);
    STATE.ml_calls.fetch_add(1, Ordering::SeqCst);
    let gated = STATE.ml_installed.get() != 0 && in_frame();
    if gated && ml_fixture_of(this) {
        STATE.ml_fixture.fetch_add(1, Ordering::SeqCst);
        original(this);
        return;
    }
    if gated && batch::collect(this, What::Ship) {
        return;
    }
    if gated && c_api::actor_all_on() {
        STATE.ml_keyed.fetch_add(1, Ordering::SeqCst);
        match STATE.ml_scope_test.get() {
            Some(scope) => scope(Some(original), this),
            None => c_api::actor_all_ship_execute(original, this),
        }
        return;
    }
    STATE.ml_native.fetch_add(1, Ordering::SeqCst);
    original(this);
}
