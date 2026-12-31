//! What the C unit sees of tempzone order while C code still reads it (tools/dev/rust_shell.py): its state
//! for the kept C parts, the gate, the Lua methods and the tests; the zone tests, the rows, the pending
//! table, the record and status, the Lua methods. X4's sites, the slot, the hook and the install stay C
//! (c_kept_*.h).
use core::ffi::c_void;

use crate::win_ffi::c_long;
use x4::c::{Volatile, c_char, c_int, c_uint, flag};
use x4::data::component;
use x4::{Address, CText, Row};

use super::lua_export;
use super::pending_keep;
use super::record_keep;
use super::rows_write::{append, note, observe_row, row};
use super::state::STATE;
use super::status_write::status_write;
use super::types::{
    CANDIDATES, CLASS_SECTOR, CLASS_SKIPPED, CLASS_ZONE, Candidate, DESTROYED, MODE_OBSERVE, MODE_OFF,
    MODE_ORDER, PENDING, PENDING_TICKS, Pending, RECORD_CAP, RECORD_LIMIT, RING, ROW_COVERED, ROW_CREATE,
    ROW_GRANT, ROW_OTHER, ROW_TIMEOUT, ROW_UNSYNCED, ROW_WAIT, Record, STOP_REASON, UNSYNCED_FRAMES,
    WORLD_KEY_CREATED, WORLD_KEY_NONE, WORLD_KEY_SAVED, ZoneFn, ZoneRow,
};
use super::zones_check::{active_view, addref, attached, destroyed, is_active, live_sector, zone_kind_ok};

/// The tick the gate issues (C's stats.issued).
pub fn issued() -> u64 {
    issued_c()
}

/// IsClass of a component through its vtable (the kept C part's tz_is_class).
pub fn is_class(component: Address, klass: u32) -> bool {
    is_class_c(component.as_c(), klass) != 0
}

/// Releases the reference in `*reference` (the kept C part's tz_release_ref: X4's or the tests').
pub fn release_ref(reference: &mut i64) {
    release_c(reference);
}

/// The zone at `zone`, in the sector with this runtime ID, gets no name, for that has an owner (C's tz_record_owned).
pub fn record_owned(sector: u64, zone: i64) -> bool {
    record_owned_c(sector, zone) != 0
}

/// Notes a zone in its sector for a created identity; false when nothing is recorded (C's created_note_zone).
pub fn note_zone(zone: Address) -> bool {
    note_zone_c(zone.as_c()) != 0
}

/// A runtime ID's world key and its class (C's world_identity_key; 0: none).
pub fn world_key(runtime: u64, klass: &mut u32) -> u64 {
    key_c(runtime, klass)
}

/// A thread class's name (C's path_thread_name).
pub fn thread_name(thread: u32) -> CText {
    CText::from_c(thread_name_c(thread))
}

/// The region thread's waits for the park and the longest in microseconds (the kept C part's
/// tz_record_platform_waits).
pub fn record_waits() -> (i64, i64) {
    let (mut waits, mut max_us) = (0i64, 0i64);
    waits_c(&mut waits, &mut max_us);
    (waits, max_us)
}

/// Arms the hook in `mode` with the pathing options (the kept C part's tz_arm).
pub fn arm(mode: i32) -> bool {
    arm_c(mode) != 0
}

/// Arms the record (1 armed, or the gate's active flag on a rerun).
pub fn record_arm() -> i32 {
    record_keep::arm()
}

/// C's lockstep_mix: the gate's 64-bit mixer.
pub fn lockstep_mix(x: u64) -> u64 {
    lockstep_mix_c(x)
}

/// The region pass's thread class (C's PATH_THREAD_PASS).
pub fn pass_thread() -> u32 {
    pass_thread_c()
}

/// The gate's active flag (C's stats.active).
pub fn record_active() -> u32 {
    active_c()
}

/// X4's zone creator 0x7877d0 (the kept C part's tz_record_platform_create; None: not pinned).
pub fn record_create() -> ZoneFn {
    create_c()
}

