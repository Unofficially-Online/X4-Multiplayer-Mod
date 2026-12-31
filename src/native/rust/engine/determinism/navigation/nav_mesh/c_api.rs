//! The mesh worker's shared C state, gate and Lua entry points, and callbacks still supplied by C.
use crate::win_ffi::{c_long, c_ulong};
use x4::c::{LargeInteger, Opaque, c_char, c_int, c_uint, flag as truth, refer, void};
use x4::thread::Handle;
use x4::{Address, CText, Row, ffi};

use super::gather_pass::Gather;
use super::poses_resolve::Pose;
use super::types::{
    AGREE_CAP, ARRIVED, ASYNC, BACKGROUND, BANK, BOUNDS_STUB, BUILD_WAIT, BuildRow, CLIENTS, DEFERRED, DONE,
    FORCED, GATE_WAIT, GENERATE, GEOMETRY_ROWS, Geometry, IDLE, JOIN_MAX, JOIN_WINDOW, KEY_NONE, MEMBERS,
    Model, NAME, NATIVE, OBSERVE, OFF, OWN, OWNERS, Owner, PARKED, PARTS, PENDING, POLL_MS, Part, REGENERATE,
    RELEASE_MS, RELEASE_WAIT, RELEASING, REPORT_BYTES, REQUEST_ROWS, REQUEST_STUB, RING, RUN, RUNNING,
    Request, SITES, SKIP_BUILT, SNAPSHOT, STUB_BYTES, SYNC, TAKE_WAIT, WAIT_SITE, WATCH_JOIN,
};
use super::{
    agreement, boxes_merge, build_run, cache_read, cost_estimate, gather_pass, geometry_note, join_wait,
    lua_export, mesh_arm, model_read, poses_resolve, publication_wait, receipt_update, release_wait,
    rows_write, session_reset, sites_install, sites_verify, snapshot_hash, status_write, tiles_apply, timing,
    watch_install, watch_rows, worker_gate, x4_needs,
};

/// Copy the selected row while the worker lock is held.
pub fn build_row(index: u32) -> BuildRow {
    *refer(row_at(index)).expect("navigation mesh build")
}

/// Start the status buffer inside the lock and finish it after unlocking.
fn status(out: *mut c_char, cap: usize) -> i32 {
    rows_write::locked(|| {
        let mut row = Row::begin_c(out, cap);
        status_write::write(&mut row);
        row
    })
    .end()
}

/// A successful parse or save always writes through the supplied pointer.
fn required<T>(out: *mut T, value: T) {
    assert!(!out.is_null(), "missing mesh output");
    ffi::put(out, value);
}

/// Only an empty list can omit its storage.
fn terms_in<'a>(terms: *const u64, count: u32) -> &'a [u64] {
    assert!(count == 0 || !terms.is_null(), "missing mesh terms");
    ffi::slice(terms, count as usize)
}

/// Refuse oversize text before even forming an argument slice. No stores on a failed parse.
fn parse_model(text: *const c_char, length: usize, out: *mut Model) -> i32 {
    if length > 180 || text.is_null() {
        return 0;
    }
    let Some(value) = model_read::parse(ffi::slice(text.cast(), length)) else {
        return 0;
    };
    required(out, value);
    1
}

/// Estimate the build from the cache worker's current gather.
fn estimate(list: *const u8, bounds: *const u8, config: *const u8) {
    let address = |p: *const u8| Address::new(p as usize);
    cost_estimate::estimate(address(list), address(bounds), address(config));
}

/// Borrow the initialized prefix only until the next possible resize.
pub fn with_known<T>(read: impl FnOnce(&[u64]) -> T) -> T {
    read(ffi::slice(known.get(), known_count.get() as usize))
}

/// The C heap keeps the old pointer and capacity valid after a failed realloc.
pub fn grow(capacity: u32) -> bool {
    let result = resize_terms(capacity as usize * size_of::<u64>());
    if result.is_null() {
        return false;
    }
    known.set(result);
    known_capacity.set(capacity);
    true
}

/// Shift the suffix one place right into the reserved slot, then publish the new value.
pub fn insert_term(index: usize, term: u64) {
    let count = known_count.get() as usize;
    let items = ffi::slice_mut(known.get(), count + 1);
    items.copy_within(index..count, index + 1);
    items[index] = term;
}

/// Release the saver's history and this client's two catch-up buffers together.
pub fn forget_terms() {
    release(known.get().cast());
    release(skip.get().cast());
    release(skip_used.get().cast());
    known.set(core::ptr::null_mut());
    skip.set(core::ptr::null_mut());
    skip_used.set(core::ptr::null_mut());
}

/// Allocate both arrays before testing either result and copy the terms before releasing the old lists.
pub fn replace_skip(terms: &[u64]) -> bool {
    let (saved, used) = if terms.is_empty() {
        (core::ptr::null_mut(), core::ptr::null_mut())
    } else {
        let saved = allocate_terms(size_of_val(terms));
        let used = allocate_flags(terms.len());
        if saved.is_null() || used.is_null() {
            release(saved.cast());
            release(used.cast());
            return false;
        }
        ffi::slice_mut(saved, terms.len()).copy_from_slice(terms);
        (saved, used)
    };
    release(skip.get().cast());
    release(skip_used.get().cast());
    skip.set(saved);
    skip_used.set(used);
    true
}

/// The saver borrows the live sorted table. A refused call leaves all four outputs untouched.
fn join_state(hash: *mut u64, builds: *mut u64, terms: *mut *const u64, count: *mut u32) -> i32 {
    if !receipt_update::enabled() {
        return 0;
    }
    required(hash, receipt.get());
    required(builds, receipt_builds.get());
    required(terms, known.get().cast_const());
    required(count, known_count.get());
    1
}

/// Check mode before touching any terms handed in by the joiner.
fn adopt(hash: u64, builds: u64, terms: *const u64, n: u32, until: u64) -> i32 {
    if !receipt_update::enabled() {
        return 0;
    }
    truth(receipt_update::adopt(hash, builds, terms_in(terms, n), until))
}

/// Run an operation with the test-visible worker lock held.
pub fn locked<T>(body: impl FnOnce() -> T) -> T {
    enter();
    let result = body();
    leave();
    result
}

/// Read the worker's manual-reset event, which may not have been allocated yet.
pub fn open_event() -> Option<Handle> {
    Handle::from_raw(open_handle())
}

/// A world reset sets the flag before waiting for the cache's build lock.
pub fn resetting() -> bool {
    x4_needs::resetting(app_flags())
}

/// Set the stage before incrementing the shared failure counter.
fn failure(why: *const c_char) -> i32 {
    set_stage(why);
    add_failure();
    0
}

/// Keep a persistent stage name visible to the next gate check.
pub fn fail(why: &'static core::ffi::CStr) {
    failure(why.as_ptr());
}

/// The C caller keeps the same counter and counted flag through several retries.
fn wait_closed(cache: *const u8, counter: *mut u64, counted: *mut c_int) {
    worker_gate::wait_closed(Address::new(cache as usize), || {
        assert!(!counted.is_null(), "missing mesh wait flag");
        if ffi::get(counted) == 0 {
            assert!(!counter.is_null(), "missing mesh wait count");
            ffi::put(counter, ffi::get(counter).wrapping_add(1));
            ffi::put(counted, 1);
        }
    });
}

/// A watch can retain its request ring even after a failed arm.
pub fn has_requests() -> bool {
    !requests.get().is_null()
}

