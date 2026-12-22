//! What the C unit sees of Interrupt while C code still calls it (tools/dev/rust_shell.py): the rows and flags
//! (interrupt_failures is every observer's failure counter), the two observers for the tests, the swaps, the
//! install and restore, the Lua methods; the two hooks X4 calls are return-address entries (their C names in
//! c_kept_hook.h). The nested observers (NPC pilot, registry origin, script RNG, NPC trigger, the faults) and the
//! parts' installs are reached through imports under their C names.
use x4::c::{Opaque, Volatile, c_char, c_int, c_uint, flag};
use crate::win_ffi::c_ulong;
use x4::{Address, Cell};

use super::entry_install::{entry_swap, event_swap, install, restore};
use super::event_observe::{event_body, event_observe};
use super::lua_export;
use super::range_observe::{range_observe, run_body};
use super::state::STATE;
use super::types::*;

/// C's INTERRUPT_LIMIT by its C name (an array length).
const INTERRUPT_LIMIT: usize = LIMIT;

/// Row `i`'s address as C sees it (C's `&interrupt_samples[i]`: interrupt_current, npc_trigger_irq_begin).
pub fn sample_address(i: usize) -> Address {
    Address::new(STATE.samples.as_ptr().cast::<Sample>().wrapping_add(i) as usize)
}

/// A scope record's address for C.
fn scope_at<const N: usize>(bytes: &Cell<[u8; N]>) -> Address {
    Address::new(bytes.as_ptr() as usize)
}

/// npc_pilot_begin for a run-range call (kind 2): 1 when a row was opened, 2 when nested, 0 when not entered.
pub fn pilot_begin_range(scope: &PilotScope, run: &Run, rng: Address) -> c_int {
    pilot_begin_c(
        scope_at(&scope.0),
        run.exec,
        Opaque::NULL,
        PILOT_RANGE,
        rng,
        run.begin,
        run.end,
        c_uint::from(run.mode),
    )
}

/// npc_pilot_begin for an event call (kind 3, no range).
pub fn pilot_begin_event(scope: &PilotScope, context: Opaque, rng: Address) -> c_int {
    pilot_begin_c(scope_at(&scope.0), Opaque::NULL, context, PILOT_EVENT, rng, 0, 0, 0)
}

/// The pilot row's interrupt origin from X4's return address `caller` (C's `pilot.sample->irq_origin = ..`).
pub fn pilot_origin_set(scope: &PilotScope, caller: usize) {
    pilot_origin_set_c(scope_at(&scope.0), caller);
}

/// npc_pilot_end of the scope.
pub fn pilot_end(scope: &PilotScope, entered: c_int, rng: Address) {
    pilot_end_c(scope_at(&scope.0), entered, rng);
}

/// script_rng_enter of a run-range call (SR_RANGE): whether the scope was entered.
pub fn range_scope_enter(frame: &FrameScope, run: &Run, rng: Address) -> c_int {
    range_scope_enter_c(
        scope_at(&frame.0),
        run.exec,
        run.program,
        run.begin,
        run.end,
        c_uint::from(run.mode),
        rng,
    )
}

/// script_rng_enter of an event call (SR_EVENT, no program, range or mode).
pub fn event_scope_enter(frame: &FrameScope, context: Opaque, rng: Address) -> c_int {
    event_scope_enter_c(scope_at(&frame.0), context, rng)
}

/// script_rng_leave of the frame (`abnormal`: AbnormalTermination()).
pub fn scope_leave(frame: &FrameScope, scoped: c_int, rng: Address, abnormal: bool) {
    scope_leave_c(scope_at(&frame.0), scoped, rng, flag(abnormal));
}

/// interrupt_fault(IFAULT_READ, actor, pc, 0, script).
pub fn fault_read(actor: c_uint, pc: u64, script: &[c_char; SCRIPT_TEXT]) {
    let mut text = *script;
    fault_read_c(actor, pc, &mut text);
}

/// interrupt_fault(IFAULT_END, actor, pc, 0, script).
pub fn fault_end(actor: c_uint, pc: u64, script: &[c_char; SCRIPT_TEXT]) {
    let mut text = *script;
    fault_end_c(actor, pc, &mut text);
}

/// interrupt_fault(IFAULT_UNWIND, actor, pc, 0, script).
pub fn fault_unwind(actor: c_uint, pc: u64, script: &[c_char; SCRIPT_TEXT]) {
    let mut text = *script;
    fault_unwind_c(actor, pc, &mut text);
}

/// interrupt_fault(IFAULT_EVENT_UNWIND, actor, pc, 0, script).
pub fn fault_event_unwind(actor: c_uint, pc: u64, script: &[c_char; SCRIPT_TEXT]) {
    let mut text = *script;
    fault_event_unwind_c(actor, pc, &mut text);
}

