//! The gate, tests and neighbouring passes share the original C state, including the slot, scratch
//! arrays and turn callback. Thread discovery stays in the Windows C unit.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{flag, row};
use x4::{Address, CText};

use super::types::{CAPACITY, CURSOR, ENTRIES, HOLD, ORDER, WORDS};
use super::{
    cursor_read, frame_sample, lua_export, order_apply, order_leave, order_restore, schedule_arm,
    status_write, worker_bind,
};

/// Size of the stack snapshot in bytes.
const WINDOW_BYTES: usize = WORDS * 8;

/// The slot count is returned only when the whole list is valid.
fn list(worker: Address, out: *mut u64) -> c_int {
    let Some((_, count)) = cursor_read::list(worker, ENTRIES) else {
        return 0;
    };
    Address::new(out as usize).store_plain(cursor_read::round(count));
    1
}

/// The session's keys as the join's scratch holds them.
fn leave_out(session: *const u64, n: c_uint) -> c_int {
    let session = Address::new(session as usize);
    flag(order_leave::leave_out(n as usize, |i| session.offset(i * 8).load_plain::<u64>()))
}

/// The frame scan leaves the entry untouched on a missing, ambiguous or out-of-bounds match.
fn scan(
    words: Address,
    count: usize,
    low: usize,
    limit: usize,
    ret: u64,
    worker: u64,
    out: *mut usize,
) -> c_int {
    let word = |i: usize| words.offset(i.wrapping_mul(8)).load_plain::<u64>();
    let Some(entry) = worker_bind::scan(count, low, limit, ret, worker, word) else {
        return 0;
    };
    Address::new(out as usize).store_plain(entry);
    1
}

/// Do not start the optional status row when there is nothing to report.
fn fallbacks(out: *mut c_char, capacity: usize) -> c_int {
    if status_write::notes_due() { row(out, capacity, status_write::fallbacks) } else { 0 }
}