/// The worker samples the geometry ring independently from the watch flag.
pub fn has_geometries() -> bool {
    !geometries.get().is_null()
}

/// Try both allocations even if the first fails. Reuse either successful allocation on the next arm.
pub fn reserve_rings() -> bool {
    if !has_requests() {
        requests.set(allocate_requests());
    }
    if !has_geometries() {
        geometries.set(allocate_geometries());
    }
    has_requests() && has_geometries()
}

/// Read one request while its storage remains allocated for the watch.
pub fn request_at(index: usize) -> Request {
    *refer(requests.get().wrapping_add(index)).expect("mesh requests")
}

/// Read one geometry from the diagnostic ring.
pub fn geometry_at(index: usize) -> Geometry {
    *refer(geometries.get().wrapping_add(index)).expect("mesh geometries")
}

/// Publish the count before copying the geometry, in the same order as the request writer.
pub fn publish_geometry(row: Geometry) {
    let index = next_geometry().wrapping_sub(1) as u64 % GEOMETRY_ROWS;
    ffi::put(geometries.get().wrapping_add(index as usize), row);
}

/// Read the current gather's owner note.
pub fn owner_at(index: usize) -> Owner {
    *refer(owner_note(index)).expect("mesh owner note")
}

/// Read one animated part note from this gather.
pub fn part_at(index: usize) -> Part {
    *refer(part_note(index)).expect("mesh part note")
}

/// Read the two complete instructions shared with the request trampoline.
pub fn request_head() -> [u8; 7] {
    ffi::get(head_bytes().cast())
}

/// Read all six original bounds call bytes, including the one skipped on return.
pub fn bounds_call() -> [u8; 6] {
    ffi::get(bounds_bytes().cast())
}

/// All three gather arguments are native addresses. Obstacles may be absent.
fn snapshot(list: *const u8, bounds: *const u8, obstacles: *const u8) -> u64 {
    let address = |p: *const u8| Address::new(p as usize);
    snapshot_hash::hash(address(list), address(bounds), address(obstacles))
}

/// The worker signals this event after posting one request.
pub fn wake() -> Option<Handle> {
    Handle::from_raw(queue_wake())
}

/// The join thread signals completion after the last pose callback.
pub fn done() -> Option<Handle> {
    Handle::from_raw(queue_done())
}

/// Call the original hierarchy callback with the native output, which may be null.
pub fn hierarchy(component: Opaque, out: Address, space: Opaque, flag: u64) -> Opaque {
    hierarchy_call(component, out.as_c().cast(), space, flag)
}

/// Keep the private comparison transform aligned for the callback.
pub fn stock_transform(component: Opaque, stock: &mut Pose, space: Opaque, flag: u64) {
    hierarchy_call(component, stock.0.as_mut_ptr(), space, flag);
}

/// Ask for the component pose at the gate's current game time.
pub fn simulation_transform(component: Opaque, out: Address, time: f64, space: Opaque) {
    transform_call(component, out.as_c().cast(), time, space);
}

/// The native part callback returns either a bank entry or the part's own matrix.
pub fn stock_part(component: Opaque, part: Address) -> Address {
    Address::new(part_call(component, part) as usize)
}

/// A null return selects the published pose instead.
pub fn node_pose(component: Opaque, node: &mut Pose, part: Address, time: f64) -> bool {
    !node_call(component, node.0.as_mut_ptr(), part, time).is_null()
}

/// Both callbacks return the original C output pointer.
pub fn pose_output() -> Address {
    Address::new(output_pose() as usize)
}

/// Arguments of one of the two native tile sites, passed on without copying their buffers.
pub struct TileRequest {
    /// Horizontal tile index along X.
    x: i32,
    /// Horizontal tile index along Z.
    z: i32,
    /// Native build context.
    context: Opaque,
    /// Optional output for the number of bytes in the finished tile.
    size: *mut c_int,
    /// Gathered parts for the native builder.
    parts: Opaque,
    /// Recast configuration used to filter merged boxes.
    rc: Opaque,
    /// Seventh argument forwarded to the native tile callback.
    a7: Opaque,
    /// Eighth argument forwarded to the native tile callback.
    a8: Opaque,
    /// Ninth argument forwarded to the native tile callback.
    a9: Opaque,
}

impl TileRequest {
    /// The filtering code inspects only the Recast configuration.
    pub fn config(&self) -> Address {
        Address::new(self.rc.value())
    }

    /// The original call writes the byte count through the caller's pointer.
    pub fn build(&self) -> Opaque {
        tile_call(self.x, self.z, self.context, self.size, self.parts, self.rc, self.a7, self.a8, self.a9)
    }

    /// A missing size pointer contributes zero. Store into the shared native allocation.
    pub fn hold(self, index: u32, data: Opaque) {
        hold_tile(index, self.x, self.z, ffi::get(self.size), data);
    }
}

/// Resize the native array without changing its address on allocation failure.
pub fn reserve_tiles(capacity: u32) -> bool {
    let grown = grow_tiles(capacity);
    if grown.is_null() {
        return false;
    }
    set_tiles(grown);
    true
}

/// The loop hands the native function and the actual busy predicate to the same path as the tests.
fn run(
    kind: u32,
    cache: Opaque,
    id: u64,
    params: Opaque,
    original: Opaque,
    busy: Option<build_run::Busy>,
) -> u64 {
    let original = Address::new(original.value());
    build_run::Build { kind, cache, id, params, original, busy }.run()
}

/// Publish the build in its reserved slot while holding the worker lock.
pub fn write_build(index: u64, row: BuildRow) {
    required(writable_row((index % RING) as u32), row);
}

/// A joiner's matching entry is skipped only on its first use, including duplicate terms.
pub fn skip_once(term: u64) -> bool {
    let terms = terms_in(skip.get(), skip_count.get());
    let Some(i) = receipt_update::find(terms, term) else {
        return false;
    };
    let used = skip_used.get();
    assert!(!used.is_null(), "missing mesh usage flags");
    let slot = used.wrapping_add(i);
    let first = ffi::get(slot) == 0;
    ffi::put(slot, if first { SKIP_BUILT } else { 1 });
    first
}

/// The catch-up built this saved term again and nobody has asked for it since.
pub fn skip_built(term: u64) -> bool {
    receipt_update::find(terms_in(skip.get(), skip_count.get()), term)
        .is_some_and(|i| ffi::get(skip_used.get().wrapping_add(i)) == SKIP_BUILT)
}

/// Preserve a null event handle when Windows refuses the allocation.
fn raw(handle: Option<Handle>) -> *mut void {
    handle.map_or(core::ptr::null_mut(), Handle::raw)
}

/// Save the gate's manual-reset event.
pub fn save_open(handle: Option<Handle>) {
    set_open(raw(handle));
}

/// Save the event used to wake a waiting join.
pub fn save_wake(handle: Option<Handle>) {
    set_wake(raw(handle));
}

/// Save the event used to signal completion to the worker.
pub fn save_done(handle: Option<Handle>) {
    set_done(raw(handle));
}

/// The guarded semaphore read rejects both an unreadable address and a missing handle.
pub fn read_handle(at: Address) -> Option<Handle> {
    Handle::from_raw(at.read()?)
}

/// Probe below then above the first site, retaining only a page all callers reach.
pub fn allocate_page(anchor: Address) -> Address {
    let page = x4::patch::alloc_near(anchor.as_c(), STUB_BYTES, |page| {
        sites_install::fits(Address::new(page as usize))
    });
    Address::new(page as usize)
}

