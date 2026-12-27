//! The listener X4 calls through our vtable entries (C's death_listener and death_execute): with 'all' every
//! ship's kill with a portable key on a word from (tick, key, reason); without it a fixture actor's kill on a
//! word from (tick, actor, call); every other kill as X4's. The word touched is the delivering thread's X4
//! random word (its TLS block +0x318, the word X4's listener draws the wreck's drift from); it comes back
//! after.
use x4::c::{Opaque, Word};
use x4::data::{component, ship, thread_state};
use x4::guard::{self, Flow};
use x4::{Address, Ordering, gate, os, tls};

use super::state::STATE;
use super::types::{ACTOR_CAPACITY, DeathFn, EVENTS, EventCells, FIXTURE_DOMAIN, PHASE_ADMITTED};
use super::{c_api, rows_note, seed_mix};
use crate::determinism::scripts::radar::target_asks::died;

/// X4's own kill listener of a ship.
pub fn x4_listener() -> DeathFn {
    ship::proposed::function::ON_KILL_EVENT.as_c_fn::<DeathFn>()
}

/// 'all' keys every ship now (C's `InterlockedCompareExchange(&death_all, 0, 0)`).
pub fn all_on() -> bool {
    STATE.all.load(Ordering::SeqCst) != 0
}

/// The fixture actor (1-based) whose component is `object` with the runtime ID it was filled with; 0 for
/// none.
fn fixture_actor(object: Address) -> u32 {
    let runtime_id = || object.offset(component::RUNTIME_ID.offset).read::<u64>();
    for slot in 0..ACTOR_CAPACITY as u32 {
        if c_api::actor_component(slot) == object && runtime_id() == Some(c_api::actor_id(slot)) {
            return slot + 1;
        }
    }
    0
}

/// One more failure counted by the UI thread (C's plain `++death_failures`).
fn failure_count() {
    STATE.failures.store(STATE.failures.load(Ordering::Relaxed).wrapping_add(1), Ordering::Relaxed);
}

/// Slot 8 of every ship class's vtable: X4's kill listener of ship `this`, keyed where it can be; what is left
/// of a large one goes into a row (`target_asks`).
pub fn listener(this: Opaque, source: Opaque, time: f64, reason: u32, killer: Opaque) {
    let ship = Address::new(this.value());
    let asked = if source == this { died::before(ship) } else { None };
    keyed_listener(this, source, time, reason, killer);
    died::after(ship, asked, reason);
}

/// X4's kill listener, keyed where it can be.
fn keyed_listener(this: Opaque, source: Opaque, time: f64, reason: u32, killer: Opaque) {
    c_api::cause_note(this, source, reason, killer);
    let original = x4_listener();
    let object = Address::new(this.value());
    let fixture_kill =
        gate::active() && gate::boot_phase() == PHASE_ADMITTED && source == this && gate::on_frame_thread();
    let actor = if fixture_kill { fixture_actor(object) } else { 0 };
    if actor == 0 || all_on() {
        if all_on() {
            if all_run(original, object, this, source, time, reason, killer) {
                return;
            }
            STATE.all_unkeyed.fetch_add(1, Ordering::SeqCst);
        }
        original(this, source, time, reason, killer);
        return;
    }
    fixture_run(original, actor, this, source, time, reason, killer);
}

/// 'all': the kill on a word from the tick, the ship's portable key and the reason (in the load too, a save
/// with a kill due then, at tick 0); false when it has no key here (then X4's listener runs as it is).
fn all_run(
    original: DeathFn,
    object: Address,
    this: Opaque,
    source: Opaque,
    time: f64,
    reason: u32,
    killer: Opaque,
) -> bool {
    let block = tls::x4_block();
    let word = if block.is_null() { None } else { Word::<u64>::at(block.offset(thread_state::RNG_STATE)) };
    let admitted = gate::boot_phase() == PHASE_ADMITTED;
    let mut key = 0;
    if gate::active()
        && (if admitted { gate::on_frame_thread() } else { gate::boot_mode() != 0 })
        && source == this
        && time.is_finite()
        && word.is_some()
        && let Some(runtime) = object.offset(component::RUNTIME_ID.offset).read::<u64>()
    {
        let mut klass = 0;
        key = c_api::world_identity_key(runtime, &mut klass);
    }
    let Some(word) = word.filter(|_| key != 0) else {
        return false;
    };
    let saved = word.get();
    if admitted {
        let clock = block.offset(thread_state::GAME_TIME).load_plain::<u64>();
        rows_note::all_note(gate::tick(), key, reason, time, clock);
    }
    guard::finally_flow(
        || {
            word.set(seed_mix::all_seed(gate::tick(), key, reason));
            original(this, source, time, reason, killer);
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            word.set(saved);
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
            os::set_last_error(error);
        },
    );
    STATE.all_keyed.fetch_add(1, Ordering::SeqCst);
    STATE.calls.bump();
    true
}

/// A fixture actor's kill: its record (the table, or the scratch record when full or in play mode), then X4's
/// listener on the actor's seed.
fn fixture_run(
    original: DeathFn,
    actor: u32,
    this: Opaque,
    source: Opaque,
    time: f64,
    reason: u32,
    killer: Opaque,
) {
    let mut event = &STATE.scratch;
    if c_api::play_mode() == 0 {
        let count = STATE.event_count.get();
        if count as usize == EVENTS {
            STATE.dropped.bump();
        } else {
            event = &STATE.events[count as usize];
            STATE.event_count.set(count + 1);
        }
    }
    event.clear();
    event.actor.set(actor);
    event.tick.set(gate::tick());
    let calls = &STATE.actor_calls[actor as usize - 1];
    calls.bump();
    event.call.set(calls.get());
    event.reason.set(reason);
    event.time.set(time.to_bits());
    STATE.calls.bump();
    let rng = Word::<u64>::at(tls::random_word_address());
    if rng.is_none() || !time.is_finite() {
        failure_count();
    }
    execute(original, event, rng, this, source, time, reason, killer);
}

/// X4's listener for a fixture actor's kill on the actor's seed (when seeded); the caller's word comes back
/// even when X4's listener unwinds.
#[allow(clippy::too_many_arguments)]
pub fn execute(
    original: DeathFn,
    event: &EventCells,
    rng: Option<Word<u64>>,
    this: Opaque,
    source: Opaque,
    time: f64,
    reason: u32,
    killer: Opaque,
) {
    let saved = rng.map_or(0, Word::get);
    let restore_rng = STATE.seeded.get() != 0 && rng.is_some();
    guard::finally_flow(
        || {
            if restore_rng && let Some(word) = rng {
                let seed =
                    c_api::actor_seed(FIXTURE_DOMAIN, event.tick.get(), event.actor.get(), event.call.get());
                word.set(seed);
            }
            event.before.set(rng.map_or(0, Word::get));
            original(this, source, time, reason, killer);
            event.after.set(rng.map_or(0, Word::get));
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
}
