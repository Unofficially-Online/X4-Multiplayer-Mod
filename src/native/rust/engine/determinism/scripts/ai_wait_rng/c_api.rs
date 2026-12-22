//! What the C unit sees of AI wait RNG while C code still reads it (tools/dev/rust_shell.py).
use x4::c::{Opaque, Volatile, Word, c_char, c_int, c_uint};
use crate::win_ffi::{c_long, c_ulong};

use super::state::STATE;
use super::types::{DOMAIN, NAMES, Name, PROBES, RING, RestoreRow, Slot, TABLE, WaitGuard};
use super::{lua_export, names_find, names_set, ordinals_count, session_arm, status_write, waits_apply};

/// X4's WaitAction Reattach (C's world_wait_fn).
pub type ReattachFn = extern "C" fn(Opaque, Opaque, Opaque) -> u8;
/// The seam that gives the loading thread's RNG word (C's ai_wait_word).
pub type WordSource = extern "C" fn() -> *mut u64;

/// The seam's first value: the executing thread's X4 RNG word, NULL without a thread state (C's
/// interrupt_rng).
pub extern "C" fn thread_word() -> *mut u64 {
    interrupt_rng_c()
}

/// The word the seam gives now (C calls `ai_wait_word()` unchecked: a NULL seam faults).
pub fn thread_word_now() -> Option<Word<u64>> {
    Word::from_c((STATE.word.get().expect("ai_wait_word"))())
}

/// C's lockstep_mix.
pub fn mix(x: u64) -> u64 {
    lockstep_mix_c(x)
}

/// C's lockstep_seed.
pub fn lockstep_seed(domain: u64, tick: u64, owner: u64, stream: u64, ordinal: u64, detail: u64) -> u64 {
    lockstep_seed_c(domain, tick, owner, stream, ordinal, detail)
}

/// Generator steps from one word to another; UNKNOWN_STEPS when not known (C's script_rng_steps).
pub fn rng_steps(from: u64, to: u64) -> u32 {
    script_rng_steps_c(from, to)
}

/// The script name's hash (C's world_wait_rng_hash of the guard's zero-terminated name).
pub fn script_hash(name: &[u8; 96]) -> u64 {
    world_wait_rng_hash_c(name.as_ptr().cast::<c_char>())
}

/// World wait's full read of one Wait restore into `guard` (C's world_wait_guard_read).
pub fn guard_read(wait: Opaque, exec: Opaque, value: Opaque, guard: &mut WaitGuard) -> bool {
    guard_read_c(wait, exec, value, guard) != 0
}

/// World wait's entry is installed (C's world_wait_installed).
pub fn world_wait_installed() -> bool {
    world_wait_installed_c() != 0
}

/// The entry word world wait installed (C's world_wait_patched).
pub fn world_wait_patched() -> u64 {
    world_wait_patched_c()
}

/// World wait's restore has begun (C's world_wait_restoring).
pub fn world_wait_restoring() -> bool {
    world_wait_restoring_c() != 0
}

/// World wait's thunk on the published page is the one it builds (C's world_wait_thunk_matches).
pub fn world_wait_thunk_matches() -> bool {
    world_wait_thunk_matches_c() != 0
}

/// World wait's image pins hold (C's world_wait_pins).
pub fn world_wait_pins() -> bool {
    world_wait_pins_c() != 0
}

/// The kept C part's entry patch (C's ai_wait_install).
pub fn install() -> bool {
    install_c() != 0
}

/// The gate's thunk page exists (C's `thunk` not NULL).
pub fn thunk_present() -> bool {
    thunk_present_c() != 0
}

