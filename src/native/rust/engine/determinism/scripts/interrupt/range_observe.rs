//! The run-range hook: X4's run of a context's interrupt handlers inside the script RNG's scope, with the NPC
//! pilot, the registry origin and the NPC trigger observers around it in C's order, a fixture actor's row, and a
//! keyed fixture run's seed in the thread's RNG word, put back however the run leaves.
use core::cell::Cell as Local;

use x4::c::Opaque;
use x4::data::{ai_script_context, exec_state};
use x4::guard::{self, Flow};
use x4::{Address, Cell, Ordering, os, script_cuts, tls};

use super::c_api;
use super::sample_begin::{rng_value, sample_begin, sample_end, unwind_fault};
use super::state::STATE;
use super::types::{
    FRAME_BYTES, FrameScope, KIND_RANGE, OPTION_NPC_DIAG, PilotScope, RANGE_MIX, RUN_THUNK, Run, RunFn,
    SCRIPT_TEXT, SEED_DOMAIN,
};

/// X4's run-range call entered from `back` (C's interrupt_run: X4's own function through the slot's copied
/// prologue, the thread's RNG word).
pub extern "C" fn run_body(
    exec: Opaque,
    program: Opaque,
    begin: u64,
    end: u64,
    mode: u8,
    back: Address,
) -> usize {
    let original = RUN_THUNK.original::<RunFn>().expect("interrupt thunk slot 800");
    let run = Run { exec, program, begin, end, mode };
    range_observe(original, tls::random_word_address(), run, back.value())
}

/// The script RNG's scope of the run around the observers (C's interrupt_observe).
pub fn range_observe(original: RunFn, rng: Address, run: Run, caller: usize) -> usize {
    let frame = FrameScope(Cell::new([0; FRAME_BYTES]));
    let scoped = c_api::range_scope_enter(&frame, &run, rng);
    // Normal play without NPC diag or fixture seeding: pilot_begin returns 0, sample_begin returns None,
    // restore_rng is false, and interrupt_current is NULL, so collapse all three SEH frames into one and
    // skip PilotScope, run_context guarded reads, and inner GetLastError/SetLastError.
    if c_api::boot_options() & OPTION_NPC_DIAG == 0
        && c_api::gate_play_mode() != 0
        && STATE.seeded.get() == 0
        && c_api::interrupt_current().is_null()
        && script_cuts::taken(script_cuts::INTERRUPT)
    {
        return guard::finally_flow(
            || Flow::Done(original(run.exec, run.program, run.begin, run.end, run.mode)),
            |abnormal| {
                if abnormal {
                    unwind_fault(None, false);
                }
                if scoped != 0 {
                    c_api::scope_leave(&frame, scoped, rng, abnormal);
                }
            },
        );
    }
    if scoped == 0 && script_cuts::on(script_cuts::INTERRUPT) {
        return range_observe_native(original, rng, run, caller);
    }
    guard::finally_flow(
        || Flow::Done(range_observe_native(original, rng, run, caller)),
        |abnormal| c_api::scope_leave(&frame, scoped, rng, abnormal),
    )
}

/// The AI script context a run belongs to, or NULL: in a running session, the ExecState's context value is a
/// script reference to an AIScriptContext (C's tag, data and base checks).
fn run_context(exec: Opaque) -> Opaque {
    if c_api::stats_active() == 0 || c_api::boot_phase() != 3 {
        return Opaque::NULL;
    }
    let at = Address::new(exec.value());
    if at.offset(exec_state::CONTEXT_TYPE).read::<u32>()
        != Some(ai_script_context::REF_TYPE_AI_SCRIPT_CONTEXT)
    {
        return Opaque::NULL;
    }
    match at.offset(exec_state::CONTEXT_DATA).read::<usize>() {
        Some(value) if value >= ai_script_context::SCRIPT_REF_BASE => {
            Opaque::of_value(value - ai_script_context::SCRIPT_REF_BASE)
        }
        _ => Opaque::NULL,
    }
}