x4::c_api! {
    module "determinism/scripts/radar/gravidar_round_robin" prefix x4grr;
    functions {
        fn ai_sched_step(count: u64) -> u64 = cursor_read::step(count);
        fn ai_sched_advance(cursor: u64, count: u64) -> u64 = cursor_read::advance(cursor, count);
        fn ai_sched_scan(words: *const u64, count: usize, low: usize, limit: usize, ret: u64,
                         worker: u64, entry: *mut usize) -> c_int =
            scan(Address::new(words as usize), count, low, limit, ret, worker, entry);
        fn ai_sched_frame_ok() -> c_int = flag(worker_bind::frame_ok());
        fn ai_sched_bind() -> c_int = flag(worker_bind::bind());
        fn ai_sched_list(worker: Address, count: *mut u64) -> c_int = list(worker, count);
        fn ai_sched_boot(phase: c_int) -> c_int = flag(schedule_arm::boot(phase));
        fn ai_sched_release() -> c_int = flag(schedule_arm::release());
        fn ai_sched_admit() -> c_int = flag(frame_sample::admit());
        fn ai_sched_frame() -> c_int = flag(frame_sample::frame());
        fn ai_sched_publish_with(native: Option<extern "C" fn(*mut c_void, u8)>, worker: *mut c_void,
                                 reset: u8) -> c_int =
            flag(order_apply::publish_with(native.expect("Gravidar publish"), worker, reset));
        fn ai_sched_publish(worker: *mut c_void, reset: u8) = order_apply::publish(worker, reset);
        fn ai_sched_leave_out(session: *const u64, n: c_uint) -> c_int = leave_out(session, n);
        fn ai_sched_settle() -> c_int = flag(order_restore::settle());
        fn ai_sched_restore() = order_restore::restore();
        fn ai_sched_arm(mask: c_uint) -> c_int = flag(schedule_arm::arm(mask));
        fn ai_sched_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::status);
        fn ai_sched_fallbacks(out: *mut c_char, capacity: usize) -> c_int = fallbacks(out, capacity);
    }
    lua {
        lua_ai_schedule = lua_export::arm;
        lua_ai_schedule_status = lua_export::status;
        lua_ai_schedule_fallbacks = lua_export::fallbacks;
    }
    imports {
        fn find_teb() -> Address = "ai_sched_find_teb()";
        fn armed() -> c_int = "ai_sched_armed";
        fn publish_armed() = "InterlockedExchange(&ai_sched_armed, 1)";
        fn failures() -> i64 = "ai_sched_failures";
        fn failure() = "InterlockedIncrement64(&ai_sched_failures)";
        fn worker() -> Address = "ai_sched_worker";
        fn set_worker(value: Address) = "ai_sched_worker = value";
        fn slot() -> Address = "(unsigned char *)ai_sched_slot";
        fn set_slot(value: Address) = "ai_sched_slot = (volatile uint64_t *)value";
        fn stage() -> CText = "ai_sched_stage";
        fn set_stage(value: CText) = "ai_sched_stage = value";
        fn turn_ok() -> c_int = "!ai_sched_turn || ai_sched_turn()";
        fn lookup(runtime: u64) -> u64 = "world_identity_lookup(runtime)";
        fn snapshot(live: Address, bytes: usize) = "memcpy(ai_sched_order_copy, live, bytes)";
        fn place(dest: Address, index: usize) =
            "memcpy(dest, ai_sched_order_copy[index], sizeof(ai_sched_order_copy[index]))";
        fn clear_note() = "ai_sched_fallback_note[0] = 0";
        fn notes() -> CText = "ai_sched_fallback_note[0] ? ai_sched_fallback_note + 1 : \"-\"";
        fn write_note(pos: usize, runtime: u64, vt: u64, name: *const c_char, parent: u64, id: u64,
                      key: u64) -> c_int =
            "snprintf(ai_sched_fallback_note + pos, sizeof(ai_sched_fallback_note) - pos, \" [runtime=%llx vt=%llx macro=%s parent=%llx/%llx key=%016llx]\", runtime, vt, name, parent, id, key)";
        fn path_ready() -> c_int = "path_installed && (path_options & 1)";
        fn time_sync_ready() -> c_int = "gravidar_installed && gravidar_time_sync";
        fn world_installed() -> c_int = "world_identity_installed";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    c_vars {
        zeroed: c_int = "ai_sched_zeroed";
        latched: c_int = "ai_sched_latched";
        admitted: c_int = "ai_sched_admitted";
        pending: c_int = "ai_sched_pending";
        restored: c_int = "ai_sched_restored";
        held: c_int = "ai_sched_held";
        released: c_int = "ai_sched_released";
        permuted: c_int = "ai_sched_permuted";
        schedule_mask: c_uint = "ai_sched_mask";
        order_count: c_uint = "ai_sched_order_count";
        left: c_uint = "ai_sched_left";
        left_passes: u64 = "ai_sched_left_passes";
        left_out: [u8; 4096] = "ai_sched_left_out";
        binds: u64 = "ai_sched_binds";
        boot_checks: u64 = "ai_sched_boot_checks";
        boot_busy: u64 = "ai_sched_boot_busy";
        boot_writes: u64 = "ai_sched_boot_writes";
        boot_prior: u64 = "ai_sched_boot_prior";
        boot_cursor: u64 = "ai_sched_boot_cursor";
        boot_count: u64 = "ai_sched_boot_count";
        schedule_cursor: u64 = "ai_sched_cursor";
        schedule_count: u64 = "ai_sched_count";
        samples: u64 = "ai_sched_samples";
        sample_tick: u64 = "ai_sched_sample_tick";
        irregular: u64 = "ai_sched_irregular";
        hash: u64 = "ai_sched_hash";
        hold_phase: u64 = "ai_sched_hold_phase";
        hold_enabled: u64 = "ai_sched_hold_enabled";
        orders: u64 = "ai_sched_orders";
        order_restores: u64 = "ai_sched_order_restores";
        order_moved: u64 = "ai_sched_order_moved";
        order_hash: u64 = "ai_sched_order_hash";
        order_unmapped: u64 = "ai_sched_order_unmapped";
        order_fallback: u64 = "ai_sched_order_fallback";
        order_collisions: u64 = "ai_sched_order_collisions";
        priority_native: u64 = "ai_sched_priority_native";
        priority_portable: u64 = "ai_sched_priority_portable";
        divisor: u64 = "ai_sched_divisor";
        schedule_entry: usize = "ai_sched_entry";
        window: [u64; 8192] = "ai_sched_window";
        perm: [u32; 4096] = "ai_sched_perm";
        keys: [u64; 4096] = "ai_sched_keys";
        order_bounds: [usize; 2] = "ai_sched_order_bounds";
        order_sectors: [usize; 4096] = "ai_sched_order_sectors";
    }
    constants {
        AI_SCHED_GRAVIDAR = CURSOR;
        AI_SCHED_HOLD = HOLD;
        AI_SCHED_ORDER = ORDER;
        AI_SCHED_ENTRIES = ENTRIES;
        AI_SCHED_ORDER_CAP = CAPACITY;
        AI_SCHED_WINDOW = WINDOW_BYTES;
    }
    c_includes {
        "determinism/scripts/radar/gravidar_round_robin/c_kept_thread.h";
    }
}
