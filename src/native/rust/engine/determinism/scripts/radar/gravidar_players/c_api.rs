//! What the C unit sees of Gravidar players while C code still reads it (tools/dev/rust_shell.py): the pass list the
//! stubs read, the kick and done gravidar.h calls, the scanned marks gravidar_wide calls, the rows, and the calls into
//! view_points, region_camera, world_created, the AI schedule and the kept C arming.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::Volatile;
use crate::win_ffi::c_long;
use x4::{Address, Row};

use super::lua_export;
use super::marks_write::write_marks;
use super::passes_set::{set_done, set_kick};
use super::state::STATE;
use super::status_write::{scan_status_due, write_scan_status, write_status};
use super::types::{MAX, TableCells, VIEW_MAX};

/// The tests' stand-in for a view point's sector (C's gplay_sector_test).
pub type SectorTestFn = extern "C" fn(c_uint) -> *mut c_void;

/// View point `point`'s object (view_points.h; NULL when gone).
pub fn view_object(point: u32) -> Address {
    Address::new(view_object_c(point) as usize)
}

/// The runtime ID latched for view point `point`.
pub fn view_id(point: u32) -> u64 {
    view_id_c(point)
}

/// The view points latched this step (0 when not latched).
pub fn view_count() -> u32 {
    view_count_c()
}

/// The sector above `object` (region_camera's rc_ancestor of the sector class).
pub fn view_ancestor_sector(object: Address) -> Address {
    Address::new(ancestor_sector_c(object.as_c().cast()) as usize)
}

/// A runtime ID's portable key (world_created's world_identity_portable).
pub fn portable_id(runtime: u64) -> u64 {
    portable_id_c(runtime)
}

/// The radar join's last wait (us; gravidar's overlap).
pub fn overlap_wait_us() -> u64 {
    overlap_wait_us_c()
}

/// The AI schedule sampled this step for `worker`'s gravidar turn (armed, admitted, pending, its mask, its worker and
/// tick; gravidar_round_robin.h).
pub fn schedule_ready(worker: Address) -> bool {
    schedule_ready_c(worker.as_c()) != 0
}

/// The AI schedule's cursor slot (NULL none).
pub fn schedule_slot() -> Address {
    Address::new(schedule_slot_c())
}

/// The AI schedule's cursor at its sample.
pub fn schedule_cursor() -> u64 {
    schedule_cursor_c()
}

/// The AI schedule's step over `count` sectors (ai_sched_step).
pub fn schedule_step(count: u64) -> u64 {
    schedule_step_c(count)
}

/// The AI schedule's turn divisor.
pub fn schedule_divisor() -> u64 {
    schedule_divisor_c()
}

/// The AI schedule's turn function is set.
pub fn schedule_turn_set() -> bool {
    schedule_turn_set_c() != 0
}

/// Gravidar::Run's pin (the bytes and hash stay in C's types.h).
pub fn run_pin_ok() -> bool {
    run_pin_ok_c() != 0
}

/// gravidar_wide's zone sort is handed our marks (C's `gwide_scan_marks = gscan_marks`).
pub fn scan_marks_install() {
    let _ = scan_marks_install_c();
}

/// A Lua method may act now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The kept C arming (sites.h) with the measurement's period: true when armed.
pub fn arm(every: u32) -> bool {
    arm_c(every) != 0
}

/// C's gscan_marks over the caller's `count` marks.
fn marks_c(worker: *mut u8, count: c_uint, marks: *mut u8) -> c_int {
    write_marks(Address::new(worker as usize), x4::c::slice_mut(marks, count as usize))
}

/// C's gscan_status: 0 when not due (the out buffer untouched), else the continued row.
fn scan_status_c(out: *mut c_char, capacity: usize) -> c_int {
    if !scan_status_due() {
        return 0;
    }
    write_scan_status(&mut Row::continue_c(out, capacity))
}

