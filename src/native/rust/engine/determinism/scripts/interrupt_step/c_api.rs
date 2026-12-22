//! What the C unit sees of Interrupt step while C code still calls it (tools/dev/rust_shell.py): the rows and the
//! patch, the observer for the tests, the hook X4's step entry reaches through the thunk, the swap, install and
//! restore, the Lua methods. interrupt_current and interrupt_step_active stay C (c_shared.h): imports.
use x4::Address;
use x4::c::{Opaque, c_int, c_uint, flag};
use crate::win_ffi::c_ulong;

use super::entry_install::{step_install, step_restore, step_swap};
use super::lua_export;
use super::state::STATE;
use super::step_observe::{step_observe, step_run};
use super::types::*;

/// C's INTERRUPT_STEP_LIMIT by its C name (an array length).
const INTERRUPT_STEP_LIMIT: usize = LIMIT;

/// Row `i`'s address as C sees it (C's `&interrupt_steps[i]`: interrupt_step_active).
pub fn step_address(i: usize) -> Address {
    Address::new(STATE.steps.as_ptr().cast::<StepSample>().wrapping_add(i) as usize)
}

x4::c_api! {
    module "determinism/scripts/interrupt_step" prefix x4istep;
    state {
        interrupt_steps: [StepSample; INTERRUPT_STEP_LIMIT] = STATE.steps;
        interrupt_step_count: c_uint = STATE.count;
        interrupt_step_calls: u64 = STATE.calls;
        interrupt_step_original_word: u64 = STATE.original_word;
        interrupt_step_patched_word: u64 = STATE.patched_word;
        interrupt_step_installed: c_int = STATE.installed;
        interrupt_step_restored: c_int = STATE.restored;
    }
    functions {
        fn interrupt_step_observe(original: Option<extern "C" fn(Opaque)>, exec: Opaque, rng: *mut u64) =
            step_observe(original.expect("interrupt_step_observe original"), exec, Address::new(rng as usize));
        #[hook] fn interrupt_step_run(exec: Opaque) = step_run(exec);
        fn interrupt_step_swap(expected: u64, value: u64) -> c_int = flag(step_swap(expected, value));
        fn interrupt_step_restore() -> c_int = flag(step_restore());
        fn interrupt_step_install() -> c_int = flag(step_install());
    }
    lua {
        lua_interrupt_step = lua_export::interrupt_step;
        lua_interrupt_step_clear = lua_export::interrupt_step_clear;
    }
    imports {
        fn ui_thread() -> c_ulong = "ui_thread";
        fn stats_issued() -> u64 = "stats.issued";
        fn interrupt_current() -> Address = "(unsigned char *)(void *)interrupt_current";
        fn current_ordinal() -> u64 = "interrupt_current->ordinal";
        fn current_actor() -> c_uint = "interrupt_current->actor";
        fn current_step_visit() -> u64 = "++interrupt_current->trigger_steps";
        fn step_active() -> Address = "(unsigned char *)(void *)interrupt_step_active";
        fn set_step_active(s: Address) = "(void)(interrupt_step_active = (interrupt_step_sample *)(void *)s)";
        fn count_dropped() = "(void)++interrupt_step_dropped";
        fn fault_rng() =
            "interrupt_fault(IFAULT_STEP_RNG, interrupt_current->actor, 0, 0, interrupt_current->script)";
        fn fault_read(actor: c_uint, pc: u64) =
            "interrupt_fault(IFAULT_STEP_READ, actor, pc, 0, interrupt_current->script)";
        fn fault_after(actor: c_uint, pc: u64) =
            "interrupt_fault(IFAULT_STEP_AFTER, actor, pc, 0, interrupt_current ? interrupt_current->script : NULL)";
        fn fault_unwind(actor: c_uint, pc: u64) =
            "interrupt_fault(IFAULT_STEP_UNWIND, actor, pc, 0, interrupt_current ? interrupt_current->script : NULL)";
    }
    constants {
        INTERRUPT_STEP_LIMIT = LIMIT;
        INTERRUPT_STEP_ENTRY = x4::data::exec_state::function::STEP.rva;
    }
    layouts {
        type interrupt_step_sample = StepSample { tick: tick, ordinal: ordinal, parent: parent, pc: pc, next: next,
                                                  type: type_rva, action: action, rng_before: rng_before,
                                                  rng_after: rng_after, trigger_visit: trigger_visit,
                                                  trigger_children: trigger_children, actor: actor, chance: chance,
                                                  flags_before: flags_before, flags_after: flags_after };
    }
}
