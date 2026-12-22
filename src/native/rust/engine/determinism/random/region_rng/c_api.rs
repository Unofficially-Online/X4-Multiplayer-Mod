//! What the C unit sees of region RNG while C code still reads it (tools/dev/rust_shell.py). The Move hook X4
//! calls through U::Region's vtable slot, the pins and the slot check stay C (c_kept.h).
use x4::c::{Opaque, Volatile, Word, c_char, c_int, c_uint};
use crate::win_ffi::c_long;
use x4::data::{damage_field, region};
use x4::{Address, Row};

use super::state::STATE;
use super::types::{
    DOMAIN, FIELD_CAP, FIELD_MAX, Field, KEY, MEMO, OBSERVE, OrdinalSlot, PROBES, PassRow, RING, TABLE, Tally,
};
use super::{fields_walk, lua_export, scope_run, session_arm, status_write};

/// X4's Move of a region (C's region_rng_fn).
pub type MoveFn = extern "C" fn(Opaque);

/// Two words at `at` by the scripts' guarded read (script_rng_read); None when unreadable.
pub fn read_pair(at: Address) -> Option<[u64; 2]> {
    let mut words = [0u64; 2];
    (read_pair_c(at, &mut words) != 0).then_some(words)
}

/// One word at `at` by the scripts' guarded read; None when unreadable.
pub fn read_word(at: Address) -> Option<u64> {
    let mut word = 0u64;
    (read_word_c(at, &mut word) != 0).then_some(word)
}

/// `bytes` of a field vector at `at` into `out` by the scripts' guarded read; false when unreadable.
pub fn read_vector(at: Address, out: &mut [u64; FIELD_MAX], bytes: usize) -> bool {
    read_vector_c(at, out, bytes) != 0
}

/// C's lockstep_mix.
pub fn lockstep_mix(x: u64) -> u64 {
    lockstep_mix_c(x)
}

/// C's lockstep_seed.
pub fn lockstep_seed(domain: u64, tick: u64, a: u64, b: u64, c: u64, d: u64) -> u64 {
    lockstep_seed_c(domain, tick, a, b, c, d)
}

/// Generator steps from one word to another; UNKNOWN_DRAWS when not known (C's script_rng_steps).
pub fn steps(from: u64, to: u64) -> u32 {
    script_rng_steps_c(from, to)
}

/// The saved ID of a runtime ID, 0 when none (C's script_rng_saved).
pub fn saved_id(runtime: u64) -> u64 {
    script_rng_saved_c(runtime)
}

/// The world identity map is installed (C's world_identity_installed).
pub fn world_identity_installed() -> bool {
    world_identity_installed_c() != 0
}

/// X4's Move and the DamageField update are the pinned bytes and both slots hold them (kept C's
/// region_rng_pinned).
pub fn pinned() -> bool {
    pinned_c() != 0
}

/// U::Region's Move slot from `expected` to `value` (the scripts lane's script_rng_slot_swap).
pub fn slot_swap(expected: Address, value: Address) -> bool {
    slot_swap_c(expected, value) != 0
}

/// X4's U::Region::Move (C's `X4P(REGION_RNG_MOVE)`).
pub fn x4_move() -> Address {
    x4_move_c()
}

