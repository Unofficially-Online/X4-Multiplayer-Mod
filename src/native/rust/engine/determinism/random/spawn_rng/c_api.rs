//! What the C unit sees of spawn RNG while C code still reads it (tools/dev/rust_shell.py). The pins, the entry-word
//! swap and the creation trace's started flag stay C (c_kept.h).
use x4::c::{Volatile, Word, c_char, c_int};
use crate::win_ffi::c_long;
use x4::data::ship_generator;
use x4::{Address, Row};

use super::state::STATE;
use super::types::{CallRow, DOMAIN, KEY, OBSERVE, RING, Scope, THUNK_SLOT};
use super::{lua_export, scope_set, session_arm, status_write};

/// The job of a generator state, its ID's FNV-1a hash (C's spawn_rng_job; session/join/join.h).
pub type JobFn = extern "C" fn(usize) -> u64;
/// The calling thread's random word (C's spawn_rng_word; the tests' stand-in).
pub type WordFn = extern "C" fn() -> *mut u64;

/// The calling thread's random word: the tests' stand-in, else X4's own (interrupt_rng); None without one.
pub fn thread_word() -> Option<Word<u64>> {
    match STATE.word_test.get() {
        Some(word) => Word::from_c(word()),
        None => Word::from_c(interrupt_rng_c()),
    }
}

/// The address of a thread's word (kept in the scope).
pub fn word_address(word: Word<u64>) -> Address {
    Address::new(word.as_ptr() as usize)
}

/// The word a scope kept (an open scope always has one).
pub fn word_at(address: Address) -> Word<u64> {
    Word::at(address).expect("spawn_rng scope word")
}

/// One word at `at` by the scripts' guarded read; None when unreadable.
pub fn read_word(at: Address) -> Option<u64> {
    let mut word = 0u64;
    (read_word_c(at, &mut word) != 0).then_some(word)
}

/// Generator steps from one word to another; UNKNOWN_DRAWS when not known (C's script_rng_steps).
pub fn steps(from: u64, to: u64) -> u32 {
    script_rng_steps_c(from, to)
}

/// The thunk page exists (C's `thunk`).
pub fn thunk_present() -> bool {
    thunk_present_c() != 0
}

/// The Generate wrapper's thunk slot is ready (C's thunk_slot_ready(SPAWN_RNG_THUNK)).
pub fn thunk_slot_ready() -> bool {
    thunk_slot_ready_c() != 0
}

/// The pins of Generate and the two functions it reaches (kept C's spawn_rng_pins).
pub fn pins() -> bool {
    pins_c() != 0
}

/// The address Generate's entry jumps to: 32 bytes into the Generate wrapper's thunk slot (C's
/// `thunk + SPAWN_RNG_THUNK + 32`).
pub fn thunk_target() -> Address {
    thunk_target_c()
}

/// Generate's entry word from `expected` to `value` by interlocked swap (kept C's spawn_rng_swap).
pub fn swap(expected: u64, value: u64) -> bool {
    swap_c(expected, value) != 0
}