/// FindZoneAt pinned (the kept C part's tz_record_platform_ready).
pub fn record_ready() -> bool {
    ready_c() != 0
}

/// The caller's image return addresses into `out`, their count (the kept C part's tz_record_platform_stack).
pub fn record_stack(out: &mut [u32]) -> u32 {
    stack_c(out.as_mut_ptr(), out.len() as c_uint)
}

/// The region pass's park at a request: 1 synced, 0 not, 2 timeout (the kept C part's
/// tz_record_platform_synced).
pub fn record_synced() -> i32 {
    synced_c()
}

/// A return address's request site (the kept C part's tz_site).
pub fn site_of(ret: usize) -> u32 {
    site_c(ret)
}

/// FindZoneAt: the tests' stand-in or X4's (the kept C part's tz_zone_at; None: none).
pub fn zone_at() -> ZoneFn {
    zone_at_c()
}

/// Arms 'live' (the kept C part's tz_live_arm: 1 armed, or the gate's active flag on a rerun).
pub fn live_arm() -> i32 {
    live_arm_c()
}

/// Arms 'near' (the kept C part's tz_near_arm: 1 armed, or the gate's active flag on a rerun).
pub fn near_arm() -> i32 {
    near_arm_c()
}

/// A C pointer as an address.
fn at<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// C's tz_row: the row of `index` into `out`.
fn row_c(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let mut text = Row::begin_c(out, capacity);
    row(index, &mut text)
}

/// C's tz_record_slot: the slot of (sector, position) (*found 1) or the empty slot ending its probe
/// (*found 0); UINT_MAX: full.
fn record_slot_c(sector: u64, position: *const u32, found: *mut c_int) -> c_uint {
    let at = x4::ffi::get(position.cast::<[u32; 3]>());
    let answer = STATE.record.entries.with_mut(|entries| record_keep::slot(entries, sector, &at));
    x4::ffi::put(found, flag(matches!(answer, Some((_, true)))));
    answer.map_or(c_uint::MAX, |(i, _)| i as c_uint)
}

/// C's tz_record_remove_at: the entry at `i` out (under the lock), its zone into *gone.
fn record_remove_at_c(i: c_uint, gone: *mut i64) {
    x4::ffi::put(gone, STATE.record.entries.with_mut(|entries| record_keep::remove_at(entries, i as usize)));
}

/// C's tz_status: the row's length, 0 when it does not fit.
fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut text = Row::begin_c(out, capacity);
    if status_write(&mut text) { text.length() } else { 0 }
}

