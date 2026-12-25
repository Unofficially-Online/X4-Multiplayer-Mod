//! X4's timer call through the thunk, decided: the gate's work only on the frame thread in admitted frames; a
//! battle fixture actor's call, any other keyed object's call, or X4's own schedule.
use x4::c::Word;
use x4::data::{component, thread_state};
use x4::{Address, gate, tls};

use super::c_api;
use super::state::STATE;
use super::timer_apply::Original;
use super::types::ACTOR_SLOTS;
use super::{failure_count, fixture_apply, objects_apply};
use crate::perf::fight_move::later::{Kind, later};

/// X4 calls this for `object` through thunk slot 576 (attention_refresh), on any thread.
pub fn refresh(object: Address) {
    if later(Kind::Attention, object.value(), 0) {
        return;
    }
    let original = Original::Thunk;
    let admitted = gate::active() && gate::boot_phase() == 3 && gate::on_frame_thread();
    let actor = if admitted { fixture_actor_find(object) } else { 0 };
    if actor == 0 && admitted && STATE.objects.armed.is_set() {
        let block = tls::x4_block();
        let rng = random_word_find(block);
        let time = if rng.is_some() {
            block.offset(thread_state::GAME_TIME).read::<f64>().unwrap_or(f64::NAN)
        } else {
            f64::NAN
        };
        objects_apply::apply(original, object, rng, time);
        return;
    }
    if actor == 0 {
        original.apply(object);
        return;
    }
    fixture_refresh(original, object, actor);
}

/// The fixture actor (1-based) whose component is `object` and whose runtime ID still matches; 0 none.
fn fixture_actor_find(object: Address) -> u32 {
    for slot in 0..ACTOR_SLOTS as u32 {
        if object == c_api::actor_component(slot)
            && object.offset(component::RUNTIME_ID.offset).read::<u64>() == Some(c_api::actor_id(slot))
        {
            return slot + 1;
        }
    }
    0
}

/// This thread's X4 random word inside its X4 block (C's `tls && tls[0] ? tls[0] + RNG_STATE : NULL`).
fn random_word_find(block: Address) -> Option<Word<u64>> {
    if block.is_null() { None } else { Word::at(block.offset(thread_state::RNG_STATE)) }
}

/// A fixture actor's call: its sample's per-tick count, then the seeded call, or X4's own when the thread has no
/// random word or no finite game time (a failure).
fn fixture_refresh(original: Original, object: Address, actor: u32) {
    let sample = &STATE.fixture.samples[actor as usize - 1];
    if sample.tick.get() != gate::tick() {
        sample.tick.set(gate::tick());
        sample.calls.set(0);
    }
    sample.calls.bump();
    STATE.fixture.calls.bump();
    let block = tls::x4_block();
    let rng = random_word_find(block);
    let time = rng.and_then(|_| block.offset(thread_state::GAME_TIME).read::<f64>());
    let Some(time) = time.filter(|time| time.is_finite()) else {
        failure_count();
        original.apply(object);
        return;
    };
    sample.time.set(time.to_bits());
    fixture_apply::execute(original, sample, actor, rng, object, time);
}
