//! What the C unit sees of the NPC pilot while C code still calls it (tools/dev/rust_shell.py): the rows,
//! tokens and counters (core/gate.c and the tests read them), the scope interrupt and npc_rng open around
//! each run, the watch, the Lua methods. The thread's current scope and overflow depth stay C thread-locals;
//! the provenance guard, the AI script names, the cue names and the saved IDs are imports.
use core::ffi::c_char;

use x4::Address;
use x4::c::{Opaque, Volatile, Word, c_int, c_uint, flag};
use crate::win_ffi::c_ulong;

use super::lua_export;
use super::runs_observe;
use super::state::STATE;
use super::types::{CONTEXTS, Context, DEPTH, Guard, LIMIT, PARENT_TEXT, SAVED, Sample, Scope};
use super::watch_arm;

/// C's NPC_PILOT_LIMIT and NPC_PILOT_CONTEXTS by their C names (array lengths).
const NPC_PILOT_LIMIT: usize = LIMIT;
/// See NPC_PILOT_LIMIT.
const NPC_PILOT_CONTEXTS: usize = CONTEXTS;

/// An AI script context's script name, encoded into `out` (ai_script, npc_encode): 0 when either fails.
pub fn script_name<const N: usize>(context: usize, out: &mut [c_char; N]) -> c_int {
    script_name_c(Address::new(context), out.as_mut_ptr(), N)
}

/// npc_cue_name_ex of the ExecState at `exec` (any use case) into `out`: 1 named.
pub fn cue_name(exec: usize, out: &mut [c_char; PARENT_TEXT]) -> c_int {
    cue_name_c(Address::new(exec), out)
}

/// npc_provenance_guard_read of the ExecState at `exec` into `guard`.
pub fn guard_read(exec: usize, guard: &mut Guard) -> c_int {
    guard_read_c(Address::new(exec), guard)
}

/// npc_provenance_current_matches(`current`); when it does, the bracket's caller and its source.
pub fn provenance_names(current: usize, caller: &mut u64, source: &mut c_uint) -> c_int {
    provenance_names_c(Address::new(current), caller, source)
}

/// The thread's current scope (C's npc_pilot_current).
pub fn pilot_current() -> *mut Scope {
    npc_pilot_current.get()
}

/// Make `scope` the thread's current one.
pub fn set_pilot_current(scope: *mut Scope) {
    npc_pilot_current.set(scope);
}

/// Runs nested too deep the thread is inside (C's npc_pilot_overflow_depth).
pub fn overflow_depth() -> u32 {
    npc_pilot_overflow_depth.get()
}

/// Set the thread's overflow depth.
pub fn set_overflow_depth(depth: u32) {
    npc_pilot_overflow_depth.set(depth);
}

/// begin's entry: the pointers as addresses and the RNG word.
#[allow(clippy::too_many_arguments)]
fn begin_entry(
    scope: *mut Scope,
    exec: Opaque,
    event_context: Opaque,
    kind: c_uint,
    rng: *mut u64,
    begin: u64,
    end: u64,
    mode: c_uint,
) -> c_int {
    let exec = Address::new(exec.value());
    let event_context = Address::new(event_context.value());
    runs_observe::begin(scope, exec, event_context, kind, Word::from_c(rng), begin, end, mode)
}

