//! What the C unit sees of the Gravidar posts while C code still reads it (tools/dev/rust_shell.py).
use core::ffi::{c_char, c_int};
use core::sync::atomic::Ordering;

use x4::c::{Opaque, Volatile, flag, refer_slice, slice_mut};
use crate::win_ffi::c_long;
use x4::{Address, Row};

use super::lua_export as methods;
use super::state::{
    CHUNK, ENTRIES_MAX, ENTRY_BYTES, GROUP_BYTES, Item, KEY_CREATED, KEY_NONE, KEY_SAVED, LIST, PostRow,
    RING, SET_MAX, STATE, TICK_ROWS,
};
use super::{posts_arm as arm, posts_log as note, rows_write as rows, status_write as status};

x4::c_api! {
    module "determinism/scripts/radar/gravidar_posts" prefix x4gpost;
    state {
        gpost_armed: i32 = STATE.armed;
        gpost_active: Volatile<c_long> = STATE.active;
        gpost_busy: Volatile<c_long> = STATE.busy;
        gpost_probe_unit: u64 = STATE.probe_unit;
        gpost_probe_contact: u64 = STATE.probe_contact;
        gpost_probe_runtime: u64 = STATE.probe_runtime;
        gpost_find_override: Option<extern "C" fn(Opaque, u64, u32) -> Opaque> = STATE.find_override;
        gpost_ring: [PostRow; 4096] = STATE.ring;
        gpost_rows: Volatile<i64> = STATE.rows;
        gpost_posts: u64 = STATE.posts;
        gpost_changes: u64 = STATE.changes;
        gpost_timers: u64 = STATE.timers;
        gpost_dropped: u64 = STATE.dropped;
        gpost_unmapped: u64 = STATE.unmapped;
        gpost_failures: u64 = STATE.failures;
        gpost_oversize: u64 = STATE.oversize;
        gpost_digest: u64 = STATE.digest;
        gpost_homeless: u64 = STATE.homeless;
        gpost_absent: u64 = STATE.absent;
    }
    functions {
        fn gpost_bits(f: f32) -> u32 = f.to_bits();
        fn gpost_list(out: *mut c_char, cap: usize, items: *const Item, count: u32) -> c_int = rows::list(slice_mut(out.cast::<u8>(), cap), refer_slice(items, LIST), count);
        fn gpost_arm(keyed: c_int) -> c_int = flag(arm::arm(keyed != 0));
        fn gpost_note(unit: Opaque, result: Opaque, saved: u64, klass: u32) = note::note(Address::new(unit.value()), Address::new(result.value()), saved, klass);
        fn gpost_restore() = arm::restore();
        fn gpost_status(out: *mut c_char, capacity: usize) -> c_int = status::status(&mut Row::begin_c(out, capacity));
        fn gpost_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = { let count = STATE.rows.load(Ordering::SeqCst); if index as i64 >= count { 0 } else { rows::row(&mut Row::begin_c(out, capacity), index, count) } };
    }
    lua {
        lua_gravidar_posts = methods::gravidar_posts;
        lua_gravidar_posts_probe = methods::gravidar_posts_probe;
        lua_gravidar_posts_status = methods::gravidar_posts_status;
        lua_gravidar_post_row = methods::gravidar_post_row;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn key_all() -> c_int = "InterlockedCompareExchange(&gravidar_key_all, 0, 0)";
        fn world_key(runtime: u64, class: &mut u32) -> u64 = "world_identity_key(runtime, class)";
        fn pilot_reverse(saved: u64) -> u64 = "pilot_reverse(saved)";
        fn created_runtime_of(id: u64) -> u64 = "created_runtime_of(id)";
        fn lockstep_mix(x: u64) -> u64 = "lockstep_mix(x)";
        fn lockstep_seed(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 = "lockstep_seed(domain, tick, actor, stream, ordinal, detail)";
        fn gwide_vector_raw(at: Address, stride: usize, max: usize, bounds: *mut usize) -> c_int = "gwide_vector(at, stride, max, bounds)";
        fn gwide_entry_home_raw(worker: Address, entry: Address, groups: *mut usize, group: &mut u32, wide: &mut u32) -> *const u8 = "gwide_entry_home(worker, entry, groups, group, wide)";
    }
    constants {
        GPOST_RING = RING;
        GPOST_LIST = LIST;
        GPOST_SET_MAX = SET_MAX;
        GPOST_TICK_ROWS = TICK_ROWS;
        GPOST_ENTRIES_MAX = ENTRIES_MAX;
        GPOST_CHUNK = CHUNK;
        GWIDE_ENTRY = ENTRY_BYTES;
        GWIDE_GROUP = GROUP_BYTES;
        WORLD_KEY_SAVED = KEY_SAVED;
        WORLD_KEY_CREATED = KEY_CREATED;
        WORLD_KEY_NONE = KEY_NONE;
    }
    layouts {
        type gpost_item_t = Item { key: key, runtime: runtime, klass: klass, r#type: class_rva, pos: pos, d: distance, bound: bound, vis: visibility, size: size, group: group, flags: flags, state: state, wide: wide };
        type gpost_row_t = PostRow { tick: tick, unit: unit, time: time, now: now, old: old, added: added, removed: removed, edges: edges, pos: pos, range: range, factor: factor, size: size, vis: visibility, group: group, groups: groups, unit_klass: unit_klass, flags: flags, state: state, wide: wide, plus: plus, minus: minus, edge: edge };
    }
}

/// C's `gwide_vector`, with the two-word bounds as an array (the import takes C's `uintptr_t *`).
pub fn gwide_vector(at: Address, stride: usize, max: usize, bounds: &mut [usize; 2]) -> c_int {
    gwide_vector_raw(at, stride, max, bounds.as_mut_ptr())
}

/// C's `gwide_entry_home`, with the groups bounds as an array (the import takes C's `uintptr_t *`).
pub fn gwide_entry_home(
    worker: Address,
    entry: Address,
    groups: &mut [usize; 2],
    group: &mut u32,
    wide: &mut u32,
) -> Address {
    Address::new(gwide_entry_home_raw(worker, entry, groups.as_mut_ptr(), group, wide) as usize)
}
