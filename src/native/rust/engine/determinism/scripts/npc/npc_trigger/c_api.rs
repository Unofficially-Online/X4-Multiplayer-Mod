//! What the C unit sees of the NPC trigger while C code still calls it (tools/dev/rust_shell.py): the execution
//! rows, cause keys and counters (core/gate.c and the tests read them), the interrupt's cause entry, the action
//! context nested_action opens, the observer npc_rng calls, the Lua methods. The thread's current execution,
//! action context and foreign depth stay C thread-locals; the interrupt rows, the nested action read, the cue
//! names and the provenance capture are imports.
use core::ffi::c_char;

use x4::c::{Opaque, Volatile, Word, c_int, c_uint, cstr_bounded};
use crate::win_ffi::c_ulong;

use super::actions_scope;
use super::causes_begin::irq_begin;
use super::lua_export;
use super::runs_observe::observe;
use super::state::STATE;
use super::types::{
    ACTOR, AMBIENT, AMBIGUOUS, ActionContext, CANDIDATE, CAUSE_KEYS, CAUSE_LIMIT, CUE_TEXT, Cause, CauseKey,
    FOREIGN, OVERFLOW, PARAMETER, SCRIPT_TEXT, TRIGGER_LIMIT, Trigger, UNREADABLE,
};

/// C's NPC_TRIGGER_LIMIT and NPC_CAUSE_KEYS by their C names (array lengths).
const NPC_TRIGGER_LIMIT: usize = TRIGGER_LIMIT;
/// See NPC_TRIGGER_LIMIT.
const NPC_CAUSE_KEYS: usize = CAUSE_KEYS;

/// An interrupt row's fields the cause and the execution rows read (C's interrupt_sample, read through imports).
#[derive(Clone, Copy)]
pub struct IrqView {
    /// The interrupt's tick.
    pub tick: u64,
    /// The interrupt row's ordinal.
    pub ordinal: u64,
    /// The interrupt's actor.
    pub actor: u32,
    /// Its position.
    pub pc: u64,
    /// Its range start.
    pub begin: u64,
    /// Its range end.
    pub end: u64,
    /// Its event.
    pub event: u32,
    /// Its mode.
    pub mode: u32,
    /// Its kind (1: a script interrupt).
    pub kind: u32,
    /// An argument type or value other than zero.
    pub arguments: bool,
    /// The cause key npc_trigger_irq_begin gave it.
    pub trigger_cause: u64,
    /// The status npc_trigger_irq_begin gave it.
    pub trigger_status: u32,
}

/// The interrupt instruction row's fields an execution reads (C's interrupt_step_sample, read through an import).
#[derive(Clone, Copy)]
pub struct StepView {
    /// The interrupt row's ordinal it belongs to.
    pub parent: u64,
    /// Its tick.
    pub tick: u64,
    /// Its own ordinal.
    pub ordinal: u64,
    /// The interrupt's step count at it.
    pub trigger_visit: u64,
    /// Its position.
    pub pc: u64,
    /// Its node type.
    pub type_: u64,
    /// Its Execute.
    pub action: u64,
}

/// An action as nested_action reads it (the fields the context keeps).
#[derive(Clone, Copy)]
pub struct ActionRead {
    /// The program shape.
    pub program: u64,
    /// The position.
    pub pc: u64,
    /// The node type.
    pub type_: u64,
    /// The Execute.
    pub action: u64,
}

/// The interrupt row at `irq` (non-NULL).
pub fn irq_read(irq: *mut IrqRecord) -> IrqView {
    let mut w = [0u64; 12];
    irq_read_c(irq, &mut w);
    IrqView {
        tick: w[0],
        ordinal: w[1],
        actor: w[2] as u32,
        pc: w[3],
        begin: w[4],
        end: w[5],
        event: w[6] as u32,
        mode: w[7] as u32,
        kind: w[8] as u32,
        arguments: w[9] != 0,
        trigger_cause: w[10],
        trigger_status: w[11] as u32,
    }
}

/// The interrupt row's script name, the bytes before its first 0 (at most its array).
pub fn irq_script<'a>(irq: *mut IrqRecord) -> &'a [u8] {
    cstr_bounded(irq_script_c(irq), SCRIPT_TEXT).unwrap_or(&[])
}

/// The interrupt instruction running now (C's interrupt_step_active), None outside one.
pub fn step_read() -> Option<StepView> {
    let mut w = [0u64; 7];
    (step_read_c(&mut w) != 0).then(|| StepView {
        parent: w[0],
        tick: w[1],
        ordinal: w[2],
        trigger_visit: w[3],
        pc: w[4],
        type_: w[5],
        action: w[6],
    })
}

