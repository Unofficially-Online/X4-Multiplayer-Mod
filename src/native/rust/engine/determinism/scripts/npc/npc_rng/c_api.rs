//! What the C unit sees of the interpreter entry while C code still reads it (tools/dev/rust_shell.py): the
//! experiment's rows, keys and current row (npc_speak, npc_enqueue and the tests follow them), the entry patch's
//! words and flags, the routing the tests call with their own interpreter, X4's entry through the thunk slot (a
//! return-address entry), swap, restore and install, the Lua methods. The script RNG's scope, the pilot,
//! provenance and trigger observers, the cue names, the program hash and nested action's words are imports.
use core::ffi::c_char;

use x4::Address;
use x4::c::{Opaque, Word, c_int, c_uint, flag};
use crate::win_ffi::c_ulong;

use super::entry_observe::{entry, run};
use super::lua_export;
use super::patches_install::{install, restore, swap};
use super::runs_observe::observe;
use super::state::STATE;
use super::types::{CUE_TEXT, ExecKey, ExecSample, FrameScope, KEYS, LIMIT, NESTED_WORD_BYTES};

/// C's NPC_EXEC_LIMIT and NPC_EXEC_KEYS by their C names (array lengths).
const NPC_EXEC_LIMIT: usize = LIMIT;
/// See NPC_EXEC_LIMIT.
const NPC_EXEC_KEYS: usize = KEYS;

/// X4's interpreter run of an ExecState (C's npc_exec_fn).
pub type RunFn = extern "C" fn(Opaque);
/// A run function C may hand as NULL.
pub type ExecFn = Option<RunFn>;

/// The run once (C's `original(exec)`; NULL faults as C's call through it).
pub fn exec_call(original: ExecFn, exec: Opaque) {
    original.expect("npc_exec_fn")(exec);
}

/// The thread's RNG word (C's interrupt_rng(); NULL: none).
pub fn interrupt_rng() -> Address {
    Address::new(interrupt_rng_c() as usize)
}

/// md/cue_name.h's npc_cue_name of the execution into `out`: 0 unreadable, 1 named, 2 foreign.
pub fn npc_cue_name(exec: Opaque, out: &mut [c_char; CUE_TEXT]) -> i32 {
    npc_cue_name_c(exec, out)
}

/// nested_action's program shape hash of the execution; None when unreadable.
pub fn program_hash(exec: Opaque) -> Option<u64> {
    let mut hash = 0u64;
    (program_hash_c(exec, &mut hash) != 0).then_some(hash)
}

/// script_rng_enter of an interpreter run (SR_EXEC, no program, range or mode): whether the scope was entered.
pub fn scope_enter(frame: &FrameScope, exec: Opaque, rng: Address) -> c_int {
    scope_enter_c(Address::new(frame.0.as_ptr() as usize), exec, rng)
}

/// script_rng_leave of the frame (`abnormal`: AbnormalTermination()).
pub fn scope_leave(frame: &FrameScope, scoped: c_int, rng: Address, abnormal: bool) {
    scope_leave_c(Address::new(frame.0.as_ptr() as usize), scoped, rng, flag(abnormal));
}

/// The NPC pilot, provenance and trigger observers around the run, in C's order on C's stack records.
pub fn observers_around(selected: ExecFn, exec: Opaque, rng: Address, caller: u64) {
    observers_c(selected, exec, rng, caller);
}

/// The provenance observer's pins hold (npc_provenance_pinned).
pub fn provenance_pinned() -> bool {
    provenance_pinned_c() != 0
}

/// C's npc_provenance_enabled set.
pub fn set_provenance_enabled(on: c_int) {
    let _ = set_provenance_enabled_c(on);
}

/// C's nested_action_installed.
pub fn nested_installed() -> c_int {
    nested_installed_c()
}

/// nested action's word in X4's code is still the one it installed.
pub fn nested_word_ours() -> bool {
    nested_word_ours_c() != 0
}

/// X4's 16 bytes nested action replaced (C's nested_action_original).
pub fn nested_original() -> [u8; NESTED_WORD_BYTES] {
    let mut bytes = [0u8; NESTED_WORD_BYTES];
    nested_original_c(&mut bytes);
    bytes
}

/// The experiment's entry: the RNG word pointer as a word (NULL: none).
fn observe_entry(original: ExecFn, exec: Opaque, rng: *mut u64) {
    observe(original, exec, Word::from_c(rng));
}

/// The routing's entry: the RNG word pointer as an address (NULL: none; the scope and observers take it as is).
fn entry_entry(selected: ExecFn, exec: Opaque, rng: *mut u64, caller: u64) {
    entry(selected, exec, Address::new(rng as usize), caller);
}

