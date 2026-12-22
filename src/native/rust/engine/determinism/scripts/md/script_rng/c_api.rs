//! What the C unit sees of the script RNG while C code still calls it (tools/dev/rust_shell.py): the hooks, the
//! npc and interrupt entries, the neighbours that read the open frame, and the tests.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::Address;
use x4::c::*;
use crate::win_ffi::c_long;

use super::lua_export;
use super::scope_restore::restore_scope;
use super::scope_set::set_scope;
use super::state::STATE;
use super::tallies_count;
use super::types::*;
use super::{cues_resolve, keys_compute, memory_read, owners_resolve, row_write, self_time_count};

/// The census observer (C's `void (*)(const script_rng_frame *, unsigned, uintptr_t)`).
pub type WatchFn = Option<extern "C" fn(*const Frame, c_uint, usize)>;

/// The frame at `at` (a caller's record, live while it is in the thread's chain); None for NULL.
pub fn frame<'a>(at: Opaque) -> Option<&'a Frame> {
    refer(at.value() as *const Frame)
}

/// The thread's open frame (C's script_rng_current).
pub fn current_frame() -> Opaque {
    Opaque::of_value(script_rng_current.get() as usize)
}

/// Make `at` the thread's open frame.
pub fn set_current_frame(at: Opaque) {
    script_rng_current.set(at.value() as *mut Frame);
}

/// Hand the frame at `at` to the observer, when one is set.
pub fn watch(at: Opaque, source: u32, record: usize) {
    if let Some(observer) = STATE.watch.get() {
        observer(at.value() as *const Frame, source, record);
    }
}

/// The hooks' status row into `rest` (md/script_rng_hooks.h's script_rng_status): what it answered.
pub fn status(rest: &mut [u8]) -> c_int {
    status_c(rest.as_mut_ptr().cast(), rest.len())
}

/// Arm through the hooks (md/script_rng_hooks.h's script_rng_arm): true when armed.
pub fn arm(mode: i32, mask: u32, rows: bool, options: u32) -> bool {
    arm_c(mode, mask, flag(rows), options) != 0
}

/// The world identity table's address (its identity only: the caches belong to it).
pub fn world_identities() -> usize {
    world_identities_c()
}

/// A runtime ID's portable key and its class (C's world_identity_key).
pub fn world_identity_key(runtime: u64, class: &mut u32) -> u64 {
    world_identity_key_c(runtime, class)
}

/// The created-ID table's generation (C's world_identity_generation).
pub fn world_identity_generation() -> u64 {
    world_identity_generation_c()
}

/// Non-zero once the world identity table is sealed (C's plain read of world_identity_sealed).
pub fn world_identity_sealed() -> i32 {
    world_identity_sealed_c()
}

/// An AI context's script name hash and name (C's ai_script_with with the guarded reader); 0 unnamed.
pub fn ai_script_named(context: Address, text: &mut [c_char; AI_NAME_TEXT]) -> u64 {
    ai_script_named_c(context, text)
}

/// The static cue's path text and its length (cue_name.h's cue_path_with; a refusal is counted): 0 refused.
pub fn cue_path_named(definition: usize, full: &mut [c_char; CUE_PATH_TEXT], length: &mut usize) -> i32 {
    cue_path_named_c(definition, full, length)
}

/// The FNV-1a 64 key of the first `length` bytes of a cue path (cue_name.h's cue_fnv from its basis).
pub fn cue_path_key(full: &[c_char; CUE_PATH_TEXT], length: usize) -> u64 {
    cue_path_key_c(full, length)
}

/// The mission owners' slot scope of a cue entry (players/missions/mission_owners.h; 0 none).
pub fn mpp_frame_enter(object: Address) -> u32 {
    mpp_frame_enter_c(object)
}

/// The mission owners' slot scope of an AI context's entry (0 none).
pub fn mpp_ai_frame_enter(context: usize) -> u32 {
    mpp_ai_frame_enter_c(context)
}

/// Leave a mission owners' slot scope.
pub fn mpp_frame_leave(slot: u32) {
    mpp_frame_leave_c(slot)
}

/// gate.c's and the tests' census row (C's script_rng_row): 0 past the cursor, out untouched.
fn row_at(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let cursor = row_write::read_cursor();
    if index as i64 >= cursor {
        return 0;
    }
    row(out, capacity, |r| row_write::write_row(index, cursor, r))
}

