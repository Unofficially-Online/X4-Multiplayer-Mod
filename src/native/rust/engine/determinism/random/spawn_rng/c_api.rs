//! What the C unit sees of spawn RNG while C code still reads it (tools/dev/rust_shell.py). The pins, the entry-word
//! swap and the creation trace's started flag stay C (c_kept.h).
use crate::win_ffi::c_long;
use x4::c::{Volatile, Word, c_char, c_int, c_uint};
use x4::data::{mass_traffic, resource_area, ship_generator};
use x4::{Address, Row};

use super::state::STATE;
use super::types::{
    CallRow, DOMAIN, GOD_PROD_ENTRY_RVA, GOD_PROD_THUNK_SLOT, GOD_STATION_ENTRY_RVA, GOD_STATION_THUNK_SLOT,
    KEY, MT_DOMAIN, MT_ORD_SLOTS, MT_THUNK_SLOT, OBSERVE, RESAREA_DOMAIN, RESAREA_THUNK_SLOT, RING,
    STATION_ENTRY_RVA, STATION_LOADOUT_ENTRY_RVA, STATION_LOADOUT_THUNK_SLOT, STATION_THUNK_SLOT, Scope,
    THUNK_SLOT,
};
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

/// Whether thunk slot `slot` is ready (C's thunk_slot_ready(slot)).
pub fn thunk_slot_ready_at(slot: u32) -> bool {
    thunk_slot_ready_at_c(slot) != 0
}

/// The pins of Generate and the two functions it reaches (kept C's spawn_rng_pins).
pub fn pins() -> bool {
    pins_c() != 0
}

/// The pins of StationGenerator::Generate and StationGenerator::ApplyLoadout (kept C's spawn_rng_station_pins).
pub fn station_pins() -> bool {
    station_pins_c() != 0
}

/// The pins of U::ResourceArea::ResourceArea (kept C's spawn_rng_resarea_pins).
pub fn resarea_pins() -> bool {
    resarea_pins_c() != 0
}

/// The pins of both MakeRealShip call sites (kept C's spawn_rng_mt_pins).
pub fn mt_pins() -> bool {
    mt_pins_c() != 0
}

/// The address Generate's entry jumps to: 32 bytes into the Generate wrapper's thunk slot (C's
/// `thunk + SPAWN_RNG_THUNK + 32`).
pub fn thunk_target() -> Address {
    thunk_target_c()
}

/// The address an entry jumps to: 32 bytes into `slot` (C's `thunk + slot + 32`).
pub fn thunk_target_at(slot: u32) -> Address {
    thunk_target_at_c(slot)
}

/// The address a call site jumps to: 0 bytes into `slot` (C's `thunk + slot`).
pub fn thunk_jump_at(slot: u32) -> Address {
    thunk_jump_at_c(slot)
}

/// Generate's entry word from `expected` to `value` by interlocked swap (kept C's spawn_rng_swap).
pub fn swap(expected: u64, value: u64) -> bool {
    swap_c(expected, value) != 0
}

/// Entry word at `rva` from `expected` to `value` by interlocked swap (kept C's spawn_rng_swap_at).
pub fn swap_at(rva: u32, expected: u64, value: u64) -> bool {
    swap_at_c(rva, expected, value) != 0
}

