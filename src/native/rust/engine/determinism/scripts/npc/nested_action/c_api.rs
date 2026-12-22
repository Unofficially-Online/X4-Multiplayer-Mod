//! What the C unit sees of the nested action rows while C code still reads them (tools/dev/rust_shell.py): the
//! rows, the current row and counters (npc_action and the tests follow them), the program hash and action read its
//! neighbours call, the observer, X4's dispatch through the thunk slot, install and restore, the Lua methods. The
//! installation state and the 16-byte swap stay C (c_shared.h, c_kept_swap.h); the interrupt's current rows, the
//! faults, the NPC trigger's action context and the NPC action observer are imports.
use core::ffi::{c_char, c_void};

use x4::c::{Opaque, Word, c_int, c_uint, flag};
use crate::win_ffi::c_ulong;
use x4::data::script_action;

use super::actions_observe::observe;
use super::actions_read::{action_read, program_hash};
use super::lua_export;
use super::patches_install::{action_dispatch, install, restore};
use super::state::STATE;
use super::types::{LIMIT, Sample, TriggerScope, WORD_BYTES};

/// C's NESTED_ACTION_LIMIT by its C name (an array length).
const NESTED_ACTION_LIMIT: usize = LIMIT;

/// X4's script action (C's nested_action_fn): Execute(node, exec, frame).
pub type ActionFn = Option<extern "C" fn(Opaque, Opaque, Opaque)>;

/// The interrupt fault sites of this module, in the order of `fault_site_c`'s list (C's IFAULT_ACTION_*).
#[derive(Clone, Copy)]
pub enum Fault {
    /// No thread RNG word.
    Rng = 0,
    /// Nesting deeper than DEPTH_MAX.
    Depth = 1,
    /// The frame is not the ExecState's context value.
    Frame = 2,
    /// The action read refused.
    Read = 3,
    /// The counter or flags unreadable after the action.
    After = 4,
    /// X4 unwound through the action.
    Unwind = 5,
}

/// interrupt_fault at `site` with the actor, position, depth and script text.
pub fn fault(site: Fault, actor: u32, pc: u64, depth: u32, script: *const c_char) {
    fault_c(fault_site_c(site as c_uint), actor, pc, depth, script);
}

/// X4's action once (C's `original(node, exec, frame)`; NULL faults as C's call through it).
pub fn action_call(original: ActionFn, node: Opaque, exec: Opaque, frame: Opaque) {
    original.expect("nested_action_fn")(node, exec, frame);
}

/// The node's Execute from its vtable, read without the guard as X4's own call site reads it.
pub fn execute_of(node: Opaque) -> ActionFn {
    x4::call::vtable_entry_of_live::<ActionFn>(node.value() as *mut c_void, script_action::slot::EXECUTE)
}

/// npc_action_observe with the thread's RNG word (C's interrupt_rng() as the last argument).
pub fn npc_action_observe(original: ActionFn, node: Opaque, exec: Opaque, frame: Opaque) {
    npc_action_observe_c(original, node, exec, frame);
}

/// npc_trigger_action_begin into the context on our stack.
pub fn trigger_action_begin(context: &TriggerScope, node: Opaque, exec: Opaque) {
    trigger_action_begin_c(context.0.as_ptr() as usize, node, exec);
}

/// npc_trigger_action_end of the context.
pub fn trigger_action_end(context: &TriggerScope) {
    trigger_action_end_c(context.0.as_ptr() as usize);
}

/// C's nested_action_installed.
pub fn installed() -> c_int {
    installed_c()
}

/// C's nested_action_installed set.
pub fn set_installed(on: c_int) {
    let _ = set_installed_c(on);
}

/// C's nested_action_restored set.
pub fn set_restored(restored: bool) {
    let _ = set_restored_c(flag(restored));
}

/// C's nested_action_original set (X4's 16 bytes).
pub fn set_original(word: [u8; WORD_BYTES]) {
    let mut bytes = word;
    set_original_c(&mut bytes);
}

/// C's nested_action_patched set (our 16 bytes).
pub fn set_patched(word: [u8; WORD_BYTES]) {
    let mut bytes = word;
    set_patched_c(&mut bytes);
}

/// The word from X4's to ours (C's nested_action_swap(original, patched)).
pub fn swap_in() -> bool {
    swap_in_c() != 0
}

/// The word from ours back to X4's (C's nested_action_swap(patched, original)).
pub fn swap_back() -> bool {
    swap_back_c() != 0
}

/// The NPC cue-name layout is pinned (npc_action's npc_layout_pinned).
pub fn layout_pinned() -> bool {
    layout_pinned_c() != 0
}

/// The observer's entry: the RNG word pointer as a word (NULL: none).
fn observe_entry(original: ActionFn, node: Opaque, exec: Opaque, frame: Opaque, rng: *mut u64) {
    observe(original, node, exec, frame, Word::from_c(rng));
}

