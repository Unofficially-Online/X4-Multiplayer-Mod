//! What the C unit sees of shape order while C code still reads it (tools/dev/rust_shell.py): the state the tests
//! set, the functions gate.c, the step watch, character_play and the tests call, the six hooks X4 calls through
//! the stubs, and the neighbours' C this module asks for (gate.c's frame state, world_created's guarded read,
//! view_points' compare-and-swap, the build table's expected bytes).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Opaque, Volatile};
use x4::c::{flag, is, refer, row};
use x4::data::asset_manager::global::{INSTANCE, QUEUE_LOCK, SYNC_LOAD_SEMAPHORE, TYPE_LIMITS};
use x4::data::asset_manager::proposed::function::QUEUE_LOAD;
use x4::data::asset_manager::proposed::{ENTRY_SIZE, LOADING, QUEUE_STRIDE, QUEUE_SYNC_FLAGS, TABLES};
use x4::data::asset_queue::proposed::DEPTH;
use x4::data::collision_description::proposed::{MESH_KEY, SHAPE_KEY};
use x4::data::collision_file_cache::proposed::function::{REQUEST_MESH_FILE, REQUEST_SHAPE_FILE};
use x4::data::collision_file_cache::proposed::{MESH_FILES, SHAPE_FILES};
use x4::data::jolt_body_interface::proposed::function::NOTIFY_SHAPE_CHANGED;
use x4::data::jolt_mutable_compound_shape::proposed::SUB_SHAPE_SIZE;
use x4::data::jolt_mutable_compound_shape::proposed::function::{
    ADD_SHAPE, CALCULATE_SUB_SHAPE_BOUNDS, REMOVE_SHAPE,
};
use x4::data::physics_scene::proposed::SYNC_BODIES;
use x4::data::physics_scene::proposed::function::STEP_PREPASS;
use x4::hook::Code;
use x4::image::{address, read_global};
use x4::mem::Plain;
use x4::patch::CodePage;
use x4::thread::Handle;
use x4::{Address, Row};

use super::file_find::{cached, entry};
use super::hang_write::{set_base, write_hang};
use super::hook_arm::{arm, page_fits, write_stubs};
use super::hook_restore::{restore, swap_call};
use super::keep_set::{layout_ok, set_keep};
use super::lua_export;
use super::notify_filter::filter_update;
use super::prepass_apply::{repeat_prepass, sync_first};
use super::removal_latch::{apply_append, latch_removal};
use super::request_filter::load_missing;
use super::site_verify::{call_state, check, owned, pins_ok, rel_to, stub, stubs_owned};
use super::state::STATE;
use super::status_write::{write_move_row, write_status};
use super::types::{CALLS, Call, MAX_CHILDREN, MoveRow, OFF, PLACE, QUEUES, RING, Removal, SCENES, SEEN};
use super::types::{STOP_REASON, STUB_SIZE, SYNC, TYPES, WAIT, WAIT_MS};

/// Jolt's RemoveShape (C's sorder_remove_fn): compound, index.
pub type RemoveFn = extern "C" fn(*mut c_void, u32);
/// The engine's append-only AddShape (C's sorder_add_fn): compound, position, rotation, shape, two words.
pub type AddFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void, u64, u64) -> u64;
/// CalculateSubShapeBounds (C's sorder_bounds_fn): compound, first index, count.
pub type BoundsFn = extern "C" fn(*mut c_void, u32, u32);
/// Scene::Step's pre-pass (C's sorder_pass_fn): scene.
pub type PassFn = extern "C" fn(*mut c_void);
/// The shape builder's file lookup (C's sorder_request_fn): cache, description, and five words passed on.
pub type RequestFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void, u64, u64, u64) -> u64;
/// The asset manager's load queue (C's sorder_queue_fn): manager, the key, the flags.
pub type QueueFn = extern "C" fn(*mut c_void, *const u64, u32) -> u8;
/// Synchronous asset load with a four-word request on the calling thread.
pub type DirectFn = extern "C" fn(*mut c_void, *const u32);
/// NotifyShapeChanged (C's sorder_notify_fn): interface, body id, previous centre of mass, update, activation.
pub type NotifyFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u64, u64);