/// nested_action_read of the action `node` of `exec`, None when it refuses.
pub fn action_read(node: Opaque, exec: Opaque) -> Option<ActionRead> {
    let mut w = [0u64; 4];
    (action_read_c(node, exec, &mut w) != 0).then_some(ActionRead {
        program: w[0],
        pc: w[1],
        type_: w[2],
        action: w[3],
    })
}

/// nested_program_hash of `exec`, None when it refuses.
pub fn program_hash(exec: Opaque) -> Option<u64> {
    let mut hash = 0;
    (program_hash_c(exec, &mut hash) != 0).then_some(hash)
}

/// npc_cue_name of `exec` into `cue`: 0 unreadable, 1 named, 2 another use case.
pub fn cue_name(exec: Opaque, cue: &mut [c_char; CUE_TEXT]) -> i32 {
    cue_name_c(exec, cue)
}

/// No provenance frame open and no provenance overflow running.
pub fn provenance_idle() -> bool {
    provenance_idle_c() != 0
}

/// The thread's traced execution (C's npc_trigger_current).
pub fn trigger_current() -> *mut Trigger {
    npc_trigger_current.get()
}

/// Make `row` the thread's traced execution.
pub fn set_trigger_current(row: *mut Trigger) {
    npc_trigger_current.set(row);
}

/// The thread's open action context (C's npc_trigger_action_current).
pub fn action_current() -> *mut ActionContext {
    npc_trigger_action_current.get()
}

/// Make `context` the thread's open action context.
pub fn set_action_current(context: *mut ActionContext) {
    npc_trigger_action_current.set(context);
}

/// Foreign executions the thread is inside (C's npc_trigger_foreign_depth).
pub fn foreign_depth() -> u32 {
    npc_trigger_foreign_depth.get()
}

/// Set the thread's foreign depth.
pub fn set_foreign_depth(depth: u32) {
    npc_trigger_foreign_depth.set(depth);
}

/// The observer's entry: the RNG word pointer as a word (NULL: none).
fn observe_entry(original: Option<extern "C" fn(Opaque)>, exec: Opaque, rng: *mut u64, caller: u64) {
    observe(original, exec, Word::from_c(rng), caller);
}