/// The join's job lookup the rows print (session/join/join.h's join_jobs_find).
pub fn join_jobs_find() -> Option<JobFn> {
    join_jobs_find_c()
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The status row into `out` (cleared first; built only when `ui`) passed through C's srow_done, as the Lua method
/// does.
pub fn status_done(out: &mut [u8], ui: bool, build: impl FnOnce(&mut Row<'_>) -> c_int) -> c_int {
    out[0] = 0;
    let answer = if ui {
        let mut row = Row::begin(out);
        build(&mut row)
    } else {
        0
    };
    srow_done_c(out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}

/// C's spawn_rng_begin: the scope written through C's pointer, zeroed when it does not apply.
fn begin_c(state_pointer: usize, s: *mut Scope) -> c_int {
    let (applies, scope) = scope_set::begin(state_pointer);
    Word::from_c(s).expect("spawn_rng_begin scope").set(scope);
    x4::c::flag(applies)
}

/// C's spawn_rng_end over the scope C holds.
fn end_c(s: *mut Scope, normal: c_int) {
    let word = Word::from_c(s).expect("spawn_rng_end scope");
    let mut scope = word.get();
    if scope.active == 0 {
        return;
    }
    scope_set::end(&mut scope, normal != 0);
    word.set(scope);
}

x4::c_api! {
    module "determinism/random/spawn_rng" prefix x4srng;
    state {
        spawn_rng_active: Volatile<c_long> = STATE.active;
        spawn_rng_armed: c_int = STATE.armed;
        spawn_rng_installed: c_int = STATE.installed;
        spawn_rng_restored: c_int = STATE.restored;
        spawn_rng_mode: c_int = STATE.mode;
        spawn_rng_original_word: u64 = STATE.original_word;
        spawn_rng_patched_word: u64 = STATE.patched_word;
        spawn_rng_calls: Volatile<i64> = STATE.calls;
        spawn_rng_keyed: Volatile<i64> = STATE.keyed;
        spawn_rng_null: Volatile<i64> = STATE.null;
        spawn_rng_unreadable: Volatile<i64> = STATE.unreadable;
        spawn_rng_failures: Volatile<i64> = STATE.failures;
        spawn_rng_cursor: Volatile<i64> = STATE.cursor;
        spawn_rng_boot_calls: Volatile<i64> = STATE.boot_calls;
        spawn_rng_ring: [CallRow; 1024] = STATE.ring;
        spawn_rng_job: Option<extern "C" fn(usize) -> u64> = STATE.job;
        spawn_rng_word: Option<extern "C" fn() -> *mut u64> = STATE.word_test;
    }
    functions {
        fn spawn_rng_begin(state_pointer: usize, s: *mut Scope) -> c_int = begin_c(state_pointer, s);
        fn spawn_rng_end(s: *mut Scope, normal: c_int) = end_c(s, normal);
        fn spawn_rng_arm(mode: c_int) -> c_int = x4::c::flag(session_arm::arm(mode));
        fn spawn_rng_owned() -> c_int = x4::c::flag(session_arm::owned());
        fn spawn_rng_restore() = session_arm::restore();
        fn spawn_rng_status(out: *mut c_char, cap: usize) -> c_int =
            x4::c::row(out, cap, status_write::status_write);
        fn spawn_rng_row(index: u64, out: *mut c_char, cap: usize) -> c_int = {
            match status_write::row_cursor(index) {
                None => 0,
                Some(cursor) => {
                    let mut row = Row::begin_c(out, cap);
                    status_write::row_write(index, cursor, &mut row)
                }
            }
        };
    }
    lua {
        lua_spawn_rng = lua_export::spawn_rng;
        lua_spawn_rng_status = lua_export::spawn_rng_status;
        lua_spawn_rng_row = lua_export::spawn_rng_row;
    }
    imports {
        fn read_word_c(at: Address, out: &mut u64) -> c_int = "script_rng_read(at, out, 8)";
        fn script_rng_steps_c(from: u64, to: u64) -> u32 = "script_rng_steps(from, to)";
        fn interrupt_rng_c() -> *mut u64 = "interrupt_rng()";
        fn thunk_present_c() -> c_int = "thunk != NULL";
        fn thunk_slot_ready_c() -> c_int = "thunk_slot_ready(SPAWN_RNG_THUNK)";
        fn pins_c() -> c_int = "spawn_rng_pins()";
        fn thunk_target_c() -> Address = "thunk + SPAWN_RNG_THUNK + 32";
        fn swap_c(expected: u64, value: u64) -> c_int = "spawn_rng_swap(expected, value)";
        fn join_jobs_find_c() -> Option<extern "C" fn(usize) -> u64> = "join_jobs_find";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn srow_done_c(out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(\"spawn_rng_status\", out, capacity, answer)";
    }
    constants {
        SPAWN_RNG_ENTRY = ship_generator::function::GENERATE.rva;
        SPAWN_RNG_THUNK = THUNK_SLOT;
        SPAWN_RNG_DOMAIN = DOMAIN;
        SPAWN_RNG_RING = RING;
        SPAWN_RNG_OBSERVE = OBSERVE;
        SPAWN_RNG_KEY = KEY;
    }
    layouts {
        type spawn_rng_scope = Scope {
            word: word, saved: saved, state: state, key: key, entry: entry, tick: tick, phase: phase, ui: ui,
            active: active, site: site, chain: chain, at: at
        };
        type spawn_rng_row_t = CallRow {
            tick: tick, state: state, key: key, caller: caller, entry: entry, exit: exit, draws: draws, phase: phase,
            ui: ui, normal: normal, mode: mode, site: site, chain: chain, at: at
        };
    }
    c_includes {
        "determinism/random/spawn_rng/c_kept.h";
    }
}