/// The engine's synchronous load: the queue, the manager, the queue's lock, the loader's semaphore and the
/// per-type table sizes (C's sorder_loader; the tests and character_play build their own).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Loader {
    /// The load queue (X4's, or a test's).
    pub queue: Option<QueueFn>,
    /// The asset manager (NULL before X4 made it).
    pub manager: Address,
    /// The queue's CRITICAL_SECTION.
    pub lock: Address,
    /// The semaphore the loader releases after a synchronous file.
    pub done: Option<Handle>,
    /// The per-type table sizes.
    pub limits: Address,
    /// Checked direct target for collision requests, absent for queued loads.
    pub direct: Option<DirectFn>,
}

/// The patched call `i`'s RVA and X4's callee, from the facts (the calls table's rows in C's order).
pub const fn call_of(i: usize) -> Call {
    use x4::data::collision_file_cache::proposed::site::{
        BUILDER_MESH_REQUEST_CALL, BUILDER_SHAPE_REQUEST_CALL,
    };
    use x4::data::physics_body_record::proposed::site::{
        APPLY_SHAPE_ADD_CALL, APPLY_SHAPE_NOTIFY_CALL, APPLY_SHAPE_REMOVE_CALL,
    };
    use x4::data::physics_scene::proposed::site::STEP_PREPASS_CALL_BA65D;
    let site = match i {
        0 => &APPLY_SHAPE_REMOVE_CALL,
        1 => &APPLY_SHAPE_ADD_CALL,
        2 => &STEP_PREPASS_CALL_BA65D,
        3 => &BUILDER_SHAPE_REQUEST_CALL,
        4 => &BUILDER_MESH_REQUEST_CALL,
        _ => &APPLY_SHAPE_NOTIFY_CALL,
    };
    Call { rva: site.rva, target: site.target }
}

/// The value at `at` by world_created's guarded copy (an access violation fails it); None when it faulted.
pub fn created<T: Plain + Default>(at: Address) -> Option<T> {
    let mut value = T::default();
    let dest = (&mut value as *mut T).cast::<c_void>();
    if is(created_read(at.as_c().cast_const().cast(), dest, size_of::<T>())) { Some(value) } else { None }
}

/// C's InterlockedIncrement of the 32-bit count at `at` (X4's file reference).
pub fn increment_i32(at: Address) {
    interlocked_increment(at.as_c().cast());
}

/// The running build's expected bytes at a 9.00 RVA (C's `!memcmp(X4P(rva), X4EXPECT(rva, bytes, n), n)`).
pub fn expected_bytes_at(rva: u32, bytes: &[u8]) -> bool {
    is(expect_same(rva, bytes.as_ptr(), bytes.len()))
}

/// Four bytes at a 9.00 RVA swapped by view_points' compare-and-swap.
pub fn swap_rel(rva: u32, expected: [u8; 4], value: [u8; 4]) -> bool {
    is(view_cas_bytes(rva, expected.as_ptr(), value.as_ptr(), 4))
}

/// The loader's queue called with `key` and the synchronous load's flags; its byte answer.
pub fn queue_load(loader: &Loader, key: u64) -> u8 {
    let at = key;
    let queue = loader.queue.expect("sorder_loader.queue");
    queue(loader.manager.as_c().cast(), &at, QUEUE_SYNC_FLAGS)
}

/// The image is loaded (C's `image`).
pub fn image_loaded() -> bool {
    !x4::image::base().is_null()
}

/// The stub page as a code page (None before it exists).
pub fn stub_page() -> Option<CodePage<STUB_SIZE>> {
    CodePage::from_c(STATE.stubs.get().as_c())
}

/// A fresh page of `size` bytes every patched call reaches (C's sorder_alloc_near); NULL when none.
pub fn alloc_stub_page(size: usize) -> Address {
    let anchor = x4::image::p(STATE.calls.at(0).rva);
    Address::new(x4::patch::alloc_near(anchor, size, |page| page_fits(page as usize, size)) as usize)
}

