//! What the C unit sees of gravidar deadlines while C code still reads it (tools/dev/rust_shell.py). The Move hook
//! X4 calls through U::Sector's vtable slot, the pins and the slot check stay C (c_kept.h).
use x4::Address;
use x4::c::{Opaque, Volatile, c_char, c_int, c_uint, flag, row};
use crate::win_ffi::c_long;
use x4::data::{component, sector};

use super::scan_times_set::{admit, unit_set};
use super::sectors_find::first_move;
use super::state::STATE;
use super::types::{DOMAIN, STOP_REASON, TABLE, Tally};
use super::{deadlines_arm, deadlines_restore, lua_export, move_apply, status_write};

/// C's GDL_TABLE (the first-Move table's length).
pub const GDL_TABLE: usize = TABLE;

/// X4's Move of a sector (C's gdl_move_fn).
pub type MoveFn = extern "C" fn(Opaque);

/// One byte at `at` by the scripts' guarded read (script_rng_read); None when unreadable.
pub fn read_u8(at: Address) -> Option<u8> {
    let mut value = 0u8;
    (read_u8_c(at, &mut value) != 0).then_some(value)
}

/// One word at `at` by the scripts' guarded read; None when unreadable.
pub fn read_u64(at: Address) -> Option<u64> {
    let mut value = 0u64;
    (read_u64_c(at, &mut value) != 0).then_some(value)
}

/// One double at `at` by the scripts' guarded read; None when unreadable.
pub fn read_f64(at: Address) -> Option<f64> {
    let mut value = 0.0f64;
    (read_f64_c(at, &mut value) != 0).then_some(value)
}

/// One int at `at` by the scripts' guarded read; None when unreadable.
pub fn read_i32(at: Address) -> Option<i32> {
    let mut value = 0i32;
    (read_i32_c(at, &mut value) != 0).then_some(value)
}

/// The saved ID of a runtime ID, 0 when none (C's script_rng_saved_with; its class is not used here).
pub fn saved_with(runtime: u64) -> u64 {
    let mut klass: c_uint = 0;
    saved_with_c(runtime, &mut klass)
}

/// The table walk's visit of one unit (C's gdl_unit, handed to gdig_tree).
extern "C" fn unit_callback(unit: *mut u8) -> c_int {
    flag(unit_set(Address::new(unit as usize)))
}

/// Walk one bucket tree of the Gravidar worker with the unit reset (C's gdig_tree(head, gdl_unit)).
pub fn units_walk(head: Address) -> bool {
    gdig_tree_c(head, Some(unit_callback)) != 0
}

x4::c_api! {
    module "determinism/scripts/radar/gravidar_deadlines" prefix x4gdl;
    state {
        gdl_active: Volatile<c_long> = STATE.active;
        gdl_admitted: c_int = STATE.admitted;
        gdl_armed: c_int = STATE.armed;
        gdl_calls: Volatile<i64> = STATE.counts.calls;
        gdl_depth: c_int = STATE.depth;
        gdl_due: Volatile<i64> = STATE.counts.due;
        gdl_failures: Volatile<i64> = STATE.counts.failures;
        gdl_fields: Volatile<i64> = STATE.counts.fields;
        gdl_first: Volatile<i64> = STATE.counts.first;
        gdl_high: Volatile<i64> = STATE.counts.high;
        gdl_installed: c_int = STATE.installed;
        gdl_keyed: Volatile<i64> = STATE.counts.keyed;
        gdl_last: Tally = STATE.last;
        gdl_low: Volatile<i64> = STATE.counts.low;
        gdl_native: Volatile<i64> = STATE.counts.native;
        gdl_nested: Volatile<i64> = STATE.counts.nested;
        gdl_now: Tally = STATE.now;
        gdl_passed: Volatile<i64> = STATE.counts.passed;
        gdl_passes: Volatile<i64> = STATE.counts.passes;
        gdl_rebased: Volatile<i64> = STATE.counts.rebased;
        gdl_restored: c_int = STATE.restored;
        gdl_seen: [u64; GDL_TABLE] = STATE.seen;
        gdl_seen_count: c_uint = STATE.seen_count;
        gdl_stage: *const c_char = STATE.stage;
        gdl_threads: Volatile<i64> = STATE.counts.threads;
        gdl_units_active: u64 = STATE.units_active;
        gdl_units_rebased: u64 = STATE.units_rebased;
        gdl_unmapped: Volatile<i64> = STATE.counts.unmapped;
        gdl_unscoped: Volatile<i64> = STATE.counts.unscoped;
    }
    functions {
        fn gdl_admit() -> c_int = flag(admit());
        fn gdl_arm() -> c_int = flag(deadlines_arm::arm());
        fn gdl_first_move(runtime: u64) -> c_int = first_move(runtime);
        fn gdl_restore() = deadlines_restore::restore();
        fn gdl_run(original: Option<extern "C" fn(Opaque)>, tls: *mut u8, object: Opaque) =
            move_apply::run(original.expect("original"), Address::new(tls as usize), object);
        fn gdl_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_gravidar_deadlines = lua_export::gravidar_deadlines;
        lua_gravidar_deadlines_status = lua_export::gravidar_deadlines_status;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn ui_thread() -> u32 = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn world_identity_installed() -> c_int = "world_identity_installed";
        fn gravidar_time_sync() -> c_long = "gravidar_time_sync";
        fn pinned() -> c_int = "gdl_pinned()";
        fn slot_to_hook() -> c_int = "script_rng_slot_swap(GDL_SLOT, X4P(GDL_MOVE), (void *)gdl_move)";
        fn slot_to_x4() -> c_int = "script_rng_slot_swap(GDL_SLOT, (void *)gdl_move, X4P(GDL_MOVE))";
        fn read_u8_c(at: Address, out: &mut u8) -> c_int = "script_rng_read(at, out, 1)";
        fn read_u64_c(at: Address, out: &mut u64) -> c_int = "script_rng_read(at, out, 8)";
        fn read_f64_c(at: Address, out: &mut f64) -> c_int = "script_rng_read(at, out, 8)";
        fn read_i32_c(at: Address, out: &mut i32) -> c_int = "script_rng_read(at, out, 4)";
        fn saved_with_c(runtime: u64, klass: &mut c_uint) -> u64 = "script_rng_saved_with(runtime, klass)";
        fn lockstep_mix(x: u64) -> u64 = "lockstep_mix(x)";
        fn lockstep_seed(domain: u64, tick: u64, a: u64, b: u64, c: u64, d: u64) -> u64 =
            "lockstep_seed(domain, tick, a, b, c, d)";
        fn gdig_tree_c(head: Address, visit: Option<extern "C" fn(*mut u8) -> c_int>) -> c_int =
            "gdig_tree(head, visit)";
    }
    constants {
        GDL_DOMAIN = DOMAIN;
        GDL_TABLE = TABLE;
        GDL_STOP_REASON = STOP_REASON;
        GDL_FIELD = sector::HAS_GRAVIDAR_FIELD;
        GDL_DUE = sector::RADAR_FACTOR_DUE;
        GDL_ATTENTION = component::ATTENTION.offset;
    }
    layouts {
        type gdl_tally = Tally { tick: tick, calls: calls, passes: passes, keyed: keyed, dueset: dueset, open: open };
    }
    c_includes {
        "determinism/scripts/radar/gravidar_deadlines/c_kept.h";
    }
}