/// Use the hash stored in the same native table that the stand-in image tests inspect.
pub fn check_hash(pin: u32, bytes: &[u8]) -> bool {
    x4::mem::hash_ok_c(bytes, pin_digest(pin))
}

/// A bounded release model, including any embedded NUL.
fn configure_model(text: *const c_char, length: usize) -> i32 {
    if text.is_null() || length > 180 {
        return 0;
    }
    truth(mesh_arm::set_model(ffi::slice(text.cast(), length)))
}

/// Native tile callbacks share a signature, including the output byte count.
type Tile = extern "C" fn(i32, i32, Opaque, *mut i32, Opaque, Opaque, Opaque, Opaque, Opaque) -> Opaque;

/// Give each jump the exact prototype expected by the original call site.
pub fn target(i: u32) -> Address {
    use x4::hook::Code;
    type Generate = extern "C" fn(Opaque, u64) -> u64;
    type Regenerate = extern "C" fn(Opaque, u64, Opaque) -> u64;
    type Wait = extern "C" fn(*mut void, u32) -> u32;
    type Collect = extern "C" fn(Opaque, Opaque, Opaque, Opaque, Opaque);
    type Post = extern "C" fn(Opaque, Opaque, f64) -> u64;
    type SlotsPost = extern "C" fn(Opaque, Opaque, f64, u8) -> u64;
    type Link = extern "C" fn(Opaque, *mut f32, Opaque, u64) -> Opaque;
    type PartPose = extern "C" fn(Opaque, Address) -> *mut f32;
    match i {
        0 => Code::of::<Generate>(c_functions::nmesh_generate),
        1 => Code::of::<Regenerate>(c_functions::nmesh_regenerate),
        WAIT_SITE => Code::of::<Wait>(c_functions::nmesh_wait),
        3 | 4 => Code::of::<Collect>(c_functions::nmesh_gather),
        5 => Code::of::<Regenerate>(c_functions::nmesh_publish),
        6 => Code::of::<Tile>(c_functions::nmesh_tile_generate),
        7 => Code::of::<Tile>(c_functions::nmesh_tile_rebuild),
        8 => Code::of::<Post>(c_functions::nmesh_post),
        9 => Code::of::<Link>(c_functions::nmesh_hier),
        11..=16 => Code::of::<SlotsPost>(c_functions::nmesh_slots_post),
        _ => Code::of::<PartPose>(c_functions::nmesh_part_pose),
    }
    .address()
}

/// Install native entries only after the gate and release state are ready.
pub fn bind_native() {
    use x4::data::component::proposed as published;
    use x4::data::detour_nav_mesh::proposed as detour_mesh;
    use x4::data::nav_mesh_cache::proposed::function as mesh;
    use x4::data::{app, component, detour, event_source, memory, positional};
    use x4::image::address;

    use_native_tls();
    bind_hier(address(published::function::GET_WORLD_TRANSFORM.rva).as_c_fn());
    bind_transform(address(component::function::TRANSFORM_RELATIVE_TO.rva).as_c_fn());
    bind_part(address(published::rva::PUBLISHED_PART_POSE).as_c_fn());
    bind_node(address(positional::function::GET_NODE_TRANSFORM.rva).as_c_fn());
    bind_gather(address(mesh::GATHER.rva).as_c_fn());
    bind_publish(address(mesh::PUBLISH.rva).as_c_fn());
    bind_tile(address(mesh::BUILD_TILE.rva).as_c_fn());
    bind_post(address(event_source::function::POST_EVENT_DEFERRED.rva).as_c_fn());
    bind_slots_post(address(event_source::function::POST_EVENT.rva).as_c_fn());
    bind_reference(address(detour_mesh::rva::NAVMESH_TILE_REF_AT).as_c_fn());
    bind_remove(address(detour_mesh::function::NAVMESH_REMOVE_TILE.rva).as_c_fn());
    bind_add(address(detour_mesh::function::NAVMESH_ADD_TILE.rva).as_c_fn());
    bind_free(address(detour::proposed::rva::FREE).as_c_fn());
    bind_delete(address(memory::rva::OPERATOR_DELETE_SIZED).as_c_fn());
    bind_flags(address(app::global::STATE_FLAGS.rva));
    use_native_exists();
}