/// The hook stub `i` jumps to (C's sorder_target).
pub fn target_code(i: usize) -> Code {
    match i {
        0 => Code::of::<RemoveFn>(c_functions::sorder_remove),
        1 => Code::of::<AddFn>(c_functions::sorder_add),
        2 => Code::of::<PassFn>(c_functions::sorder_prepass),
        3 => Code::of::<RequestFn>(c_functions::sorder_shape_request),
        4 => Code::of::<RequestFn>(c_functions::sorder_mesh_request),
        _ => Code::of::<NotifyFn>(c_functions::sorder_notify),
    }
}

/// The engine's own synchronous load (C's sorder_native_loader): unreadable words stay NULL.
pub fn native_loader() -> Loader {
    Loader {
        queue: Some(QUEUE_LOAD.as_c_fn::<QueueFn>()),
        manager: read_global::<usize>(&INSTANCE).map_or(Address::NULL, Address::new),
        lock: address(QUEUE_LOCK.rva),
        done: read_global::<usize>(&SYNC_LOAD_SEMAPHORE).and_then(|h| Handle::from_raw(h as *mut c_void)),
        limits: address(TYPE_LIMITS.rva),
        direct: None,
    }
}

/// Only the two collision lookups opt into loading on the step thread.
fn shape_loader() -> Loader {
    let mut loader = native_loader();
    if direct_allowed() != 0 {
        direct_target(&mut loader);
    }
    loader
}

/// Run the direct request without the queue lock or semaphore.
pub fn direct_load(loader: &Loader, direct: DirectFn, key: u64) {
    let request = direct_request(key);
    direct(loader.manager.as_c().cast(), request.as_ptr());
}

/// The two key words followed by flags and the queue number.
fn direct_request(key: u64) -> [u32; 4] {
    [key as u32, (key >> 32) as u32, QUEUE_SYNC_FLAGS, 3]
}

/// An address C passed.
fn at(pointer: *const c_void) -> Address {
    Address::new(pointer as usize)
}

/// A shape or mesh lookup: a missing file loaded first ('sync'), then the original.
#[allow(clippy::too_many_arguments)]
fn request(
    original: RequestFn,
    loader: Option<&Loader>,
    (cache, desc): (*mut c_void, *mut c_void),
    (key_at, map): (usize, usize),
    (r8, r9): (*mut c_void, *mut c_void),
    (a5, a6, a7): (u64, u64, u64),
    timeout_ms: u32,
) -> u64 {
    load_missing(loader, at(cache), at(desc), key_at, map, timeout_ms);
    original(cache, desc, r8, r9, a5, a6, a7)
}