x4::c_api! {
    module "determinism/scripts/npc/npc_trigger" prefix x4ntrg;
    state {
        npc_triggers: [Trigger; NPC_TRIGGER_LIMIT] = STATE.triggers;
        npc_cause_keys: [CauseKey; NPC_CAUSE_KEYS] = STATE.cause_keys;
        npc_cause_count: c_uint = STATE.cause_count;
        npc_trigger_count: c_uint = STATE.trigger_count;
        npc_cause_calls: u64 = STATE.cause_calls;
        npc_trigger_calls: u64 = STATE.trigger_calls;
        npc_trigger_seen: Volatile<i64> = STATE.seen;
        npc_trigger_foreign_thread: Volatile<i64> = STATE.foreign_thread;
        npc_trigger_unsupported: Volatile<i64> = STATE.unsupported;
    }
    functions {
        fn npc_trigger_irq_begin(irq: *mut IrqRecord) = irq_begin(irq);
        fn npc_trigger_action_begin(context: *mut ActionContext, node: Opaque, exec: Opaque) =
            actions_scope::begin(context, node, exec);
        fn npc_trigger_action_end(context: *mut ActionContext) = actions_scope::end(context);
        fn npc_trigger_observe(original: Option<extern "C" fn(Opaque)>, exec: Opaque, rng: *mut u64, caller: u64) =
            observe_entry(original, exec, rng, caller);
    }
    lua {
        lua_npc_cause = lua_export::npc_cause;
        lua_npc_trigger = lua_export::npc_trigger;
        lua_npc_trigger_clear = lua_export::npc_trigger_clear;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_options() -> u64 = "boot_options";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn lockstep_mix(x: u64) -> u64 = "lockstep_mix(x)";
        fn failure_bump() = "(void)InterlockedIncrement64(&interrupt_failures)";
        fn interrupt_now() -> *mut IrqRecord = "interrupt_current";
        fn irq_read_c(irq: *mut IrqRecord, w: &mut [u64; 12]) =
            "({ const interrupt_sample *i = irq; uint64_t *o = *w; o[0] = i->tick; o[1] = i->ordinal; o[2] = i->actor; o[3] = i->pc; o[4] = i->begin; o[5] = i->end; o[6] = i->event; o[7] = i->mode; o[8] = i->kind; o[9] = i->types[0] || i->types[1] || i->values[0] || i->values[1]; o[10] = i->trigger_cause; o[11] = i->trigger_status; (void)0; })";
        fn irq_script_c(irq: *mut IrqRecord) -> *const c_char = "irq->script";
        fn irq_set_status(irq: *mut IrqRecord, status: c_uint) = "(void)(irq->trigger_status = status)";
        fn irq_set_trigger(irq: *mut IrqRecord, cause: u64, occurrence: u64, status: c_uint) =
            "(void)(irq->trigger_cause = cause, irq->trigger_occurrence = occurrence, irq->trigger_status = status)";
        fn step_read_c(w: &mut [u64; 7]) -> c_int =
            "({ const interrupt_step_sample *t = interrupt_step_active; if (t) { uint64_t *o = *w; o[0] = t->parent; o[1] = t->tick; o[2] = t->ordinal; o[3] = t->trigger_visit; o[4] = t->pc; o[5] = t->type; o[6] = t->action; } t != NULL; })";
        fn step_children_bump() -> u64 = "++interrupt_step_active->trigger_children";
        fn cue_name_c(exec: Opaque, out: &mut [c_char; 256]) -> c_int = "npc_cue_name(exec, *out)";
        fn program_hash_c(exec: Opaque, hash: &mut u64) -> c_int = "nested_program_hash(exec, hash)";
        fn action_read_c(node: Opaque, exec: Opaque, w: &mut [u64; 4]) -> c_int =
            "({ nested_action_sample a = {0}; int ok = nested_action_read(node, exec, &a); if (ok) { (*w)[0] = a.program; (*w)[1] = a.pc; (*w)[2] = a.type; (*w)[3] = a.action; } ok; })";
        fn provenance_capture(exec: Opaque, tick: u64, ordinal: u64) = "npc_provenance_capture(exec, tick, ordinal)";
        fn provenance_idle_c() -> c_int = "!npc_provenance_current && !npc_provenance_overflow_depth";
        fn provenance_clear() = "(void)(npc_provenance_count = 0)";
    }
    c_vars {
        #[thread_own] npc_trigger_current: *mut Trigger = "npc_trigger_current";
        #[thread_own] npc_trigger_action_current: *mut ActionContext = "npc_trigger_action_current";
        #[thread_own] npc_trigger_foreign_depth: c_uint = "npc_trigger_foreign_depth";
    }
    constants {
        NPC_TRIGGER_LIMIT = TRIGGER_LIMIT;
        NPC_CAUSE_LIMIT = CAUSE_LIMIT;
        NPC_CAUSE_KEYS = CAUSE_KEYS;
        NPC_TRIGGER_CANDIDATE = CANDIDATE;
        NPC_TRIGGER_AMBIENT = AMBIENT;
        NPC_TRIGGER_PARAMETER = PARAMETER;
        NPC_TRIGGER_FOREIGN = FOREIGN;
        NPC_TRIGGER_UNREADABLE = UNREADABLE;
        NPC_TRIGGER_AMBIGUOUS = AMBIGUOUS;
        NPC_TRIGGER_ACTOR = ACTOR;
        NPC_TRIGGER_OVERFLOW = OVERFLOW;
    }
    layouts {
        type npc_cause_sample = Cause {
            tick: tick, irq: irq, actor: actor, key: key, occurrence: occurrence, script: script, pc: pc,
            begin: begin, end: end, event: event, mode: mode, status: status
        };
        type npc_trigger_sample = Trigger {
            tick: tick, ordinal: ordinal, parent: parent, key: key, cause: cause, irq: irq, step: step,
            actor: actor, visit: visit, child: child, program: program, pc: pc, caller: caller,
            parent_key: parent_key, action_program: action_program, action_pc: action_pc,
            action_type: action_type, action: action, before: before, after: after,
            action_visits: action_visits, depth: depth, status: status, legacy: legacy, cue: cue,
            native_exec: native_exec, native_irq: native_irq
        };
        type npc_trigger_action_context = ActionContext {
            previous: previous, owner: owner, visit: visit, children: children, program: program, pc: pc,
            r#type: type_, action: action, valid: valid
        };
        type npc_cause_key = CauseKey { cause: cause, script: script, calls: calls };
    }
    opaque {
        type interrupt_sample = IrqRecord;
    }
}
