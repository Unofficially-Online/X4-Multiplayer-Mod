//! What the C unit sees of path determinism while C code still reads it (tools/dev/rust_shell.py).
use x4::c::*;
use crate::win_ffi::{c_long, c_ulong};
use x4::{Address, Cell};

use super::batches_read::admits;
use super::budget_restore::restore;
use super::budget_set::budget_frame;
use super::hashes_compute::{HASH_V, fnv, mix};
use super::items_compute::{collect, elapsed_us, item_order, sort_items};
use super::keys_resolve::{id_epoch, saved};
use super::lua_export;
use super::stamps_write::{frame, refresh_frame};
use super::state::{STATE, TABLES};
use super::status_write::status;
use super::types::{BUDGET_BIT, BUDGET_LIFTED, BUDGET_NATIVE, CAPACITY, Class, Item, Member, REFRESH_BIT};
use super::walk_arm::{arm, pins, restamp_arm};

/// C's PATH_DET_CAPACITY (the tables' length).
pub const PATH_DET_CAPACITY: usize = CAPACITY;
/// C's WORLD_KEY_SAVED (determinism/creation/world_identity.h).
pub const KEY_SAVED: u32 = 0;
/// C's WORLD_KEY_CREATED.
pub const KEY_CREATED: u32 = 1;
/// C's WORLD_KEY_NONE.
pub const KEY_NONE: u32 = 2;

/// path_stamp.h's cursor callback (C: unsigned char *(*)(const unsigned char *batch)).
pub type CursorAfter = Option<extern "C" fn(*const u8) -> *mut u8>;
/// A test's stand-in for the client slot (C: unsigned (*)(void)).
pub type SlotTest = Option<extern "C" fn() -> c_uint>;

/// The cursor the pass leaves in `batch` (NULL: the batch's own), through path_stamp.h's callback.
pub fn cursor_after(callback: extern "C" fn(*const u8) -> *mut u8, batch: Address) -> Address {
    Address::new(callback(batch.as_c().cast_const()) as usize)
}

/// The test's client slot.
pub fn slot_test(callback: extern "C" fn() -> c_uint) -> u32 {
    callback()
}

