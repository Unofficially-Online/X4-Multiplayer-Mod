//! What the C unit sees of the NPC provenance while C code still calls it (tools/dev/rust_shell.py): the
//! rows, cue tokens, counters, switch and early predicate (core/gate.c and the tests read them), the frame
//! bracket npc_rng opens around each interpreter run, the guard and current-match npc_pilot asks, the capture
//! npc_trigger asks for, the pins and the Lua method. The thread's current frame, overflow depth and denied
//! depth stay C thread-locals; the AI script names, cue names, saved IDs, AI dispatch origins and action
//! reads are imports.
use core::ffi::c_char;

use x4::Address;
use x4::c::{Opaque, c_int, c_uint, flag, get, put};
use crate::win_ffi::c_ulong;

use super::cues_read;
use super::frames_scope;
use super::guards_read;
use super::lua_export;
use super::pins_verify;
use super::samples_capture;
use super::state::STATE;
use super::types::{CUES, CueToken, DEPTH, Frame, Guard, LIMIT, Link, NAME_TEXT, PARENTS, Sample, Value};

/// C's NPC_PROVENANCE_LIMIT and NPC_PROVENANCE_CUES by their C names (array lengths).
const NPC_PROVENANCE_LIMIT: usize = LIMIT;
/// See NPC_PROVENANCE_LIMIT.
const NPC_PROVENANCE_CUES: usize = CUES;

/// An AI script context's script name, encoded into `out` (ai_script, npc_encode): 0 when either fails.
pub fn script_name(context: usize, out: &mut [c_char; NAME_TEXT]) -> c_int {
    script_name_c(Address::new(context), out.as_mut_ptr(), NAME_TEXT)
}

/// npc_cue_name_ex of the ExecState at `exec` (any use case) into `out`: 1 named.
pub fn cue_name_ex(exec: Address, out: &mut [c_char; NAME_TEXT]) -> c_int {
    cue_name_ex_c(exec, out)
}

/// nested_action_read of the action node `node` of the ExecState at `exec`: its position, type and action;
/// None when it cannot be read.
pub fn action_read(node: usize, exec: usize) -> Option<[u64; 3]> {
    let mut words = [0u64; 3];
    (action_read_c(Address::new(node), Address::new(exec), &mut words) != 0).then_some(words)
}

/// ai_origin_consume: the verified caller of the AI script interpreter run of `exec` (0 none).
pub fn origin_consume(exec: usize) -> u64 {
    origin_consume_c(Address::new(exec))
}

/// The thread's current frame (C's npc_provenance_current).
pub fn provenance_current() -> *mut Frame {
    npc_provenance_current.get()
}

/// Make `frame` the thread's current one.
pub fn set_provenance_current(frame: *mut Frame) {
    npc_provenance_current.set(frame);
}

/// Runs nested too deep the thread is inside (C's npc_provenance_overflow_depth).
pub fn overflow_depth() -> u32 {
    npc_provenance_overflow_depth.get()
}

/// Set the thread's overflow depth.
pub fn set_overflow_depth(depth: u32) {
    npc_provenance_overflow_depth.set(depth);
}

/// Denied reentries the thread is inside (C's npc_provenance_denied_depth).
pub fn denied_depth() -> u32 {
    npc_provenance_denied_depth.get()
}

/// Set the thread's denied depth.
pub fn set_denied_depth(depth: u32) {
    npc_provenance_denied_depth.set(depth);
}

/// guard_read's entry: the ExecState as an address, the guard through C's pointer.
fn guard_read_entry(exec: Opaque, g: *mut Guard) -> c_int {
    let mut guard = Guard::ZERO;
    let ok = guards_read::guard_read(exec.value(), &mut guard);
    put(g, guard);
    flag(ok)
}

/// cue_read's entry: the link through C's pointer.
fn cue_read_entry(cue: usize, link: *mut Link) -> c_int {
    let mut out = Link::ZERO;
    let ok = cues_read::cue_read(cue, &mut out);
    put(link, out);
    flag(ok)
}