/// Our hook in the slot (kept C's region_rng_move).
pub fn move_hook() -> Address {
    move_hook_c()
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// C's region_rng_fields for the tests: the walk into a copy, then the found entries and the count written
/// through C's pointers.
fn fields_into(object: *const u8, out: *mut Field, count: *mut c_uint, counted: c_int) -> c_int {
    let mut found = [Field::ZERO; FIELD_CAP];
    let mut n = 0u32;
    let ok = fields_walk::fields(Address::new(object as usize), &mut found, &mut n, counted != 0);
    for (j, field) in found[..n as usize].iter().enumerate() {
        Word::from_c(out.wrapping_add(j)).expect("region_rng_fields out").set(*field);
    }
    Word::from_c(count).expect("region_rng_fields count").set(n);
    x4::c::flag(ok)
}

x4::c_api! {
    module "determinism/random/region_rng" prefix x4rrng;
    state {
        region_rng_active: Volatile<c_long> = STATE.active;
        region_rng_armed: c_int = STATE.armed;
        region_rng_installed: c_int = STATE.installed;
        region_rng_restored: c_int = STATE.restored;
        region_rng_mode: c_int = STATE.mode;
        region_rng_depth: c_int = STATE.depth;
        region_rng_epoch: u32 = STATE.epoch;
        region_rng_epoch_tick: u64 = STATE.epoch_tick;
        region_rng_draws: u64 = STATE.draws;
        region_rng_slots: [OrdinalSlot; 1024] = STATE.slots;
        region_rng_ring: [PassRow; 4096] = STATE.ring;
        region_rng_now: Tally = STATE.now;
        region_rng_last: Tally = STATE.last;
        region_rng_calls: Volatile<i64> = STATE.counts.calls;
        region_rng_scoped: Volatile<i64> = STATE.counts.scoped;
        region_rng_keyed: Volatile<i64> = STATE.counts.keyed;
        region_rng_passed: Volatile<i64> = STATE.counts.passed;
        region_rng_threads: Volatile<i64> = STATE.counts.threads;
        region_rng_nested: Volatile<i64> = STATE.counts.nested;
        region_rng_unmapped: Volatile<i64> = STATE.counts.unmapped;
        region_rng_table_full: Volatile<i64> = STATE.counts.table_full;
        region_rng_fields_seen: Volatile<i64> = STATE.counts.fields_seen;
        region_rng_field_overflow: Volatile<i64> = STATE.counts.field_overflow;
        region_rng_passes: Volatile<i64> = STATE.counts.passes;
        region_rng_draws_unknown: Volatile<i64> = STATE.counts.draws_unknown;
        region_rng_cursor: Volatile<i64> = STATE.counts.cursor;
        region_rng_failures: Volatile<i64> = STATE.counts.failures;
        region_rng_walks: Volatile<i64> = STATE.counts.walks;
        region_rng_memo_hits: Volatile<i64> = STATE.counts.memo_hits;
    }
    functions {
        fn region_rng_run(original: Option<extern "C" fn(Opaque)>, rng: *mut u64, object: Opaque) =
            scope_run::run(original.expect("original"), Word::from_c(rng), object);
        fn region_rng_fields(object: *const u8, out: *mut Field, count: *mut c_uint, counted: c_int) -> c_int =
            fields_into(object, out, count, counted);
        fn region_rng_memo_flush() = fields_walk::memo_flush();
        fn region_rng_arm(mode: c_int) -> c_int = x4::c::flag(session_arm::arm(mode));
        fn region_rng_restore() = session_arm::restore();
        fn region_rng_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, status_write::status_write);
        fn region_rng_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = {
            match status_write::row_cursor(index) {
                None => 0,
                Some(cursor) => {
                    let mut row = Row::begin_c(out, capacity);
                    status_write::row_write(index, cursor, &mut row)
                }
            }
        };
    }
    lua {
        lua_region_rng = lua_export::region_rng;
        lua_region_rng_status = lua_export::region_rng_status;
        lua_region_rng_row = lua_export::region_rng_row;
    }
    imports {
        fn read_pair_c(at: Address, out: &mut [u64; 2]) -> c_int = "script_rng_read(at, out, 16)";
        fn read_word_c(at: Address, out: &mut u64) -> c_int = "script_rng_read(at, out, 8)";
        fn read_vector_c(at: Address, out: &mut [u64; 256], bytes: usize) -> c_int = "script_rng_read(at, out, bytes)";
        fn lockstep_mix_c(x: u64) -> u64 = "lockstep_mix(x)";
        fn lockstep_seed_c(domain: u64, tick: u64, a: u64, b: u64, c: u64, d: u64) -> u64 =
            "lockstep_seed(domain, tick, a, b, c, d)";
        fn script_rng_steps_c(from: u64, to: u64) -> u32 = "script_rng_steps(from, to)";
        fn script_rng_saved_c(runtime: u64) -> u64 = "script_rng_saved(runtime)";
        fn world_identity_installed_c() -> c_int = "world_identity_installed";
        fn pinned_c() -> c_int = "region_rng_pinned()";
        fn slot_swap_c(expected: Address, value: Address) -> c_int =
            "script_rng_slot_swap(REGION_RNG_SLOT, expected, value)";
        fn x4_move_c() -> Address = "(unsigned char *)X4P(REGION_RNG_MOVE)";
        fn move_hook_c() -> Address = "(unsigned char *)(void *)region_rng_move";
        fn accept_ui_c() -> c_int = "accept_ui()";
    }
    constants {
        REGION_RNG_DOMAIN = DOMAIN;
        REGION_RNG_FIELD_CAP = FIELD_CAP;
        REGION_RNG_FIELD_MAX = FIELD_MAX;
        REGION_RNG_TABLE = TABLE;
        REGION_RNG_PROBES = PROBES;
        REGION_RNG_RING = RING;
        REGION_RNG_MEMO = MEMO;
        REGION_RNG_OBSERVE = OBSERVE;
        REGION_RNG_KEY = KEY;
        REGION_RNG_LAST = damage_field::LAST_PASS_TIME;
        REGION_RNG_DUE = damage_field::NEXT_PASS_TIME;
        REGION_RNG_FIELDS = region::FIELDS;
    }
    layouts {
        type region_rng_slot_t = OrdinalSlot { saved: saved, count: count, epoch: epoch };
        type region_rng_field_t = Field { field: field, last: last, due: due, index: index };
        type region_rng_row_t = PassRow {
            tick: tick, region: region, ordinal: ordinal, key: key, word: word, exit: exit, last: last, due: due,
            prior: prior, draws: draws, field: field, seeded: seeded, mapped: mapped
        };
        type region_rng_tally = Tally {
            tick: tick, calls: calls, keyed: keyed, passes: passes, draws: draws, keyset: keyset, dueset: dueset,
            open: open
        };
    }
    c_includes {
        "determinism/random/region_rng/c_kept.h";
    }
}
