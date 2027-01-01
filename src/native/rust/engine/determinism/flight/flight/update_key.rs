//! X4's Steering update through our vtable entry: the diagnostic's observer around it, the dock rows' note,
//! the thread's current model and slot set for its length; then a fixture ship's update recorded and run on a
//! keyed word, another ship's keyed by actor_all, or X4's own (C's flight_seed, flight_execute,
//! flight_update, flight_update_body). The pathing threads.
use core::ffi::c_void;

use x4::c::{Opaque, Word};
use x4::data::{navigation_agent, pathing_manager, steering_flight_control_model as steering, thread_state};
use x4::guard::{self, Flow};
use x4::{Address, Ordering, call, gate, image, os, tls};

use crate::determinism::flight::dock_pause;
use crate::determinism::flight::spline_phase::beside;

use super::avoidance_read::read_avoidance;
use super::c_api;
use super::faults_log::fault;
use super::identity_check::sample_for;
use super::state::STATE;
use super::types::*;

/// X4's Steering update (C's `(flight_fn)(X4P(FLIGHT_UPDATE))`).
pub fn original() -> FlightFn {
    call::function::<FlightFn>(&steering::function::STEP)
}

/// An admitted frame (C's `stats.active && boot_phase == 3`).
fn admitted() -> bool {
    gate::active() && gate::boot_phase() == 3
}

/// The keyed word of a fixture's update: (tick, ship, call ordinal).
pub fn seed(tick: u64, actor: u32, ordinal: u64) -> u64 {
    c_api::actor_seed(DOMAIN, tick, actor, 0, ordinal, 0)
}

/// X4's update of fixture `actor` on its keyed word, fresh obstacles and the full update by the switches;
/// the caller's word comes back even when it unwinds (a fault row, fatal when keyed).
#[allow(clippy::too_many_arguments)] // C's flight_execute: X4's six arguments and the module's four
pub fn execute(
    original: FlightFn,
    sample: &Sample,
    actor: u32,
    rng: Option<Word<u64>>,
    model: Opaque,
    slot: Opaque,
    dt: f32,
    time: f64,
    cheap: u8,
    player: u8,
) {
    let saved = rng.map_or(0, Word::get);
    // The restore belongs to this call, even if the stop changes the options before an exception arrives.
    let keyed = STATE.seeded.is_set();
    let restore_rng = keyed && rng.is_some();
    guard::finally_flow(
        || {
            if restore_rng && let Some(word) = rng {
                word.set(seed(gate::tick(), actor, sample.calls.get()));
            }
            sample.rng_before.set(rng.map_or(0, Word::get));
            // Wrecks have no live pathing cache: fresh contact geometry, not Gravidar's timing.
            if STATE.avoidance_refresh.is_set() {
                Address::new(model.value()).offset(steering::OBSTACLES_TIME).store_plain::<f64>(-1.0);
                STATE.refreshes.fetch_add(1, Ordering::SeqCst);
            }
            original(model, slot, dt, time, if STATE.full.is_set() { 0 } else { cheap }, player);
            sample.rng_after.set(rng.map_or(0, Word::get));
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            if restore_rng && let Some(word) = rng {
                word.set(saved);
            }
            if abnormal {
                fault(FAULT_UNWIND, actor, 0, keyed);
            }
            os::set_last_error(error);
        },
    );
}

/// X4 calls this through the swapped entry for every Steering update: the observer around it, the dock note, `dock_pause`,
/// the thread's current model and slot for its length (the outer ones back, also on an exception).
pub fn update(model: Opaque, slot: Opaque, dt: f32, time: f64, cheap: u8, player: u8) {
    beside::model_moves();
    let outer_model = c_api::flight_current_model.get();
    let outer_slot = c_api::flight_current_slot.get();
    let observer = Address::new(c_api::observer()).as_c_fn::<ObserverFn>();
    if let Some(observe) = observer {
        observe(model, slot, 0, cheap);
    }
    let mut asks = None;
    if admitted() {
        c_api::ptf_gate_note(Address::new(model.value()), time, cheap);
        asks = dock_pause::before(Address::new(model.value()));
    }
    c_api::flight_current_model.set(model.value() as *mut c_void);
    c_api::flight_current_slot.set(slot.value() as *mut c_void);
    guard::finally(
        || update_body(model, slot, dt, time, cheap, player),
        || {
            c_api::flight_current_model.set(outer_model);
            c_api::flight_current_slot.set(outer_slot);
        },
    );
    if let Some(before) = &asks {
        dock_pause::after(Address::new(model.value()), before, time);
    }
    if let Some(observe) = observer {
        observe(model, slot, 1, cheap);
    }
}