x4::c_api! {
    module "determinism/scripts/npc/npc_provenance" prefix x4nprv;
    state {
        npc_provenance_samples: [Sample; NPC_PROVENANCE_LIMIT] = STATE.samples;
        npc_provenance_cues: [CueToken; NPC_PROVENANCE_CUES] = STATE.cues;
        npc_provenance_count: c_uint = STATE.count;
        npc_provenance_cue_count: c_uint = STATE.cue_count;
        npc_provenance_calls: u64 = STATE.calls;
        npc_provenance_unresolved: u64 = STATE.unresolved;
        npc_provenance_unowned: u64 = STATE.unowned;
        npc_provenance_failures: u64 = STATE.failures;
        npc_provenance_overflows: u64 = STATE.overflows;
        npc_provenance_enabled: c_int = STATE.enabled;
        npc_provenance_early_eligible: Option<extern "C" fn() -> c_int> = STATE.early_eligible;
    }
    functions {
        fn npc_provenance_guard_read(exec: Opaque, g: *mut Guard) -> c_int = guard_read_entry(exec, g);
        fn npc_provenance_guard_same(g: *const Guard) -> c_int = flag(guards_read::guard_same(&get(g)));
        fn npc_provenance_enter(frame: *mut Frame, exec: Opaque, caller: u64) -> c_int =
            frames_scope::enter(frame, exec.value(), caller);
        fn npc_provenance_current_matches(native_current: usize) -> c_int =
            flag(frames_scope::current_matches(native_current));
        fn npc_provenance_leave(frame: *mut Frame, entered: c_int) = frames_scope::leave(frame, entered);
        fn npc_provenance_cue_read(cue: usize, link: *mut Link) -> c_int = cue_read_entry(cue, link);
        fn npc_provenance_cue_token(id: u64) -> u64 = cues_read::cue_token(id);
        fn npc_provenance_decode(event: c_uint, slot: c_uint, tag: c_uint, payload: u64) -> Value =
            cues_read::decode(event, slot, tag, payload);
        fn npc_provenance_capture(exec: Opaque, tick: u64, trigger: u64) =
            samples_capture::capture(exec.value(), tick, trigger);
        fn npc_provenance_pinned() -> c_int = flag(pins_verify::pinned());
    }
    lua {
        lua_npc_provenance = lua_export::npc_provenance;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_options() -> u64 = "boot_options";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn failure_bump() = "(void)InterlockedIncrement64(&interrupt_failures)";
        fn world_identity_lookup(runtime: u64) -> u64 = "world_identity_lookup(runtime)";
        fn layout_pinned() -> c_int = "npc_layout_pinned()";
        fn origin_consume_c(exec: Address) -> u64 = "ai_origin_consume((void *)exec)";
        fn script_name_c(context: Address, out: *mut c_char, capacity: usize) -> c_int =
            "({ char raw[96]; ai_script((void *)context, raw) && npc_encode(raw, out, capacity); })";
        fn cue_name_ex_c(exec: Address, out: &mut [c_char; 256]) -> c_int =
            "npc_cue_name_ex((void *)exec, *out, 0)";
        fn action_read_c(node: Address, exec: Address, w: &mut [u64; 3]) -> c_int =
            "({ nested_action_sample a = {0}; int ok = nested_action_read((void *)node, (void *)exec, &a); if (ok) { (*w)[0] = a.pc; (*w)[1] = a.type; (*w)[2] = a.action; } ok; })";
    }
    c_vars {
        #[thread_own] npc_provenance_current: *mut Frame = "npc_provenance_current";
        #[thread_own] npc_provenance_overflow_depth: c_uint = "npc_provenance_overflow_depth";
        #[thread_own] npc_provenance_denied_depth: c_uint = "npc_provenance_denied_depth";
    }
    constants {
        NPC_PROVENANCE_LIMIT = LIMIT;
        NPC_PROVENANCE_CUES = CUES;
        NPC_PROVENANCE_DEPTH = DEPTH;
        NPC_PROVENANCE_PARENTS = PARENTS;
    }
    layouts {
        type npc_provenance_guard = Guard { exec: exec, value: value, context: context, id: id, tag: tag };
        type npc_provenance_frame = Frame {
            previous: previous, native_parent: native_parent, caller: caller, caller_raw: caller_raw,
            self: own, depth: depth, readable: readable, caller_source: caller_source,
            scope_phase: scope_phase
        };
        type npc_provenance_cue = CueToken { pointer: pointer, id: id, token: token };
        type npc_provenance_link = Link { token: token, name: name };
        type npc_provenance_value = Value { tag: tag, kind: kind, value: value };
        type npc_provenance_sample = Sample {
            tick: tick, trigger: trigger, time: time, owner_pc: owner_pc, owner_type: owner_type,
            owner_action: owner_action, owner_caller: owner_caller, owner_caller_raw: owner_caller_raw,
            owner_saved: owner_saved, flags: flags, event: event, state: state, pending: pending,
            block: block, depth: depth, owner_kind: owner_kind, owner_status: owner_status,
            ancestry_count: ancestry_count, owner_caller_source: owner_caller_source, cue: cue,
            links: links, ancestry: ancestry, owner: owner, values: values
        };
    }
}