x4::c_api! {
    module "determinism/navigation/tempzone_order" prefix x4tzo;
    state {
        tz_mode: c_int = STATE.arm.mode;
        tz_installed: c_int = STATE.arm.installed;
        tz_restored: c_int = STATE.arm.restored;
        tz_blocked: c_int = STATE.arm.blocked;
        tz_open: c_int = STATE.arm.open;
        tz_active: Volatile<c_long> = STATE.arm.active;
        tz_original_word: u64 = STATE.arm.original_word;
        tz_patched_word: u64 = STATE.arm.patched_word;
        tz_saved_zone: u64 = STATE.arm.saved_zone;
        tz_saved_flag: c_long = STATE.arm.saved_flag;
        tz_stage: CText = STATE.arm.stage;
        tz_noted: Volatile<i64> = STATE.asks.noted;
        tz_rows: Volatile<i64> = STATE.asks.rows;
        tz_failures: Volatile<i64> = STATE.asks.failures;
        tz_finds: Volatile<i64> = STATE.asks.finds;
        tz_misses: Volatile<i64> = STATE.asks.misses;
        tz_creates: Volatile<i64> = STATE.asks.creates;
        tz_unblocked: Volatile<i64> = STATE.asks.unblocked;
        tz_other_creates: Volatile<i64> = STATE.asks.other_creates;
        tz_other_made: Volatile<i64> = STATE.asks.other_made;
        tz_other_in_pass: Volatile<i64> = STATE.asks.other_in_pass;
        tz_outside: Volatile<i64> = STATE.asks.outside;
        tz_passes: u64 = STATE.slot.passes;
        tz_blocks: u64 = STATE.slot.blocks;
        tz_opens: u64 = STATE.slot.opens;
        tz_cleared: u64 = STATE.slot.cleared;
        tz_granted: u64 = STATE.slot.granted;
        tz_stored: u64 = STATE.slot.stored;
        tz_found: u64 = STATE.slot.found;
        tz_waits: u64 = STATE.slot.waits;
        tz_overflow: u64 = STATE.slot.overflow;
        tz_requests: u64 = STATE.slot.requests;
        tz_max: u64 = STATE.slot.max;
        tz_drew: u64 = STATE.slot.drew;
        tz_unmapped: u64 = STATE.slot.unmapped;
        tz_gone: u64 = STATE.slot.gone;
        tz_candidates: [Candidate; 256] = STATE.tables.candidates;
        tz_ring: [ZoneRow; 4096] = STATE.tables.ring;
        tz_pending: [Pending; 1024] = STATE.pending.entries;
        tz_pending_lock: Volatile<c_long> = STATE.pending.lock;
        tz_other_same: Volatile<i64> = STATE.pending.other_same;
        tz_pending_evicted: Volatile<i64> = STATE.pending.evicted;
        tz_live: c_int = STATE.live.on;
        tz_live_checks: u64 = STATE.live.checks;
        tz_live_covered: u64 = STATE.live.covered;
        tz_live_kinds: u64 = STATE.live.kinds;
        tz_live_early: u64 = STATE.live.early;
        tz_near: c_int = STATE.near.on;
        tz_near_asks: Volatile<i64> = STATE.near.asks;
        tz_records: [Record; 4096] = STATE.record.entries;
        tz_record_lock: Volatile<c_long> = STATE.record.lock;
        tz_record: c_int = STATE.record.on;
        tz_rec_held: c_uint = STATE.record.held;
        tz_rec_max: c_uint = STATE.record.max;
        tz_rec_live: Volatile<i64> = STATE.record.live;
        tz_rec_kinds: Volatile<i64> = STATE.record.kinds;
        tz_rec_dropped: Volatile<i64> = STATE.record.dropped;
        tz_rec_unsynced: Volatile<i64> = STATE.record.unsynced;
        tz_rec_sweeps: Volatile<i64> = STATE.record.sweeps;
        tz_rec_timeout: Volatile<i64> = STATE.record.timeout;
        tz_rec_named: Volatile<i64> = STATE.record.named;
        tz_rec_nameless: Volatile<i64> = STATE.record.nameless;
        tz_rec_owned: Volatile<i64> = STATE.record.owned;
        tz_timeout_tick: u64 = STATE.record.timeout_tick;
        tz_unsynced_stack: [u32; 10] = STATE.record.unsynced_stack;
        tz_unsynced_depth: c_uint = STATE.record.unsynced_depth;
        tz_unsynced_tick: u64 = STATE.record.unsynced_tick;
        tz_last_ret: usize = STATE.tests.last_ret;
        tz_original_override: Option<extern "C" fn(*mut c_void, *mut i64, *const c_void, u8) -> *mut i64> =
            STATE.tests.original;
        tz_release_override: Option<extern "C" fn(*mut i64)> = STATE.tests.release;
        tz_zone_at_override: Option<extern "C" fn(*mut c_void, *mut i64, *const c_void) -> *mut i64> =
            STATE.tests.zone_at;
        tz_record_synced_override: Option<extern "C" fn() -> c_int> = STATE.tests.synced;
        tz_create_override: Option<extern "C" fn(*mut c_void, *mut i64, *const c_void) -> *mut i64> =
            STATE.tests.create;
    }
    functions {
        fn tz_zone_kind_ok(zone: *mut u8) -> c_int = flag(zone_kind_ok(at(zone)));
        fn tz_active_view(zone: *const u8) -> c_int = flag(active_view(at(zone)));
        fn tz_live_sector(zone: *const u8) -> *mut u8 = live_sector(at(zone)).as_c();
        fn tz_attached(zone: *const u8) -> c_int = flag(attached(at(zone)));
        fn tz_is_active(zone: *const u8) -> c_int = flag(is_active(at(zone)));
        fn tz_addref(zone: *mut u8) = addref(at(zone));
        fn tz_destroyed(zone: *const u8) -> c_int = flag(destroyed(at(zone)));
        fn tz_append(r: *const ZoneRow) = append(x4::ffi::get(r));
        fn tz_note(sector: *mut c_void, position: *const c_void, site: u32) =
            note(at(sector), at(position), site);
        fn tz_observe_row(
            kind: u8,
            sector: *mut c_void,
            position: *const c_void,
            site: u32,
            zone: i64,
            thread: c_uint
        ) =
            observe_row(kind, at(sector), at(position), site, zone, thread);
        fn tz_record_row(
            kind: u8,
            sector: *mut c_void,
            position: *const c_void,
            site: u32,
            zone: i64,
            thread: c_uint
        ) =
            observe_row(kind, at(sector), at(position), site, zone, thread);
        fn tz_row(index: u64, out: *mut c_char, cap: usize) -> c_int = row_c(index, out, cap);
        fn tz_pending_take(sector: *mut c_void, position: *const c_void, out: *mut i64) -> c_int =
            flag(pending_keep::take(at(sector), at(position), at(out)).is_some());
        fn tz_pending_add(sector: *mut c_void, position: *const c_void, zone: i64) =
            pending_keep::add(at(sector), at(position), zone);
        fn tz_pending_clear() = pending_keep::clear();
        fn tz_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
        fn tz_record_enter() = record_keep::enter();
        fn tz_record_leave() = record_keep::leave();
        fn tz_record_slot(sector: u64, position: *const u32, found: *mut c_int) -> c_uint =
            record_slot_c(sector, position, found);
        fn tz_record_remove_at(i: c_uint, gone: *mut i64) = record_remove_at_c(i, gone);
        fn tz_record_add(sector: u64, position: *const u32, zone: i64) -> c_int =
            flag(record_keep::add(sector, &x4::ffi::get(position.cast::<[u32; 3]>()), zone));
        fn tz_record_sweep(all: c_int) = record_keep::sweep(all != 0);
        fn tz_record_clear() = record_keep::clear();
        fn tz_record_reset() = record_keep::reset();
        fn tz_record_run(
            original: Option<extern "C" fn(*mut c_void, *mut i64, *const c_void, u8) -> *mut i64>,
            ret: usize,
            sector: *mut c_void,
            out: *mut i64,
            position: *const c_void,
            thread: c_uint
        ) -> *mut i64 = record_keep::run(original, ret, at(sector), at(out), at(position), thread);
        fn tz_record_arm() -> c_int = record_keep::arm();
    }
    lua {
        lua_tempzone_order = lua_export::tempzone_order;
        lua_tempzone_record = lua_export::tempzone_record;
        lua_tempzone_live = lua_export::tempzone_live;
        lua_tempzone_near = lua_export::tempzone_near;
        lua_tempzone_order_status = lua_export::tempzone_order_status;
        lua_tempzone_order_row = lua_export::tempzone_order_row;
    }
    imports {
        fn arm_c(mode: c_int) -> c_int = "tz_arm(mode, path_options)";
        fn live_arm_c() -> c_int = "tz_live_arm()";
        fn near_arm_c() -> c_int = "tz_near_arm()";
        fn issued_c() -> u64 = "stats.issued";
        fn is_class_c(component: *mut u8, klass: c_uint) -> c_int = "tz_is_class(component, klass)";
        fn release_c(reference: *mut i64) = "tz_release_ref(reference)";
        fn note_zone_c(zone: *mut u8) -> c_int = "created_note_zone(zone)";
        fn record_owned_c(sector: u64, zone: i64) -> c_int = "tz_record_owned(sector, zone)";
        fn key_c(runtime: u64, klass: *mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn thread_name_c(thread: c_uint) -> *const c_char = "path_thread_name(thread)";
        fn waits_c(waits: *mut i64, max_us: *mut i64) = "tz_record_platform_waits(waits, max_us)";
        fn lockstep_mix_c(x: u64) -> u64 = "lockstep_mix(x)";
        fn pass_thread_c() -> c_uint = "PATH_THREAD_PASS";
        fn active_c() -> c_uint = "stats.active";
        fn create_c() -> Option<extern "C" fn(*mut c_void, *mut i64, *const c_void) -> *mut i64> =
            "tz_record_platform_create()";
        fn ready_c() -> c_int = "tz_record_platform_ready()";
        fn stack_c(out: *mut u32, n: c_uint) -> c_uint = "tz_record_platform_stack(out, n)";
        fn synced_c() -> c_int = "tz_record_platform_synced()";
        fn site_c(ret: usize) -> u32 = "tz_site(ret)";
        fn zone_at_c() -> Option<extern "C" fn(*mut c_void, *mut i64, *const c_void) -> *mut i64> =
            "tz_zone_at()";
    }
    constants {
        TZ_CANDIDATES = CANDIDATES;
        TZ_RING = RING;
        TZ_PENDING = PENDING;
        TZ_PENDING_TICKS = PENDING_TICKS;
        TZ_RECORD_CAP = RECORD_CAP;
        TZ_RECORD_LIMIT = RECORD_LIMIT;
        TZ_UNSYNCED_FRAMES = UNSYNCED_FRAMES;
        TZ_STOP_REASON = STOP_REASON;
        TZ_DESTROYED = DESTROYED;
        TZ_CLASS_ZONE = CLASS_ZONE;
        TZ_CLASS_SKIPPED = CLASS_SKIPPED;
        TZ_CLASS_SECTOR = CLASS_SECTOR;
        TZ_COMPONENT_FLAGS = component::FLAGS;
        TZ_PARENT = component::PARENT.offset;
        TZ_VIEW = component::global::VIEW_CACHE_INDEX.rva;
        TZ_OFF = MODE_OFF;
        TZ_ORDER = MODE_ORDER;
        TZ_OBSERVE = MODE_OBSERVE;
        TZ_ROW_GRANT = ROW_GRANT;
        TZ_ROW_WAIT = ROW_WAIT;
        TZ_ROW_CREATE = ROW_CREATE;
        TZ_ROW_OTHER = ROW_OTHER;
        TZ_ROW_COVERED = ROW_COVERED;
        TZ_ROW_UNSYNCED = ROW_UNSYNCED;
        TZ_ROW_TIMEOUT = ROW_TIMEOUT;
        WORLD_KEY_SAVED = WORLD_KEY_SAVED;
        WORLD_KEY_CREATED = WORLD_KEY_CREATED;
        WORLD_KEY_NONE = WORLD_KEY_NONE;
    }
    layouts {
        type tz_candidate_t = Candidate { sector: sector, runtime: runtime, position: position, site: site };
        type tz_row_t = ZoneRow {
            tick: tick, sector: sector, zone: zone, set: set, position: position, site: site, n: n,
            draws: draws, kind: kind, thread: thread, klass: klass, active: active,
        };
        type tz_pending_t = Pending { sector: sector, tick: tick, position: position, zone: zone };
        type tz_record_t = Record { sector: sector, position: position, owned: owned, zone: zone };
    }
    c_includes {
        "determinism/navigation/tempzone_order/c_kept_sites.h";
        "determinism/navigation/tempzone_order/c_kept_slot.h";
        "determinism/navigation/tempzone_order/c_kept_hook.h";
    }
}

/// The C arrays' sizes are the Rust tables'.
const _: () = assert!(CANDIDATES == 256 && RING == 4096 && PENDING == 1024 && RECORD_CAP == 4096);
/// The unsynced stack's size is C's.
const _: () = assert!(UNSYNCED_FRAMES == 10);