/// World identity's saved IDs are installed (C's world_identity_installed).
pub fn world_identity_installed() -> bool {
    world_identity_installed_c() != 0
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

x4::c_api! {
    module "determinism/scripts/ai_wait_rng" prefix x4await;
    state {
        ai_wait_active: Volatile<c_long> = STATE.active;
        ai_wait_armed: c_int = STATE.armed;
        ai_wait_restored: c_int = STATE.restored;
        ai_wait_shared: c_int = STATE.shared;
        ai_wait_slots: [Slot; 262144] = STATE.slots;
        ai_wait_used_index: [u32; 262144] = STATE.used_index;
        ai_wait_used_count: u32 = STATE.used_count;
        ai_wait_names: [Name; 1024] = STATE.names;
        ai_wait_ring: [RestoreRow; 32768] = STATE.ring;
        ai_wait_slots_tick: u64 = STATE.slots_tick;
        ai_wait_last_tick: u64 = STATE.last_tick;
        ai_wait_last: u64 = STATE.last;
        ai_wait_draws: u64 = STATE.draws;
        ai_wait_keyset: u64 = STATE.keyset;
        ai_wait_drawset: u64 = STATE.drawset;
        ai_wait_dueset: u64 = STATE.dueset;
        ai_wait_gap_draws: u64 = STATE.gap_draws;
        ai_wait_last_thread: c_ulong = STATE.last_thread;
        ai_wait_calls: Volatile<i64> = STATE.calls;
        ai_wait_keyed: Volatile<i64> = STATE.keyed;
        ai_wait_passed: Volatile<i64> = STATE.passed;
        ai_wait_foreign: Volatile<i64> = STATE.foreign;
        ai_wait_unmapped: Volatile<i64> = STATE.unmapped;
        ai_wait_threads: Volatile<i64> = STATE.threads;
        ai_wait_table_full: Volatile<i64> = STATE.table_full;
        ai_wait_nodraw: Volatile<i64> = STATE.nodraw;
        ai_wait_draws_unknown: Volatile<i64> = STATE.draws_unknown;
        ai_wait_gaps: Volatile<i64> = STATE.gaps;
        ai_wait_gap_unknown: Volatile<i64> = STATE.gap_unknown;
        ai_wait_cursor: Volatile<i64> = STATE.cursor;
        ai_wait_failures: Volatile<i64> = STATE.failures;
        ai_wait_word: Option<extern "C" fn() -> *mut u64> = STATE.word;
    }
    functions {
        fn ai_wait_ordinal(tick: u64, owner: u64, stream: u64, start: u64) -> u64 =
            ordinals_count::ordinal_count(tick, owner, stream, start);
        fn ai_wait_name_put(hash: u64, name: *const c_char) = {
            // C's strlen of the name: a NULL name faults.
            names_set::name_set(hash, x4::c::cstr_bounded(name, usize::MAX).expect("name"))
        };
        fn ai_wait_name_get(hash: u64) -> *const c_char = match names_find::name_find(hash) {
            Some(slot) => STATE.names[slot].name.as_ptr().cast::<c_char>(),
            None => core::ptr::null(),
        };
        fn ai_wait_run(
            caller: usize,
            original: Option<extern "C" fn(Opaque, Opaque, Opaque) -> u8>,
            rng: *mut u64,
            wait: Opaque,
            exec: Opaque,
            value: Opaque
        ) -> u8 = waits_apply::keyed_apply(caller, original.expect("Reattach"), Word::from_c(rng), wait, exec, value);
        fn ai_wait_call(
            original: Option<extern "C" fn(Opaque, Opaque, Opaque) -> u8>,
            wait: Opaque,
            exec: Opaque,
            value: Opaque,
            caller: usize
        ) -> u8 = waits_apply::wait_apply(original.expect("Reattach"), wait, exec, value, caller);
        fn ai_wait_entry_owned() -> c_int = x4::c::flag(session_arm::entry_verify());
        fn ai_wait_owned() -> c_int = x4::c::flag(session_arm::owned_verify());
        fn ai_wait_arm() -> c_int = x4::c::flag(session_arm::arm());
        fn ai_wait_restore() = session_arm::restore();
        fn ai_wait_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, status_write::status_write);
        fn ai_wait_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = {
            // C answers 0 before it touches `out` when there is no such row.
            let cursor = status_write::cursor_read();
            if index as i64 >= cursor {
                0
            } else {
                x4::c::row(out, capacity, |row| status_write::row_write(index, cursor, row))
            }
        };
    }
    lua {
        lua_ai_wait_rng = lua_export::ai_wait_rng;
        lua_ai_wait_rng_status = lua_export::ai_wait_rng_status;
        lua_ai_wait_rng_row = lua_export::ai_wait_rng_row;
    }
    imports {
        fn interrupt_rng_c() -> *mut u64 = "interrupt_rng()";
        fn guard_read_c(wait: Opaque, exec: Opaque, value: Opaque, guard: &mut WaitGuard) -> c_int =
            "world_wait_guard_read(wait, exec, value, guard)";
        fn world_wait_rng_hash_c(name: *const c_char) -> u64 = "world_wait_rng_hash(name)";
        fn lockstep_seed_c(domain: u64, tick: u64, owner: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, owner, stream, ordinal, detail)";
        fn lockstep_mix_c(x: u64) -> u64 = "lockstep_mix(x)";
        fn script_rng_steps_c(from: u64, to: u64) -> u32 = "script_rng_steps(from, to)";
        fn world_wait_installed_c() -> c_uint = "world_wait_installed";
        fn world_wait_patched_c() -> u64 = "world_wait_patched";
        fn world_wait_restoring_c() -> c_int = "world_wait_restoring";
        fn world_wait_thunk_matches_c() -> c_int = "world_wait_thunk_matches()";
        fn world_wait_pins_c() -> c_int = "world_wait_pins()";
        fn install_c() -> c_int = "ai_wait_install()";
        fn thunk_present_c() -> c_int = "thunk != NULL";
        fn world_identity_installed_c() -> c_int = "world_identity_installed";
        fn accept_ui_c() -> c_int = "accept_ui()";
    }
    constants {
        AI_WAIT_DOMAIN = DOMAIN;
        AI_WAIT_TABLE = TABLE;
        AI_WAIT_PROBES = PROBES;
        AI_WAIT_RING = RING;
        AI_WAIT_NAMES = NAMES;
    }
    layouts {
        type ai_wait_slot_t = Slot { tick: tick, owner: owner, stream: stream, start: start, count: count, used: used };
        type ai_wait_name_t = Name { hash: hash, name: name };
        type ai_wait_row_t = RestoreRow {
            tick: tick, owner: owner, script: script, slot: slot, pc: pc, start: start, ordinal: ordinal, key: key,
            natural: natural, exit: exit, due: due, version: version, draws: draws, pre: pre, thread: thread
        };
        type world_wait_guard = WaitGuard {
            exec: exec, value: value, context: context, context_vtable: context_vtable, entity: entity,
            script: script, program: program, begin: begin, end: end, vtable: vtable, lifetime: lifetime,
            runtime: runtime, saved: saved, pc: pc, slot: slot, time: time, version: version, since: since, tag: tag,
            blocking: blocking, listeners: listeners, timeout: timeout, expression: expression, name: name
        };
    }
    c_includes {
        "determinism/scripts/ai_wait_rng/c_kept.h";
    }
}