x4::c_api! {
    module "determinism/navigation/path_determinism" prefix x4pdet;
    state {
        path_det_armed: Volatile<c_long> = STATE.switches.armed;
        path_det_budget_applied: c_int = STATE.budget.applied;
        path_det_budget_frames: u64 = STATE.budget.frames;
        path_det_budget_manager: *mut u8 = STATE.budget.manager;
        path_det_budget_restored: c_int = STATE.budget.restored;
        path_det_check_keys: u64 = STATE.keys.checked;
        path_det_collect_us: u64 = STATE.timings.collect_us;
        path_det_created: u64 = STATE.keys.created;
        path_det_created_only: u64 = STATE.keys.created_only;
        path_det_current: u64 = STATE.stamping.current;
        path_det_cursor_after: Option<extern "C" fn(*const u8) -> *mut u8> = STATE.walk.cursor_after;
        path_det_direct: u64 = STATE.stamping.direct;
        path_det_early_calls: u64 = STATE.early.calls;
        path_det_early_count: c_uint = STATE.early.count;
        path_det_early_every: c_uint = STATE.early.every;
        path_det_early_refreshed: u64 = STATE.early.refreshed;
        path_det_early_slot_test: Option<extern "C" fn() -> c_uint> = STATE.early.slot_test;
        path_det_failures: Volatile<i64> = STATE.failures;
        path_det_fast: Volatile<c_long> = STATE.switches.fast;
        path_det_frames: u64 = STATE.stamping.frames;
        path_det_id_count: i64 = STATE.keys.id_count;
        path_det_id_created: u64 = STATE.keys.id_created;
        path_det_id_hits: u64 = STATE.keys.hits;
        path_det_id_table: *const void = STATE.keys.id_table;
        path_det_items: [Item; PATH_DET_CAPACITY] = TABLES.items;
        path_det_items_valid: c_int = STATE.order.valid;
        path_det_key_mismatches: u64 = STATE.keys.mismatches;
        path_det_last_bank: c_uint = STATE.stamping.last_bank;
        path_det_last_count: c_uint = STATE.stamping.last_count;
        path_det_last_time: u64 = STATE.stamping.last_time;
        path_det_lookups: u64 = STATE.keys.lookups;
        path_det_mask: c_uint = STATE.switches.mask;
        path_det_max_total_us: u64 = STATE.timings.max_total_us;
        path_det_order_hash: u64 = STATE.stamping.order_hash;
        path_det_players_last: c_uint = STATE.stamping.players_last;
        path_det_players_total: u64 = STATE.stamping.players_total;
        path_det_rebuilds: u64 = STATE.order.rebuilds;
        path_det_refresh_us: u64 = STATE.timings.refresh_us;
        path_det_restamp: Volatile<c_long> = STATE.switches.restamp;
        path_det_restamped: u64 = STATE.stamping.restamped;
        path_det_reuses: u64 = STATE.order.reuses;
        path_det_seq_valid: c_int = STATE.walk.valid;
        path_det_skipped: u64 = STATE.stamping.skipped;
        path_det_sort_us: u64 = STATE.timings.sort_us;
        path_det_stage: *const c_char = STATE.stage;
        path_det_stale: u64 = STATE.stamping.stale;
        path_det_stamp_hash: u64 = STATE.stamping.stamp_hash;
        path_det_stamped: u64 = STATE.stamping.stamped;
        path_det_total_us: u64 = STATE.timings.total_us;
        path_det_unmapped: u64 = STATE.keys.unmapped;
        path_det_walk_hash: u64 = STATE.walk.hash;
        path_det_walk_players: c_uint = STATE.walk.players;
        path_det_walk_thread: Volatile<c_ulong> = STATE.walk.thread;
        path_det_walking: Volatile<c_long> = STATE.walk.inside;
    }
    functions {
        fn path_det_admits(vtable: *const u8, nav_vtable: *const u8) -> c_int =
            flag(admits(Address::new(vtable as usize), Address::new(nav_vtable as usize)));
        fn path_det_arm(mask: c_uint) -> c_int = flag(arm(mask));
        fn path_det_budget_frame(manager: *mut u8) -> c_int = flag(budget_frame(Address::new(manager as usize)));
        fn path_det_collect(manager: *mut u8, nav_vtable: *const u8, count: *mut c_uint, skipped: *mut u64) -> c_int = {
            // C writes *count first and *skipped at the walk's end: a NULL one faults (the process ends here at once).
            let count = slice_mut(count, 1).first_mut().expect("count");
            let skipped = slice_mut(skipped, 1).first_mut().expect("skipped");
            collect(Address::new(manager as usize), Address::new(nav_vtable as usize), count, skipped)
        };
        fn path_det_elapsed_us(from: LargeInteger, to: LargeInteger) -> u64 = elapsed_us(from.0, to.0);
        fn path_det_fnv(hash: u64, data: *const void, size: usize) -> u64 = {
            // C reads data[0..size]: NULL with a size faults (the process ends here); NULL with 0 reads nothing.
            assert!(size == 0 || !data.is_null(), "data");
            fnv(hash, slice(data.cast::<u8>(), size))
        };
        fn path_det_frame(manager: *mut u8) -> c_int = flag(frame(Address::new(manager as usize)));
        fn path_det_id_epoch(table: *mut *const void, count: *mut i64, created: *mut u64, generation: *mut c_uint) =
            id_epoch(refer(table.cast_const().cast::<Cell<Address>>()).expect("table"),
                     refer(count.cast_const().cast::<Cell<i64>>()).expect("count"),
                     refer(created.cast_const().cast::<Cell<u64>>()).expect("created"),
                     refer(generation.cast_const().cast::<Cell<u32>>()).expect("gen"));
        fn path_det_item_order(a: *const void, b: *const void) -> c_int =
            item_order(refer(a.cast::<Item>()).expect("a"), refer(b.cast::<Item>()).expect("b"));
        fn path_det_mix(hash: u64, word: u64) -> u64 = mix(hash, word);
        fn path_det_pins() -> c_int = flag(pins());
        fn path_det_refresh_frame(refresh: Option<extern "C" fn(Opaque)>, sync: Option<extern "C" fn()>,
                                  manager: *mut u8, tls: *mut u8, nav_vtable: *const u8,
                                  read_bank: *const Volatile<u32>) -> c_int =
            flag(refresh_frame(refresh, sync, Address::new(manager as usize), Address::new(tls as usize),
                               Address::new(nav_vtable as usize), Address::new(read_bank as usize)));
        fn path_det_restamp_arm() -> c_int = flag(restamp_arm());
        fn path_det_restore() = restore();
        fn path_det_saved(e: *const Member, generation: c_uint, agent: *const u8, object: *const u8, runtime: u64,
                          klass: *mut c_uint, lookups: *mut u64, hits: *mut u64, sealed_miss: *mut u8) -> u64 =
            saved(refer(e).expect("member"), generation, Address::new(agent as usize), Address::new(object as usize), runtime,
                  slice_mut(klass, 1).first_mut().expect("klass"),
                  refer(lookups.cast_const().cast::<Cell<u64>>()).expect("lookups"),
                  refer(hits.cast_const().cast::<Cell<u64>>()).expect("hits"),
                  slice_mut(sealed_miss, 1).first_mut().expect("sealed_miss"));
        fn path_det_sort_items(items: *mut Item, n: c_uint) = sort_items(slice_mut(items, n as usize), n as usize);
        fn path_det_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status);
    }
    lua {
        lua_path_determinism = lua_export::path_determinism;
        lua_path_determinism_restamp = lua_export::path_determinism_restamp;
        lua_path_determinism_fast = lua_export::path_determinism_fast;
        lua_path_determinism_early = lua_export::path_determinism_early;
        lua_path_determinism_status = lua_export::path_determinism_status;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn stats_slot() -> c_uint = "stats.slot";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn ui_thread() -> u32 = "ui_thread";
        fn path_installed() -> c_int = "path_installed";
        fn path_options() -> c_uint = "path_options";
        fn accept_ui() -> c_int = "accept_ui()";
        fn pslot_canonical_vtable(vtable: usize) -> usize = "pslot_canonical_vtable(vtable)";
        fn world_identity_count() -> i64 = "InterlockedCompareExchange64(&world_identity_count, 0, 0)";
        fn world_identity_generation() -> u64 = "world_identity_generation()";
        fn world_identities() -> Address = "(unsigned char *)world_identities";
        fn world_identity_sealed() -> c_long = "world_identity_sealed";
        fn world_key_portable() -> c_int = "world_key_portable()";
        fn created_lookup(runtime: u64) -> u64 = "created_lookup(runtime)";
        fn world_identity_key(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn nrw_walk_refresh() -> Option<extern "C" fn(Opaque)> = "(path_det_refresh_fn)nrw_walk_refresh()";
    }
    constants {
        PATH_DET_CAPACITY = CAPACITY;
        PATH_DET_REFRESH_BIT = REFRESH_BIT;
        PATH_DET_BUDGET_BIT = BUDGET_BIT;
        PATH_DET_BUDGET_LIFTED = BUDGET_LIFTED;
        PATH_DET_BUDGET_NATIVE = BUDGET_NATIVE;
        PATH_DET_HASH_V = HASH_V;
        PATH_DET_SAVED = Class::SAVED.value();
        PATH_DET_CREATED = Class::CREATED.value();
        PATH_DET_LOCAL = Class::LOCAL.value();
        WORLD_KEY_NONE = KEY_NONE;
        WORLD_KEY_SAVED = KEY_SAVED;
        WORLD_KEY_CREATED = KEY_CREATED;
    }
    layouts {
        type path_det_item = Item { id: id, controller: controller, klass: klass };
        type path_det_member = Member { node: node, agent: agent, object: object, controller: controller,
            runtime: runtime, saved: saved, admitted: admitted, klass: klass, gen: generation, sealed_miss: sealed_miss };
    }
}