x4::c_api! {
    module "determinism/scripts/md/script_rng" prefix x4srng;
    state {
        script_rng_active: Volatile<c_long> = STATE.active;
        script_rng_armed: c_int = STATE.armed;
        script_rng_mode: c_int = STATE.mode;
        script_rng_restored: c_int = STATE.restored;
        script_rng_cue_installed: c_int = STATE.cue_installed;
        script_rng_stack_installed: c_int = STATE.stack_installed;
        script_rng_exec_owned: c_int = STATE.exec_owned;
        script_rng_rows: c_int = STATE.rows;
        script_rng_draw_ring: c_int = STATE.draw_ring;
        script_rng_mask: c_uint = STATE.mask;
        script_rng_depth_max: c_uint = STATE.depth_max;
        script_rng_name_count: c_uint = STATE.name_count;
        script_rng_options: c_uint = STATE.options;
        script_rng_unmapped_keyed: i64 = STATE.unmapped_keyed;
        script_rng_unkeyed_rows: i64 = STATE.unkeyed_rows;
        script_rng_epoch: u32 = STATE.epoch;
        script_rng_ai_hits: i64 = STATE.ai_hits;
        script_rng_ai_misses: i64 = STATE.ai_misses;
        script_rng_self: u64 = STATE.self_ticks;
        script_rng_slots: [OrdinalSlot; 262144] = STATE.slots;
        script_rng_names: [CueName; 4096] = STATE.names;
        script_rng_ring: [RingRow; 32768] = STATE.ring;
        script_rng_now: Tally = STATE.now;
        script_rng_last: Tally = STATE.last;
        script_rng_wake_digest: u64 = STATE.wake_digest;
        script_rng_wake_steps: u64 = STATE.wake_steps;
        script_rng_ai_digest: u64 = STATE.ai_digest;
        script_rng_ai_steps: u64 = STATE.ai_steps;
        script_rng_wake_last: Tally = STATE.wake_last;
        script_rng_ai_last: Tally = STATE.ai_last;
        script_rng_cursor: Volatile<i64> = STATE.cursor;
        script_rng_failures: Volatile<i64> = STATE.failures;
        script_rng_threads: Volatile<i64> = STATE.threads;
        script_rng_created: i64 = STATE.created;
        script_rng_sources: [i64; 9] = STATE.sources;
        script_rng_why: [i64; 6] = STATE.why;
        script_rng_outer: i64 = STATE.outer;
        script_rng_child: i64 = STATE.child;
        script_rng_same: i64 = STATE.same;
        script_rng_nested_unkeyed: i64 = STATE.nested_unkeyed;
        script_rng_unkeyed: i64 = STATE.unkeyed;
        script_rng_table_full: i64 = STATE.table_full;
        script_rng_restores: i64 = STATE.restores;
        script_rng_draws_unknown: i64 = STATE.draws_unknown;
        script_rng_draws: u64 = STATE.draws;
        script_rng_guidance_frames: Volatile<i64> = STATE.guidance_frames;
        script_rng_watch: Option<extern "C" fn(*const Frame, c_uint, usize)> = STATE.watch;
    }
    functions {
        fn script_rng_wake_fold(t: *const Tally) = tallies_count::wake_fold(refer(t).expect("tally"));
        fn script_rng_roll(tick: u64) = tallies_count::count_tick(tick);
        fn script_rng_enter(f: *mut Frame, source: c_uint, object: Opaque, program: Opaque, begin: u64, end: u64,
                            mode: c_uint, rng: *mut u64) -> c_int = {
            let entry = Entry {
                source,
                object: Address::new(object.value()),
                program: Address::new(program.value()),
                begin,
                end,
                mode,
            };
            let at = Opaque::of_value(f as usize);
            flag(set_scope(refer(f).expect("script_rng_enter frame"), at, &entry, Address::new(rng as usize)))
        };
        fn script_rng_leave(f: *mut Frame, entered: c_int, rng: *mut u64, abnormal: c_int) = {
            if entered != 0 {
                let at = Opaque::of_value(f as usize);
                restore_scope(refer(f).expect("script_rng_leave frame"), at, true, Address::new(rng as usize),
                              abnormal != 0);
            }
        };
        fn script_rng_row(index: u64, out: *mut c_char, cap: usize) -> c_int = row_at(index, out, cap);
        fn script_rng_read(source: *const c_void, dest: *mut c_void, bytes: usize) -> c_int =
            flag(memory_read::read_into(Address::new(source as usize), slice_mut(dest.cast::<u8>(), bytes)));
        fn script_rng_key(source: c_uint, tick: u64, owner: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            keys_compute::key(source, tick, owner, stream, ordinal, detail);
        fn script_rng_stream(script: u64, source: c_uint, kind: c_uint, program: u64) -> u64 =
            keys_compute::stream(script, source, kind, program);
        fn script_rng_steps(from: u64, to: u64) -> u32 = keys_compute::steps(from, to);
        fn script_rng_saved(runtime: u64) -> u64 = owners_resolve::saved(runtime);
        fn script_rng_saved_with(runtime: u64, klass: *mut c_uint) -> u64 = {
            let mut class = get(klass);
            let saved = owners_resolve::saved_with(runtime, &mut class);
            put(klass, class);
            saved
        };
        fn script_rng_locate(source: c_uint, object: Opaque, id: *mut Identity, record: *mut usize) -> c_uint = {
            let mut at = get(record);
            let why = owners_resolve::locate(source, Address::new(object.value()),
                                             refer(id).expect("script_rng_locate id"), &mut at);
            put(record, at);
            why
        };
        fn script_rng_ai(id: *mut Identity) -> c_uint = owners_resolve::resolve_ai(refer(id).expect("script_rng_ai id"));
        fn script_rng_md(id: *mut Identity) -> c_uint = cues_resolve::resolve_cue(refer(id).expect("script_rng_md id"));
        fn script_rng_cache_flush() = owners_resolve::flush_caches();
        fn script_rng_clock_start() = self_time_count::clock_start();
        fn script_rng_us(ticks: u64) -> u64 = self_time_count::microseconds(ticks);
    }
    lua {
        lua_script_rng = lua_export::script_rng;
        lua_script_rng_status = lua_export::script_rng_status;
        lua_script_rng_row = lua_export::script_rng_row;
    }
    imports {
        fn status_c(out: *mut c_char, capacity: usize) -> c_int = "script_rng_status(out, capacity)";
        fn arm_c(mode: c_int, mask: c_uint, rows: c_int, options: c_uint) -> c_int =
            "script_rng_arm(mode, mask, rows, options)";
        fn world_identities_c() -> usize = "(uintptr_t)world_identities";
        fn world_identity_key_c(runtime: u64, class: &mut u32) -> u64 = "world_identity_key(runtime, class)";
        fn world_identity_generation_c() -> u64 = "world_identity_generation()";
        fn world_identity_sealed_c() -> c_int = "(int)world_identity_sealed";
        fn ai_script_named_c(context: Address, text: &mut [c_char; 96]) -> u64 =
            "ai_script_with(script_rng_read, context, *text)";
        fn cue_path_named_c(definition: usize, full: &mut [c_char; 1024], length: &mut usize) -> c_int =
            "({ cue_path path; int named = cue_path_with(script_rng_read, (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT)), definition, *full, sizeof(*full), &path); if (named) { *length = path.length; } else { cue_path_refused(&path); } named; })";
        fn cue_path_key_c(full: &[c_char; 1024], length: usize) -> u64 = "cue_fnv(CUE_FNV_BASIS, *full, length)";
        fn mpp_frame_enter_c(object: Address) -> c_uint = "SCRIPT_RNG_MPP_ENTER(object)";
        fn mpp_ai_frame_enter_c(context: usize) -> c_uint = "SCRIPT_RNG_MPP_AI_ENTER(context)";
        fn mpp_frame_leave_c(slot: c_uint) = "SCRIPT_RNG_MPP_LEAVE(slot)";
    }
    c_vars {
        #[thread_own] script_rng_current: *mut Frame = "script_rng_current";
    }
    constants {
        SCRIPT_RNG_DOMAIN = DOMAIN;
        SCRIPT_RNG_MD_SCRIPT = MD_SCRIPT;
        SCRIPT_RNG_DEPTH = DEPTH_LIMIT;
        SCRIPT_RNG_TABLE = ORDINAL_SLOTS;
        SCRIPT_RNG_PROBES = PROBES;
        SCRIPT_RNG_NAMES = NAME_SLOTS;
        SCRIPT_RNG_RING = RING_ROWS;
        SCRIPT_RNG_STEP_CAP = STEP_LIMIT;
        SCRIPT_RNG_AI_CACHE = AI_CACHE_SLOTS;
        SCRIPT_RNG_SAVED_CACHE = SAVED_CACHE_SLOTS;
        SCRIPT_RNG_UNMAPPED_OWNER = UNMAPPED_OWNER;
        SCRIPT_RNG_UNKEYED_DOMAIN = UNKEYED_DOMAIN;
        SCRIPT_RNG_OBSERVE = MODE_OBSERVE;
        SCRIPT_RNG_KEY = MODE_KEY;
        SCRIPT_RNG_AI = KIND_AI;
        SCRIPT_RNG_MD = KIND_MD;
        SCRIPT_RNG_BOOT = MASK_BOOT;
        SR_EXEC = SOURCE_EXEC;
        SR_RANGE = SOURCE_RANGE;
        SR_EVENT = SOURCE_EVENT;
        SR_STACK = SOURCE_STACK;
        SR_CUE = SOURCE_CUE;
        SR_SOURCES = SOURCES;
        SR_OUTER = STATE_OUTER;
        SR_CHILD = STATE_CHILD;
        SR_SAME = STATE_SAME;
        SR_NESTED_UNKEYED = STATE_NESTED_UNKEYED;
        SR_UNKEYED = STATE_UNKEYED;
        SR_OK = WHY_OK;
        SR_UNREADABLE = WHY_UNREADABLE;
        SR_UNMAPPED = WHY_UNMAPPED;
        SR_UNNAMED = WHY_UNNAMED;
        SR_FOREIGN = WHY_FOREIGN;
        SR_MASKED = WHY_MASKED;
        SR_REASONS = WHY_TABLE_FULL;
        SCRIPT_RNG_OPT_NATURAL = OPTION_NATURAL;
        SCRIPT_RNG_OPT_UNMAPPED = OPTION_UNMAPPED;
        SCRIPT_RNG_OPT_TRACE = OPTION_TRACE;
        SCRIPT_RNG_AI_VT = x4::data::ai_script_context::global::VTABLE.rva;
        SCRIPT_RNG_STACK_VT = x4::data::ai_call_stack_context::global::VTABLE.rva;
        SCRIPT_RNG_CUE_VT = x4::data::cue::global::VTABLE.rva;
        SCRIPT_RNG_AI_VALUE = x4::data::ai_script_context::SCRIPT_REF_BASE;
        SCRIPT_RNG_MD_VALUE = x4::data::cue::SCRIPT_REF_BASE;
        SCRIPT_RNG_CONTEXT_SCRIPT = x4::data::ai_script_context::SCRIPT;
        CUE_PATH_TEXT = CUE_PATH_TEXT;
        CUE_PATH_DEF = x4::data::cue::DEFINITION;
        CUE_PATH_SCRIPT = x4::data::cue::MD_SCRIPT;
        WORLD_KEY_SAVED = KEY_SAVED;
        WORLD_KEY_CREATED = KEY_CREATED;
        WORLD_KEY_NONE = KEY_NONE;
    }
    layouts {
        type script_rng_identity = Identity {
            owner: owner, script: script, program: program, detail: detail, stream: stream, local: local,
            kind: kind, instance: instance, created: created, name: name
        };
        type script_rng_frame = Frame {
            parent: parent, owner: owner, tick: tick, key: key, parent_key: parent_key, saved: saved, seed: seed,
            ordinal: ordinal, id: id, source: source, state: state, depth: depth, seeded: seeded, why: why,
            exec: exec, pc_begin: pc_begin, pc_end: pc_end, range_begin: range_begin, range_end: range_end,
            mpp_slot: mpp_slot
        };
        type script_rng_slot = OrdinalSlot { owner: owner, stream: stream, count: count, epoch: epoch };
        type script_rng_name = CueName { definition: definition, module: module, hash: hash, name: name };
        type script_rng_row_t = RingRow {
            tick: tick, owner: owner, stream: stream, detail: detail, ordinal: ordinal, key: key, parent: parent,
            seed: seed, exit: exit, caller: caller, draws: draws, depth: depth, source: source, state: state,
            kind: kind, instance: instance, seeded: seeded, why: why, name: name, pc_begin: pc_begin,
            pc_end: pc_end, range_begin: range_begin, range_end: range_end
        };
        type script_rng_tally = Tally {
            tick: tick, draws: draws, keyset: keyset, drawset: drawset, self: self_ticks, exec_keyset: exec_keyset,
            phase: phase, open: open, entries: entries, outer: outer, child: child, unkeyed: unkeyed,
            unknown: unknown, exec_outer: exec_outer, src: src
        };
    }
}