x4::c_api! {
    module "determinism/scripts/npc/npc_rng" prefix x4nrng;
    state {
        npc_exec_samples: [ExecSample; NPC_EXEC_LIMIT] = STATE.samples;
        npc_exec_current: *mut ExecSample = STATE.current;
        npc_exec_keys: [ExecKey; NPC_EXEC_KEYS] = STATE.keys;
        npc_exec_count: c_uint = STATE.count;
        npc_exec_calls: u64 = STATE.calls;
        npc_exec_original_word: u64 = STATE.original_word;
        npc_exec_patched_word: u64 = STATE.patched_word;
        npc_exec_installed: c_int = STATE.installed;
        npc_exec_restored: c_int = STATE.restored;
    }
    functions {
        fn npc_exec_observe(original: Option<extern "C" fn(Opaque)>, exec: Opaque, rng: *mut u64) =
            observe_entry(original, exec, rng);
        fn npc_exec_entry(selected: Option<extern "C" fn(Opaque)>, exec: Opaque, rng: *mut u64, caller: u64) =
            entry_entry(selected, exec, rng, caller);
        #[return_address] fn npc_exec_run(exec: Opaque, ret: Address) = run(exec, ret);
        fn npc_exec_swap(expected: u64, value: u64) -> c_int = flag(swap(expected, value));
        fn npc_exec_restore() -> c_int = flag(restore());
        fn npc_exec_install() -> c_int = flag(install());
    }
    lua {
        lua_npc_exec = lua_export::npc_exec;
        lua_npc_exec_clear = lua_export::npc_exec_clear;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_options() -> u64 = "boot_options";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn interrupt_rng_c() -> *mut u64 = "interrupt_rng()";
        fn failures_bump() = "(void)InterlockedIncrement64(&interrupt_failures)";
        fn lockstep_mix(value: u64) -> u64 = "lockstep_mix(value)";
        fn lockstep_seed(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, actor, stream, ordinal, detail)";
        fn npc_cue_name_c(exec: Opaque, out: &mut [c_char; 256]) -> c_int = "npc_cue_name(exec, *out)";
        fn program_hash_c(exec: Opaque, hash: &mut u64) -> c_int = "nested_program_hash(exec, hash)";
        fn scope_enter_c(frame: Address, exec: Opaque, rng: Address) -> c_int =
            "script_rng_enter((script_rng_frame *)(void *)frame, SR_EXEC, exec, NULL, 0, 0, 0, (uint64_t *)(void *)rng)";
        fn scope_leave_c(frame: Address, scoped: c_int, rng: Address, abnormal: c_int) =
            "script_rng_leave((script_rng_frame *)(void *)frame, scoped, (uint64_t *)(void *)rng, abnormal)";
        fn observers_c(selected: Option<extern "C" fn(Opaque)>, exec: Opaque, rng: Address, caller: u64) =
            "({ npc_pilot_scope pilot; int pilot_entered = npc_pilot_begin(&pilot, exec, NULL, 1, (uint64_t *)(void *)rng, 0, 0, 0); npc_provenance_frame frame; int entered = npc_provenance_enter(&frame, exec, caller); npc_trigger_observe(selected, exec, (uint64_t *)(void *)rng, caller); npc_provenance_leave(&frame, entered); npc_pilot_end(&pilot, pilot_entered, (uint64_t *)(void *)rng); })";
        fn provenance_pinned_c() -> c_int = "npc_provenance_pinned()";
        fn set_provenance_enabled_c(on: c_int) -> c_int = "(npc_provenance_enabled = on)";
        fn nested_installed_c() -> c_int = "nested_action_installed";
        fn nested_word_ours_c() -> c_int = "*(unsigned __int128 *)(X4P(NESTED_ACTION_WORD)) == nested_action_patched";
        fn nested_original_c(out: &mut [u8; 16]) = "memcpy(*out, &nested_action_original, 16)";
    }
    constants {
        NPC_EXEC_LIMIT = LIMIT;
        NPC_EXEC_KEYS = KEYS;
        NPC_EXEC_ENTRY = x4::data::exec_state::function::RUN.rva;
    }
    layouts {
        type npc_exec_sample = ExecSample {
            tick: tick, ordinal: ordinal, parent: parent, key: key, call: call, program: program, pc: pc,
            before: before, scoped: scoped, after: after, restored: restored, depth: depth, cue: cue
        };
        type npc_exec_key = ExecKey { key: key, program: program, pc: pc, tick: tick, calls: calls, cue: cue };
    }
}
