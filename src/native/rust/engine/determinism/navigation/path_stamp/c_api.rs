//! What the C unit sees of path stamp while C code still reads it (tools/dev/rust_shell.py).
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::{c_long, c_ulong};
use x4::thread::Handle;
use x4::{Address, CText};

use super::list_compute::{before_release, cursor_after, drop_list, identities_same, make_list, wait};
use super::lua_export;
use super::refresh_verify::check_refresh;
use super::rest_apply::{frame, rest};
use super::stamp_arm::{arm, read_limit};
use super::stamp_restore::restore;
use super::stamps_write::{Sync, joined, plain};
use super::state::STATE;
use super::status_write::status;
use super::types::{CAPACITY, Kind, MODE_CHECK, MODE_ON};

/// C's PATH_DET_LOCAL: a list item keyed only on this client (left out of both hashes).
pub const PATH_DET_LOCAL_CLASS: u32 = 2;
/// C's PATH_DET_REFRESH_BIT: path_determinism's walk is on.
pub const PATH_DET_REFRESH_MASK: u32 = 1;

/// Both modules in Rust: the handover is our own table. With the C walk keep its field accessors.
pub fn shared_table() -> bool {
    path_det_items_address() == super::super::path_determinism::TABLES.items.as_ptr() as usize
}

/// The cursor callback path_det_collect calls while the list is made (C: pstamp_cursor).
extern "C" fn cursor_callback(batch: *const u8) -> *mut u8 {
    cursor_after(Address::new(batch as usize)).as_c()
}

/// The comparing refresh path_det_refresh_frame calls in 'check' (C: pstamp_check_refresh).
extern "C" fn check_refresh_callback(controller: Opaque) {
    check_refresh(Address::new(controller.value()));
}

/// path_det_collect asks path stamp for the pass's cursors from now on.
pub fn cursor_after_attach() {
    set_path_det_cursor_after(Some(cursor_callback));
}

/// path_det_collect uses the batches' own cursors again.
pub fn cursor_after_detach() {
    set_path_det_cursor_after(None);
}

/// Microseconds between two performance counter values, as path_determinism measures them.
pub fn elapsed_us(from: i64, to: i64) -> u64 {
    path_det_elapsed_us(LargeInteger(from), LargeInteger(to))
}

/// path_parallel's lists event (None before path stamp or path_parallel made it).
pub fn ppar_lists_event() -> Option<Handle> {
    Handle::from_raw(ppar_lists_event_raw())
}

/// Hand path_parallel the lists event made at arming.
pub fn set_ppar_lists_event(event: Option<Handle>) {
    set_ppar_lists_event_raw(event.map_or(core::ptr::null_mut(), Handle::raw));
}

/// Set path_determinism's stage text (C: path_det_stage = "...").
pub fn path_det_stage_set(text: &'static core::ffi::CStr) {
    path_det_stage_text(CText::of(text));
}

/// path_det_refresh_frame with the comparing refresh, the read bank word as its C pointer.
pub fn path_det_refresh_frame_checked(
    sync: Sync,
    manager: Address,
    tls: Address,
    vtable: Address,
    bank: Address,
) -> bool {
    let read_bank = bank.as_c().cast_const().cast::<Volatile<u32>>();
    path_det_refresh_frame(Some(check_refresh_callback), sync, manager, tls, vtable, read_bank) != 0
}

