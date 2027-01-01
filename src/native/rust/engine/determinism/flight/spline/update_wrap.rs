//! Join pending spline work, then run the original update exactly once with the original arguments.
use x4::c::Opaque;
use x4::data::{flight_control_model, navigation_agent, spline_flight_control_model};
use x4::{Address, Ordering, call, gate};

use super::c_api;
use super::requests_read::pending;
use super::route_join::{join, join_pending};
use super::state::STATE;
use super::types::{ACTOR_SLOTS, AFTER, BEFORE, FIXTURE_TIMEOUT_MS, FlightFn, JOIN_ALL_TIMEOUT_MS, Sample};
use crate::determinism::flight::spline_phase::beside;
use crate::perf::pipe_path::early;

/// X4's spline model update (C's `(flight_fn)(X4P(SPLINE_UPDATE))`).
fn original() -> FlightFn {
    call::function::<FlightFn>(&spline_flight_control_model::function::UPDATE)
}

/// The Agent that owns `model`; None when unreadable.
fn model_agent(model: Address) -> Option<Address> {
    model.offset(flight_control_model::proposed::AGENT).read::<Address>()
}

/// An address as the pointer X4's update takes.
fn c_pointer(at: Address) -> Opaque {
    Opaque::of_value(at.value())
}

/// One more failure (a read or a wait); the gate stops on it.
fn failure() {
    STATE.failures.fetch_add(1, Ordering::SeqCst);
}

/// The model's and the slot's bytes into the sample's `half`; false when either is unreadable (the slot is
/// not read then, as C's `||`).
fn model_slot_read(sample: &Sample, model: Address, slot: Address, half: usize) -> bool {
    sample.model.with_mut(|words| model.read_slice(&mut words[half]))
        && sample.slot.with_mut(|words| slot.read_slice(&mut words[half]))
}

/// The Agent's flight parameters into the sample (C reads the whole 0x1a0 bytes from the limits on).
fn params_read(sample: &Sample, agent: Address) -> bool {
    sample.params.with_mut(|words| agent.offset(navigation_agent::LIMITS).read_slice(words))
}

/// A fixture ship's update: the sample's before half, the join, the refresh, X4's update with the applied
/// cheap flag, the after half (C's spline_observe).
#[allow(clippy::too_many_arguments)]
pub fn observe(
    original: FlightFn,
    sample: &Sample,
    model: Address,
    agent: Address,
    slot: Address,
    dt: f32,
    time: f64,
    cheap: u8,
    player: u8,
) {
    if sample.tick.get() != early::tick() {
        sample.tick.set(early::tick());
        sample.calls.set(0);
    }
    sample.calls.set(sample.calls.get() + 1);
    sample.cheap.set(u64::from(cheap));
    sample.applied_cheap.set(if STATE.refresh.is_set() { 0 } else { u64::from(cheap) });
    sample.player.set(u64::from(player));
    sample.waited.set(0);
    sample.dt.set(dt.to_bits());
    sample.time.set(time.to_bits());
    if !model_slot_read(sample, model, slot, BEFORE)
        || !params_read(sample, agent)
        || !pending(sample, model, BEFORE)
    {
        failure();
    }
    if STATE.join.is_set()
        && c_api::scw_phase_on.get() == 0
        && !join_pending(sample, model, FIXTURE_TIMEOUT_MS)
    {
        failure();
    }
    if STATE.refresh.is_set() {
        // Fresh obstacle geometry; contact membership and avoidance stay X4's.
        model.offset(spline_flight_control_model::proposed::OBSTACLES_TIME).store_plain::<f64>(-1.0);
        STATE.refreshes.fetch_add(1, Ordering::SeqCst);
    }
    // applied_cheap is 0 or X4's cheap byte: C's (unsigned char) cast keeps it.
    let applied_cheap = sample.applied_cheap.get() as u8;
    original(c_pointer(model), c_pointer(slot), dt, time, applied_cheap, player);
    if !model_slot_read(sample, model, slot, AFTER) || !pending(sample, model, AFTER) {
        failure();
    }
    STATE.calls.fetch_add(1, Ordering::SeqCst);
}

/// Any other update: the join for all (admitted frames only, `gated`) before the update.
#[allow(clippy::too_many_arguments)]
pub fn other(
    original: FlightFn,
    model: Address,
    slot: Address,
    dt: f32,
    time: f64,
    cheap: u8,
    player: u8,
    gated: bool,
    timeout_ms: u32,
) {
    if gated && STATE.join_all.is_set() && c_api::scw_phase_on.get() == 0 {
        let joined = join(model, timeout_ms, &STATE.all);
        if !joined.ok {
            STATE.all_failures.fetch_add(1, Ordering::SeqCst);
            failure();
        }
    }
    original(c_pointer(model), c_pointer(slot), dt, time, cheap, player);
}

/// The fixture slot whose ship's Agent is `agent` (only in admitted frames); None when no fixture ship's.
fn fixture_slot_find(agent: Address) -> Option<usize> {
    (0..ACTOR_SLOTS)
        .find(|&i| c_api::fixture_agent(i as u32) == agent && c_api::agent_identity(i as u32, agent) != 0)
}

/// X4 calls this through the swapped vtable entry for every spline model's update (C's spline_update).
pub fn update(model: Address, slot: Address, dt: f32, time: f64, cheap: u8, player: u8) {
    beside::model_moves();
    let original = original();
    let gated = gate::active() && gate::boot_phase() == 3;
    let fixture = if gated {
        model_agent(model).and_then(|agent| fixture_slot_find(agent).map(|index| (index, agent)))
    } else {
        None
    };
    if let Some((index, agent)) = fixture {
        if agent.offset(navigation_agent::FLIGHT_MODEL).read::<Address>() == Some(model) {
            observe(original, &STATE.samples[index], model, agent, slot, dt, time, cheap, player);
            return;
        }
        failure();
    }
    other(original, model, slot, dt, time, cheap, player, gated, JOIN_ALL_TIMEOUT_MS);
}
