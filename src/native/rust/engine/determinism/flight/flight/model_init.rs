//! Every new Steering model: X4's constructor through the thunk, then its wander started straight ahead; a
//! fixture's model gets the constructor's two angles drawn on a keyed word, once per model lifetime (C's
//! flight_wander_start, flight_init_model, flight_init_generation, flight_construct_observe,
//! flight_construct).
use x4::c::Opaque;
use x4::data::{flight_control_model, random, steering_flight_control_model as steering};
use x4::{Address, Ordering, call, gate, image};

use super::c_api;
use super::faults_log::fault;
use super::identity_check::{identity, retire};
use super::state::STATE;
use super::types::{
    ACTOR_SLOTS, CTOR_SLOT, CtorFn, FAULT_CONSTRUCT, FAULT_STALE_AGENT, INIT_DOMAIN, RandomFn, Sample,
};
use crate::perf::sector_owner::dice;

/// X4's float draw (C's `(flight_random_fn)(X4P(X4_RVA_RANDOM_FLOAT_RANGE))`).
pub fn x4_random() -> RandomFn {
    call::function::<RandomFn>(&random::function::FLOAT_RANGE)
}

/// The vtable a Steering model has (C's `X4P(FLIGHT_ENTRY) - UPDATE_SLOT_OFFSET`).
pub fn steering_vtable() -> Address {
    let entry = image::address(steering::proposed::site::VTABLE_UPDATE.rva);
    Address::new(entry.value().wrapping_sub(steering::proposed::UPDATE_SLOT_OFFSET as usize))
}

/// A new model's wander angles at 0, straight ahead, on every PC (only the wander reads them); in a session.
pub fn wander_start(model: Address) {
    if model.is_null() || !gate::active() {
        return;
    }
    model.offset(steering::WANDER_ANGLES).store_plain::<[u8; 8]>([0; 8]);
    STATE.wander_starts.fetch_add(1, Ordering::SeqCst);
}

/// The constructor's two angles of `model` drawn on the keyed word (X4's two draws with its float limits),
/// once per model: the sample remembers the model and counts the generation.
pub fn init_model(random: RandomFn, s: &Sample, actor: u32, model: Address) {
    if s.initialized_model.get() == model {
        return;
    }
    let generation = s.init_generation.get().wrapping_add(1);
    let mut rng = c_api::actor_seed(INIT_DOMAIN, 0, actor, generation, 0, 0);
    let azimuth_limit = f32::from_bits(steering::proposed::WANDER_AZIMUTH_LIMIT);
    let polar_limit = f32::from_bits(steering::proposed::WANDER_POLAR_LIMIT);
    let azimuth = random(&mut rng, azimuth_limit);
    let polar = random(&mut rng, polar_limit);
    model.offset(steering::WANDER_ANGLES).store_plain::<f32>(azimuth);
    model.offset(steering::WANDER_POLAR).store_plain::<f32>(polar);
    s.initialized_model.set(model);
    s.init_generation.set(generation);
    STATE.inits.fetch_add(1, Ordering::SeqCst);
}

/// A placement construction is a new lifetime even at the same address: the model drawn again.
pub fn init_generation(random: RandomFn, s: &Sample, actor: u32, model: Address) {
    s.initialized_model.set(Address::NULL);
    s.model.set(model);
    init_model(random, s, actor, model);
}

/// The construction checks of a fixture: the constructor returned the model, the model's Agent is `agent` and
/// its vtable the Steering one.
fn construction_ok(result: Address, model: Address, agent: Address) -> bool {
    result == model
        && model.offset(flight_control_model::proposed::AGENT).read::<Address>() == Some(agent)
        && model.read::<Address>() == Some(steering_vtable())
}

/// A fixture's model constructed in an admitted frame: a stale fixture retired, a wrong construction a fatal
/// fault, else the angles drawn for the new lifetime.
pub fn construct_observe(random: RandomFn, result: Address, model: Address, agent: Address) {
    if !gate::active() || gate::boot_phase() != 3 {
        return;
    }
    for i in 0..ACTOR_SLOTS as u32 {
        let s = &STATE.samples[i as usize];
        if s.agent.get() != agent {
            continue;
        }
        let (same, other) = identity(i, agent);
        if !same {
            retire(i, FAULT_STALE_AGENT, other);
            continue;
        }
        if !construction_ok(result, model, agent) {
            fault(FAULT_CONSTRUCT, i + 1, other, true);
            return;
        }
        init_generation(random, s, i + 1, model);
        STATE.ctor_calls.fetch_add(1, Ordering::SeqCst);
        break;
    }
}

/// X4 calls this through the constructor's jump (thunk slot 640): X4's constructor, the wander start, the
/// fixture's draw (C's flight_construct).
pub fn construct(model: Opaque, agent: Opaque) -> Opaque {
    let original = CTOR_SLOT.original::<CtorFn>().expect("flight thunk slot 640");
    let before = dice::model_begins();
    let result = original(model, agent);
    dice::model_made(before);
    let at = Address::new(result.value());
    wander_start(at);
    construct_observe(x4_random(), at, Address::new(model.value()), Address::new(agent.value()));
    result
}
