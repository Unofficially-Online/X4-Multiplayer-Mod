//! What the C unit sees of the NPC action rows while C code still reads them (tools/dev/rust_shell.py): the rows,
//! the current row and speech owner (npc_speak, npc_enqueue and the tests follow them), the cue-name cache
//! (md/cue_name.h), the observer nested_action.h calls, the cue names and layout pins its neighbours call, the Lua
//! methods. The nested action observer and read, the cue-name walk, the faults and the session are imports.
use core::ffi::c_char;

use x4::Address;
use x4::c::{Opaque, c_int, c_uint, flag};
use crate::win_ffi::c_ulong;

use super::actions_observe::observe;
use super::lua_export;
use super::names_read::{self, cue_name, cue_name_ex, layout_pinned};
use super::state::STATE;
use super::types::{Action, LIMIT, NAME_LIMIT, NameEntry, Sample};

/// C's NPC_ACTION_LIMIT and NPC_NAME_LIMIT by their C names (array lengths).
const NPC_ACTION_LIMIT: usize = LIMIT;
/// See NPC_ACTION_LIMIT.
const NPC_NAME_LIMIT: usize = NAME_LIMIT;

/// X4's script action (C's nested_action_fn), handed through to the nested action observer.
pub type NestedFn = Option<extern "C" fn(Opaque, Opaque, Opaque)>;

/// The interrupt fault sites of this module, in the order of `fault_site_c`'s list (C's IFAULT_NPC_*).
#[derive(Clone, Copy)]
pub enum Fault {
    /// The cue could not be named.
    Name = 0,
    /// Nesting deeper than DEPTH_MAX.
    Depth = 1,
    /// The frame is not the ExecState's context value.
    Frame = 2,
    /// nested_action_read refused.
    Read = 3,
    /// The counter or flags unreadable after the action.
    After = 4,
    /// No thread RNG word.
    Rng = 5,
    /// X4 unwound through the action.
    Unwind = 6,
}

/// interrupt_fault at `site` with the actor, position, depth and script text.
pub fn fault(site: Fault, actor: u32, pc: u64, depth: u32, script: *const c_char) {
    fault_c(fault_site_c(site as c_uint), actor, pc, depth, script);
}

/// The nested action observer (npc/nested_action.h): X4's action once, its row under a fixture interrupt.
pub fn nested_observe(original: NestedFn, node: Opaque, exec: Opaque, frame: Opaque, rng: *mut u64) {
    nested_observe_c(original, node, exec, frame, rng);
}

/// nested_action_read into the row at `sample` (C writes the sample in place); false when it refused.
pub fn nested_read(node: Opaque, exec: Opaque, sample: Address) -> bool {
    nested_read_c(node, exec, sample) != 0
}

/// md/cue_name.h's npc_cue_name_with with the guarded reader.
pub fn cue_name_with(exec: Opaque, out: *mut c_char, npc_only: i32) -> i32 {
    cue_name_with_c(exec, out, npc_only)
}

x4::c_api! {
    module "determinism/scripts/npc/npc_action" prefix x4npca;
    state {
        npc_actions: [Action; NPC_ACTION_LIMIT] = STATE.actions;
        npc_current: *mut Action = STATE.current;
        npc_speech_owner: *mut Action = STATE.speech_owner;
        npc_names: [NameEntry; NPC_NAME_LIMIT] = STATE.names;
        npc_action_count: c_uint = STATE.count;
        npc_action_calls: u64 = STATE.calls;
        npc_action_rows: c_int = STATE.rows;
    }
    functions {
        fn npc_action_observe(original: Option<extern "C" fn(Opaque, Opaque, Opaque)>, node: Opaque, exec: Opaque, frame: Opaque, rng: *mut u64) =
            observe(original, node, exec, frame, rng);
        fn npc_cue_name_ex(exec: Opaque, out: *mut c_char, npc_only: c_int) -> c_int =
            cue_name_ex(exec, out, npc_only);
        fn npc_cue_name(exec: Opaque, out: *mut c_char) -> c_int = cue_name(exec, out);
        fn cue_path_pinned() -> c_int = flag(names_read::cue_path_pinned());
        fn npc_layout_pinned() -> c_int = flag(layout_pinned());
    }
    lua {
        lua_npc_action_rows = lua_export::npc_action_rows;
        lua_npc_action = lua_export::npc_action;
        lua_npc_action_clear = lua_export::npc_action_clear;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_options() -> u64 = "boot_options";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn gate_play_mode() -> c_int = "gate_play_mode";
        fn step_active() -> c_int = "interrupt_step_active != NULL";
        fn step_parent() -> u64 = "interrupt_step_active->parent";
        fn step_ordinal() -> u64 = "interrupt_step_active->ordinal";
        fn step_actor() -> c_uint = "interrupt_step_active->actor";
        fn dropped_bump() = "(void)++npc_action_dropped";
        fn fault_site_c(index: c_uint) -> c_uint =
            "((const unsigned[]){IFAULT_NPC_NAME, IFAULT_NPC_DEPTH, IFAULT_NPC_FRAME, IFAULT_NPC_READ, IFAULT_NPC_AFTER, IFAULT_NPC_RNG, IFAULT_NPC_UNWIND})[index]";
        fn fault_c(site: c_uint, actor: c_uint, pc: u64, depth: c_uint, script: *const c_char) =
            "interrupt_fault(site, actor, pc, depth, script)";
        fn nested_observe_c(original: Option<extern "C" fn(Opaque, Opaque, Opaque)>, node: Opaque, exec: Opaque, frame: Opaque, rng: *mut u64) =
            "nested_action_observe(original, node, exec, frame, rng)";
        fn nested_read_c(node: Opaque, exec: Opaque, sample: Address) -> c_int =
            "nested_action_read(node, exec, (nested_action_sample *)(void *)sample)";
        fn cue_name_with_c(exec: Opaque, out: *mut c_char, npc_only: c_int) -> c_int =
            "npc_cue_name_with(read_local, exec, out, npc_only)";
        fn cue_pin_count() -> c_uint =
            "(unsigned)(sizeof((const npc_cue_pin[]){CUE_PATH_PINS}) / sizeof(npc_cue_pin))";
        fn cue_pin_rva(index: c_uint) -> c_uint = "((const npc_cue_pin[]){CUE_PATH_PINS})[index].rva";
        fn cue_pin_size(index: c_uint) -> c_uint = "((const npc_cue_pin[]){CUE_PATH_PINS})[index].size";
        fn cue_pin_sha(index: c_uint) -> *const c_char = "((const npc_cue_pin[]){CUE_PATH_PINS})[index].sha";
    }
    constants {
        NPC_ACTION_LIMIT = LIMIT;
        NPC_NAME_LIMIT = NAME_LIMIT;
    }
    layouts {
        type nested_action_sample = Sample {
            tick: tick, ordinal: ordinal, interrupt: interrupt, step: step, parent: parent, program: program,
            pc: pc, next: next, action: action, before: before, after: after, actor: actor,
            depth: depth, owner: owner, chance: chance, flags_before: flags_before, flags_after: flags_after
        };
        type npc_action_sample = Action { state: state, named: named, cue: cue };
        type npc_name_entry = NameEntry { definition: definition, cue: cue };
    }
}