/// interrupt_observe for C (the tests): X4's `original` (unchecked: NULL panics where C would call it).
#[allow(clippy::too_many_arguments)]
fn observe_c(
    original: Option<RunFn>,
    rng: *mut u64,
    exec: Opaque,
    program: Opaque,
    begin: u64,
    end: u64,
    mode: u8,
    caller: usize,
) -> usize {
    let run = Run { exec, program, begin, end, mode };
    range_observe(original.expect("interrupt_observe original"), Address::new(rng as usize), run, caller)
}

// X4's run-range entry (C's interrupt_run) the thunk pair dispatches to: five arguments, the return address.
x4::return_address_hook!(x4irq_interrupt_run, run_body, 5);
// The event vtable entry's hook (C's interrupt_event): one argument, the return address.
x4::return_address_hook!(x4irq_interrupt_event, event_body, 1);

x4::c_api! {
    module "determinism/scripts/interrupt" prefix x4irq;
    state {
        interrupt_samples: [Sample; INTERRUPT_LIMIT] = STATE.samples;
        interrupt_count: c_uint = STATE.count;
        interrupt_calls: u64 = STATE.calls;
        interrupt_original_word: u64 = STATE.original_word;
        interrupt_patched_word: u64 = STATE.patched_word;
        interrupt_failures: Volatile<i64> = STATE.failures;
        interrupt_installed: c_int = STATE.installed;
        interrupt_event_installed: c_int = STATE.event_installed;
        interrupt_restored: c_int = STATE.restored;
        interrupt_seeded: c_int = STATE.seeded;
        interrupt_actor_tick: [u64; ACTOR_CAPACITY] = STATE.actor_tick;
        interrupt_actor_calls: [u64; ACTOR_CAPACITY] = STATE.actor_calls;
        interrupt_seeds: u64 = STATE.seeds;
    }
    functions {
        fn interrupt_observe(original: Option<extern "C" fn(Opaque, Opaque, u64, u64, u8) -> usize>, rng: *mut u64,
                             exec: Opaque, program: Opaque, begin: u64, end: u64, mode: u8, caller: usize) -> usize =
            observe_c(original, rng, exec, program, begin, end, mode, caller);
        fn interrupt_event_observe(original: Option<extern "C" fn(Opaque)>, rng: *mut u64, context: Opaque,
                                   caller: usize) =
            event_observe(original.expect("interrupt_event_observe original"), Address::new(rng as usize), context,
                          caller);
        fn interrupt_swap(expected: u64, value: u64) -> c_int = flag(entry_swap(expected, value));
        fn interrupt_event_swap(expected: Opaque, value: Opaque) -> c_int =
            flag(event_swap(Address::new(expected.value()), Address::new(value.value())));
        fn interrupt_restore() = restore();
        fn interrupt_install(seed: c_int) -> c_int = flag(install(seed));
    }
    lua {
        lua_interrupt = lua_export::interrupt;
        lua_interrupt_clear = lua_export::interrupt_clear;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_options() -> u64 = "boot_options";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn gate_play_mode() -> c_int = "gate_play_mode";
        fn ai_installed() -> c_int = "ai_installed";
        fn ai_actor(context: Opaque) -> c_uint = "ai_actor(context)";
        fn ai_script(context: Opaque, text: &mut [c_char; 96]) -> u64 = "ai_script(context, *text)";
        fn actor_seed(domain: u64, tick: u64, actor: c_uint, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "actor_seed(domain, tick, actor, stream, ordinal, detail)";
        fn count_dropped() = "(void)++interrupt_dropped";
        fn fault_thread(actor: c_uint) = "interrupt_fault(IFAULT_THREAD, actor, 0, 0, NULL)";
        fn fault_read_c(actor: c_uint, pc: u64, script: &mut [c_char; 96]) =
            "interrupt_fault(IFAULT_READ, actor, pc, 0, *script)";
        fn fault_end_c(actor: c_uint, pc: u64, script: &mut [c_char; 96]) =
            "interrupt_fault(IFAULT_END, actor, pc, 0, *script)";
        fn fault_unwind_c(actor: c_uint, pc: u64, script: &mut [c_char; 96]) =
            "interrupt_fault(IFAULT_UNWIND, actor, pc, 0, *script)";
        fn fault_unwind_bare() = "interrupt_fault(IFAULT_UNWIND, 0, 0, 0, NULL)";
        fn fault_event_unwind_c(actor: c_uint, pc: u64, script: &mut [c_char; 96]) =
            "interrupt_fault(IFAULT_EVENT_UNWIND, actor, pc, 0, *script)";
        fn fault_event_unwind_bare() = "interrupt_fault(IFAULT_EVENT_UNWIND, 0, 0, 0, NULL)";
        fn interrupt_current() -> Address = "(unsigned char *)(void *)interrupt_current";
        fn set_interrupt_current(sample: Address) = "(void)(interrupt_current = (interrupt_sample *)(void *)sample)";
        fn trigger_irq_begin(sample: Address) = "npc_trigger_irq_begin((interrupt_sample *)(void *)sample)";
        fn pilot_begin_c(scope: Address, exec: Opaque, event_context: Opaque, kind: c_uint, rng: Address, begin: u64,
                         end: u64, mode: c_uint) -> c_int =
            "npc_pilot_begin((npc_pilot_scope *)(void *)scope, exec, event_context, kind, (uint64_t *)(void *)rng, begin, end, mode)";
        fn pilot_origin_set_c(scope: Address, caller: usize) =
            "(void)(((npc_pilot_scope *)(void *)scope)->sample->irq_origin = interrupt_origin_read(caller))";
        fn pilot_end_c(scope: Address, entered: c_int, rng: Address) =
            "npc_pilot_end((npc_pilot_scope *)(void *)scope, entered, (uint64_t *)(void *)rng)";
        fn range_scope_enter_c(frame: Address, exec: Opaque, program: Opaque, begin: u64, end: u64, mode: c_uint,
                               rng: Address) -> c_int =
            "script_rng_enter((script_rng_frame *)(void *)frame, SR_RANGE, exec, program, begin, end, mode, (uint64_t *)(void *)rng)";
        fn event_scope_enter_c(frame: Address, context: Opaque, rng: Address) -> c_int =
            "script_rng_enter((script_rng_frame *)(void *)frame, SR_EVENT, context, NULL, 0, 0, 0, (uint64_t *)(void *)rng)";
        fn scope_leave_c(frame: Address, scoped: c_int, rng: Address, abnormal: c_int) =
            "script_rng_leave((script_rng_frame *)(void *)frame, scoped, (uint64_t *)(void *)rng, abnormal)";
        fn event_hook_address() -> Address = "(unsigned char *)(void *)interrupt_event";
        fn interrupt_step_install() -> c_int = "interrupt_step_install()";
        fn interrupt_step_restore() -> c_int = "interrupt_step_restore()";
        fn nested_action_install() -> c_int = "nested_action_install()";
        fn nested_action_restore() -> c_int = "nested_action_restore()";
        fn npc_exec_install() -> c_int = "npc_exec_install()";
        fn npc_exec_restore() -> c_int = "npc_exec_restore()";
        fn npc_speak_install() -> c_int = "npc_speak_install()";
        fn npc_speak_restore() -> c_int = "npc_speak_restore()";
        fn npc_enqueue_install() -> c_int = "npc_enqueue_install()";
        fn npc_enqueue_restore() -> c_int = "npc_enqueue_restore()";
        fn npc_finish_install() -> c_int = "npc_finish_install()";
        fn npc_finish_restore() -> c_int = "npc_finish_restore()";
        fn npc_ready_install() -> c_int = "npc_ready_install()";
        fn npc_ready_restore() -> c_int = "npc_ready_restore()";
        fn npc_deadline_install() -> c_int = "npc_deadline_install()";
        fn npc_deadline_restore() -> c_int = "npc_deadline_restore()";
    }
    constants {
        INTERRUPT_LIMIT = LIMIT;
        ACTOR_CAPACITY = ACTOR_CAPACITY;
        SCRIPT_RNG_FRAME_BYTES = FRAME_BYTES;
        INTERRUPT_ENTRY = x4::data::exec_state::function::RUN_RANGE.rva;
        INTERRUPT_EVENT_ENTRY = x4::data::ai_script_context::site::VTABLE_HANDLE_SCRIPT_EVENT_ENTRY.rva;
        INTERRUPT_EVENT_HANDLER = x4::data::ai_script_context::function::HANDLE_SCRIPT_EVENT.rva;
    }
    layouts {
        type interrupt_sample = Sample { tick: tick, ordinal: ordinal, begin: begin, end: end, pc: pc,
                                         rng_before: rng_before, rng_after: rng_after, values: values,
                                         result: result, actor: actor, kind: kind, event: event,
                                         flags_before: flags_before, flags_after: flags_after, types: types,
                                         mode: mode, trigger_cause: trigger_cause,
                                         trigger_occurrence: trigger_occurrence, trigger_steps: trigger_steps,
                                         trigger_status: trigger_status, script: script };
        type npc_pilot_scope = PilotScope {};
    }
    c_includes {
        "determinism/scripts/interrupt/c_kept_hook.h";
    }
}