x4::c_api! {
    module "determinism/scripts/radar/gravidar_players" prefix x4gp;
    state {
        gplay_state: TableCells = STATE.table;
        gplay_installed: c_int = STATE.installed;
        gplay_restored: c_int = STATE.restored;
        gplay_any: Volatile<c_long> = STATE.any;
        gplay_passes: u64 = STATE.passes;
        gplay_extra: u64 = STATE.extra;
        gplay_shared: u64 = STATE.shared;
        gplay_nowhere: u64 = STATE.nowhere;
        gplay_failures: u64 = STATE.failures;
        gplay_list: u64 = STATE.list;
        gplay_last: c_uint = STATE.last;
        gplay_stage: *const c_char = STATE.stage;
        gplay_every: c_uint = STATE.every;
        gplay_wait_us: [u64; 2] = STATE.wait_us;
        gplay_wait_n: [u64; 2] = STATE.wait_n;
        gplay_sector_test: Option<extern "C" fn(c_uint) -> *mut c_void> = STATE.sector_test;
        gplay_points_test: c_uint = STATE.points_test;
        gscan_on: c_int = STATE.scan_on;
        gscan_steps: u64 = STATE.scan_steps;
        gscan_sorted: u64 = STATE.scan_sorted;
        gscan_all: u64 = STATE.scan_all;
    }
    functions {
        fn gplay_kick(worker_pointer: *mut c_void) = set_kick(Address::new(worker_pointer as usize));
        fn gplay_done() = set_done();
        fn gscan_marks(worker: *mut u8, count: c_uint, marks: *mut u8) -> c_int = marks_c(worker, count, marks);
        fn gscan_status(out: *mut c_char, capacity: usize) -> c_int = scan_status_c(out, capacity);
        fn gplay_status(out: *mut c_char, capacity: usize) -> c_int = write_status(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_gravidar_players = lua_export::gravidar_players;
        lua_gravidar_scanned = lua_export::gravidar_scanned;
        lua_gravidar_players_status = lua_export::gravidar_players_status;
    }
    imports {
        fn view_object_c(point: c_uint) -> *mut c_void = "x4_component_pointer(view_points[point])";
        fn view_id_c(point: c_uint) -> u64 = "view_ids[point]";
        fn view_count_c() -> c_uint = "(view_latched ? view_count : 0)";
        fn ancestor_sector_c(object: *mut c_void) -> *mut c_void = "rc_ancestor(object, X4_COMPONENT_CLASS_SECTOR)";
        fn portable_id_c(runtime: u64) -> u64 = "world_identity_portable(runtime)";
        fn overlap_wait_us_c() -> u64 = "gravidar_overlap_wait_us";
        fn schedule_ready_c(worker: *mut u8) -> c_int =
            "(ai_sched_armed && ai_sched_admitted && ai_sched_pending && (ai_sched_mask & AI_SCHED_GRAVIDAR) && worker == ai_sched_worker && ai_sched_sample_tick == stats.issued)";
        fn schedule_slot_c() -> usize = "(uintptr_t)ai_sched_slot";
        fn schedule_cursor_c() -> u64 = "ai_sched_cursor";
        fn schedule_step_c(count: u64) -> u64 = "ai_sched_step(count)";
        fn schedule_divisor_c() -> u64 = "ai_sched_divisor";
        fn schedule_turn_set_c() -> c_int = "(ai_sched_turn != NULL)";
        fn run_pin_ok_c() -> c_int = "hash_ok(X4P(GPLAY_RUN), GPLAY_RUN_SIZE, GPLAY_RUN_SHA)";
        fn scan_marks_install_c() -> c_int = "(gwide_scan_marks = gscan_marks, 0)";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn arm_c(every: c_uint) -> c_int = "gplay_arm(every)";
    }
    constants {
        GPLAY_MAX = MAX;
        VIEW_MAX = VIEW_MAX;
    }
    layouts {
        type gplay_table = TableCells { count: count, pos: pos, own: own, index: index };
    }
    c_includes {
        "determinism/scripts/radar/gravidar_players/sites.h";
    }
}
