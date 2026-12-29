//! What the C unit sees of Gravidar while C code still reads it (tools/dev/rust_shell.py), the calls into the C
//! neighbours and into the kept C parts (c_kept.h: the worker's wait and the radar thread's block; c_kept_hold.h:
//! the pass point's publish and the hold's end).
use core::ffi::{c_char, c_void};

use crate::win_ffi::c_long;
use x4::c::{Opaque, Volatile, Word, c_int, c_uint, flag, refer, refer_slice, slice_mut};
use x4::data::{active_gravidar_unit, gravidar, move_worker};
use x4::{Address, Row};

use super::state::STATE;
use super::types::{
    ACTOR_CAPACITY, CONTACT_LIMIT, ContactsCells, SampleCells, UnitFn, WATCH_MAX, WATCH_RING, overlap,
    watch_class, world_key,
};
use super::{
    contacts_read, lua_export, passes_apply, rows_write, sites_install, sites_restore, switches_arm,
    thread_set, unit_times_set, units_apply, watch_log,
};

/// The kept C wait: the worker still Gravidar's, running and enabled, until it reports ready, at most
/// `timeout_ms` (C's gravidar_wait).
pub fn wait(worker: Address, timeout_ms: u32) -> bool {
    wait_c(worker, timeout_ms) != 0
}

/// The kept C search: the radar thread's X4 TLS block by its thread name; NULL when not exactly one.
pub fn find_slot() -> Address {
    find_slot_c()
}

/// The kept C check: no radar worker, one not running, or one ready within `timeout_ms` (C's
/// gravidar_worker_idle).
pub fn worker_idle(timeout_ms: u32) -> bool {
    worker_idle_c(timeout_ms) != 0
}

/// The kept C scan (diagnostic, read only): X4's named threads whose clock is ahead of `now`, and the largest
/// lead in ms (C's gravidar_threads_ahead_scan).
pub fn threads_ahead(now: f64) -> (u64, u64) {
    let mut lead = 0u64;
    let ahead = threads_ahead_c(now, &raw mut lead);
    (u64::from(ahead), lead)
}

/// The address X4 calls through slot 7: the C shell's `gravidar_unit` (gate.c compares the entry with
/// `(void *)gravidar_unit`, so it is that one address in every use; declared in the card).
pub fn hook_code() -> Address {
    hook_code_c()
}

/// The component in actor slot `slot` (0-based), NULL when empty (registry's actor_components).
pub fn actor_component(slot: u32) -> Address {
    actor_component_c(slot)
}

/// The runtime ID actor slot `slot` (0-based) was filled with (registry's actor_ids).
pub fn actor_id(slot: u32) -> u64 {
    actor_id_c(slot)
}

/// Actor `actor` (1-based) is a ship (registry).
pub fn actor_is_ship(actor: u32) -> bool {
    actor_is_ship_c(actor) != 0
}

/// A Lua number names a ship's actor slot (registry).
pub fn actor_number_is_ship(actor: f64) -> bool {
    actor_number_is_ship_c(actor) != 0
}

/// The game time of one gate step (core/tick.h).
pub fn step_dt() -> f64 {
    step_dt_c()
}

