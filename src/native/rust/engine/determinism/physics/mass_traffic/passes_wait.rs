//! Wait for a confirmed ready byte, then inspect the worker's random stream while the pass is idle.
use x4::c::LargeInteger;
use x4::data::thread_state;
use x4::{Address, lockstep, os};

use super::c_api::{self, PassRef};
use super::types::{OBSERVE, OFF, STALL_MS, SYNC};
use super::{join_apply, stalls_sample};
use crate::perf::sector_owner::pictures;

/// The two callers have different fallbacks for an unavailable performance frequency.
pub fn microseconds(start: i64, now: i64, frequency: i64) -> Option<i64> {
    (frequency != 0).then(|| now.wrapping_sub(start).wrapping_mul(1_000_000).wrapping_div(frequency))
}

/// Record the distance from the previous seed or observation, preserving draws on unknown distances. `zones`: how often the
/// zones drew, each from a word of its own; `u64::MAX`: they had none.
fn count_draws(pass: PassRef, sync: bool, word: u64, zones: u64) {
    let from = if sync { pass.fields().seed.get() } else { pass.fields().word.get() };
    let previous = if sync { pass.fields().seeded.get() } else { pass.fields().sampled.get() };
    if previous == 0 {
        return;
    }
    let distance = if zones == u64::MAX { c_api::distance(from, word) } else { zones };
    if distance == u64::MAX {
        pass.fields().draws_unknown.bump();
    } else {
        pass.fields().draws.set(distance);
        pass.fields().total_draws.set(pass.fields().total_draws.get().wrapping_add(distance));
    }
}

/// Count the completed pass's draws and seed only synchronized passes for the next one.
pub fn rng_point(pass: PassRef, tick: u64) -> bool {
    let sync = pass.fields().mode.get() == SYNC;
    if pass.fields().slot.get().is_null() {
        stalls_sample::find_thread(pass);
    }
    let slot = pass.fields().slot.get();
    if slot.is_null() {
        return !sync || c_api::fail(if pass.is_region() { c"region_thread" } else { c"thread" });
    }
    let Some(word) = slot.offset(thread_state::RNG_STATE).read::<u64>() else {
        return !sync || c_api::fail(if pass.is_region() { c"region_thread_word" } else { c"thread_word" });
    };
    let seed = if sync { lockstep::seed(pass.fields().domain.get(), tick, 0, 0, 0, 0) } else { 0 };
    let zones = if pass.is_region() { u64::MAX } else { pictures::next(seed, word) };
    count_draws(pass, sync, word, zones);
    pass.fields().word.set(word);
    pass.fields().sampled.set(1);
    if sync {
        pass.fields().seed.set(seed);
        pass.fields().slot.get().offset(thread_state::RNG_STATE).store_plain(seed);
        pass.fields().seeded.set(1);
        pass.fields().seeds.bump();
    }
    true
}

/// Observe only a parked, ready pass and never wait or change its word.
fn observe(pass: PassRef, task: Address, tick: u64, parked: bool) -> bool {
    if !parked {
        pass.fields().unknown.bump();
    } else if !pass.ready(task) {
        pass.fields().busy.bump();
    } else {
        return rng_point(pass, tick);
    }
    true
}

/// While busy, let a due midstep picture run, then peek before attempting the next locked read.
fn wait(pass: PassRef, task: Address, timeout: u32) -> bool {
    let start = LargeInteger(os::performance_counter());
    let frequency = os::performance_frequency();
    let mut busy = false;
    if !pass.ready(task) {
        let started = os::tick_count64();
        let limit = u64::from(timeout.min(pass.fields().timeout_ms.get()));
        let mut sampled = false;
        loop {
            loop {
                let elapsed = os::tick_count64().wrapping_sub(started);
                busy = true;
                if elapsed >= limit {
                    stalls_sample::sample(pass, elapsed);
                    return c_api::fail(if pass.is_region() { c"region_pass" } else { c"pass" });
                }
                if !sampled && elapsed >= STALL_MS {
                    stalls_sample::sample(pass, elapsed);
                    sampled = true;
                }
                c_api::pause(&start);
                // not in a nowait collection, which runs inside the next step's path release
                if !join_apply::late_pending() {
                    c_api::draw_due();
                }
                if pass.ready_byte(task).load_plain::<u8>() != 0 {
                    break;
                }
            }
            if pass.ready(task) {
                break;
            }
        }
    }
    let now = os::performance_counter();
    let wait = microseconds(start.0, now, frequency).unwrap_or(0) as u64;
    pass.fields().wait_us.set(wait);
    pass.fields().total_wait_us.set(pass.fields().total_wait_us.get().wrapping_add(wait));
    if wait > pass.fields().max_wait_us.get() {
        pass.fields().max_wait_us.set(wait);
    }
    pass.fields().busy.set(pass.fields().busy.get().wrapping_add(u64::from(busy)));
    pass.fields().joins.bump();
    true
}

/// Record completion and seed the next RNG word for a pass already confirmed ready (idle) without waiting.
pub fn finish_ready(pass: PassRef, tick: u64) -> bool {
    if pass.fields().mode.get() == OFF {
        return true;
    }
    pass.fields().wait_us.set(0);
    pass.fields().joins.bump();
    rng_point(pass, tick)
}

/// An absent task is normal while loading. A timed out task must never be seeded.
pub fn join(pass: PassRef, tick: u64, timeout: u32, parked: bool) -> bool {
    if pass.fields().mode.get() == OFF {
        return true;
    }
    let task = pass.task();
    if task.is_null() {
        pass.fields().absent.bump();
        return true;
    }
    if pass.fields().mode.get() == OBSERVE {
        return observe(pass, task, tick, parked);
    }
    wait(pass, task, timeout) && rng_point(pass, tick)
}