/// The program hash into C's out-param (written only on success).
fn program_hash_entry(exec: Opaque, hash_out: &mut u64) -> c_int {
    match program_hash(exec) {
        Some(hash) => {
            *hash_out = hash;
            1
        }
        None => 0,
    }
}

x4::c_api! {
    module "determinism/scripts/npc/nested_action" prefix x4nact;
    state {
        nested_actions: [Sample; NESTED_ACTION_LIMIT] = STATE.actions;
        nested_current: *mut Sample = STATE.current;
        nested_action_count: c_uint = STATE.count;
        nested_action_calls: u64 = STATE.calls;
    }
    functions {
        fn nested_program_hash(exec: Opaque, hash_out: &mut u64) -> c_int = program_hash_entry(exec, hash_out);
        fn nested_action_read(node: Opaque, exec: Opaque, s: &mut Sample) -> c_int = flag(action_read(node, exec, s));
        fn nested_action_observe(original: Option<extern "C" fn(Opaque, Opaque, Opaque)>, node: Opaque, exec: Opaque, frame: Opaque, rng: *mut u64) =
            observe_entry(original, node, exec, frame, rng);
        fn nested_action_run(node: Opaque, exec: Opaque, frame: Opaque) = action_dispatch(node, exec, frame);
        fn nested_action_restore() -> c_int = flag(restore());
        fn nested_action_install() -> c_int = flag(install());
    }
    lua {
        lua_nested_action = lua_export::nested_action;
        lua_nested_action_clear = lua_export::nested_action_clear;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_options() -> u64 = "boot_options";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn interrupt_present_c() -> c_int = "interrupt_current != NULL";
        fn step_present_c() -> c_int = "interrupt_step_active != NULL";
        fn interrupt_ordinal() -> u64 = "interrupt_current->ordinal";
        fn step_ordinal() -> u64 = "interrupt_step_active->ordinal";
        fn interrupt_actor() -> c_uint = "interrupt_current->actor";
        fn interrupt_script() -> *const c_char = "interrupt_current->script";
        fn current_script() -> *const c_char = "interrupt_current ? interrupt_current->script : NULL";
        fn dropped_bump() = "(void)++nested_action_dropped";
        fn fault_site_c(index: c_uint) -> c_uint =
            "((const unsigned[]){IFAULT_ACTION_RNG, IFAULT_ACTION_DEPTH, IFAULT_ACTION_FRAME, IFAULT_ACTION_READ, IFAULT_ACTION_AFTER, IFAULT_ACTION_UNWIND})[index]";
        fn fault_c(site: c_uint, actor: c_uint, pc: u64, depth: c_uint, script: *const c_char) =
            "interrupt_fault(site, actor, pc, depth, script)";
        fn npc_action_observe_c(original: Option<extern "C" fn(Opaque, Opaque, Opaque)>, node: Opaque, exec: Opaque, frame: Opaque) =
            "npc_action_observe(original, node, exec, frame, interrupt_rng())";
        fn trigger_action_begin_c(context: usize, node: Opaque, exec: Opaque) =
            "npc_trigger_action_begin((npc_trigger_action_context *)context, node, exec)";
        fn trigger_action_end_c(context: usize) = "npc_trigger_action_end((npc_trigger_action_context *)context)";
        fn layout_pinned_c() -> c_int = "npc_layout_pinned()";
        fn installed_c() -> c_int = "nested_action_installed";
        fn set_installed_c(on: c_int) -> c_int = "(nested_action_installed = on)";
        fn set_restored_c(restored: c_int) -> c_int = "(nested_action_restored = restored)";
        fn set_original_c(bytes: &mut [u8; 16]) = "memcpy(&nested_action_original, *bytes, 16)";
        fn set_patched_c(bytes: &mut [u8; 16]) = "memcpy(&nested_action_patched, *bytes, 16)";
        fn swap_in_c() -> c_int = "nested_action_swap(nested_action_original, nested_action_patched)";
        fn swap_back_c() -> c_int = "nested_action_swap(nested_action_patched, nested_action_original)";
    }
    constants {
        NESTED_ACTION_LIMIT = LIMIT;
        NESTED_ACTION_WORD = x4::data::exec_state::proposed::site::RUN_ACTION_CALL_SITE.rva;
    }
    layouts {
        type nested_action_sample = Sample {
            tick: tick, ordinal: ordinal, interrupt: interrupt, step: step, parent: parent, program: program,
            pc: pc, next: next, action: action, before: before, after: after, actor: actor,
            depth: depth, owner: owner, chance: chance, flags_before: flags_before, flags_after: flags_after
        };
        type npc_trigger_action_context = TriggerScope {};
    }
    c_includes {
        "determinism/scripts/npc/nested_action/c_kept_swap.h";
    }
}

/// interrupt_current is set (a fixture interrupt runs).
pub fn interrupt_present() -> bool {
    interrupt_present_c() != 0
}

/// interrupt_step_active is set (an interrupt instruction runs).
pub fn step_present() -> bool {
    step_present_c() != 0
}