/// The session seed of one draw (core/seed_core.h).
pub fn lockstep_seed(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 {
    lockstep_seed_c(domain, tick, actor, stream, ordinal, detail)
}

/// The session seed of one fixture actor's draw (core/seed.h).
pub fn actor_seed(domain: u64, tick: u64, actor: u32, stream: u64, ordinal: u64, detail: u64) -> u64 {
    actor_seed_c(domain, tick, actor, stream, ordinal, detail)
}

/// The portable key of runtime ID `runtime` and its kind (world_identity).
pub fn world_identity_key(runtime: u64, klass: &mut u32) -> u64 {
    world_identity_key_c(runtime, klass)
}

/// The gate's path options (bit 0: the serial radar path).
pub fn path_options() -> u32 {
    path_options_c()
}

/// radar.h's install is in.
pub fn radar_installed() -> bool {
    radar_installed_c() != 0
}

/// A Lua method may act now (gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// gravidar_shadow installs its sites.
pub fn shadow_install() -> bool {
    shadow_install_c() != 0
}

/// gravidar_shadow takes its sites back.
pub fn shadow_restore() {
    shadow_restore_c();
}

/// gravidar_shadow copies the unit before the pass writes it.
pub fn shadow_cow(unit: Opaque) {
    shadow_cow_c(unit);
}

/// gravidar_shadow's tail of the overlap row into `out`; what snprintf would answer.
pub fn shadow_status(out: &mut [u8]) -> c_int {
    shadow_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// gravidar_shadow checks its copies against the units, both passes over.
pub fn shadow_verify(worker: Address) {
    shadow_verify_c(worker);
}

/// gravidar_players' scan tail of the overlap row into `out`; negative on a failure.
pub fn scan_status(out: &mut [u8]) -> c_int {
    scan_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// The overlap row's tail once a step waited on for a radar thread that still worked, into `out`; negative on a
/// failure.
pub fn work_status(out: &mut [u8]) -> c_int {
    work_status_c(out.as_mut_ptr().cast::<c_char>(), out.len())
}

/// gravidar_players: the joined pass is done.
pub fn players_done() {
    players_done_c();
}

/// gravidar_players takes its sites back.
pub fn players_restore() {
    players_restore_c();
}

/// gravidar_posts notes the apply's contact changes.
pub fn post_note(unit: Opaque, result: Opaque, saved: u64, klass: u32) {
    post_note_c(unit, result, saved, klass);
}

/// faction_present's fpres_vision_stamp: `observer` sees the `count` sorted contact IDs from `ids` on (the
/// active unit's vector, read in place under the unit's lock for the call).
pub fn vision_stamp(observer: u64, ids: Address, count: usize) {
    vision_stamp_c(observer, ids.as_c().cast_const().cast::<u64>(), count);
}

/// An X4 pointer argument as an address.
fn address(value: Opaque) -> Address {
    Address::new(value.value())
}

/// A C text of `length` bytes, read only where its length can match (the C compares nothing longer).
fn text_of<'a>(text: *const c_char, length: usize, longest: usize) -> Option<&'a [u8]> {
    if text.is_null() {
        return None;
    }
    Some(if length <= longest { refer_slice(text.cast::<u8>(), length) } else { &[] })
}

/// C's gravidar_execute with a test's apply, sample and word (C dereferences all three).
fn execute_c(
    original: Option<UnitFn>,
    sample: *mut SampleCells,
    actor: c_uint,
    rng: *mut u64,
    unit: Opaque,
    queue: Opaque,
    result: Opaque,
) {
    let sample = refer(sample.cast_const()).expect("gravidar_execute: sample");
    let rng = Word::from_c(rng).expect("gravidar_execute: rng");
    units_apply::execute(
        original.expect("gravidar_execute: original"),
        sample,
        actor,
        rng,
        unit,
        queue,
        result,
    );
}

x4::c_api! {
    module "determinism/scripts/radar/gravidar" prefix x4grav;
    state {
        gravidar_calls: u64 = STATE.calls;
        gravidar_contacts_truncated: u64 = STATE.contacts_truncated;
        gravidar_failures: Volatile<i64> = STATE.failures;
        gravidar_first: Volatile<c_long> = STATE.overlap.first;
        gravidar_frames: u64 = STATE.frames;
        gravidar_in_frame: Volatile<c_long> = STATE.in_frame;
        gravidar_initial: c_int = STATE.initial;
        gravidar_initialized: [Opaque; ACTOR_CAPACITY] = STATE.initialized;
        gravidar_inits: c_uint = STATE.inits;
        gravidar_installed: c_int = STATE.installed;
        gravidar_kept: c_uint = STATE.kept;
        gravidar_key_all: Volatile<c_long> = STATE.thread.key_all;
        gravidar_key_failures: Volatile<i64> = STATE.keys.failures;
        gravidar_keyed: Volatile<i64> = STATE.keys.keyed;
        gravidar_original_word: u64 = STATE.original_word;
        gravidar_overlap: Volatile<c_long> = STATE.overlap.mode;
        gravidar_overlap_idle: u64 = STATE.overlap.idle;
        gravidar_overlap_joins: u64 = STATE.overlap.joins;
        gravidar_overlap_kicks: u64 = STATE.overlap.kicks;
        gravidar_overlap_sum_wait_us: u64 = STATE.overlap.sum_wait_us;
        gravidar_overlap_wait_us: u64 = STATE.overlap.wait_us;
        gravidar_patched_word: u64 = STATE.patched_word;
        gravidar_pending: c_int = STATE.overlap.pending;
        gravidar_restored: c_int = STATE.restored;
        gravidar_seeded: c_int = STATE.seeded;
        gravidar_again_reused: c_int = STATE.thread.again_reused;
        gravidar_again_armed: c_int = STATE.thread.again_armed;
        gravidar_again_slot: Address = STATE.thread.again_slot;
        gravidar_again_zeroed: u64 = STATE.thread.again_zeroed;
        gravidar_again_busy: u64 = STATE.thread.again_busy;
        gravidar_again_clock_ms: u64 = STATE.thread.again_clock_ms;
        gravidar_early_clamped: u64 = STATE.thread.early_clamped;
        gravidar_threads_ahead: u64 = STATE.thread.threads_ahead;
        gravidar_threads_lead_ms: u64 = STATE.thread.threads_lead_ms;
        gravidar_time_again: u64 = STATE.thread.time_again;
        gravidar_time_syncs: u64 = STATE.thread.time_syncs;
        gravidar_time_stale: u64 = STATE.thread.time_stale;
        gravidar_thread_slot: Address = STATE.thread.slot;
        gravidar_time_failures: Volatile<i64> = STATE.thread.time_failures;
        gravidar_time_sync: Volatile<c_long> = STATE.thread.time_sync;
        gravidar_timeouts: u64 = STATE.timeouts;
        gravidar_unit_installed: c_int = STATE.unit_installed;
        gravidar_waits: u64 = STATE.waits;
        gravidar_watch_busy: Volatile<c_long> = STATE.watch.busy;
        gravidar_watch_count: Volatile<c_long> = STATE.watch.count;
        gravidar_watch_cursor: Volatile<i64> = STATE.watch.cursor;
        gravidar_watch_failures: Volatile<i64> = STATE.watch.failures;
        gravidar_watch_unmapped: Volatile<i64> = STATE.watch.unmapped;
    }
    functions {
        fn gravidar_boot_drain() -> c_int = flag(passes_apply::boot_drain());
        fn gravidar_defer(worker: Opaque, reset: u8) = passes_apply::defer(worker, reset);
        fn gravidar_execute(original: Option<extern "C" fn(Opaque, Opaque, Opaque)>, s: *mut SampleCells,
            actor: c_uint, rng: *mut u64, unit: Opaque, queue: Opaque, result: Opaque) =
            execute_c(original, s, actor, rng, unit, queue, result);
        fn gravidar_first_arm() -> c_int = flag(switches_arm::first_arm());
        fn gravidar_frame(original: Option<extern "C" fn(Opaque, u8)>, worker: Opaque, timeout: c_uint) -> c_int =
            flag(passes_apply::frame(original.expect("gravidar_frame: original"), address(worker), timeout));
        fn gravidar_initialize_unit_with(actor: c_uint, unit: Opaque, time: f64, keep: c_int) -> c_int =
            flag(unit_times_set::initialize_unit_with(actor, address(unit), time, keep != 0));
        fn gravidar_initialize_unit(actor: c_uint, unit: Opaque, time: f64) -> c_int =
            flag(unit_times_set::initialize_unit_with(actor, address(unit), time, false));
        fn gravidar_install(seed: c_int, initial: c_int) -> c_int = flag(sites_install::install(seed, initial));
        fn gravidar_join(worker: Opaque, timeout: c_uint) -> c_int =
            flag(passes_apply::join(address(worker), timeout));
        fn gravidar_thread_prepare() -> c_int = flag(thread_set::thread_prepare());
        fn gravidar_again_zero_at(slot: Opaque, idle: c_int, armed: c_int) -> c_int =
            flag(thread_set::again_zero_at(address(slot), idle != 0, armed != 0));
        fn gravidar_again_zero(armed: c_int) -> c_int = flag(thread_set::again_zero(armed != 0));
        fn gravidar_early_clamp() -> c_int = flag(thread_set::early_clamp());
        fn gravidar_key_status(out: *mut c_char, capacity: usize) -> c_int =
            rows_write::key_status(&mut Row::begin_c(out, capacity));
        fn gravidar_key_unit(original: Option<extern "C" fn(Opaque, Opaque, Opaque)>, unit: Opaque, queue: Opaque,
            result: Opaque) = units_apply::key_unit(original.expect("gravidar_key_unit: original"), unit, queue, result);
        fn gravidar_kick(original: Option<extern "C" fn(Opaque, u8)>, worker: Opaque, timeout: c_uint) -> c_int =
            flag(passes_apply::kick(original.expect("gravidar_kick: original"), address(worker), timeout));
        fn gravidar_overlap_arm(mode: c_int) -> c_int = flag(switches_arm::overlap_arm(mode));
        fn gravidar_overlap_mode_of(text: *const c_char, length: usize) -> c_int =
            switches_arm::mode_of(text_of(text, length, 6));
        fn gravidar_overlap_status(out: *mut c_char, capacity: usize) -> c_int =
            rows_write::overlap_status(&mut Row::begin_c(out, capacity));
        fn gravidar_read_contacts(vector: *const c_void, out: *mut ContactsCells) -> c_int =
            flag(contacts_read::read_contacts(Address::new(vector as usize),
                refer(out.cast_const()).expect("gravidar_read_contacts: out")));
        fn gravidar_register(actor: c_uint) -> c_int = flag(unit_times_set::register_with(actor, false));
        fn gravidar_register_with(actor: c_uint, keep: c_int) -> c_int =
            flag(unit_times_set::register_with(actor, keep != 0));
        fn gravidar_restore() = sites_restore::restore();
        fn gravidar_snapshot_contacts(s: *mut SampleCells, unit: Opaque, result: Opaque, after: c_int) -> c_int =
            flag(contacts_read::snapshot_contacts(refer(s.cast_const()).expect("gravidar_snapshot_contacts: s"),
                address(unit), address(result), after != 0));
        fn gravidar_swap(expected: u64, value: u64) -> c_int = flag(sites_install::swap(expected, value));
        fn gravidar_unit(unit: Opaque, queue: Opaque, result: Opaque) = units_apply::unit_apply(unit, queue, result);
        fn gravidar_unit_key(runtime: u64, klass: *mut c_uint) -> u64 =
            units_apply::unit_key(runtime, slice_mut(klass, 1).first_mut().expect("gravidar_unit_key: klass"));
        fn gravidar_unit_swap(expected: *mut c_void, value: *mut c_void) -> c_int =
            flag(sites_install::unit_swap(Address::new(expected as usize), Address::new(value as usize)));
        fn gravidar_watch_add(text: *const c_char, length: usize, slot: c_uint) -> c_int =
            flag(switches_arm::watch_add(text_of(text, length, 16), slot));
        fn gravidar_watch_record(saved: u64, ok: c_int) = watch_log::watch_record(saved, ok != 0);
        fn gravidar_watch_row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int =
            rows_write::watch_row_text(index, &mut Row::begin_c(out, capacity));
        fn gravidar_watch_set_text(index: u64, set: c_uint, out: *mut c_char, capacity: usize) -> c_int =
            rows_write::watch_set_text(index, set, &mut Row::begin_c(out, capacity));
        fn gravidar_watch_status(out: *mut c_char, capacity: usize) -> c_int =
            rows_write::watch_status(&mut Row::begin_c(out, capacity));
        fn gravidar_watched(saved: u64) -> c_int = flag(watch_log::watched(saved));
    }
    lua {
        lua_gravidar = lua_export::gravidar;
        lua_gravidar_contacts = lua_export::gravidar_contacts;
        lua_gravidar_key = lua_export::gravidar_key;
        lua_gravidar_key_status = lua_export::gravidar_key_status;
        lua_gravidar_overlap = lua_export::gravidar_overlap;
        lua_gravidar_overlap_status = lua_export::gravidar_overlap_status;
        lua_gravidar_time = lua_export::gravidar_time;
        lua_gravidar_watch = lua_export::gravidar_watch;
        lua_gravidar_watch_row = lua_export::gravidar_watch_row;
        lua_gravidar_watch_set = lua_export::gravidar_watch_set;
        lua_gravidar_watch_status = lua_export::gravidar_watch_status;
    }
    imports {
        fn wait_c(worker: Address, timeout: c_uint) -> c_int = "gravidar_wait(worker, timeout)";
        fn find_slot_c() -> Address = "gravidar_find_slot()";
        fn worker_idle_c(timeout: c_uint) -> c_int = "gravidar_worker_idle(timeout)";
        fn threads_ahead_c(now: f64, lead: *mut u64) -> c_uint = "gravidar_threads_ahead_scan(now, lead)";
        fn hook_code_c() -> Address = "(void *)gravidar_unit";
        fn actor_component_c(slot: c_uint) -> Address = "actor_components[slot]";
        fn actor_id_c(slot: c_uint) -> u64 = "actor_ids[slot]";
        fn actor_is_ship_c(actor: c_uint) -> c_int = "actor_is_ship(actor)";
        fn actor_number_is_ship_c(actor: f64) -> c_int = "actor_number_is_ship(actor)";
        fn step_dt_c() -> f64 = "gate_step_dt()";
        fn lockstep_seed_c(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, actor, stream, ordinal, detail)";
        fn actor_seed_c(domain: u64, tick: u64, actor: c_uint, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "actor_seed(domain, tick, actor, stream, ordinal, detail)";
        fn world_identity_key_c(runtime: u64, klass: &mut u32) -> u64 = "world_identity_key(runtime, klass)";
        fn path_options_c() -> c_uint = "path_options";
        fn radar_installed_c() -> c_int = "radar_installed";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn shadow_install_c() -> c_int = "gshadow_install()";
        fn shadow_restore_c() = "gshadow_restore()";
        fn shadow_cow_c(unit: Opaque) = "gshadow_cow(unit)";
        fn shadow_status_c(out: *mut c_char, capacity: usize) -> c_int = "gshadow_status(out, capacity)";
        fn shadow_verify_c(worker: Address) = "gshadow_verify(worker)";
        fn scan_status_c(out: *mut c_char, capacity: usize) -> c_int = "gscan_status(out, capacity)";
        fn work_status_c(out: *mut c_char, capacity: usize) -> c_int = "gravidar_work_status(out, capacity)";
        fn players_done_c() = "gplay_done()";
        fn players_restore_c() = "gplay_restore()";
        fn post_note_c(unit: Opaque, result: Opaque, saved: u64, klass: c_uint) =
            "gpost_note(unit, result, saved, klass)";
        fn vision_stamp_c(observer: u64, ids: *const u64, count: usize) =
            "fpres_vision_stamp(observer, ids, count)";
    }
    constants {
        GRAVIDAR_WORD = move_worker::proposed::site::RUN_PUBLISH_CALL_WORD.rva;
        GRAVIDAR_PUBLISH = gravidar::function::PUBLISH_RESULTS.rva;
        GRAVIDAR_UNIT_ENTRY = active_gravidar_unit::proposed::site::APPLY_SCAN_ENTRY_VTABLE_ENTRY.rva;
        GRAVIDAR_UNIT_APPLY = active_gravidar_unit::proposed::function::APPLY_SCAN_ENTRY.rva;
        GRAVIDAR_CONTACT_LIMIT = CONTACT_LIMIT;
        GRAVIDAR_WATCH_MAX = WATCH_MAX;
        GRAVIDAR_WATCH_RING = WATCH_RING;
        ACTOR_CAPACITY = ACTOR_CAPACITY;
        GRAVIDAR_OVERLAP_OFF = overlap::OFF;
        GRAVIDAR_OVERLAP_EARLY = overlap::EARLY;
        GRAVIDAR_OVERLAP_PASS = overlap::PASS;
        GRAVIDAR_OVERLAP_BEFORE = overlap::BEFORE;
        GRAVIDAR_OVERLAP_AFTER = overlap::AFTER;
        GRAVIDAR_OVERLAP_SHADOW = overlap::SHADOW;
        GRAVIDAR_WATCH_SAVED = watch_class::SAVED;
        GRAVIDAR_WATCH_CREATED = watch_class::CREATED;
        GRAVIDAR_WATCH_UNMAPPED = watch_class::UNMAPPED;
        WORLD_KEY_SAVED = world_key::SAVED;
        WORLD_KEY_CREATED = world_key::CREATED;
        WORLD_KEY_NONE = world_key::NONE;
    }
    layouts {
        type gravidar_contacts = ContactsCells { present: present, count: count, ids: ids };
        type gravidar_sample = SampleCells {
            tick: tick, calls: calls, time: time, before: before, after: after, rng_before: rng_before,
            rng_after: rng_after, contacts: contacts
        };
    }
    c_includes {
        "determinism/scripts/radar/gravidar/c_kept.h";
        "determinism/scripts/radar/gravidar/c_kept_hold.h";
    }
}
