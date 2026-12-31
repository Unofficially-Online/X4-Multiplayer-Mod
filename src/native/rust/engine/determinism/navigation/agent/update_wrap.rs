//! X4's Agent update through the thunk, decided: the thread's current Agent set around it (path_transforms'
//! rows name the ship), then a fixture ship's keyed update, another ship's keyed by actor_all, or X4's own
//! (agent_update). Any pathing thread.
use core::ffi::c_void;

use x4::c::{Opaque, Word};
use x4::data::{navigation_agent, thread_state};
use x4::guard::{self, Flow};
use x4::{Address, Ordering, call, gate, tls};

use super::c_api;
use super::ship_identify::identify;
use super::state::STATE;
use super::types::{ACTOR_SLOTS, AgentFn, LIMIT_WORDS};
use super::update_key::execute;
use crate::perf::pipe_path::early;

/// X4's Agent update (C's `(agent_fn)(X4P(AGENT_ORIGINAL))`).
fn original() -> AgentFn {
    call::function::<AgentFn>(&navigation_agent::function::UPDATE)
}

/// The Agent's limits words (a plain read of the Agent X4 handed over).
fn limits(agent: Address) -> [u32; LIMIT_WORDS] {
    agent.offset(navigation_agent::LIMITS).load_plain::<[u32; LIMIT_WORDS]>()
}

/// X4 calls this through thunk slot 256 for each Agent update: the thread's current Agent is `agent` for its
/// length and the outer one again after, also when an exception leaves it (C's __finally).
pub fn update(agent: Opaque, commands: Opaque, dt: f32, time: f64, cheap: u8) {
    let outer = c_api::agent_current.get();
    c_api::agent_current.set(agent.value() as *mut c_void);
    guard::finally_flow(
        || {
            update_body(agent, commands, dt, time, cheap);
            Flow::Done(())
        },
        |_| c_api::agent_current.set(outer),
    );
}

/// The fixture slot (0-based) whose ship's Agent is `agent`; only in admitted frames.
fn fixture_slot_find(agent: Address) -> Option<usize> {
    if !gate::active() || gate::boot_phase() != 3 {
        return None;
    }
    (0..ACTOR_SLOTS).find(|&i| STATE.samples[i].agent.get() == agent && identify(i as u32, agent))
}

/// The update decided and run (C's agent_update_body).
fn update_body(agent: Opaque, commands: Opaque, dt: f32, time: f64, cheap: u8) {
    let at = Address::new(agent.value());
    let original = original();
    let Some(index) = fixture_slot_find(at) else {
        if gate::active() && gate::boot_phase() == 3 && c_api::all_on() != 0 {
            c_api::all_execute(original as usize, agent, commands, dt, time, cheap, c_api::all_tls_rng());
        } else {
            original(agent, commands, dt, time, cheap);
        }
        return;
    };
    let sample = &STATE.samples[index];
    if sample.tick.get() != early::tick() {
        sample.tick.set(early::tick());
        sample.calls.set(0);
        sample.cheap.set(0);
        sample.applied_cheap.set(0);
    }
    sample.calls.bump();
    sample.cheap.set(sample.cheap.get().wrapping_add(u64::from(cheap != 0)));
    let applied = !STATE.patch.full.is_set() && cheap != 0;
    sample.applied_cheap.set(sample.applied_cheap.get().wrapping_add(u64::from(applied)));
    sample.dt.set(dt.to_bits());
    sample.time.set(time.to_bits());
    let block = tls::x4_block();
    let rng = if block.is_null() { None } else { Word::at(block.offset(thread_state::RNG_STATE)) };
    if rng.is_some() {
        sample.tls_time.set(block.offset(thread_state::GAME_TIME).load_plain::<u64>());
        sample.tls_view.set(block.offset(thread_state::VIEW_SELECTOR).load_plain::<u32>());
    }
    sample.limits_before.set(limits(at));
    if rng.is_none() {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
    }
    execute(original, sample, index as u32 + 1, rng, agent, commands, dt, time, cheap);
    sample.limits_after.set(limits(at));
    STATE.calls.fetch_add(1, Ordering::SeqCst);
}