x4::c_api! {
    module "determinism/physics/shape_order" prefix x4sorder;
    state {
        sorder_installed: c_int = STATE.installed;
        sorder_restored: c_int = STATE.restored;
        sorder_mode: c_int = STATE.mode;
        sorder_done: c_uint = STATE.done;
        sorder_stubs: *mut u8 = STATE.stubs;
        sorder_calls: [Call; 6] = STATE.calls;
        sorder_cur: Removal = STATE.current;
        sorder_ring: [MoveRow; 4096] = STATE.ring;
        sorder_rows: Volatile<i64> = STATE.rows;
        sorder_failures: Volatile<i64> = STATE.failures;
        sorder_stage: *const c_char = STATE.stage;
        sorder_removals: u64 = STATE.counts.removals;
        sorder_moves: u64 = STATE.counts.moves;
        sorder_appends: u64 = STATE.counts.appends;
        sorder_native: u64 = STATE.counts.native;
        sorder_tick: u64 = STATE.counts.tick;
        sorder_frame_moves: u64 = STATE.counts.frame_moves;
        sorder_waits: u64 = STATE.counts.waits;
        sorder_wait_passes: u64 = STATE.counts.wait_passes;
        sorder_wait_us: u64 = STATE.counts.wait_us;
        sorder_wait_max_us: u64 = STATE.counts.wait_max_us;
        sorder_last_pending: u64 = STATE.counts.last_pending;
        sorder_given_up: u64 = STATE.counts.given_up;
        sorder_given_up_file: u64 = STATE.counts.given_up_file;
        sorder_late: u64 = STATE.counts.late;
        sorder_late_file: u64 = STATE.counts.late_file;
        sorder_behind_file: u64 = STATE.counts.behind_file;
        sorder_requests: u64 = STATE.counts.requests;
        sorder_cached_hits: u64 = STATE.counts.cached_hits;
        sorder_loads: u64 = STATE.counts.loads;
        sorder_load_us: u64 = STATE.counts.load_us;
        sorder_load_max_us: u64 = STATE.counts.load_max_us;
        sorder_passed: u64 = STATE.counts.passed;
        sorder_alt_keys: u64 = STATE.counts.alt_keys;
        sorder_mass_forced: u64 = STATE.counts.mass_forced;
        sorder_resident: u64 = STATE.counts.resident;
        sorder_invalid: u64 = STATE.counts.invalid;
        sorder_unloaded: u64 = STATE.counts.unloaded;
        sorder_boot_moves: u64 = STATE.counts.boot_moves;
        sorder_boot_forced: u64 = STATE.counts.boot_forced;
        sorder_boot_loads: u64 = STATE.counts.boot_loads;
        sorder_boot_native: u64 = STATE.counts.boot_native;
        sorder_scenes_seen: [Opaque; 16] = STATE.scenes.seen;
        sorder_scenes_count: c_uint = STATE.scenes.count;
        sorder_scene_syncs: u64 = STATE.scenes.syncs;
        sorder_sync_tick: u64 = STATE.scenes.sync_tick;
        sorder_sync_tick_set: c_int = STATE.scenes.sync_tick_set;
        sorder_keep_on: c_int = STATE.files.keep_on;
        sorder_seen: [u64; 65536] = STATE.files.seen;
        sorder_seen_flags: [u8; 65536] = STATE.files.seen_flags;
        sorder_files: u64 = STATE.files.files;
        sorder_first_loads: u64 = STATE.files.first_loads;
        sorder_repeat_loads: u64 = STATE.files.repeat_loads;
        sorder_held: u64 = STATE.files.held;
        sorder_held_full: u64 = STATE.files.held_full;
        sorder_direct: u64 = STATE.counts.direct;
        sorder_waiting: Volatile<i64> = STATE.hang.waiting;
        sorder_hang_types: [u32; 16] = STATE.hang.types;
        sorder_hang_loads: u64 = STATE.hang.loads;
        sorder_hang_us: u64 = STATE.hang.us;
    }
    functions {
        fn sorder_remove_with(original: Option<extern "C" fn(*mut c_void, u32)>, compound: *mut u8, index: u32) = {
            original.expect("sorder_remove_with original")(compound.cast(), index);
            latch_removal(at(compound.cast()), index);
        };
        fn sorder_add_with(
            original: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void, u64, u64) -> u64>,
            bounds: Option<extern "C" fn(*mut c_void, u32, u32)>,
            compound: *mut u8,
            position: *mut c_void,
            rotation: *mut c_void,
            shape: *mut c_void,
            a5: u64,
            a6: u64,
        ) -> u64 = {
            let result = original.expect("sorder_add_with original")(compound.cast(), position, rotation, shape, a5, a6);
            apply_append(at(compound.cast()), |index, count| {
                bounds.expect("sorder_add_with bounds")(compound.cast(), index, count)
            });
            result
        };
        fn sorder_prepass_with(
            original: Option<extern "C" fn(*mut c_void)>,
            loader: *const Loader,
            scene: *mut u8,
            timeout_ms: c_uint,
        ) = repeat_prepass(
            || original.expect("sorder_prepass_with original")(scene.cast()),
            refer(loader).expect("sorder_loader"),
            at(scene.cast()),
            timeout_ms,
        );
        fn sorder_notify_with(
            original: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u64, u64)>,
            iface: *mut c_void,
            body_id: *mut c_void,
            previous_com: *mut c_void,
            update: u64,
            activation: u64,
        ) = {
            let update = filter_update(update);
            original.expect("sorder_notify_with original")(iface, body_id, previous_com, update, activation);
        };
        fn sorder_request_with(
            original: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void, u64, u64, u64) -> u64>,
            loader: *const Loader,
            cache: *mut u8,
            desc: *mut u8,
            key_at: c_uint,
            map: c_uint,
            r8: *mut c_void,
            r9: *mut c_void,
            a5: u64,
            a6: u64,
            a7: u64,
            timeout_ms: c_uint,
        ) -> u64 = request(
            original.expect("sorder_request_with original"),
            refer(loader),
            (cache.cast(), desc.cast()),
            (key_at as usize, map as usize),
            (r8, r9),
            (a5, a6, a7),
            timeout_ms,
        );
        #[hook] fn sorder_remove(compound: *mut c_void, index: u32) = {
            REMOVE_SHAPE.as_c_fn::<RemoveFn>()(compound, index);
            latch_removal(at(compound), index);
        };
        #[hook] fn sorder_add(
            compound: *mut c_void,
            position: *mut c_void,
            rotation: *mut c_void,
            shape: *mut c_void,
            a5: u64,
            a6: u64,
        ) -> u64 = {
            let bounds = CALCULATE_SUB_SHAPE_BOUNDS.as_c_fn::<BoundsFn>();
            let result = ADD_SHAPE.as_c_fn::<AddFn>()(compound, position, rotation, shape, a5, a6);
            apply_append(at(compound), |index, count| bounds(compound, index, count));
            result
        };
        #[hook] fn sorder_prepass(scene: *mut c_void) = {
            let original = STEP_PREPASS.as_c_fn::<PassFn>();
            repeat_prepass(|| original(scene), &native_loader(), at(scene), WAIT_MS);
        };
        #[hook] fn sorder_shape_request(
            cache: *mut c_void,
            desc: *mut c_void,
            r8: *mut c_void,
            r9: *mut c_void,
            a5: u64,
            a6: u64,
            a7: u64,
        ) -> u64 = {
            let loader = shape_loader();
            let original = REQUEST_SHAPE_FILE.as_c_fn::<RequestFn>();
            request(original, Some(&loader), (cache, desc), (SHAPE_KEY, SHAPE_FILES), (r8, r9), (a5, a6, a7), WAIT_MS)
        };
        #[hook] fn sorder_mesh_request(
            cache: *mut c_void,
            desc: *mut c_void,
            r8: *mut c_void,
            r9: *mut c_void,
            a5: u64,
            a6: u64,
            a7: u64,
        ) -> u64 = {
            let loader = shape_loader();
            let original = REQUEST_MESH_FILE.as_c_fn::<RequestFn>();
            request(original, Some(&loader), (cache, desc), (MESH_KEY, MESH_FILES), (r8, r9), (a5, a6, a7), WAIT_MS)
        };
        #[hook] fn sorder_notify(iface: *mut c_void, body_id: *mut c_void, previous_com: *mut c_void, update: u64, activation: u64) = {
            let update = filter_update(update);
            NOTIFY_SHAPE_CHANGED.as_c_fn::<NotifyFn>()(iface, body_id, previous_com, update, activation);
        };
        fn sorder_alloc_near(size: c_uint) -> *mut u8 = alloc_stub_page(size as usize).as_c();
        fn sorder_write_stubs() -> c_int = flag(write_stubs());
        fn sorder_stub(i: c_uint) -> *mut u8 = stub(i as usize).as_c();
        fn sorder_rel_to(i: c_uint, target: *const c_void) -> i32 = rel_to(i as usize, at(target));
        fn sorder_call_state(i: c_uint) -> c_int = call_state(i as usize);
        fn sorder_cas(i: c_uint, expected: i32, value: i32) -> c_int = flag(swap_call(i as usize, expected, value));
        fn sorder_pins_ok() -> c_int = flag(pins_ok());
        fn sorder_stubs_owned() -> c_int = flag(stubs_owned());
        fn sorder_arm(mode: c_int) -> c_int = flag(arm(mode));
        fn sorder_owned() -> c_int = flag(owned());
        fn sorder_check() -> c_int = flag(check());
        fn sorder_restore() = restore();
        fn sorder_keep(on: c_int) -> c_int = flag(set_keep(is(on)));
        fn sorder_keep_layout_ok() -> c_int = flag(layout_ok());
        fn sorder_cached(cache: *mut u8, map: c_uint, key: u64) -> c_int = cached(at(cache.cast()), map as usize, key);
        fn sorder_entry(loader: *const Loader, key: u64) -> *mut u8 =
            entry(refer(loader), key).map_or(core::ptr::null_mut(), Address::as_c);
        fn sorder_native_loader() -> Loader = native_loader();
        fn sorder_shape_loader() -> Loader = shape_loader();
        fn sorder_scene_first(scene: *mut u8) -> c_int = flag(sync_first(at(scene.cast())));
        fn sorder_hang_base() = set_base();
        fn sorder_hang_text(out: *mut c_char, capacity: usize) -> c_int = {
            let mut r = Row::begin_c(out, capacity);
            write_hang(&mut r)
        };
        fn sorder_row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int = {
            let mut r = Row::begin_c(out, capacity);
            write_move_row(index, &mut r)
        };
        fn sorder_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, write_status);
    }
    lua {
        lua_shape_order = lua_export::shape_order;
        lua_shape_keep = lua_export::shape_keep;
        lua_shape_order_status = lua_export::shape_order_status;
        lua_shape_order_row = lua_export::shape_order_row;
    }
    imports {
        fn direct_allowed() -> c_int = "sorder_direct_allowed()";
        fn direct_target(loader: &mut Loader) = "(void)(loader->direct = sorder_direct_target())";
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn makes_here() -> c_int = "step_makes_here()";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_mode() -> c_int = "boot_mode";
        fn accept_ui() -> c_int = "accept_ui()";
        fn join_tick_base() -> u64 = "join_tick_base()";
        fn created_read(source: *const c_void, dest: *mut c_void, bytes: usize) -> c_int = "created_read(source, dest, bytes)";
        fn interlocked_increment(count: *mut c_void) -> c_int = "(InterlockedIncrement((volatile LONG *)count), 0)";
        fn expect_same(rva: c_uint, bytes: *const u8, n: usize) -> c_int = "!memcmp(X4P(rva), X4EXPECT(rva, bytes, n), n)";
        fn view_cas_bytes(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int = "view_cas_bytes(rva, expected, value, n)";
    }
    constants {
        SORDER_OFF = OFF;
        SORDER_PLACE = PLACE;
        SORDER_WAIT = WAIT;
        SORDER_SYNC = SYNC;
        SORDER_CALLS = CALLS;
        SORDER_WAIT_MS = WAIT_MS;
        SORDER_STOP_REASON = STOP_REASON;
        SORDER_MAX_CHILDREN = MAX_CHILDREN;
        SORDER_RING = RING;
        SORDER_STUB_SIZE = STUB_SIZE;
        SORDER_SEEN = SEEN;
        SORDER_SCENES = SCENES;
        SORDER_QUEUES = QUEUES;
        SORDER_TYPES = TYPES;
        SORDER_SUBSHAPE = SUB_SHAPE_SIZE;
        SORDER_SCENE_SYNC = SYNC_BODIES;
        SORDER_LOADING = LOADING;
        SORDER_ENTRY_TABLE = TABLES;
        SORDER_ENTRY_SIZE = ENTRY_SIZE;
        SORDER_SYNC_FLAGS = QUEUE_SYNC_FLAGS;
        SORDER_QUEUE_STRIDE = QUEUE_STRIDE;
        SORDER_QUEUE_DEPTH = DEPTH;
    }
    layouts {
        type sorder_call = Call { rva: rva, target: target };
        type sorder_row = MoveRow { tick: tick, from: from, to: to, count: count };
        type sorder_current = Removal { compound: compound, index: index, pending: pending };
        type sorder_loader = Loader { queue: queue, manager: manager, lock: lock, done: done, limits: limits, direct: direct };
    }
}

#[cfg(test)]
mod direct_tests {
    /// Verify the direct request carries the entire key, flags and queue index.
    #[test]
    fn direct_load_preserves_both_key_words() {
        let request = super::direct_request(0x0123_4567_89ab_cdef);
        assert_eq!(request, [0x89ab_cdef, 0x0123_4567, 0x21, 3]);
    }
}