x4::c_api! {
    module "determinism/navigation/path_stamp" prefix x4pstamp;
    state {
        pstamp_check_at: c_uint = STATE.step.check_at;
        pstamp_check_kind: u64 = STATE.counts.check_kind;
        pstamp_check_list: u64 = STATE.counts.check_list;
        pstamp_check_original: Option<extern "C" fn(Opaque)> = STATE.step.check_original;
        pstamp_check_store: u64 = STATE.counts.check_store;
        pstamp_checks: u64 = STATE.counts.checks;
        pstamp_count: c_uint = STATE.step.count;
        pstamp_held: u64 = STATE.counts.held;
        pstamp_inline: u64 = STATE.counts.inline;
        pstamp_late_count: c_uint = STATE.step.late_count;
        pstamp_late_max: c_uint = STATE.counts.late_max;
        pstamp_late_sum: u64 = STATE.counts.late_sum;
        pstamp_limit: f64 = STATE.switches.limit;
        pstamp_listed: c_int = STATE.step.listed;
        pstamp_lists: u64 = STATE.counts.lists;
        pstamp_mode: Volatile<c_long> = STATE.switches.mode;
        pstamp_plain_sum: u64 = STATE.counts.plain_sum;
        pstamp_recorded: c_int = STATE.step.recorded;
        pstamp_remade: u64 = STATE.counts.remade;
        pstamp_stage: *const c_char = STATE.switches.stage;
        pstamp_steps: u64 = STATE.counts.steps;
        pstamp_unexpected: u64 = STATE.counts.unexpected;
        pstamp_unmapped_before: u64 = STATE.step.unmapped_before;
    }
    functions {
        fn pstamp_arm(mode: c_int) -> c_int = flag(arm(mode));
        fn pstamp_before_release() = before_release();
        fn pstamp_check_refresh(controller: Opaque) = check_refresh_callback(controller);
        fn pstamp_drop() = drop_list();
        fn pstamp_frame(manager: *mut u8) -> c_int = flag(frame(Address::new(manager as usize)));
        fn pstamp_identities_same() -> c_int = flag(identities_same());
        fn pstamp_joined(manager: *mut u8, nav_vtable: *const u8) =
            joined(Address::new(manager as usize), Address::new(nav_vtable as usize));
        fn pstamp_wait(manager: *mut u8, nav_vtable: *const u8, done: *mut c_void, ms: c_ulong) -> c_ulong =
            wait(
                Address::new(manager as usize),
                Address::new(nav_vtable as usize),
                Handle::from_raw(done),
                ms,
            );
        fn pstamp_list(manager: *mut u8, nav_vtable: *const u8) =
            make_list(Address::new(manager as usize), Address::new(nav_vtable as usize));
        fn pstamp_plain(sync: Option<extern "C" fn()>, tls: *mut u8, read_bank: *const Volatile<u32>,
                        check: c_int) -> c_int =
            flag(plain(sync, Address::new(tls as usize), Address::new(read_bank as usize), check != 0));
        fn pstamp_read_limit() -> c_int = flag(read_limit());
        fn pstamp_rest(refresh: Option<extern "C" fn(Opaque)>, sync: Option<extern "C" fn()>, tls: *mut u8) -> c_int =
            flag(rest(refresh, sync, Address::new(tls as usize)));
        fn pstamp_restore() = restore();
        fn pstamp_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status);
    }
    lua {
        lua_path_stamp_status = lua_export::path_stamp_status;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn traffic_settle() = "tp_settle()";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn ppar_installed() -> c_int = "ppar_installed";
        fn ppar_pass_batches() -> c_uint = "ppar_pass_batches";
        fn ppar_job_batch(b: c_uint) -> Address = "ppar_jobs[b].batch";
        fn ppar_job_cursor_after(b: c_uint) -> Address = "ppar_jobs[b].cursor_after";
        fn ppar_lists_event_raw() -> *mut c_void = "ppar_lists_event";
        fn set_ppar_lists_event_raw(event: *mut c_void) = "(ppar_lists_event = event)";
        fn world_identity_count() -> i64 = "InterlockedCompareExchange64(&world_identity_count, 0, 0)";
        fn world_identity_generation() -> u64 = "world_identity_generation()";
        fn nrw_walk_refresh() -> Option<extern "C" fn(Opaque)> = "(path_det_refresh_fn)nrw_walk_refresh()";
        fn path_det_armed() -> c_long = "path_det_armed";
        fn path_det_mask() -> c_uint = "path_det_mask";
        fn path_det_early_every() -> c_uint = "path_det_early_every";
        fn path_det_fast() -> c_long = "path_det_fast";
        fn path_det_restamp() -> c_long = "path_det_restamp";
        fn path_det_pins() -> c_int = "path_det_pins()";
        fn path_det_frame(manager: Address) -> c_int = "path_det_frame(manager)";
        fn path_det_refresh_frame(refresh: Option<extern "C" fn(Opaque)>, sync: Option<extern "C" fn()>,
                                  manager: Address, tls: Address, nav_vtable: Address,
                                  read_bank: *const Volatile<u32>) -> c_int =
            "path_det_refresh_frame(refresh, sync, manager, tls, nav_vtable, read_bank)";
        fn path_det_collect(manager: Address, nav_vtable: Address, count: &mut c_uint, skipped: &mut u64) -> c_int =
            "path_det_collect(manager, nav_vtable, count, skipped)";
        fn set_path_det_cursor_after(callback: Option<extern "C" fn(*const u8) -> *mut u8>) =
            "(path_det_cursor_after = callback)";
        fn path_det_elapsed_us(from: LargeInteger, to: LargeInteger) -> u64 = "path_det_elapsed_us(from, to)";
        fn path_det_mix(hash: u64, word: u64) -> u64 = "path_det_mix(hash, word)";
        fn path_det_items_address() -> usize = "(uintptr_t)path_det_items";
        fn path_det_item_controller(i: c_uint) -> Address = "path_det_items[i].controller";
        fn path_det_item_id(i: c_uint) -> u64 = "path_det_items[i].id";
        fn path_det_item_klass(i: c_uint) -> u32 = "path_det_items[i].klass";
        fn path_det_unmapped() -> u64 = "path_det_unmapped";
        fn set_path_det_unmapped(value: u64) = "(path_det_unmapped = value)";
        fn path_det_created() -> u64 = "path_det_created";
        fn set_path_det_created(value: u64) = "(path_det_created = value)";
        fn path_det_sort_us() -> u64 = "path_det_sort_us";
        fn set_path_det_collect_us(value: u64) = "(path_det_collect_us = value)";
        fn path_det_id_table_is_world() -> c_int = "path_det_id_table == (const void *)world_identities";
        fn path_det_id_count() -> i64 = "path_det_id_count";
        fn path_det_id_created() -> u64 = "path_det_id_created";
        fn path_det_walk_hash() -> u64 = "path_det_walk_hash";
        fn path_det_walk_begin(thread: u32) =
            "(path_det_walk_thread = thread, InterlockedExchange(&path_det_walking, 1))";
        fn path_det_walk_end() = "InterlockedExchange(&path_det_walking, 0)";
        fn path_det_direct_count() = "++path_det_direct";
        fn path_det_stage_text(text: CText) = "(path_det_stage = text)";
        fn path_det_add_counts(stamped: u64, current: u64, stale: u64, skipped: u64, restamped: u64) =
            "(path_det_stamped += stamped, path_det_current += current, path_det_stale += stale,
              path_det_skipped += skipped, path_det_restamped += restamped)";
        fn path_det_publish(order: u64, stamp: u64, time: u64, count: c_uint, bank: c_uint) =
            "(path_det_players_last = path_det_walk_players, path_det_players_total += path_det_walk_players,
              path_det_order_hash = order, path_det_stamp_hash = stamp, path_det_last_time = time,
              path_det_last_count = count, path_det_last_bank = bank, ++path_det_frames)";
        fn path_det_times_set(refresh_us: u64, list_us: u64) =
            "(path_det_refresh_us = refresh_us, path_det_total_us = list_us + path_det_refresh_us,
              path_det_total_us > path_det_max_total_us ? (void)(path_det_max_total_us = path_det_total_us)
              : (void)0)";
    }
    constants {
        PATH_DET_CAPACITY = CAPACITY;
        PATH_DET_LOCAL = PATH_DET_LOCAL_CLASS;
        PATH_DET_REFRESH_BIT = PATH_DET_REFRESH_MASK;
        PSTAMP_ON = MODE_ON;
        PSTAMP_CHECK = MODE_CHECK;
        PSTAMP_PLAIN = Kind::Plain.byte();
        PSTAMP_CURRENT = Kind::Current.byte();
        PSTAMP_STALE = Kind::Stale.byte();
        PSTAMP_EVENT = Kind::Event.byte();
    }
}