// The RNG word goes back after a keyed run however it leaves; the registry origin closes and the pilot ends when it
// returns; the current row is restored, an UNWIND fault counted and the origin aborted when X4 unwinds through it.
/// The observers around X4's run (C's interrupt_observe_native).
fn range_observe_native(original: RunFn, rng: Address, run: Run, caller: usize) -> usize {
    let pilot = PilotScope(Cell::new([0; 64]));
    let pilot_entered = c_api::pilot_begin_range(&pilot, &run, rng);
    if pilot_entered == 1 {
        c_api::pilot_origin_set(&pilot, caller);
    }
    let context = run_context(run.exec);
    let sample = if context.is_null() { None } else { sample_begin(context, KIND_RANGE, rng) };
    let saved = rng_value(rng);
    let restore_rng = Local::new(false);
    let previous = c_api::interrupt_current();
    // A stop during the call clears the flag; this scope stays keyed.
    let keyed = STATE.seeded.get() != 0;
    guard::finally_flow(
        || {
            let result = guard::finally_flow(
                || Flow::Done(range_run(original, rng, run, context, sample, previous, &restore_rng)),
                |_| {
                    let error = os::last_error();
                    if restore_rng.get() {
                        rng.store_plain(saved);
                    }
                    os::set_last_error(error);
                },
            );
            c_api::pilot_end(&pilot, pilot_entered, rng);
            Flow::Done(result)
        },
        |abnormal| {
            c_api::set_interrupt_current(previous);
            if abnormal {
                unwind_fault(sample, false);
                if keyed && STATE.seeded.get() == 0 {
                    STATE.failures.fetch_add(1, Ordering::SeqCst);
                }
            }
        },
    )
}

/// The row's run fields, the NPC trigger, a keyed run's seed, then X4's run with the row current, its answer and
/// the row closed (the body of C's inner __try).
fn range_run(
    original: RunFn,
    rng: Address,
    run: Run,
    context: Opaque,
    sample: Option<usize>,
    previous: Address,
    restore_rng: &Local<bool>,
) -> usize {
    if let Some(i) = sample {
        let mut s = STATE.samples.at(i);
        s.begin = run.begin;
        s.end = run.end;
        s.mode = u32::from(run.mode);
        STATE.samples.set_at(i, s);
        c_api::trigger_irq_begin(c_api::sample_address(i));
        if STATE.seeded.get() != 0 && !rng.is_null() {
            seed_run(rng, run, context, i);
            restore_rng.set(true);
        }
    }
    c_api::set_interrupt_current(sample.map_or(Address::NULL, c_api::sample_address));
    let result = original(run.exec, run.program, run.begin, run.end, run.mode);
    c_api::set_interrupt_current(previous);
    if let Some(i) = sample {
        let mut s = STATE.samples.at(i);
        s.result = result as u64;
        STATE.samples.set_at(i, s);
        sample_end(sample, context, rng);
    }
    result
}

/// A keyed fixture run: the actor's sequence in this tick, the thread's RNG word seeded from the tick, actor,
/// script, sequence and range, the row's RNG word before the run, one more seed (C's `interrupt_seeded && rng`).
fn seed_run(rng: Address, run: Run, context: Opaque, i: usize) {
    let actor = STATE.samples.at(i).actor;
    let slot = actor as usize - 1;
    let mut name = [0; SCRIPT_TEXT];
    let script_hash = c_api::ai_script(context, &mut name);
    let tick = c_api::stats_issued();
    if STATE.actor_tick.at(slot) != tick {
        STATE.actor_tick.set_at(slot, tick);
        STATE.actor_calls.set_at(slot, 0);
    }
    let sequence = STATE.actor_calls.at(slot).wrapping_add(1);
    STATE.actor_calls.set_at(slot, sequence);
    let detail = run.begin.wrapping_mul(RANGE_MIX) ^ run.end ^ (u64::from(run.mode) << 63);
    rng.store_plain(c_api::actor_seed(SEED_DOMAIN, tick, actor, script_hash, sequence, detail));
    let mut s = STATE.samples.at(i);
    s.rng_before = rng.load_plain::<u64>();
    STATE.samples.set_at(i, s);
    STATE.seeds.set(STATE.seeds.get().wrapping_add(1));
}