x4::c_api! {
    module "determinism/scripts/npc/npc_pilot" prefix x4npil;
    state {
        npc_pilots: [Sample; NPC_PILOT_LIMIT] = STATE.samples;
        npc_pilot_contexts: [Context; NPC_PILOT_CONTEXTS] = STATE.contexts;
        npc_pilot_count: c_uint = STATE.count;
        npc_pilot_context_count: c_uint = STATE.context_count;
        npc_pilot_enabled: c_int = STATE.enabled;
        npc_pilot_calls: Volatile<i64> = STATE.calls;
        npc_pilot_failures: Volatile<i64> = STATE.failures;
        npc_pilot_overflows: Volatile<i64> = STATE.overflows;
        npc_pilot_foreign: Volatile<i64> = STATE.foreign;
        npc_pilot_unmapped: Volatile<i64> = STATE.unmapped;
        npc_pilot_unreadable: Volatile<i64> = STATE.unreadable;
        npc_pilot_retired: u64 = STATE.retired;
        npc_pilot_after_unresolved: u64 = STATE.after_unresolved;
        npc_pilot_sequence: u64 = STATE.sequence;
    }
    functions {
        fn npc_pilot_configure(saved: u64) -> c_int = flag(watch_arm::configure(saved));
        fn npc_pilot_clear() -> c_int = flag(watch_arm::clear());
        fn npc_pilot_begin(scope: *mut Scope, exec: Opaque, event_context: Opaque, kind: c_uint,
            rng: *mut u64, begin: u64, end: u64, mode: c_uint) -> c_int =
            begin_entry(scope, exec, event_context, kind, rng, begin, end, mode);
        fn npc_pilot_end(scope: *mut Scope, entered: c_int, rng: *mut u64) =
            runs_observe::end(scope, entered, Word::from_c(rng));
    }
    lua {
        lua_npc_pilot_watch = lua_export::npc_pilot_watch;
        lua_npc_pilot = lua_export::npc_pilot;
        lua_npc_pilot_clear = lua_export::npc_pilot_clear;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_options() -> u64 = "boot_options";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn provenance_enabled() -> c_int = "npc_provenance_enabled";
        fn world_identity_installed() -> c_int = "world_identity_installed";
        fn interrupt_installed() -> c_int = "interrupt_installed";
        fn interrupt_event_installed() -> c_int = "interrupt_event_installed";
        fn origin_ready() -> c_int = "interrupt_origin_ready";
        fn origin_prepare() -> c_int = "interrupt_origin_prepare()";
        fn interrupt_failure_bump() = "(void)InterlockedIncrement64(&interrupt_failures)";
        fn world_identity_lookup(runtime: u64) -> u64 = "world_identity_lookup(runtime)";
        fn script_name_c(context: Address, out: *mut c_char, capacity: usize) -> c_int =
            "({ char raw[96]; ai_script((void *)context, raw) && npc_encode(raw, out, capacity); })";
        fn cue_name_c(exec: Address, out: &mut [c_char; 256]) -> c_int =
            "npc_cue_name_ex((void *)exec, *out, 0)";
        fn guard_read_c(exec: Address, guard: &mut Guard) -> c_int =
            "npc_provenance_guard_read((void *)exec, guard)";
        fn guard_same(guard: &mut Guard) -> c_int = "npc_provenance_guard_same(guard)";
        fn provenance_names_c(current: Address, caller: &mut u64, source: &mut c_uint) -> c_int =
            "({ int ok = npc_provenance_current_matches((uintptr_t)current); if (ok) { *caller = npc_provenance_current->caller; *source = npc_provenance_current->caller_source; } ok; })";
    }
    c_vars {
        #[thread_own] npc_pilot_current: *mut Scope = "npc_pilot_current";
        #[thread_own] npc_pilot_overflow_depth: c_uint = "npc_pilot_overflow_depth";
    }
    constants {
        NPC_PILOT_SAVED = SAVED;
        NPC_PILOT_LIMIT = LIMIT;
        NPC_PILOT_CONTEXTS = CONTEXTS;
        NPC_PILOT_DEPTH = DEPTH;
    }
    layouts {
        type npc_pilot_context = Context { context: context, id: id, token: token };
        type npc_pilot_sample = Sample {
            tick: tick, end_tick: end_tick, ordinal: ordinal, nest: nest, enter: enter, exit: exit,
            context: context, pc_before: pc_before, pc_after: pc_after, rng_before: rng_before,
            rng_after: rng_after, begin: begin, end: end, parent_saved: parent_saved, parent_pc: parent_pc,
            parent_caller: parent_caller, irq_origin: irq_origin, kind: kind, depth: depth, mode: mode,
            event: event, types: types, flags_before: flags_before, flags_after: flags_after, errors: errors,
            after_status: after_status, returned: returned, parent_kind: parent_kind,
            parent_status: parent_status, parent_self: parent_self,
            parent_caller_source: parent_caller_source,
            script: script, script_after: script_after, parent_name: parent_name
        };
        type npc_pilot_scope = Scope {
            previous: previous, sample: sample, context: context, exec: exec, value: value, entity: entity,
            id: id, entity_id: entity_id
        };
        type npc_provenance_guard = Guard { exec: exec, value: value, context: context, id: id, tag: tag };
    }
}