x4::c_api! {
    module "determinism/navigation/nav_mesh" prefix x4nmesh;
    functions {
        fn nmesh_site_original(i: c_uint, out: Address) = sites_verify::write_original(i, out);
        fn nmesh_site_state(i: c_uint) -> c_int = sites_verify::state(i);
        fn nmesh_pins_ok() -> c_int = truth(sites_verify::pins_ok());
        fn nmesh_split(i: c_uint) -> c_int = truth(sites_install::split(i));
        fn nmesh_cas(i: c_uint, expected: i32, value: i32) -> c_int =
            truth(sites_install::replace(i, expected, value));
        fn nmesh_reset_counters() = session_reset::reset();
        fn nmesh_begin_locked(requested: c_int) = session_reset::begin(requested);
        fn nmesh_arm(requested: c_int) -> c_int = truth(mesh_arm::arm(requested));
        fn nmesh_set_model(text: *const c_char, length: usize) -> c_int = configure_model(text, length);
        fn nmesh_set_release(value: c_int) -> c_int = truth(mesh_arm::set_release(value != 0));
        fn nmesh_set_pose(sim: c_int) -> c_int = truth(mesh_arm::set_pose(sim != 0));
        fn nmesh_owned() -> c_int = truth(sites_install::owned());
        fn nmesh_check() -> c_int = truth(mesh_arm::check());
        fn nmesh_restore() = mesh_arm::restore();
        fn nmesh_join_with(cache: Address, tick: u64, now: f64, timeout: c_uint) -> c_int =
            truth(join_wait::join_with(cache, tick, now, timeout));
        fn nmesh_join(tick: u64, timeout: c_uint) -> c_int = truth(join_wait::join(tick, timeout));
        fn nmesh_open_builds() = join_wait::open_builds();
        fn nmesh_coalesce(cache: Address, id: u64, params: Address) =
            boxes_merge::coalesce(cache, id, params);
        fn nmesh_run(kind: c_uint, cache: Opaque, id: u64, params: Opaque, original: Opaque,
                     busy: Option<extern "C" fn(Opaque, u64) -> u8>) -> u64 =
            run(kind, cache, id, params, original, busy);
        #[hook] fn nmesh_generate(cache: Opaque, id: u64) -> u64 =
            build_run::native(u32::from(GENERATE), cache, id, Opaque::NULL);
        #[hook] fn nmesh_regenerate(cache: Opaque, id: u64, params: Opaque) -> u64 =
            build_run::native(REGENERATE, cache, id, params);
        fn nmesh_gq_serve() -> c_int = truth(gather_pass::serve());
        #[hook] fn nmesh_gather(object: Opaque, list: Opaque, bounds: Opaque, obstacles: Opaque,
                                config: Opaque) =
            Gather { object, list, bounds, obstacles, config }.take();
        #[hook] fn nmesh_hier(component: Opaque, out: *mut f32, space: Opaque, flag: u64) -> Opaque =
            poses_resolve::hierarchy(component, Address::new(out as usize), space, flag);
        #[hook] fn nmesh_part_pose(component: Opaque, part: Address) -> *mut f32 =
            poses_resolve::part(component, part).as_c().cast();
        fn nmesh_tile_wanted(rc: *const u8) -> c_int = truth(tiles_apply::wanted(Address::new(rc as usize)));
        #[hook] fn nmesh_tile_generate(x: c_int, z: c_int, context: Opaque, size: *mut c_int, parts: Opaque,
                               rc: Opaque, a7: Opaque, a8: Opaque, a9: Opaque) -> Opaque =
            tiles_apply::make(TileRequest { x, z, context, size, parts, rc, a7, a8, a9 }, false);
        #[hook] fn nmesh_tile_rebuild(x: c_int, z: c_int, context: Opaque, size: *mut c_int, parts: Opaque,
                              rc: Opaque, a7: Opaque, a8: Opaque, a9: Opaque) -> Opaque =
            tiles_apply::make(TileRequest { x, z, context, size, parts, rc, a7, a8, a9 }, true);
        fn nmesh_mark_ready() = publication_wait::mark_ready();
        #[hook] fn nmesh_publish(cache: Opaque, id: u64, record: Opaque) -> u64 =
            publication_wait::publish(cache, id, record);
        #[hook] fn nmesh_post(object: Opaque, event: Opaque, time: f64) -> u64 =
            publication_wait::post(object, event, time);
        #[hook] fn nmesh_slots_post(object: Opaque, event: Opaque, time: f64, at_once: u8) -> u64 =
            publication_wait::slots_post(object, event, time, at_once);
        fn nmesh_snap_hash(list: *const u8, bounds: *const u8, obstacles: *const u8) -> u64 =
            snapshot(list, bounds, obstacles);
        fn nmesh_watch_count() -> u32 = geometry_note::count();
        fn nmesh_watch_here() -> c_int = truth(geometry_note::here());
        fn nmesh_watch_rows(list: *const u8) = geometry_note::record(Address::new(list as usize));
        fn nmesh_watch_uninstall() = watch_install::uninstall();
        fn nmesh_watch_arm() -> c_int = truth(watch_install::arm());
        fn nmesh_watch_owned() -> c_int = truth(watch_install::owned());
        fn nmesh_req_row_text(index: u64, out: *mut c_char, cap: usize) -> c_int =
            watch_rows::request(index, ffi::slice_mut(out.cast(), cap));
        fn nmesh_geom_row_text(index: u64, out: *mut c_char, cap: usize) -> c_int =
            watch_rows::geometry(index, ffi::slice_mut(out.cast(), cap));
        fn nmesh_fail(why: *const c_char) -> c_int = failure(why);
        fn nmesh_fnv(hash: u64, word: u64) -> u64 = model_read::fold(hash, word);
        fn nmesh_us(from: LargeInteger, to: LargeInteger, frequency: LargeInteger) -> u64 =
            timing::micros(from.0, to.0, frequency.0);
        fn nmesh_us_since(from: LargeInteger) -> u64 = timing::since(from.0);
        fn nmesh_gated_mode() -> c_int = truth(worker_gate::gated());
        fn nmesh_tls_native() -> Address = cache_read::thread_block();
        fn nmesh_pending(cache: *const u8) -> i64 =
            cache_read::pending(Address::new(cache as usize)).unwrap_or(-1);
        fn nmesh_stopping(cache: *const u8) -> c_int =
            truth(worker_gate::stopping(Address::new(cache as usize)));
        fn nmesh_gate_close_locked(how: c_int) = worker_gate::close(how);
        fn nmesh_pre_gate_locked() -> c_int = truth(worker_gate::before_load());
        fn nmesh_wait_closed_locked(cache: *const u8, counter: *mut u64, counted: *mut c_int) =
            wait_closed(cache, counter, counted);
        fn nmesh_release_eff_locked() -> u64 = release_wait::effective();
        fn nmesh_release_wait_locked(cache: *const u8) -> c_int =
            truth(release_wait::wait(Address::new(cache as usize)));
        fn nmesh_slow_down() = release_wait::slow_down();
        fn nmesh_wait_on(cache: *const u8, semaphore: *mut void, ms: c_ulong) -> c_ulong =
            worker_gate::wait(Address::new(cache as usize), Handle::from_raw(semaphore), ms);
        #[hook] fn nmesh_wait(semaphore: *mut void, ms: c_ulong) -> c_ulong =
            worker_gate::wait_current(Handle::from_raw(semaphore), ms);
        fn nmesh_report_text(out: *mut c_char, cap: usize) -> c_int =
            agreement::report(ffi::slice_mut(out.cast(), cap));
        fn nmesh_agree_text(tick: u64, players: c_uint, payloads: *const c_char, silent: c_uint,
                            out: *mut c_char, cap: usize) -> c_int =
            agreement::agree(tick, players, CText::from_c(payloads), silent, ffi::slice_mut(out.cast(), cap));
        fn nmesh_model_hash() -> u32 = model_read::hash();
        fn nmesh_model_parse(text: *const c_char, length: usize, out: *mut Model) -> c_int =
            parse_model(text, length, out);
        fn nmesh_estimate(list: *const u8, bounds: *const u8, config: *const u8) =
            estimate(list, bounds, config);
        fn nmesh_k_locked() -> u64 = cost_estimate::delay();
        fn nmesh_exists_native(id: u64) -> c_int = receipt_update::exists(object_at(id));
        fn nmesh_term_find(data: *const u64, count: u32, term: u64) -> i64 =
            receipt_update::find(terms_in(data, count), term).map_or(-1, |i| i as i64);
        fn nmesh_known_add(term: u64) = receipt_update::remember(term);
        fn nmesh_join_forget() = receipt_update::forget();
        fn nmesh_window_at(tick: u64) -> c_int = truth(receipt_update::window(tick));
        fn nmesh_join_state(hash: *mut u64, builds: *mut u64, terms: *mut *const u64, count: *mut u32)
            -> c_int = join_state(hash, builds, terms, count);
        fn nmesh_join_adopt(hash: u64, builds: u64, terms: *const u64, count: u32, until: u64)
            -> c_int = adopt(hash, builds, terms, count, until);
        fn nmesh_frame_text(out: *mut c_char, cap: usize) -> c_int =
            receipt_update::frame(ffi::slice_mut(out.cast(), cap));
        fn nmesh_row_text(index: u64, out: *mut c_char, cap: usize) -> c_int =
            rows_write::build(index, || Row::begin_c(out, cap));
        fn nmesh_status(out: *mut c_char, cap: usize) -> c_int = status(out, cap);
    }
    lua {
        lua_nav_mesh = lua_export::arm;
        lua_nav_mesh_slow = lua_export::slow;
        lua_nav_mesh_report = lua_export::report;
        lua_nav_mesh_agree = lua_export::agree;
        lua_nav_mesh_watch = lua_export::watch;
        lua_nav_mesh_req_row = lua_export::request;
        lua_nav_mesh_geom_row = lua_export::geometry;
        lua_nav_mesh_window = lua_export::window;
        lua_nav_mesh_status = lua_export::status;
        lua_nav_mesh_frame = lua_export::frame;
        lua_nav_mesh_row = lua_export::build;
    }
    imports {
        fn site_rva(i: c_uint) -> u32 = "nmesh_sites[i].rva";
        fn site_target(i: c_uint) -> u32 = "nmesh_sites[i].target";
        fn site_length(i: c_uint) -> c_uint = "nmesh_sites[i].len";
        fn pin_count() -> c_uint = "sizeof(nmesh_pins) / sizeof(*nmesh_pins)";
        fn pin_rva(i: c_uint) -> u32 = "nmesh_pins[i].rva";
        fn pin_size(i: c_uint) -> c_uint = "nmesh_pins[i].size";
        fn pin_digest(i: c_uint) -> *const c_char = "nmesh_pins[i].sha";
        fn split_cas(i: c_uint, expected: i32, value: i32) -> c_int = "nmesh_split_cas(i, expected, value)";
        fn cas_word(at: u32, e: i32, v: i32) -> c_int =
            "view_cas_bytes(at, (const unsigned char *)&e, (const unsigned char *)&v, 4)";
        fn session_active() -> c_int = "stats.active";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn set_open(handle: *mut void) = "nmesh_open = handle";
        fn set_wake(handle: *mut void) = "nmesh_gq_wake = handle";
        fn set_done(handle: *mut void) = "nmesh_gq_done = handle";
        fn lock_address() -> Address = "(unsigned char *)&nmesh_lock";
        fn mark_lock_ready() = "nmesh_lock_ready = 1";
        fn clear_failures() = "nmesh_failures = 0";
        fn clear_rows() = "nmesh_rows = 0";
        fn clear_ready() = "memset(nmesh_slot_ready, 0, sizeof(nmesh_slot_ready))";
        fn clear_seen() = "memset(nmesh_slot_seen, 0, sizeof(nmesh_slot_seen))";
        fn reset_queue(state: c_long) = "nmesh_gq.state = state";
        fn use_native_tls() = "nmesh_tls = nmesh_tls_native";
        fn bind_hier(f: Option<extern "C" fn(Opaque, *mut f32, Opaque, u64) -> Opaque>) =
            "nmesh_hier_call = f";
        fn bind_transform(f: Option<extern "C" fn(Opaque, *mut f32, f64, Opaque, u8)>) =
            "nmesh_gtr_call = f";
        fn bind_part(f: Option<extern "C" fn(Opaque, Opaque) -> *mut f32>) = "nmesh_part_pose_call = f";
        fn bind_node(f: Option<extern "C" fn(Opaque, *mut f32, Opaque, f64, u8, u8, Opaque) -> *mut f32>) =
            "nmesh_node_call = f";
        fn bind_gather(f: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque, Opaque)>) =
            "nmesh_gather_call = f";
        fn bind_publish(f: Option<extern "C" fn(Opaque, u64, Opaque) -> u64>) = "nmesh_publish_call = f";
        fn bind_tile(f: Option<extern "C" fn(c_int, c_int, Opaque, *mut c_int, Opaque,
                                              Opaque, Opaque, Opaque, Opaque) -> Opaque>) =
            "nmesh_tile_call = f";
        fn bind_post(f: Option<extern "C" fn(Opaque, Opaque, f64) -> u64>) = "nmesh_post_call = f";
        fn bind_slots_post(f: Option<extern "C" fn(Opaque, Opaque, f64, u8) -> u64>) =
            "nmesh_slots_post_call = f";
        fn bind_reference(f: Option<extern "C" fn(Opaque, c_int, c_int) -> u32>) = "nmesh_tile_ref_call = f";
        fn bind_remove(f: Option<extern "C" fn(Opaque, u32) -> u32>) = "nmesh_tile_remove_call = f";
        fn bind_add(f: Option<extern "C" fn(Opaque, Opaque, c_int) -> u32>) = "nmesh_tile_add_call = f";
        fn bind_free(f: Option<extern "C" fn(Opaque)>) = "nmesh_free_call = f";
        fn bind_delete(f: Option<extern "C" fn(Opaque, usize)>) = "nmesh_delete_call = f";
        fn bind_flags(at: Address) = "nmesh_app_flags = at";
        fn use_native_exists() = "nmesh_exists = nmesh_exists_native";
        fn held_busy(cache: Address) -> c_int = "nmesh_held_busy && nmesh_held_busy(cache, nmesh_held_id)";
        fn set_join_opened(value: i64) = "nmesh_join_opened.QuadPart = value";
        fn frame_time(out: &mut f64) -> c_int = "pnat_time_tls(out)";
        fn join_id(i: c_uint) -> u64 = "nmesh_join_ids[i]";
        fn join_kind(i: c_uint) -> u8 = "nmesh_join_kinds[i]";
        fn join_key(i: c_uint) -> u64 = "nmesh_join_keys[i]";
        fn join_class(i: c_uint) -> u8 = "nmesh_join_classes[i]";
        fn join_here(i: c_uint) -> u8 = "nmesh_join_here[i]";
        fn join_owned(i: c_uint) -> c_int = "nmesh_is_owned && nmesh_is_owned(nmesh_join_ids[i])";
        fn exists_now(id: u64) -> c_int = "!nmesh_exists || nmesh_exists(id)";
        fn set_busy(callback: Option<extern "C" fn(Opaque, u64) -> u8>) = "nmesh_held_busy = callback";
        fn set_low(m: c_uint, axis: c_uint, value: f32) = "nmesh_b.lo[m][axis] = value";
        fn set_high(m: c_uint, axis: c_uint, value: f32) = "nmesh_b.hi[m][axis] = value";
        fn delete_node(node: Address, size: usize) = "nmesh_delete_call(node, size)";
        fn issued_volatile() -> u64 = "*(volatile uint64_t *)&stats.issued";
        fn free_tiles() = "free(nmesh_b.tiles_held)";
        fn clear_build() = "memset(&nmesh_b, 0, sizeof(nmesh_b))";
        fn add_join_id(id: u64) = "nmesh_join_ids[nmesh_join_count] = id";
        fn add_join_key(key: u64) = "nmesh_join_keys[nmesh_join_count] = key";
        fn add_join_class(class: c_uint) = "nmesh_join_classes[nmesh_join_count] = (uint8_t)class";
        fn add_join_here(here: c_int) = "nmesh_join_here[nmesh_join_count] = here != 0";
        fn add_join_kind(kind: u8) = "nmesh_join_kinds[nmesh_join_count++] = kind";
        fn add_row() -> i64 = "InterlockedIncrement64(&nmesh_rows)";
        fn writable_row(i: c_uint) -> *mut BuildRow = "&nmesh_ring[i]";
        fn queue_wake() -> *mut void = "nmesh_gq_wake";
        fn queue_done() -> *mut void = "nmesh_gq_done";
        fn queue_state() -> c_long = "nmesh_gq.state";
        fn set_queue(value: c_long) = "InterlockedExchange(&nmesh_gq.state, value)";
        fn claim_queue(value: c_long) -> c_long =
            "InterlockedCompareExchange(&nmesh_gq.state, value, NMESH_GQ_PENDING)";
        fn set_queue_object(value: Opaque) = "nmesh_gq.object = value";
        fn set_queue_list(value: Opaque) = "nmesh_gq.list = value";
        fn set_queue_bounds(value: Opaque) = "nmesh_gq.bounds = value";
        fn set_queue_obstacles(value: Opaque) = "nmesh_gq.obstacles = value";
        fn set_queue_config(value: Opaque) = "nmesh_gq.config = value";
        fn queue_object() -> Opaque = "nmesh_gq.object";
        fn queue_list() -> Opaque = "nmesh_gq.list";
        fn queue_bounds() -> Opaque = "nmesh_gq.bounds";
        fn queue_obstacles() -> Opaque = "nmesh_gq.obstacles";
        fn queue_config() -> Opaque = "nmesh_gq.config";
        fn gather_thread() -> c_ulong = "nmesh_gq_thread";
        fn set_gather_thread(id: c_ulong) = "nmesh_gq_thread = id";
        fn set_watch_thread(id: c_ulong) = "nmesh_watch_thread = id";
        fn set_watch_list(value: Opaque) = "nmesh_watch_list = value";
        fn clear_parts() = "memset(nmesh_parts, 0, sizeof(nmesh_parts))";
        fn set_source(i: usize, value: u8) = "nmesh_parts[i].source = value";
        fn set_part_diff(i: usize, value: f32) = "nmesh_parts[i].diff = value";
        fn collect(object: Opaque, list: Opaque, bounds: Opaque, obstacles: Opaque, config: Opaque) =
            "nmesh_gather_call(object, list, bounds, obstacles, config)";
        fn hierarchy_call(component: Opaque, out: *mut f32, space: Opaque, flag: u64) -> Opaque =
            "nmesh_hier_call(component, out, space, flag)";
        fn transform_call(component: Opaque, out: *mut f32, time: f64, space: Opaque) =
            "nmesh_gtr_call(component, out, time, space, 0)";
        fn part_call(component: Opaque, part: Address) -> *mut f32 = "nmesh_part_pose_call(component, part)";
        fn node_call(component: Opaque, out: *mut f32, part: Address, time: f64) -> *mut f32 =
            "nmesh_node_call(component, out, part, time, 1, 1, NULL)";
        fn output_pose() -> *mut f32 = "nmesh_pose_out";
        fn tile_call(x: c_int, z: c_int, context: Opaque, size: *mut c_int, parts: Opaque,
                     rc: Opaque, a7: Opaque, a8: Opaque, a9: Opaque) -> Opaque =
            "nmesh_tile_call(x, z, context, size, parts, rc, a7, a8, a9)";
        fn grow_tiles(capacity: c_uint) -> Opaque =
            "realloc(nmesh_b.tiles_held, (size_t)capacity * sizeof(nmesh_tile))";
        fn set_tiles(data: Opaque) = "nmesh_b.tiles_held = data";
        fn hold_tile(i: c_uint, x: c_int, z: c_int, size: c_int, data: Opaque) =
            "nmesh_b.tiles_held[i] = (nmesh_tile){x, z, size, data}";
        fn tile_x(i: c_uint) -> c_int = "nmesh_b.tiles_held[i].x";
        fn tile_z(i: c_uint) -> c_int = "nmesh_b.tiles_held[i].z";
        fn tile_size(i: c_uint) -> c_int = "nmesh_b.tiles_held[i].size";
        fn tile_data(i: c_uint) -> Opaque = "nmesh_b.tiles_held[i].data";
        fn tile_ref(mesh: Opaque, x: c_int, z: c_int) -> u32 = "nmesh_tile_ref_call(mesh, x, z)";
        fn remove_tile(mesh: Opaque, old: u32) = "nmesh_tile_remove_call(mesh, old)";
        fn add_tile(mesh: Opaque, data: Opaque, size: c_int) -> u32 = "nmesh_tile_add_call(mesh, data, size)";
        fn free_tile(data: Opaque) = "nmesh_free_call(data)";
        fn tls_block() -> Address = "nmesh_tls ? nmesh_tls() : NULL";
        fn publish(cache: Opaque, id: u64, record: Opaque) -> u64 = "nmesh_publish_call(cache, id, record)";
        fn post(object: Opaque, event: Opaque, time: f64) -> u64 = "nmesh_post_call(object, event, time)";
        fn post_slots(object: Opaque, event: Opaque, time: f64, at_once: u8) -> u64 =
            "nmesh_slots_post_call(object, event, time, at_once)";
        fn free_event(event: Opaque) = "(**(void *(***)(void *, unsigned))event)(event, 1)";
        fn watch_list() -> Address = "(unsigned char *)nmesh_watch_list";
        fn watch_thread() -> c_ulong = "nmesh_watch_thread";
        fn owner_note(i: usize) -> *const Owner = "&nmesh_owners[i]";
        fn part_note(i: usize) -> *const Part = "&nmesh_parts[i]";
        fn set_owner(i: usize, object: Address) = "nmesh_owners[i].component = object";
        fn set_start(i: usize, first: u32) = "nmesh_owners[i].start = first";
        fn set_link_diff(i: usize, value: f32) = "nmesh_owners[i].link_diff = value";
        fn request_count() -> i64 = "InterlockedCompareExchange64(&nmesh_req_rows, 0, 0)";
        fn geometry_count() -> i64 = "InterlockedCompareExchange64(&nmesh_geom_rows, 0, 0)";
        fn next_geometry() -> i64 = "InterlockedIncrement64(&nmesh_geom_rows)";
        fn head_bytes() -> *const u8 = "nmesh_req_head";
        fn bounds_bytes() -> *const u8 = "nmesh_bounds_original";
        fn allocate_requests() -> *mut Request = "calloc(NMESH_REQ_RING, sizeof(*nmesh_req_ring))";
        fn allocate_geometries() -> *mut Geometry = "calloc(NMESH_GEOM_RING, sizeof(*nmesh_geom_ring))";
        fn request_pin() -> c_int = "hash_ok(X4P(NMESH_REQUEST), NMESH_REQ_PIN_SIZE, NMESH_REQ_PIN_SHA)";
        fn request_entry() -> Address = "(unsigned char *)(void *)nmesh_req_entry";
        fn set_resume(at: Address) = "nmesh_req_resume = at";
        fn attach_request() -> c_int =
            "view_cas_bytes(NMESH_REQUEST, nmesh_req_head, nmesh_req_patched, 5)";
        fn attach_bounds() -> c_int =
            "view_cas_bytes(NMESH_BOUNDS_SITE, nmesh_bounds_original, nmesh_bounds_patched, 5)";
        fn restore_request() -> c_int =
            "view_cas_bytes(NMESH_REQUEST, nmesh_req_patched, nmesh_req_head, 5)";
        fn restore_bounds() -> c_int =
            "view_cas_bytes(NMESH_BOUNDS_SITE, nmesh_bounds_patched, nmesh_bounds_original, 5)";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn read_count(at: Address, out: &mut u64) -> c_int = "read_local(at, out, 8)";
        fn app_flags() -> Address = "(unsigned char *)nmesh_app_flags";
        fn open_handle() -> *mut void = "nmesh_open";
        fn join_opened() -> i64 = "nmesh_join_opened.QuadPart";
        fn set_stage(why: *const c_char) = "nmesh_stage = why";
        fn add_failure() -> i64 = "InterlockedIncrement64(&nmesh_failures)";
        fn failure_count() -> i64 = "InterlockedCompareExchange64(&nmesh_failures, 0, 0)";
        fn read_slow() -> c_int = "InterlockedCompareExchange(&nmesh_slow_ms, 0, 0)";
        fn seen(i: usize) -> u8 = "nmesh_slot_seen[i]";
        fn ready(i: usize) -> u64 = "nmesh_slot_ready[i]";
        fn set_ready(i: usize, value: u64) = "nmesh_slot_ready[i] = value";
        fn mark_seen(i: usize) = "nmesh_slot_seen[i] = 1";
        fn tick_hz() -> c_uint = "gate_tick_hz";
        fn high(m: c_uint, axis: c_uint) -> f32 = "nmesh_b.hi[m][axis]";
        fn low(m: c_uint, axis: c_uint) -> f32 = "nmesh_b.lo[m][axis]";
        fn object_at(id: u64) -> usize = "(uintptr_t)join_object(id)";
        fn resize_terms(bytes: usize) -> *mut u64 = "realloc(nmesh_known, bytes)";
        fn allocate_terms(bytes: usize) -> *mut u64 = "malloc(bytes)";
        fn allocate_flags(count: usize) -> *mut u8 = "calloc(count, 1)";
        fn release(block: *mut void) = "free(block)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn clients() -> c_uint = "wire_clients";
        fn silent_slots(players: c_uint, tick: u64) -> c_uint = "noct_silent_slots(players, tick)";
        fn issued() -> u64 = "stats.issued";
        fn world_key(id: u64, class: &mut c_uint) -> u64 = "world_identity_key(id, class)";
        fn lock_ready() -> c_int = "nmesh_lock_ready";
        fn enter() = "EnterCriticalSection(&nmesh_lock)";
        fn leave() = "LeaveCriticalSection(&nmesh_lock)";
        fn row_count() -> i64 = "InterlockedCompareExchange64(&nmesh_rows, 0, 0)";
        fn row_at(index: c_uint) -> *const BuildRow = "&nmesh_ring[index]";
        fn rows() -> i64 = "nmesh_rows";
        fn request_rows() -> i64 = "nmesh_req_rows";
        fn geometry_rows() -> i64 = "nmesh_geom_rows";
        fn failures() -> i64 = "nmesh_failures";
        fn slow_ms() -> c_int = "nmesh_slow_ms";
        fn set_slow(ms: c_int) -> c_int = "InterlockedExchange(&nmesh_slow_ms, ms)";
        fn stage() -> CText = "nmesh_stage";
    }
    c_vars {
        owned_sites: c_uint = "nmesh_done";
        tiles_skipped: u64 = "nmesh_tiles_skipped";
        join_thread: c_ulong = "nmesh_join_thread";
        build_merged: u64 = "nmesh_b.merged";
        busy_now: c_int = "nmesh_busy_now";
        held_id: u64 = "nmesh_held_id";
        deferred: c_int = "nmesh_deferred";
        join_sequence: u64 = "nmesh_join_seq";
        deferred_sequence: u64 = "nmesh_deferred_seq";
        join_count: c_uint = "nmesh_join_count";
        build_cache: Address = "nmesh_b.cache";
        gather_us: u64 = "nmesh_b.gather_us";
        gather_end: i64 = "nmesh_b.gather_end.QuadPart";
        build_start: i64 = "nmesh_b.t0.QuadPart";
        snap: u64 = "nmesh_b.snap";
        tiled: c_int = "nmesh_b.tiled";
        tiles: u64 = "nmesh_b.tiles";
        skipped_tiles: u64 = "nmesh_b.skipped";
        prep_us: u64 = "nmesh_b.prep_us";
        work_us: u64 = "nmesh_b.work_us";
        held_count: c_uint = "nmesh_b.nheld";
        held_capacity: c_uint = "nmesh_b.held_cap";
        kept: u64 = "nmesh_b.kept";
        build_id: u64 = "nmesh_b.id";
        build_key: u64 = "nmesh_b.key";
        build_class: c_uint = "nmesh_b.klass";
        build_here: c_int = "nmesh_b.here";
        stubs: Address = "nmesh_stubs";
        requests: *mut Request = "nmesh_req_ring";
        geometries: *mut Geometry = "nmesh_geom_ring";
        owner_count: c_uint = "nmesh_nowners";
        request_installed: c_int = "nmesh_req_installed";
        bounds_installed: c_int = "nmesh_bounds_installed";
        request_patch: [u8; 5] = "nmesh_req_patched";
        bounds_patch: [u8; 5] = "nmesh_bounds_patched";
        joining: c_int = "nmesh_joining";
        join_tick: u64 = "nmesh_join_tick";
        ready_take: u64 = "nmesh_ready_take";
        active: c_int = "nmesh_b.active";
        background: c_int = "nmesh_b.async";
        snapped: c_int = "nmesh_b.snapped";
        build_released: c_int = "nmesh_b.released";
        release_tick: u64 = "nmesh_b.release";
        delay: u64 = "nmesh_b.k";
        build_wait: u64 = "nmesh_b.wait_us";
        build_stall: u64 = "nmesh_b.stall_us";
        release_time: f64 = "nmesh_b.release_time";
        game_time: f64 = "nmesh_time";
        build_kind: c_uint = "nmesh_b.kind";
        members: c_uint = "nmesh_b.members";
        geoms: u64 = "nmesh_b.geoms";
        tiles_est: u64 = "nmesh_b.tiles_est";
        estimate_us: u64 = "nmesh_b.est_us";
        take: u64 = "nmesh_b.take";
        known: *mut u64 = "nmesh_known";
        known_count: u32 = "nmesh_nknown";
        known_capacity: u32 = "nmesh_known_cap";
        skip: *mut u64 = "nmesh_skip";
        skip_used: *mut u8 = "nmesh_skip_used";
        skip_count: u32 = "nmesh_nskip";
        skip_until: u64 = "nmesh_skip_until";
        skipped: u64 = "nmesh_skipped";
        model: Model = "nmesh_model";
        thread_state: c_int = "nmesh_tstate";
        agree_silent: c_uint = "nmesh_agree_silent";
        mode: c_int = "nmesh_mode";
        installed: c_int = "nmesh_installed";
        restored: c_int = "nmesh_restored";
        gate: c_int = "nmesh_gate";
        held: c_int = "nmesh_held";
        closed: c_int = "nmesh_closed";
        win_on: c_int = "nmesh_win_on";
        pose_sim: c_int = "nmesh_pose_sim";
        watch_on: c_int = "nmesh_watch_on";
        agreed: c_int = "nmesh_agreed";
        generated: u64 = "nmesh_generated";
        regenerated: u64 = "nmesh_regenerated";
        join_builds: u64 = "nmesh_join_builds";
        free_builds: u64 = "nmesh_free_builds";
        waited: u64 = "nmesh_waited";
        gated: u64 = "nmesh_gated";
        pre_gate: u64 = "nmesh_pre_gate";
        deferrals: u64 = "nmesh_deferrals";
        held_deferred: u64 = "nmesh_held_deferred";
        joins: u64 = "nmesh_joins";
        join_passes: u64 = "nmesh_join_passes";
        join_us: u64 = "nmesh_join_us";
        max_join_us: u64 = "nmesh_max_join_us";
        build_us: u64 = "nmesh_build_us";
        max_build_us: u64 = "nmesh_max_build_us";
        last_pending: u64 = "nmesh_last_pending";
        max_pending: u64 = "nmesh_max_pending";
        tls_set: u64 = "nmesh_tls_set";
        tls_inits: u64 = "nmesh_tls_inits";
        tls_missing: u64 = "nmesh_tls_missing";
        receipt_builds: u64 = "nmesh_receipt_builds";
        receipt: u64 = "nmesh_receipt";
        unkeyed: u64 = "nmesh_unkeyed";
        gone: u64 = "nmesh_gone";
        ended: u64 = "nmesh_ended";
        slots_quiet: u64 = "nmesh_slots_quiet";
        released: u64 = "nmesh_released";
        async_builds: u64 = "nmesh_async_builds";
        async_inline: u64 = "nmesh_async_inline";
        stalls: u64 = "nmesh_stalls";
        stall_us: u64 = "nmesh_stall_us";
        max_stall_us: u64 = "nmesh_max_stall_us";
        gather_total_us: u64 = "nmesh_gather_total_us";
        max_gather_us: u64 = "nmesh_max_gather_us";
        merges: u64 = "nmesh_merges";
        merged: u64 = "nmesh_merged";
        tiles_swapped: u64 = "nmesh_tiles_swapped";
        tiles_dropped: u64 = "nmesh_tiles_dropped";
        tiles_failed: u64 = "nmesh_tiles_failed";
        max_k: u64 = "nmesh_max_k";
        wait_us: u64 = "nmesh_wait_us";
        flushed: u64 = "nmesh_flushed";
        win_from: u64 = "nmesh_win_from";
        win_until: u64 = "nmesh_win_until";
        resets: u64 = "nmesh_resets";
        gathers: u64 = "nmesh_gathers";
        gathers_native: u64 = "nmesh_gathers_native";
        pose_links: u64 = "nmesh_pose_links";
        pose_parts: u64 = "nmesh_pose_parts";
        pose_failed: u64 = "nmesh_pose_failed";
        agreements: u64 = "nmesh_agreements";
        agree_wait: u64 = "nmesh_agree_wait";
        agree_max_wait: u64 = "nmesh_agree_max_wait";
        ag_take: u64 = "nmesh_ag_take";
        agree_capped: u64 = "nmesh_agree_capped";
        agree_flushed: u64 = "nmesh_agree_flushed";
        agree_unheard: u64 = "nmesh_agree_unheard";
        agree_admissions: u64 = "nmesh_agree_admissions";
        agree_reports: u64 = "nmesh_agree_reports";
        slowed: u64 = "nmesh_slowed";
    }
    constants {
        NMESH_SITES = SITES;
        NMESH_WAIT_SITE = WAIT_SITE;
        NMESH_OFF = OFF;
        NMESH_GATHER = x4::data::nav_mesh_cache::proposed::function::GATHER.rva;
        NMESH_PUBLISH = x4::data::nav_mesh_cache::proposed::function::PUBLISH.rva;
        NMESH_TILE = x4::data::nav_mesh_cache::proposed::function::BUILD_TILE.rva;
        NMESH_TILE_REF = x4::data::detour_nav_mesh::proposed::rva::NAVMESH_TILE_REF_AT;
        NMESH_TILE_REMOVE = x4::data::detour_nav_mesh::proposed::function::NAVMESH_REMOVE_TILE.rva;
        NMESH_TILE_ADD = x4::data::detour_nav_mesh::proposed::function::NAVMESH_ADD_TILE.rva;
        NMESH_FREE = x4::data::detour::proposed::rva::FREE;
        NMESH_HIER = x4::data::component::proposed::function::GET_WORLD_TRANSFORM.rva;
        NMESH_PART_POSE = x4::data::component::proposed::rva::PUBLISHED_PART_POSE;
        NS_NATIVE = NATIVE;
        NMESH_RELEASE_MS = RELEASE_MS;
        NMESH_MEMBERS = MEMBERS;
        NMESH_JOIN_MAX = JOIN_MAX;
        NS_BUILD_WAIT = BUILD_WAIT;
        NS_DEFERRED = DEFERRED;
        NMESH_GENERATE = x4::data::nav_mesh_cache::proposed::function::GENERATE.rva;
        NMESH_REGENERATE = x4::data::nav_mesh_cache::proposed::function::REGENERATE.rva;
        NMESH_BUSY = x4::data::nav_mesh_cache::proposed::function::IS_BUSY.rva;
        NMESH_GQ_NONE = IDLE;
        NMESH_GQ_PENDING = PENDING;
        NMESH_GQ_RUNNING = RUNNING;
        NMESH_GQ_DONE = DONE;
        NMESH_WATCH_JOIN = WATCH_JOIN;
        NMESH_SRC_BANK = BANK;
        NMESH_SRC_OWN = OWN;
        NS_SNAPSHOT = SNAPSHOT;
        NS_BACKGROUND = BACKGROUND;
        NMESH_AGREE_CAP = AGREE_CAP;
        NMESH_WATCH_OWNERS = OWNERS;
        NMESH_WATCH_PARTS = PARTS;
        NMESH_REQ_RING = REQUEST_ROWS;
        NMESH_GEOM_RING = GEOMETRY_ROWS;
        NMESH_NAME = NAME;
        NMESH_STUB_SIZE = STUB_BYTES;
        NMESH_REQ_STUB = REQUEST_STUB;
        NMESH_BOUNDS_STUB = BOUNDS_STUB;
        NMESH_REQUEST = x4::data::walk_mesh::proposed::function::REQUEST_REBUILD.rva;
        NMESH_BOUNDS_SITE = x4::data::nav_mesh_cache::proposed::site::GATHER_CALL_BOUNDS.rva;
        NMESH_REQ_PIN_SIZE = x4::data::walk_mesh::proposed::REQUEST_REBUILD_HEAD;
        NMESH_GATE_WAIT = GATE_WAIT;
        NMESH_POLL_MS = POLL_MS;
        NS_RUN = RUN;
        NS_PARKED = PARKED;
        NS_TAKE_WAIT = TAKE_WAIT;
        NS_RELEASE_WAIT = RELEASE_WAIT;
        NS_RELEASING = RELEASING;
        NMESH_K_REGENERATE = REGENERATE;
        NMESH_JOIN_WINDOW = JOIN_WINDOW;
        NMESH_OBSERVE = OBSERVE;
        NMESH_SYNC = SYNC;
        NMESH_ASYNC = ASYNC;
        NMESH_K_GENERATE = GENERATE;
        NMESH_GATE_ARRIVED = ARRIVED;
        NMESH_GATE_FORCED = FORCED;
        NMESH_RING = RING;
        NMESH_AGREE_BYTES = REPORT_BYTES;
        GATE_CLIENTS_MAX = CLIENTS;
        WORLD_KEY_NONE = KEY_NONE;
    }
    layouts {
        type nmesh_req_row = Request {
            tick: tick, owner: owner, listener_id: listener_id, box: area,
            thread: thread, scope: scope, site: site, listener_class: listener_class, frames: frames
        };
        type nmesh_geom_row = Geometry {
            take: take, id: id, owner: owner, hash: hash, index: index, count: count,
            owner_class: owner_class,
            kind: kind, source: source, children: children, live_children: live_children,
            pose_diff: pose_diff, link_diff: link_diff, name: name, gkind: build_kind
        };
        type nmesh_owner_note = Owner { component: component, start: start, link_diff: link_diff };
        type nmesh_part_note = Part { source: source, diff: diff };
        type nmesh_row = BuildRow {
            tick: tick, id: id, us: micros, time: time, take: take,
            gather_us: gather_us, prep_us: prep_us, wait_us: wait_us, stall_us: stall_us,
            tiles: tiles, kept: kept, skipped: skipped, geoms: geoms, est_us: est_us, k: k,
            merged: merged, snap: snap, kind: kind, joined: joined, async: background
        };
        type nmesh_model_t = Model {
            base_us: base_us, geom_us: geom_us, tile_us: tile_us, safety_pct: safety_pct,
            kmin: kmin, kmax: kmax, sync_us: sync_us, coalesce: coalesce, pair_us: pair_us
        };
    }
    c_includes {
        "determinism/navigation/nav_mesh/c_kept_tls.h";
        "determinism/navigation/nav_mesh/c_kept_request.h";
        "determinism/navigation/nav_mesh/c_kept_split.h";
    }
}