/// Portable world identity key for a runtime ID (0 when none; C's world_identity_key).
pub fn world_identity_key(runtime: u64) -> u64 {
    let mut klass: c_uint = 0;
    resarea_world_identity_key_c(runtime, &mut klass)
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

/// C's spawn_rng_begin_resarea: deterministic yield RNG scope for U::ResourceArea::ResourceArea.
fn begin_resarea_c(yield_def: usize, sector: usize, randomize_yield: u8, s: *mut Scope) -> c_int {
    let (applies, scope) = scope_set::begin_resarea(yield_def, sector, randomize_yield);
    Word::from_c(s).expect("spawn_rng_begin_resarea scope").set(scope);
    x4::c::flag(applies)
}

/// C's spawn_rng_begin_mt: deterministic per-(step, zone, ordinal) RNG scope for MakeRealShip.
fn begin_mt_c(network: usize, site_rva: usize, s: *mut Scope) -> c_int {
    let (applies, scope) = scope_set::begin_mt(network, site_rva);
    Word::from_c(s).expect("spawn_rng_begin_mt scope").set(scope);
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
        spawn_rng_station_installed: c_int = STATE.station_installed;
        spawn_rng_resarea_installed: c_int = STATE.resarea_installed;
        spawn_rng_mt_installed: c_int = STATE.mt_installed;
        spawn_rng_restored: c_int = STATE.restored;
        spawn_rng_mode: c_int = STATE.mode;
        spawn_rng_original_word: u64 = STATE.original_word;
        spawn_rng_patched_word: u64 = STATE.patched_word;
        spawn_rng_station_original_word: u64 = STATE.station_original_word;
        spawn_rng_station_patched_word: u64 = STATE.station_patched_word;
        spawn_rng_station_loadout_original_word: u64 = STATE.station_loadout_original_word;
        spawn_rng_station_loadout_patched_word: u64 = STATE.station_loadout_patched_word;
        spawn_rng_god_prod_original_word: u64 = STATE.god_prod_original_word;
        spawn_rng_god_prod_patched_word: u64 = STATE.god_prod_patched_word;
        spawn_rng_god_station_original_word: u64 = STATE.god_station_original_word;
        spawn_rng_god_station_patched_word: u64 = STATE.god_station_patched_word;
        spawn_rng_resarea_original_word: u64 = STATE.resarea_original_word;
        spawn_rng_resarea_patched_word: u64 = STATE.resarea_patched_word;
        spawn_rng_mt_move_original_word: u64 = STATE.mt_move_original_word;
        spawn_rng_mt_move_patched_word: u64 = STATE.mt_move_patched_word;
        spawn_rng_mt_direct_original_word: u64 = STATE.mt_direct_original_word;
        spawn_rng_mt_direct_patched_word: u64 = STATE.mt_direct_patched_word;
        spawn_rng_calls: Volatile<i64> = STATE.calls;
        spawn_rng_keyed: Volatile<i64> = STATE.keyed;
        spawn_rng_null: Volatile<i64> = STATE.null;
        spawn_rng_unreadable: Volatile<i64> = STATE.unreadable;
        spawn_rng_failures: Volatile<i64> = STATE.failures;
        spawn_rng_cursor: Volatile<i64> = STATE.cursor;
        spawn_rng_boot_calls: Volatile<i64> = STATE.boot_calls;
        spawn_rng_resarea_calls: Volatile<i64> = STATE.resarea_calls;
        spawn_rng_mt_calls: Volatile<i64> = STATE.mt_calls;
        spawn_rng_ring: [CallRow; 1024] = STATE.ring;
        spawn_rng_job: Option<extern "C" fn(usize) -> u64> = STATE.job;
        spawn_rng_word: Option<extern "C" fn() -> *mut u64> = STATE.word_test;
    }
    functions {
        fn spawn_rng_begin(state_pointer: usize, s: *mut Scope) -> c_int = begin_c(state_pointer, s);
        fn spawn_rng_begin_resarea(yield_def: usize, sector: usize, randomize_yield: u8, s: *mut Scope) -> c_int =
            begin_resarea_c(yield_def, sector, randomize_yield, s);
        fn spawn_rng_begin_mt(network: usize, site_rva: usize, s: *mut Scope) -> c_int =
            begin_mt_c(network, site_rva, s);
        fn spawn_rng_mt_ord_reset() = scope_set::mt_ord_reset();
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
        fn thunk_slot_ready_at_c(slot: u32) -> c_int = "thunk_slot_ready(slot)";
        fn pins_c() -> c_int = "spawn_rng_pins()";
        fn station_pins_c() -> c_int = "spawn_rng_station_pins()";
        fn resarea_pins_c() -> c_int = "spawn_rng_resarea_pins()";
        fn mt_pins_c() -> c_int = "spawn_rng_mt_pins()";
        fn thunk_target_c() -> Address = "thunk + SPAWN_RNG_THUNK + 32";
        fn thunk_target_at_c(slot: u32) -> Address = "thunk + slot + 32";
        fn thunk_jump_at_c(slot: u32) -> Address = "thunk + slot";
        fn swap_c(expected: u64, value: u64) -> c_int = "spawn_rng_swap(expected, value)";
        fn swap_at_c(rva: u32, expected: u64, value: u64) -> c_int = "spawn_rng_swap_at(rva, expected, value)";
        fn resarea_world_identity_key_c(runtime: u64, klass: *mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn join_jobs_find_c() -> Option<extern "C" fn(usize) -> u64> = "join_jobs_find";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn srow_done_c(out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(\"spawn_rng_status\", out, capacity, answer)";
    }
    constants {
        SPAWN_RNG_ENTRY = ship_generator::function::GENERATE.rva;
        SPAWN_RNG_THUNK = THUNK_SLOT;
        SPAWN_RNG_STATION_ENTRY = STATION_ENTRY_RVA;
        SPAWN_RNG_STATION_THUNK = STATION_THUNK_SLOT;
        SPAWN_RNG_STATION_LOADOUT_ENTRY = STATION_LOADOUT_ENTRY_RVA;
        SPAWN_RNG_STATION_LOADOUT_THUNK = STATION_LOADOUT_THUNK_SLOT;
        SPAWN_RNG_GOD_PROD_ENTRY = GOD_PROD_ENTRY_RVA;
        SPAWN_RNG_GOD_PROD_THUNK = GOD_PROD_THUNK_SLOT;
        SPAWN_RNG_GOD_STATION_ENTRY = GOD_STATION_ENTRY_RVA;
        SPAWN_RNG_GOD_STATION_THUNK = GOD_STATION_THUNK_SLOT;
        SPAWN_RNG_RESAREA_ENTRY = resource_area::proposed::function::CONSTRUCT.rva;
        SPAWN_RNG_RESAREA_THUNK = RESAREA_THUNK_SLOT;
        SPAWN_RNG_MT_TARGET = mass_traffic::proposed::function::MAKE_REAL_SHIP.rva;
        SPAWN_RNG_MT_CALL_MOVE = mass_traffic::proposed::site::MAKE_REAL_CALL_MOVE_SITE.rva;
        SPAWN_RNG_MT_CALL_DIRECT = mass_traffic::proposed::site::MAKE_REAL_CALL_DIRECT_SITE.rva;
        SPAWN_RNG_MT_THUNK = MT_THUNK_SLOT;
        SPAWN_RNG_MT_ORD_SLOTS = MT_ORD_SLOTS;
        SPAWN_RNG_DOMAIN = DOMAIN;
        SPAWN_RNG_RESAREA_DOMAIN = RESAREA_DOMAIN;
        SPAWN_RNG_MT_DOMAIN = MT_DOMAIN;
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
