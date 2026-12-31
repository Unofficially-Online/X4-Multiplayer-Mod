//! One fixture ship's Agent update: the thread's random word seeded from (tick, ship, call number) and put
//! back after in a __finally, nested agents continuing actor_all's stream (agent_execute).
use x4::c::{Opaque, Word};
use x4::guard::{self, Flow};
use x4::{Ordering, os};

use super::c_api;
use super::state::STATE;
use super::types::{AgentFn, DOMAIN, Sample};
use crate::perf::pipe_path::early;

/// Run X4's update `original` for fixture actor `actor` (1-based), recording into `sample`. `rng` is the
/// thread's random word (None: C's NULL; then nothing is seeded); agent_full runs every update full.
#[allow(clippy::too_many_arguments)] // C's agent_execute: X4's five arguments and the module's four
pub fn execute(
    original: AgentFn,
    sample: &Sample,
    actor: u32,
    rng: Option<Word<u64>>,
    agent: Opaque,
    commands: Opaque,
    dt: f32,
    time: f64,
    cheap: u8,
) {
    let saved = rng.map_or(0, Word::get);
    let restore_rng = STATE.patch.seeded.is_set() && rng.is_some();
    c_api::set_depth(c_api::depth().wrapping_add(1)); // nested agents continue this stream (actor_all)
    guard::finally_flow(
        || {
            if restore_rng && let Some(word) = rng {
                word.set(c_api::actor_seed(DOMAIN, early::tick(), actor, 0, sample.calls.get(), 0));
            }
            sample.rng_before.set(rng.map_or(0, Word::get));
            original(agent, commands, dt, time, if STATE.patch.full.is_set() { 0 } else { cheap });
            sample.rng_after.set(rng.map_or(0, Word::get));
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            c_api::set_depth(c_api::depth().wrapping_sub(1));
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
