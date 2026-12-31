//! The step hook: X4's step function inside a recorded interrupt run on the UI thread gets a row (its reads, the
//! RNG word before and after, the program counter and flags after); the row is the active one while X4's step
//! runs (the NPC observers count into it) and stops being so however the step leaves.
use x4::c::Opaque;
use x4::data::exec_state;
use x4::guard::{self, Flow};
use x4::{Address, os, tls};

use super::c_api;
use super::state::STATE;
use super::step_read::step_read;
use super::types::{LIMIT, STEP_THUNK, StepFn, StepSample};
use crate::perf::sector_owner::{deeds, dice};

/// X4's step of `exec` (C's interrupt_step_run: X4's own function through the slot's copied prologue, the
/// thread's RNG word).
pub fn step_run(exec: Opaque) {
    deeds::step_begins(exec);
    let original = STEP_THUNK.original::<StepFn>().expect("interrupt step thunk slot 896");
    dice::one_action(|| step_observe(original, exec, tls::random_word_address()));
}

/// One instruction observed (C's interrupt_step_observe): without a row X4's step only.
pub fn step_observe(original: StepFn, exec: Opaque, rng: Address) {
    if os::thread_id() != c_api::ui_thread() || c_api::interrupt_current().is_null() {
        original(exec);
        return;
    }
    let index = STATE.count.get();
    if index as usize == LIMIT {
        c_api::count_dropped();
        original(exec);
        return;
    }
    if rng.is_null() {
        c_api::fault_rng();
        original(exec);
        return;
    }
    let i = index as usize;
    STATE.count.set(index + 1);
    let mut s = StepSample::ZERO;
    s.tick = c_api::stats_issued();
    let ordinal = STATE.calls.get().wrapping_add(1);
    STATE.calls.set(ordinal);
    s.ordinal = ordinal;
    s.parent = c_api::current_ordinal();
    s.actor = c_api::current_actor();
    s.trigger_visit = c_api::current_step_visit();
    if !step_read(exec, &mut s) {
        c_api::fault_read(s.actor, s.pc);
    }
    s.rng_before = rng.load_plain::<u64>();
    STATE.steps.set_at(i, s);
    let previous = c_api::step_active();
    c_api::set_step_active(c_api::step_address(i));
    guard::finally_flow(
        || {
            original(exec);
            c_api::set_step_active(previous);
            step_after(i, exec, rng);
            Flow::Done(())
        },
        |abnormal| {
            c_api::set_step_active(previous);
            if abnormal {
                let s = STATE.steps.at(i);
                c_api::fault_unwind(s.actor, s.pc);
            }
        },
    );
}

/// After X4's step: the RNG word, then the program counter and flags (an AFTER fault when either is unreadable).
fn step_after(i: usize, exec: Opaque, rng: Address) {
    let mut s = STATE.steps.at(i);
    s.rng_after = rng.load_plain::<u64>();
    let e = Address::new(exec.value());
    let next = e.offset(exec_state::PROGRAM_COUNTER).read::<u64>();
    if let Some(next) = next {
        s.next = next;
    }
    let flags = if next.is_some() { e.offset(exec_state::FLAGS).read::<u16>() } else { None };
    if let Some(flags) = flags {
        s.flags_after = u32::from(flags);
    }
    STATE.steps.set_at(i, s);
    if flags.is_none() {
        c_api::fault_after(s.actor, s.pc);
    }
}