/// The update decided and run (C's flight_update_body).
fn update_body(model: Opaque, slot: Opaque, dt: f32, time: f64, cheap: u8, player: u8) {
    let at = Address::new(model.value());
    let original = original();
    let enter = STATE.steer_seq.fetch_add(1, Ordering::SeqCst) + 1;
    let found = if admitted() { sample_for(at) } else { None };
    let Some((sample, actor)) = found else {
        if admitted() && c_api::all_on() != 0 {
            let rng = c_api::all_tls_rng();
            c_api::all_execute(original as usize, model, slot, dt, time, cheap, player, rng);
        } else {
            original(model, slot, dt, time, cheap, player);
        }
        return;
    };
    sample_before(sample, actor, at, Address::new(slot.value()), dt, time, cheap, player, enter);
    let block = tls::x4_block();
    let rng = if block.is_null() { None } else { Word::at(block.offset(thread_state::RNG_STATE)) };
    execute(original, sample, actor, rng, model, slot, dt, time, cheap, player);
    sample.seq_out.set((STATE.steer_seq.fetch_add(1, Ordering::SeqCst) + 1) as u64);
    if !read_avoidance(sample, at, 1) {
        fault(FAULT_AVOIDANCE_AFTER, actor, 0, false);
    }
    sample.after.set(Address::new(slot.value()).load_plain::<[u32; SLOT_WORDS]>());
    STATE.calls.fetch_add(1, Ordering::SeqCst);
}

/// The behaviour's vtable as a 9.00 RVA: the behaviour, else the fallback one; 0 without either.
fn behaviour_rva(model: Address) -> u64 {
    let mut behaviour = model.offset(steering::BEHAVIOUR).load_plain::<Address>();
    if behaviour.is_null() {
        behaviour = model.offset(steering::BEHAVIOUR_FALLBACK).load_plain::<Address>();
    }
    if behaviour.is_null() { 0 } else { image::rva900_of(behaviour.load_plain::<Address>()) as u64 }
}

/// The sample's counts and its before half (the call, slot, model, limits, behaviour, obstacles, thread,
/// counter, banks): plain reads of what X4 handed over, as C's memcpy.
#[allow(clippy::too_many_arguments)] // the update's arguments and the counter at entry
fn sample_before(
    s: &Sample,
    actor: u32,
    model: Address,
    slot: Address,
    dt: f32,
    time: f64,
    cheap: u8,
    player: u8,
    enter: i64,
) {
    if s.tick.get() != gate::tick() {
        s.tick.set(gate::tick());
        s.calls.set(0);
        s.cheap.set(0);
        s.applied_cheap.set(0);
    }
    s.calls.bump();
    s.cheap.set(s.cheap.get().wrapping_add(u64::from(cheap != 0)));
    let applied = !STATE.full.is_set() && cheap != 0;
    s.applied_cheap.set(s.applied_cheap.get().wrapping_add(u64::from(applied)));
    s.dt.set(dt.to_bits());
    s.before.set(slot.load_plain::<[u32; SLOT_WORDS]>());
    s.time_bits.set(time.to_bits());
    s.last_cheap.set(cheap);
    s.last_player.set(player);
    let agent = s.agent.get();
    let limits = agent.offset(navigation_agent::LIMITS);
    s.model_before.set(model.load_plain::<[u32; MODEL_WORDS]>());
    s.agent_limits.set(limits.load_plain::<[u32; LIMIT_WORDS]>());
    s.slot_before.set(slot.load_plain::<[u32; BLOCK_WORDS]>());
    s.params_before.set(limits.load_plain::<[u32; BLOCK_WORDS]>());
    s.behaviour_rva.set(behaviour_rva(model));
    // Clear the known pointer fields; the rest are local diagnostics.
    s.model_before.with_mut(|words| {
        words[..MODEL_POINTERS / 4].fill(0);
        words[MODEL_BEHAVIOURS / 4..(MODEL_BEHAVIOURS + MODEL_BEHAVIOURS_SIZE) / 4].fill(0);
    });
    if !read_avoidance(s, model, 0) {
        fault(FAULT_AVOIDANCE_BEFORE, actor, 0, false);
    }
    let block = tls::x4_block();
    s.tls_time.set(0);
    s.tls_view.set(0);
    if !block.is_null() {
        s.tls_time.set(block.offset(thread_state::GAME_TIME).load_plain::<u64>());
        s.tls_view.set(block.offset(thread_state::VIEW_SELECTOR).load_plain::<u32>());
    }
    s.seq_in.set(enter as u64);
    s.thread.set(os::thread_id());
    s.slot_rel.set(slot.value().wrapping_sub(agent.value()) as u64);
    s.bank_read.set(u32::MAX);
    s.bank_write.set(u32::MAX);
    let read = image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva);
    let write = image::address(pathing_manager::global::STATE_BUFFER_INDEX_WRITE.rva);
    // C ignores whether each read worked (a failed read leaves u32::MAX, or a partial word).
    if let Some(bank) = read.read::<u32>() {
        s.bank_read.set(bank);
    }
    if let Some(bank) = write.read::<u32>() {
        s.bank_write.set(bank);
    }
}
