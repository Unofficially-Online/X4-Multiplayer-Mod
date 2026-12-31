//! The octree probe's C boundary. C tests see the same tables and counters as the gate.
use core::ffi::CStr;

use crate::win_ffi::c_long;
use x4::c::{
    CRITICAL_SECTION, CVar, LargeInteger, Opaque, Volatile, Word, c_char, c_int, c_uint, flag as truth,
    refer, void,
};
use x4::data::nav_octree::proposed::function as octree_fn;
use x4::data::nav_octree_builder::proposed::function as make_fn;
use x4::data::nav_octree_cache::{self, function as cache_fn, proposed::function as native};
use x4::data::{object_nav_octree_builder as builder, x_lib_object};
use x4::mem::Plain;
use x4::thread::Handle;
use x4::{Address, CText, Row};

use super::state::{NOCT_BUILDER_SIZE, SHARED, TABLES};
use super::types::{
    AGREED, Assignment, BASE_SITES, BUILD, BUILT, CAPTURED, CHUNK_BYTES, CLIENTS, Context, DEADLINE,
    DEFAULT_DELAY, DUE_MAX, EMPTY, EXISTING, FOUND, FREE, GATE_CLIENTS_MAX, GET, GONE, HIDDEN, Hidden,
    INVALIDATE, INVALIDATED, Invalidation, JOIN_MS, JoinKey, KEY_NONE, LOOK_ROWS, Lookup, MAKE, MAX_DELAY,
    MISS, NEVER, NOCT_FRESH, NOCT_HIDDEN, NOCT_INVALS, NOCT_JOIN_MARKS, NOCT_JOIN_WAITS, NOCT_LEAVE_COUNTS,
    NOCT_LOOK_FRAME, NOCT_LOOK_RING, NOCT_ORDER, NOCT_RECORDS, NOCT_RING, NOCT_SNAPS, NOOP, OBSERVE, OFF,
    Order, PENDING, PILOTS, PLACE, POP, POSE, Part, REPORT_BITS, REPORT_BYTES, REQUEST, REQUESTED, Record,
    Redirect, Report, SCRATCH_PARTS, SHOWN_ROWS, SITES, STOP_REASON, STUB_BYTES, SYNC, Shown, Snapshot,
    VISIBLE,
};
use super::x4_needs::{LOOK_RETURNS, PATCH_SITES, site};
use super::{
    builds_drain, builds_track, content_hash, counters_reset, installation_run, join_adopt, join_export,
    join_extras, join_wait, joins_run, lookups_count, lua_export, models_leave, order_compute, records_apply,
    report_encode, reports_apply, requests_read, requests_track, results_track, rows_write, sites_update,
    snapshots_capture, snapshots_replay, snapshots_track, status_write, visibility_apply,
};

/// One element of a shared table. The caller holds the octree lock for its entire use.
pub fn entry<T: Plain, const N: usize>(table: &CVar<[T; N]>, index: usize) -> Word<T> {
    assert!(index < N);
    Word::from_c(table.as_ptr().cast::<T>().wrapping_add(index)).expect("octree table")
}

/// Pass C the actual record so its writes are visible to the next lookup.
fn pointer(record: Option<Word<Record>>) -> *mut Record {
    record.map_or(core::ptr::null_mut(), Word::as_ptr)
}

/// Publish the supplied stage before incrementing the gate's stop counter.
fn failure(why: *const c_char) -> i32 {
    failure_stage.set(why);
    add_failure();
    0
}

/// Record a failure with a stage name that remains valid until the next status read.
pub fn fail(why: &'static CStr) {
    failure(why.as_ptr());
}

/// Read a single request count with the same reader as C.
pub fn count(at: Address) -> Option<u64> {
    let mut value = 0;
    (read_count(at, &mut value) != 0).then_some(value)
}

/// Copy one octree publication while holding the ring lock.
pub fn shown(index: u32) -> Shown {
    *refer(shown_at(index)).expect("octree publication")
}

/// Copy one lookup while holding the ring lock.
pub fn lookup(index: u32) -> Lookup {
    *refer(lookup_at(index)).expect("octree lookup")
}

/// The lookup and invalidation sites' names in the rows (each its call's address), then the tail and others.
const SITE_NAMES: [&CStr; 10] = [
    c"446a8b", c"53f129", c"53fcfa", c"75b0db", c"7450d3", c"745255", c"753510", c"784691", c"tail", c"other",
];
/// The lookup results' names in the rows.
const RESULT_NAMES: [&CStr; 4] = [c"miss", c"hidden", c"visible", c"invalidated"];

/// Index 9 names every unknown return site.
pub fn site_label(site: u8) -> CText {
    CText::of(SITE_NAMES[usize::from(site.min(9))])
}

/// An unknown result displays as a miss.
pub fn result_label(result: u8) -> CText {
    CText::of(RESULT_NAMES[if result < 4 { usize::from(result) } else { 0 }])
}

/// C's NOCT_CHUNK_BYTES by its C name (an array length).
const NOCT_CHUNK_BYTES: usize = CHUNK_BYTES;

/// A stage set by the installer or a failure, possibly null in a status dump.
pub fn stage() -> CText {
    CText::from_c(stage_c())
}

/// Format the whole row while locked and end it after releasing the lock.
fn status(out: *mut c_char, cap: usize) -> i32 {
    rows_write::locked(|| {
        let mut row = Row::begin_c(out, cap);
        status_write::write(&mut row);
        row
    })
    .end()
}

/// Use the initialized C lock, including the enter and leave calls interposed by tests.
pub fn locked<T>(body: impl FnOnce() -> T) -> T {
    enter();
    let result = body();
    leave();
    result
}

/// The object's final reference releases the XLib holder through its release method.
pub fn release_holder(holder: Address) {
    let pointer = holder.as_c().cast::<void>();
    x4::call::vtable_entry_of_live::<extern "C" fn(*mut void)>(
        pointer,
        x_lib_object::proposed::slot::REFERENCE_INTERFACE_RELEASE,
    )(pointer);
}

/// The original lookup and the C test double both return the object through this output.
pub fn object_for(id: u64) -> Address {
    let mut object = Opaque::NULL;
    lookup_object(&mut object, id);
    Address::new(object.value())
}

/// The worker and synchronous join share the same manual-reset build event.
pub fn open_event() -> Option<Handle> {
    Handle::from_raw(open_handle())
}

/// The manual reset event may be absent during setup.
pub fn snapshot_event() -> Option<Handle> {
    Handle::from_raw(event_handle())
}

/// The wait result is advisory. The builder checks the snapshot and stop conditions again under lock.
pub fn wait_for_snapshot() {
    if let Some(event) = snapshot_event() {
        event.wait(50);
    }
}

/// Use the same guarded reader as C for the header and separately stored depth.
pub fn read_bytes(at: Address, bytes: &mut [u8]) -> Option<()> {
    (read_buffer(at, bytes.as_mut_ptr(), bytes.len()) != 0).then_some(())
}

/// Read into the current thread's chunk before borrowing its initialized prefix.
pub fn with_chunk<T>(at: Address, size: usize, consume: impl FnOnce(&[u8]) -> T) -> Option<T> {
    let bytes = hash_chunk();
    if read_buffer(at, bytes, size) == 0 {
        return None;
    }
    Some(consume(x4::mem::own_slice(bytes, size)))
}

/// Hash a result into the caller's cell count even if the final read fails.
fn content(octree: *const u8, cells: *mut u64) -> u64 {
    let output = Word::from_c(cells).expect("octree cell count");
    content_hash::digest(Address::new(octree as usize), |n| output.set(n))
}

/// What the walk over the models' octrees counts, in the caller's array.
fn leave_counts(counts: *mut u64) -> Array<u64> {
    Array::output(counts, NOCT_LEAVE_COUNTS)
}

/// Erase by the index of the record the lookup returned.
pub fn erase_record(slot: Word<Record>) {
    records_apply::erase(record_index(slot.as_ptr()) as usize);
}

/// The pop callback writes the flag only when it finds a request.
fn pop(original: extern "C" fn(Opaque, *mut u8) -> u64, cache: Opaque, flag: *mut u8) -> u64 {
    builds_track::pop(|| original(cache, flag), || Word::from_c(flag).expect("request flag").get())
}

/// Track a creation after the native caller has returned its pointer. X4 gets no octree of a dropped request.
fn made(octree: Opaque) -> Opaque {
    Opaque::of_value(results_track::created(Address::new(octree.value())).value())
}

/// Capture the root lookup's actual return value even when it differs from the out parameter.
fn existing(root: Opaque, result: *mut Opaque) -> *mut Opaque {
    if context.get().valid != 0 && !result.is_null() {
        let octree = x4::ffi::get(result);
        results_track::looked(root.value() as u64, Address::new(octree.value()));
        if !octree.is_null() {
            context.modify(|ctx| ctx.existing = Address::new(octree.value()));
        }
    }
    result
}

/// Where the collector takes a part to be. X4 answers with the place its animation has now, on the PC that moves it:
/// one that draws the station, not one that does not. An octree takes every part at rest.
fn part_pose(component: Opaque, part: Opaque) -> Opaque {
    if builds_track::old_way() {
        type PoseFn = extern "C" fn(Opaque, Opaque) -> Opaque;
        let published_pose = x4::image::address(x4::data::component::proposed::rva::PUBLISHED_PART_POSE);
        return published_pose.as_c_fn::<PoseFn>().expect("part pose")(component, part);
    }
    Opaque::of_value(super::x4_needs::part_at_rest(Address::new(part.value())).value())
}

/// X4's live transform of a component in a space: (component, m[16], time, space, flag).
type LiveFn = extern "C" fn(Opaque, *mut f32, f64, Opaque, u8);
/// X4's published transform of a component in a space: (component, m[16], space, flag).
type PublishedFn = extern "C" fn(Opaque, *mut f32, Opaque, u64) -> Opaque;

/// Where the collector takes a child to stand in its object. X4 composes the places this PC last published for its
/// picture: old ones, or none, on a PC that does not draw the object. Inside our collection (the join, the main thread)
/// the live chain answers at the step's time, as the walk meshes' gather does; everywhere else X4's own answer.
fn child_place(child: Opaque, out: *mut f32, object: Opaque, flag: u64) -> Opaque {
    use x4::data::component;
    if snapshots_capture::collecting() && flag & 0xff == 0 && !out.is_null() && !builds_track::old_way() {
        let live_place = component::function::TRANSFORM_RELATIVE_TO.as_c_fn::<LiveFn>();
        live_place(child, out, snapshots_capture::step_time(), object, 0);
        return Opaque::of_value(out as usize);
    }
    let published_place = component::proposed::function::GET_WORLD_TRANSFORM.as_c_fn::<PublishedFn>();
    published_place(child, out, object, flag)
}

/// Native invalidation precedes inspection of the object ID.
fn invalidate(original: extern "C" fn(Opaque), site: u32, object: Opaque) {
    original(object);
    requests_track::invalidated(site, Address::new(object.value()));
}

/// Injected request function for a cache miss, used only when the low ask byte is set.
pub type Request = extern "C" fn(Opaque, u64, u32);

/// A lookup's inputs, shared by the test double and the live entry.
struct Query {
    /// Original cache receiving a repeated request.
    cache: Opaque,
    /// Output location that receives a reference.
    out: *mut Opaque,
    /// The requested object.
    object: Opaque,
    /// Selects the trigger-parts variant.
    flag: u32,
    /// A missing result may request a build.
    ask: u32,
}

impl Query {
    /// Pass through the original return pointer when filtering clears the caller's output.
    fn get(
        self,
        original: extern "C" fn(Opaque, *mut Opaque, Opaque, u32, u32) -> *mut Opaque,
        request: Option<Request>,
        site: u32,
    ) -> *mut Opaque {
        let Self { cache, out, object, flag, ask } = self;
        let ask = requests_track::asks(ask);
        let result = original(cache, out, object, flag, ask);
        if records_apply::deadline() && !out.is_null() {
            requests_track::filter(
                site,
                Address::new(x4::ffi::get(out).value()),
                Address::new(object.value()),
                flag,
                ask,
                || x4::ffi::put(out, Opaque::NULL),
                |id, byte| request.expect("cache request")(cache, id, byte),
            );
        }
        result
    }
}

/// One of the joiner's lookups, with no request on a miss.
pub type Get = extern "C" fn(Opaque, *mut Opaque, Opaque, u32, u32) -> *mut Opaque;

/// A counted C buffer. Access individual elements without holding a borrow across a cache call.
#[derive(Clone, Copy)]
pub struct Array<T: Plain> {
    /// First element, or null for unused inputs.
    data: *mut T,
    /// Element count from the C call or allocation.
    count: usize,
}

impl<T: Plain> Array<T> {
    /// An input supplied by session join. A null pointer is allowed for unused inputs.
    fn input(data: *const T, count: u32) -> Self {
        Self { data: data.cast_mut(), count: count as usize }
    }

    /// A caller-owned output or counter array.
    fn output(data: *mut T, count: usize) -> Self {
        Self { data, count }
    }

    /// Allocate a zeroed transfer buffer on the C heap, returning a null pointer for zero entries.
    pub fn zeroed(count: usize) -> Option<Self> {
        if count == 0 {
            return Some(Self::output(core::ptr::null_mut(), 0));
        }
        let data = allocate(count, size_of::<T>());
        (!data.is_null()).then(|| Self::output(data.cast(), count))
    }

    /// Free a temporary buffer or a transfer that could not be completed.
    pub fn free(self) {
        release_array(self.data.cast());
    }

    /// Number of entries supplied by session join or allocated for export.
    pub fn count(self) -> usize {
        self.count
    }

    /// Access only the entry being used, preserving the C short circuit on unused null inputs.
    fn at(self, index: usize) -> Word<T> {
        assert!(index < self.count);
        Word::from_c(self.data.wrapping_add(index)).expect("join buffer")
    }

    /// Read a single element by value.
    pub fn get(self, index: usize) -> T {
        self.at(index).get()
    }

    /// Update an output element or an element of a private allocation.
    pub fn set(self, index: usize, value: T) {
        self.at(index).set(value);
    }
}

impl Array<u64> {
    /// Counts are cumulative across the caller's admission work.
    pub fn increment(self, index: usize) {
        self.set(index, self.get(index).wrapping_add(1));
    }
}

/// The caller's pointer and count for one export.
pub struct Output<T: Plain> {
    /// Destination of the transferred allocation.
    data: *mut *mut T,
    /// Destination of the number of exported elements.
    count: *mut u32,
}

impl<T: Plain> Output<T> {
    /// Clear a previous result even if this call will fail the mode checks.
    pub fn clear_pointer(&self) {
        Word::from_c(self.data).expect("join output").set(core::ptr::null_mut());
    }

    /// Set the current number of entries.
    pub fn set_count(&self, count: u32) {
        Word::from_c(self.count).expect("join count").set(count);
    }

    /// Transfer the C heap allocation to session join.
    pub fn give(&self, rows: Array<T>) {
        Word::from_c(self.data).expect("join output").set(rows.data);
    }
}

/// Read the cache instance only after the admission preconditions.
pub fn global_cache() -> Option<Address> {
    let at = x4::image::address(nav_octree_cache::global::INSTANCE.rva);
    let mut cache = Address::NULL;
    (read_cache(at, &mut cache) != 0 && !cache.is_null()).then_some(cache)
}

/// Resolve the live cache lookup for adoption.
pub fn native_get() -> Get {
    native::LOOKUP.as_c_fn()
}

/// Resolve the live cache request for adoption.
pub fn native_request() -> Request {
    native::REQUEST.as_c_fn()
}

/// The test can replace the getter for the joiner's first wait.
pub fn wait_get() -> Get {
    test_get().as_c_fn().unwrap_or_else(native_get)
}

/// The test can replace requests for already visible keys.
pub fn shown_request() -> Request {
    test_request().as_c_fn().unwrap_or_else(native_request)
}

/// Send a native request without opening another record in the hook.
pub fn ask(request: Request, cache: Address, id: u64, flag: u32) {
    request(Opaque::of_value(cache.value()), id, flag);
}

/// X4's own function that takes one octree out of a map: (cache, map, key).
pub type Take = extern "C" fn(Opaque, Opaque, u64);

/// Resolve it for the models' octrees a join takes out.
pub fn native_take() -> Take {
    native::TAKE_OUT.as_c_fn()
}

/// Take the octree under `key` out of `map`, one of the cache's.
pub fn take_out(take: Take, cache: Address, map: Address, key: u64) {
    take(Opaque::of_value(cache.value()), Opaque::of_value(map.value()), key);
}

/// Take a reference from the output word of a lookup with ask cleared.
pub fn lookup_cached(get: Get, cache: Address, object: Address, flag: u32) -> Address {
    let mut out = Opaque::NULL;
    get(Opaque::of_value(cache.value()), &mut out, Opaque::of_value(object.value()), flag, 0);
    Address::new(out.value())
}

/// Remapped object pointers, one per session key.
fn objects(data: *const *mut void, count: u32) -> Array<Address> {
    Array::input(data.cast(), count)
}

/// Cache builder supplied by the live gate or a C test.
pub type Build = extern "C" fn(Opaque, u64, u32) -> u8;

/// Resolve the builder after reading the global cache.
pub fn native_build() -> Build {
    cache_fn::BUILD.as_c_fn()
}

/// Some tests supply no builder because the join is known to have no due records.
pub fn build_key(build: Option<Build>, cache: Address, key: u64) -> bool {
    build.expect("inline octree builder")(Opaque::of_value(cache.value()), key >> 1, (key & 1) as u32) != 0
}

/// Compare and swap exactly four displacement bytes through the view's cross-block helper.
pub fn swap_relative(i: usize, before: i32, after: i32) -> bool {
    let original = before.to_le_bytes();
    let desired = after.to_le_bytes();
    replace_bytes(site(i).rva.wrapping_add(1), original.as_ptr(), desired.as_ptr()) != 0
}

/// Access the gate's real vtable entry point, including in a mixed build.
pub fn slot_hook() -> Address {
    slot_address()
}

/// Enter a live cache lookup with its own return site in addition to X4's five arguments.
extern "C" fn lookup_body(
    cache: Opaque,
    out: *mut Opaque,
    object: Opaque,
    flag: u32,
    ask: u32,
    ret: Address,
) -> *mut Opaque {
    let query = Query { cache, out, object, flag, ask };
    query.get(native_get(), Some(native_request()), lookups_count::site_of(ret, false))
}

x4::return_address_hook!(x4noct_lookup, lookup_body, 5);

/// Select the entry which the stub jumps to, preserving the caller's return address.
pub fn target(kind: u8) -> Address {
    match kind {
        POP => pop_address(),
        BUILD => build_address(),
        MAKE => creation_address(),
        REQUEST => request_address(),
        INVALIDATE => invalidate_address(),
        EXISTING => existing_address(),
        POSE => part_pose_address(),
        PLACE => child_place_address(),
        _ => x4::hook::Code::of(x4noct_lookup as unsafe extern "C" fn()).address(),
    }
}

/// Clear a whole shared C table without making a table-sized stack copy.
pub fn clear_table<T: Plain, const N: usize>(table: &CVar<[T; N]>) {
    x4::mem::own_zero(table.as_ptr().cast(), 0, size_of::<[T; N]>());
}

/// Publish a permanent stage string.
pub fn stage_set(why: &'static CStr) {
    failure_stage.set(why.as_ptr());
}

/// Create the manual-reset snapshot event initially unsignaled.
pub fn create_snapshot_event() {
    let raw = x4::thread::event_create(true, false).map_or(core::ptr::null_mut(), Handle::raw);
    set_snapshot_event(raw);
}

/// Create the manual-reset build event initially open.
pub fn create_open_event() {
    let raw = x4::thread::event_create(true, true).map_or(core::ptr::null_mut(), Handle::raw);
    set_open_event(raw);
}

x4::c_api! {
    module "determinism/navigation/nav_octree" prefix x4noct;
    state {
        noct_sites: [Redirect; 19] = PATCH_SITES;
        noct_look_returns: [u32; 9] = LOOK_RETURNS;
        noct_installed: c_int = SHARED.install.installed;
        noct_restored: c_int = SHARED.install.restored;
        noct_mode: c_int = SHARED.install.mode;
        noct_done: c_uint = SHARED.install.done;
        noct_delay: c_uint = SHARED.install.delay;
        noct_stubs: Address = SHARED.install.stubs;
        noct_lock: CRITICAL_SECTION = SHARED.install.lock;
        noct_lock_ready: c_int = SHARED.install.lock_ready;
        noct_open: *mut void = SHARED.install.open;
        noct_snapshot: c_int = SHARED.install.snapshot;
        noct_slot1_swapped: c_int = SHARED.install.slot1_swapped;
        noct_view_ask_done: c_int = SHARED.install.view_ask_done;
        #[c_typedef = "noct_slot1_fn"] noct_slot1_original: Option<extern "C" fn(*mut void)> = SHARED.install.slot1_original;
        #[c_typedef = "noct_lookup_fn"] noct_lookup_original: Option<extern "C" fn(*mut *mut void, u64) -> *mut *mut void> =
            SHARED.install.lookup_original;
        #[c_typedef = "noct_append_fn"] noct_append_original: Option<extern "C" fn(*mut void, *mut void, *mut void, *mut void)> =
            SHARED.install.append_original;
        noct_snap_event: *mut void = SHARED.install.snap_event;
        noct_snap_scratch: Address = SHARED.install.snap_scratch;
        noct_stage: CText = SHARED.install.stage;
        noct_closed: c_int = SHARED.builds.closed;
        noct_busy: c_int = SHARED.builds.busy;
        noct_held: c_int = SHARED.builds.held;
        noct_deferred: c_int = SHARED.builds.deferred;
        noct_joining: c_int = SHARED.builds.joining;
        noct_drained: c_int = SHARED.builds.drained;
        noct_drain_join: c_int = SHARED.builds.drain_join;
        noct_pops: u64 = SHARED.builds.pops;
        noct_builds: u64 = SHARED.builds.builds;
        noct_deferrals: u64 = SHARED.builds.deferrals;
        noct_join_builds: u64 = SHARED.builds.join_builds;
        noct_free_builds: u64 = SHARED.builds.free_builds;
        noct_build_us: u64 = SHARED.builds.build_us;
        noct_max_build_us: u64 = SHARED.builds.max_build_us;
        noct_waited: u64 = SHARED.builds.waited;
        noct_joins: u64 = SHARED.builds.joins;
        noct_join_passes: u64 = SHARED.builds.join_passes;
        noct_join_us: u64 = SHARED.builds.join_us;
        noct_max_join_us: u64 = SHARED.builds.max_join_us;
        noct_last_pending: u64 = SHARED.builds.last_pending;
        noct_max_pending: u64 = SHARED.builds.max_pending;
        noct_held_deferred: u64 = SHARED.builds.held_deferred;
        noct_asks_held: u64 = SHARED.builds.asks_held;
        noct_ring: [Shown; NOCT_RING] = TABLES.ring;
        noct_rows: Volatile<i64> = SHARED.rows.rows;
        noct_failures: Volatile<i64> = SHARED.rows.failures;
        noct_records: [Record; NOCT_RECORDS] = TABLES.records;
        noct_hidden: [Hidden; NOCT_HIDDEN] = TABLES.hidden;
        noct_invals: [Invalidation; NOCT_INVALS] = TABLES.invals;
        noct_hidden_count: c_uint = SHARED.records.hidden_count;
        noct_record_count: c_uint = SHARED.records.record_count;
        noct_live: c_uint = SHARED.records.live;
        noct_gen: u64 = SHARED.records.generation;
        noct_serial: u64 = SHARED.records.serial;
        noct_inval_count: u64 = SHARED.records.inval_count;
        noct_visible_tick: u64 = SHARED.records.visible_tick;
        noct_next_due: u64 = SHARED.records.next_due;
        noct_requested: u64 = SHARED.records.requested;
        noct_published: u64 = SHARED.records.published;
        noct_hides: u64 = SHARED.records.hides;
        noct_rerequests: u64 = SHARED.records.rerequests;
        noct_view_asks: u64 = SHARED.records.view_asks;
        noct_invalidations: u64 = SHARED.records.invalidations;
        noct_stale: u64 = SHARED.records.stale;
        noct_unrecorded: u64 = SHARED.records.unrecorded;
        noct_inline: u64 = SHARED.records.inline;
        noct_inline_us: u64 = SHARED.records.inline_us;
        noct_max_inline_us: u64 = SHARED.records.max_inline_us;
        noct_postponed: u64 = SHARED.records.postponed;
        noct_max_records: u64 = SHARED.records.max_records;
        noct_max_hidden: u64 = SHARED.records.max_hidden;
        noct_drain_us: u64 = SHARED.records.drain_us;
        noct_order: [Order; NOCT_ORDER] = TABLES.order;
        noct_fresh: [u64; NOCT_FRESH] = TABLES.fresh;
        noct_fresh_count: c_uint = SHARED.agreed.fresh_count;
        noct_next_index: u64 = SHARED.agreed.next_index;
        noct_shown_index: u64 = SHARED.agreed.shown_index;
        noct_local_w: u64 = SHARED.agreed.local_w;
        noct_agreed_total: u64 = SHARED.agreed.agreed_total;
        noct_keys_hash: u64 = SHARED.agreed.keys_hash;
        noct_local_records: u64 = SHARED.agreed.local_records;
        noct_reports: u64 = SHARED.agreed.reports;
        noct_max_wait: u64 = SHARED.agreed.max_wait;
        noct_held_id: u64 = SHARED.agreed.held_id;
        noct_unheard: u64 = SHARED.agreed.unheard;
        noct_silent: c_uint = SHARED.agreed.silent;
        noct_held_flag: u32 = SHARED.agreed.held_flag;
        noct_enumerated: c_int = SHARED.agreed.enumerated;
        noct_slot_reports: [Report; GATE_CLIENTS_MAX] = TABLES.slot_reports;
        noct_look_frame: [Lookup; NOCT_LOOK_FRAME] = TABLES.look_frame;
        noct_look_ring: [Lookup; NOCT_LOOK_RING] = TABLES.look_ring;
        noct_look_frame_count: c_uint = SHARED.rows.look_frame_count;
        noct_looks: Volatile<i64> = SHARED.rows.looks;
        noct_look_overflow: u64 = SHARED.rows.look_overflow;
        noct_snaps: [Snapshot; NOCT_SNAPS] = TABLES.snaps;
        noct_snap_count: c_uint = SHARED.snapshots.count;
        noct_snap_fresh: [u64; NOCT_FRESH] = TABLES.snap_fresh;
        noct_snap_fresh_count: c_uint = SHARED.snapshots.fresh_count;
        noct_scratch_builder: [u8; NOCT_BUILDER_SIZE] = TABLES.scratch_builder.0;
        noct_builder_view: Volatile<c_long> = SHARED.snapshots.builder_view;
        noct_main_view: c_long = SHARED.snapshots.main_view;
        noct_snap_captured: u64 = SHARED.snapshots.captured;
        noct_snap_gone: u64 = SHARED.snapshots.gone;
        noct_snap_used: u64 = SHARED.snapshots.used;
        noct_snap_live: u64 = SHARED.snapshots.live;
        noct_snap_waits: u64 = SHARED.snapshots.waits;
        noct_snap_max_parts: u64 = SHARED.snapshots.max_parts;
        noct_snap_us: u64 = SHARED.snapshots.us;
        noct_snap_max_us: u64 = SHARED.snapshots.max_us;
        noct_snap_dropped: u64 = SHARED.snapshots.dropped;
        noct_join_waits: [u64; NOCT_JOIN_WAITS] = TABLES.join_waits;
        noct_join_nwaits: c_uint = SHARED.join.wait_count;
        noct_join_native_records: u64 = SHARED.join.native_records;
        noct_join_waited_ms: u64 = SHARED.join.waited_ms;
        noct_join_wait_left: u64 = SHARED.join.wait_left;
        noct_join_shown_added: u64 = SHARED.join.shown_added;
        noct_join_hold: c_int = SHARED.join.hold;
        noct_join_hold_ms: c_uint = SHARED.join.hold_ms;
        noct_join_marks: [u64; NOCT_JOIN_MARKS] = TABLES.join_marks;
        noct_join_nmarked: c_uint = SHARED.join.mark_count;
        noct_join_marked_hides: u64 = SHARED.join.marked_hides;
        noct_join_extra: [u64; NOCT_JOIN_WAITS] = TABLES.join_extra;
        noct_join_nextra: c_uint = SHARED.join.extra_count;
        noct_join_sweep: c_int = SHARED.join.sweep;
        noct_join_swept: [u64; NOCT_LEAVE_COUNTS] = TABLES.join_swept;
        noct_join_replay_until: u64 = SHARED.join.replay_until;
        noct_replay_inline: u64 = SHARED.join.replay_inline;
        noct_replay_unbuilt: u64 = SHARED.join.replay_unbuilt;
        noct_replay_inline_us: u64 = SHARED.join.replay_inline_us;
        noct_view_override: Address = SHARED.tests.view_override;
        #[c_typedef = "noct_request_fn"] noct_join_request_test: Option<extern "C" fn(*mut void, u64, u32)> = SHARED.tests.request;
        #[c_typedef = "noct_get_fn"] noct_join_get_test: Option<extern "C" fn(*mut void, *mut *mut void, *mut void, u32, u32) -> *mut *mut void> =
            SHARED.tests.get;
    }
    functions {
        fn noct_rel_to(i: c_uint, target: *const void) -> i32 =
            sites_update::relative(i as usize, Address::new(target as usize));
        fn noct_site_state(i: c_uint) -> c_int = sites_update::state(i as usize);
        fn noct_pins_ok() -> c_int = truth(sites_update::pins());
        fn noct_reset_counters() = counters_reset::reset();
        fn noct_arm(mode: c_int, delay: c_uint, snapshot: c_int) -> c_int =
            truth(installation_run::arm(mode, delay, snapshot));
        fn noct_owned() -> c_int = truth(installation_run::owned());
        fn noct_check() -> c_int = truth(installation_run::check());
        fn noct_restore() = installation_run::restore();
        fn noct_join_with(cache: Address, build: Option<extern "C" fn(Opaque, u64, u32) -> u8>,
                          tick: u64, timeout: c_uint) -> c_int =
            truth(joins_run::join_with(cache, build, tick, timeout));
        fn noct_join(tick: u64, timeout: c_uint) -> c_int = truth(joins_run::join(tick, timeout));
        fn noct_open_builds() = builds_drain::open();
        fn noct_join_export(head: *mut u64, entries: *mut *mut Assignment, ne: *mut u32,
                            keys: *mut *mut JoinKey, nh: *mut u32) -> c_int =
            truth(join_export::export(Array::output(head, 4), Output { data: entries, count: ne },
                                     Output { data: keys, count: nh }));
        fn noct_join_native(keys: *const JoinKey, count: u32) =
            join_wait::native(Array::input(keys, count));
        fn noct_join_export_shown(shown: *mut *mut JoinKey, n: *mut u32) -> c_int =
            truth(join_export::export_shown(Output { data: shown, count: n }));
        fn noct_join_shown_with(cache: Address, keys: *const JoinKey, n: u32,
                                local: *const *mut void) -> c_int =
            truth(join_adopt::shown(cache, Array::input(keys, n), objects(local, n)));
        fn noct_join_adopt_shown(keys: *const JoinKey, n: u32, local: *const *mut void) -> c_int =
            truth(join_adopt::cache().is_some_and(|cache|
                join_adopt::shown(cache, Array::input(keys, n), objects(local, n))));
        fn noct_join_adopt(head: *const u64, entries: *const Assignment, ne: u32, keys: *const JoinKey,
                           nh: u32, local: *const *mut void, held: *const *mut void,
                           counts: *mut u64) -> c_int =
            truth(join_adopt::Admission {
                head: Array::input(head, 4), entries: Array::input(entries, ne), objects: objects(local, ne),
                hidden: Array::input(keys, nh), hidden_objects: objects(held, nh),
                counts: Array::output(counts, 4),
            }.adopt());
        fn noct_join_models_with(take: Option<extern "C" fn(Opaque, Opaque, u64)>, cache: Address,
                                 joiner: c_int, counts: *mut u64) -> c_int =
            truth(models_leave::leave(take.expect("take out octree"), cache, joiner != 0, leave_counts(counts)));
        fn noct_join_models(counts: *mut u64) -> c_int = truth(models_leave::leave_here(leave_counts(counts)));
        fn noct_join_extras(named: *const u64, n: u32, first: *mut u64) -> c_uint =
            join_extras::note(Array::input(named, n), Word::from_c(first).expect("first extra"));
        fn noct_join_extras_out(take: Option<extern "C" fn(Opaque, Opaque, u64)>, cache: Address,
                                counts: *mut u64) -> c_int =
            truth(join_extras::take_out(take.expect("take out octree"), cache, leave_counts(counts)));
        fn noct_join_wait(cache: Address, tick: u64) = join_wait::wait(cache, tick);
        fn noct_pop_with(original: Option<extern "C" fn(Opaque, *mut u8) -> u64>,
                         cache: Opaque, flag: *mut u8) -> u64 =
            pop(original.expect("pop request"), cache, flag);
        #[hook] fn noct_pop(cache: Opaque, flag: *mut u8) -> u64 =
            pop(native::POP.as_c_fn(), cache, flag);
        fn noct_build_with(original: Option<extern "C" fn(Opaque, u64, u32) -> u8>,
                           cache: Opaque, id: u64, flag: u32) -> u8 =
            builds_track::build(id, flag, || original.expect("build octree")(cache, id, flag));
        #[hook] fn noct_build(cache: Opaque, id: u64, flag: u32) -> u8 =
            noct_build_with(Some(cache_fn::BUILD.as_c_fn()), cache, id, flag);
        fn noct_content(octree: *const u8, cells: *mut u64) -> u64 = content(octree, cells);
        fn noct_octree_with(original: Option<extern "C" fn(Opaque) -> Opaque>, builder: Opaque) -> Opaque =
            made(snapshots_replay::octree(original.expect("create octree"), builder));
        #[hook] fn noct_octree(builder: Opaque) -> Opaque =
            noct_octree_with(Some(make_fn::MAKE.as_c_fn()), builder);
        fn noct_request_with(original: Option<extern "C" fn(Opaque, u64, u32)>,
                             cache: Opaque, id: u64, flag: u32) =
            requests_track::request(id, flag, || original.expect("cache request")(cache, id, flag));
        #[hook] fn noct_request(cache: Opaque, id: u64, flag: u32) =
            noct_request_with(Some(native::REQUEST.as_c_fn()), cache, id, flag);
        fn noct_invalidate_with(original: Option<extern "C" fn(Opaque)>, site: c_uint, object: Opaque) =
            invalidate(original.expect("invalidate octree"), site, object);
        #[return_address] fn noct_invalidate(object: Opaque, ret: Address) =
            invalidate(octree_fn::INVALIDATE.as_c_fn(), lookups_count::site_of(ret, true), object);
        fn noct_get_with(
            original: Option<extern "C" fn(Opaque, *mut Opaque, Opaque, u32, u32) -> *mut Opaque>,
                         request: Option<extern "C" fn(Opaque, u64, u32)>, site: c_uint, cache: Opaque,
                         out: *mut Opaque, object: Opaque, flag: u32, ask: u32) -> *mut Opaque =
            Query { cache, out, object, flag, ask }.get(original.expect("lookup octree"), request, site);
        fn noct_existing_with(
            original: Option<extern "C" fn(Opaque, *mut Opaque, Opaque, u32) -> *mut Opaque>,
                              cache: Opaque, out: *mut Opaque, root: Opaque, flag: u32) -> *mut Opaque =
            existing(root, original.expect("root lookup")(cache, out, root, flag));
        #[hook] fn noct_existing(cache: Opaque, out: *mut Opaque, root: Opaque, flag: u32) -> *mut Opaque =
            noct_existing_with(Some(native::FIND_BY_ROOT.as_c_fn()), cache, out, root, flag);
        #[hook] fn noct_part_pose(component: Opaque, part: Opaque) -> Opaque = part_pose(component, part);
        #[hook] fn noct_child_place(child: Opaque, out: *mut f32, object: Opaque, flag: u64) -> Opaque =
            child_place(child, out, object, flag);
        fn noct_snap_find(key: u64) -> *mut Snapshot =
            snapshots_track::find(key).map_or(core::ptr::null_mut(), Word::as_ptr);
        fn noct_snap_note(id: u64, flag: u32) = snapshots_track::note(id, flag);
        fn noct_snap_drop(id: u64) = snapshots_track::invalidate(id);
        fn noct_snap_clear() = snapshots_track::clear();
        fn noct_object_release(object: Address) = snapshots_capture::release(object);
        fn noct_snap_capture(tick: u64) = snapshots_capture::capture(tick);
        fn noct_slot1_with(original: Option<extern "C" fn(Opaque)>,
                           append: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque)>, builder: Address) =
            snapshots_replay::fill(original, append, builder);
        #[hook] fn noct_slot1(builder: Opaque) = snapshots_replay::dispatch(builder);
        fn noct_entry(index: u64) -> *mut Order = order_compute::at(index).as_ptr();
        fn noct_enumerate(cache: Address) -> c_int = truth(requests_read::enumerate(cache));
        fn noct_view_ask_state() -> c_int = sites_update::view_ask_state();
        fn noct_view_ask_patch(on: c_int) -> c_int = truth(sites_update::view_ask_patch(on != 0));
        fn noct_keys_fold(hash: u64, klass: c_uint, portable: u64, flag: u64, tick: u64) -> u64 =
            order_compute::keys_fold(hash, klass, portable, flag, tick);
        fn noct_assign(tick: u64) -> c_int = truth(order_compute::assign(tick));
        fn noct_report_text(out: *mut c_char, cap: usize) -> c_int =
            report_encode::report(x4::ffi::slice_mut(out.cast(), cap));
        fn noct_agree_text(tick: u64, players: c_uint, payloads: *const c_char, absent: c_uint,
                           out: *mut c_char, cap: usize) -> c_int =
            reports_apply::agree(tick, players, CText::from_c(payloads), absent,
                                 x4::ffi::slice_mut(out.cast(), cap));
        fn noct_fail(why: *const c_char) -> c_int = failure(why);
        fn noct_slot(key: u64) -> c_uint = records_apply::slot(key) as u32;
        fn noct_find(key: u64) -> *mut Record = pointer(records_apply::find(key));
        fn noct_insert(key: u64) -> *mut Record = pointer(records_apply::insert(key));
        fn noct_is_live(record: *const Record) -> c_int =
            truth(refer(record).expect("octree record").live());
        fn noct_erase(record: *mut Record) = records_apply::erase(record_index(record) as usize);
        fn noct_hidden_find(octree: *const void) -> c_int =
            visibility_apply::find(Address::new(octree as usize)).map_or(-1, |i| i as i32);
        fn noct_hidden_drop(index: c_uint) = visibility_apply::remove(index as usize);
        fn noct_show(octree: *const void, key: u64) =
            visibility_apply::show(Address::new(octree as usize), key);
        fn noct_hide(octree: Opaque, due: u64, key: u64) -> c_int =
            truth(visibility_apply::hide(Address::new(octree.value()), due, key));
        fn noct_invalidated_since(id: u64, serial: u64) -> c_int =
            truth(visibility_apply::invalidated(id, serial));
        fn noct_deadline() -> c_int = truth(records_apply::deadline());
        fn noct_frame() -> u64 = frame();
        fn noct_note_request(id: u64, flag: u32) = records_apply::request(id, flag);
        fn noct_join_mark(key: u64) = records_apply::mark(key);
        fn noct_join_marked(key: u64) -> c_int = truth(records_apply::marked(key));
        fn noct_us(from: LargeInteger, to: LargeInteger, frequency: LargeInteger) -> u64 =
            requests_read::micros(from.0, to.0, frequency.0);
        fn noct_pending(cache: *const u8) -> i64 =
            requests_read::pending(Address::new(cache as usize)).unwrap_or(-1);
        fn noct_site_of(ret: *const void, invalidation: c_int) -> c_uint =
            lookups_count::site_of(Address::new(ret as usize), invalidation != 0);
        fn noct_look_note(id: u64, site: c_uint, flag: c_uint, ask: c_uint, result: c_uint) =
            lookups_count::note(id, site, flag, ask, result);
        fn noct_look_flush(tick: u64) = lookups_count::flush(tick);
        fn noct_row_text(index: u64, out: *mut c_char, cap: usize) -> c_int =
            rows_write::shown(index, || Row::begin_c(out, cap));
        fn noct_look_text(index: u64, out: *mut c_char, cap: usize) -> c_int =
            rows_write::lookup(index, || Row::begin_c(out, cap));
        fn noct_status(out: *mut c_char, cap: usize) -> c_int = status(out, cap);
        fn noct_silent_slots(clients: c_uint, tick: u64) -> c_uint = lua_export::silent_slots(clients, tick);
    }
    lua {
        lua_nav_octree = lua_export::arm;
        lua_nav_octree_status = lua_export::status;
        lua_nav_octree_report = lua_export::report;
        lua_nav_octree_agree = lua_export::agree;
        lua_nav_octree_lookup_row = lua_export::lookup;
        lua_nav_octree_row = lua_export::shown;
    }
    imports {
        fn active() -> c_int = "stats.active";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn ui_thread() -> u32 = "ui_thread";
        fn wire_version() -> c_uint = "wire_version";
        fn set_mode(value: c_int) = "noct_mode = value";
        fn set_snapshot(value: c_int) = "noct_snapshot = value";
        fn set_scratch(parts: Address) = "noct_snap_scratch = parts";
        fn set_snapshot_event(handle: *mut void) = "noct_snap_event = handle";
        fn set_open_event(handle: *mut void) = "noct_open = handle";
        fn initialize_lock() = "InitializeCriticalSection(&noct_lock)";
        fn set_lock_ready(value: c_int) = "noct_lock_ready = value";
        fn set_delay(value: c_uint) = "noct_delay = value";
        fn save_collector(at: Address) = "noct_slot1_original = (noct_slot1_fn)(void *)at";
        fn save_lookup(at: Address) = "noct_lookup_original = (noct_lookup_fn)(void *)at";
        fn save_append(at: Address) = "noct_append_original = (noct_append_fn)(void *)at";
        fn swapped() -> c_int = "noct_slot1_swapped";
        fn set_swapped(value: c_int) = "noct_slot1_swapped = value";
        fn set_installed(value: c_int) = "noct_installed = value";
        fn set_restored(value: c_int) = "noct_restored = value";
        fn slot_address() -> Address = "(unsigned char *)(void *)noct_slot1";
        fn pop_address() -> Address = "(unsigned char *)(void *)noct_pop";
        fn build_address() -> Address = "(unsigned char *)(void *)noct_build";
        fn creation_address() -> Address = "(unsigned char *)(void *)noct_octree";
        fn request_address() -> Address = "(unsigned char *)(void *)noct_request";
        fn invalidate_address() -> Address = "(unsigned char *)(void *)noct_invalidate";
        fn existing_address() -> Address = "(unsigned char *)(void *)noct_existing";
        fn part_pose_address() -> Address = "(unsigned char *)(void *)noct_part_pose";
        fn child_place_address() -> Address = "(unsigned char *)(void *)noct_child_place";
        fn replace_bytes(rva: c_uint, before: *const u8, after: *const u8) -> c_int =
            "view_cas_bytes(rva, before, after, 4)";
        fn replace_byte(rva: c_uint, before: *const u8, after: *const u8) -> c_int =
            "view_cas_bytes(rva, before, after, 1)";
        fn clear_failures() = "noct_failures = 0";
        fn clear_rows() = "noct_rows = 0";
        fn clear_looks() = "noct_looks = 0";
        fn set_serial(value: u64) = "noct_serial = value";
        fn set_inval_count(value: u64) = "noct_inval_count = value";
        fn set_unheard(value: u64) = "noct_unheard = value";
        fn set_reports(value: u64) = "noct_reports = value";
        fn set_local_records(value: u64) = "noct_local_records = value";
        fn set_snap_us(value: u64) = "noct_snap_us = value";
        fn set_snap_waits(value: u64) = "noct_snap_waits = value";
        fn set_snap_live(value: u64) = "noct_snap_live = value";
        fn set_snap_used(value: u64) = "noct_snap_used = value";
        fn set_snap_gone(value: u64) = "noct_snap_gone = value";
        fn set_snap_captured(value: u64) = "noct_snap_captured = value";
        fn set_snap_dropped(value: u64) = "noct_snap_dropped = value";
        fn reset_builder_view() = "noct_builder_view = -1";
        fn set_joining(value: c_int) = "noct_joining = value";
        fn set_closed(value: c_int) = "noct_closed = value";
        fn busy() -> c_int = "noct_busy";
        fn deferred() -> c_int = "noct_deferred";
        fn set_last_pending(count: u64) = "noct_last_pending = count";
        fn set_max_pending(count: u64) = "noct_max_pending = count";
        fn add_held_deferred() -> u64 = "++noct_held_deferred";
        fn add_ask_held() -> u64 = "++noct_asks_held";
        fn add_passes(count: u64) = "noct_join_passes += count";
        fn add_inline() -> u64 = "++noct_inline";
        fn add_inline_us(us: u64) = "noct_inline_us += us";
        fn set_max_inline_us(us: u64) = "noct_max_inline_us = us";
        fn add_postponed() -> u64 = "++noct_postponed";
        fn add_replay_unbuilt() -> u64 = "++noct_replay_unbuilt";
        fn add_replay_inline() -> u64 = "++noct_replay_inline";
        fn add_replay_us(us: u64) = "noct_replay_inline_us += us";
        fn add_published() -> u64 = "++noct_published";
        fn set_max_wait(ticks: u64) = "noct_max_wait = ticks";
        fn set_visible_tick(tick: u64) = "noct_visible_tick = tick";
        fn enumerated() -> c_int = "noct_enumerated";
        fn drained() -> c_int = "noct_drained";
        fn set_drained(value: c_int) = "noct_drained = value";
        fn set_drain_us(us: u64) = "noct_drain_us = us";
        fn drain_join() -> c_int = "noct_drain_join";
        fn set_drain_join(value: c_int) = "noct_drain_join = value";
        fn replay_until() -> u64 = "noct_join_replay_until";
        fn hold() -> c_int = "noct_join_hold";
        fn add_join() -> u64 = "++noct_joins";
        fn add_join_us(us: u64) = "noct_join_us += us";
        fn set_max_join_us(us: u64) = "noct_max_join_us = us";
        fn allocate(count: usize, size: usize) -> *mut void = "calloc(count, size)";
        fn release_array(array: *mut void) = "free(array)";
        fn read_cache(at: Address, out: &mut Address) -> c_int = "read_local(at, out, 8)";
        fn test_request() -> Address = "(unsigned char *)noct_join_request_test";
        fn test_get() -> Address = "(unsigned char *)noct_join_get_test";
        fn set_hold(hold: c_int) = "noct_join_hold = hold";
        fn hold_ms() -> c_uint = "noct_join_hold_ms";
        fn sweep() -> c_int = "noct_join_sweep";
        fn set_sweep(sweep: c_int) = "noct_join_sweep = sweep";
        fn set_wait_left(left: u64) = "noct_join_wait_left = left";
        fn set_waited_ms(ms: u64) = "noct_join_waited_ms = ms";
        fn reset_native() = "noct_join_native_records = 0";
        fn add_native() -> u64 = "++noct_join_native_records";
        fn add_shown() -> u64 = "++noct_join_shown_added";
        fn set_shown_index(index: u64) = "noct_shown_index = index";
        fn set_enumerated(value: c_int) = "noct_enumerated = value";
        fn hash_chunk() -> *mut u8 = "noct_hash_buffer";
        fn read_buffer(at: Address, out: *mut u8, size: usize) -> c_int = "created_read(at, out, size)";
        fn set_held(value: c_int) = "noct_held = value";
        fn set_deferred(value: c_int) = "noct_deferred = value";
        fn set_held_id(id: u64) = "noct_held_id = id";
        fn set_held_flag(flag: u32) = "noct_held_flag = flag";
        fn set_busy(value: c_int) = "noct_busy = value";
        fn joining() -> c_int = "noct_joining";
        fn open_handle() -> *mut void = "noct_open";
        fn serial() -> u64 = "noct_serial";
        fn advance_serial() -> u64 = "++noct_serial";
        fn add_inval_count() -> u64 = "++noct_inval_count";
        fn add_invalidation() -> u64 = "++noct_invalidations";
        fn add_pop() -> u64 = "++noct_pops";
        fn add_build() -> u64 = "++noct_builds";
        fn add_deferral() -> u64 = "++noct_deferrals";
        fn add_waited() -> u64 = "++noct_waited";
        fn add_build_us(us: u64) = "noct_build_us += us";
        fn set_max_build_us(us: u64) = "noct_max_build_us = us";
        fn add_free_build() -> u64 = "++noct_free_builds";
        fn add_join_build() -> u64 = "++noct_join_builds";
        fn next_row() -> i64 = "InterlockedIncrement64(&noct_rows)";
        fn tls_snapshot() -> c_int = "noct_tls_snapshot";
        fn add_stale() -> u64 = "++noct_stale";
        fn add_hide() -> u64 = "++noct_hides";
        fn add_marked_hide() -> u64 = "++noct_join_marked_hides";
        fn add_unrecorded() -> u64 = "++noct_unrecorded";
        fn add_rerequest() -> u64 = "++noct_rerequests";
        fn add_view_ask() -> u64 = "++noct_view_asks";
        fn unheard() -> u64 = "noct_unheard";
        fn add_unheard() -> u64 = "++noct_unheard";
        fn reports() -> u64 = "noct_reports";
        fn add_reports() -> u64 = "++noct_reports";
        fn local_records() -> u64 = "noct_local_records";
        fn add_local_records() -> u64 = "++noct_local_records";
        fn held_id() -> u64 = "noct_held_id";
        fn held_flag() -> u32 = "noct_held_flag";
        fn view_override() -> Address = "noct_view_override";
        fn game_time() -> f64 = "noct_view_override ? stats.game : *(volatile double *)(X4P(X4_RVA_TIMER_GAME_TIME))";
        fn scratch_builder() -> Address = "noct_scratch_builder";
        fn scratch_parts() -> Address = "noct_snap_scratch";
        fn set_main_view(view: c_int) = "noct_main_view = view";
        fn exchange_view(view: c_int) -> c_int = "InterlockedExchange(&noct_builder_view, view)";
        fn lookup_object(out: &mut Opaque, id: u64) = "noct_lookup_original(out, id)";
        fn collect(builder: Address) = "noct_slot1_original(builder)";
        fn collector() -> Address = "(unsigned char *)noct_slot1_original";
        fn append() -> Address = "(unsigned char *)noct_append_original";
        fn event_handle() -> *mut void = "noct_snap_event";
        fn main_thread() -> u32 = "main_thread";
        fn read_failures() -> i64 = "InterlockedCompareExchange64(&noct_failures, 0, 0)";
        fn set_tls_snapshot(value: c_int) = "noct_tls_snapshot = value";
        fn add_dropped() -> u64 = "++noct_snap_dropped";
        fn add_gone() -> u64 = "++noct_snap_gone";
        fn add_live() -> u64 = "++noct_snap_live";
        fn live_note(builder: Address) = "noct_live_note(builder)";
        fn add_used() -> u64 = "++noct_snap_used";
        fn add_wait() -> u64 = "++noct_snap_waits";
        fn add_captured() -> u64 = "++noct_snap_captured";
        fn add_capture_us(us: u64) = "noct_snap_us += us";
        fn set_max_capture_us(us: u64) = "noct_snap_max_us = us";
        fn set_max_parts(count: u64) = "noct_snap_max_parts = count";
        fn enter() = "EnterCriticalSection(&noct_lock)";
        fn leave() = "LeaveCriticalSection(&noct_lock)";
        fn frame() -> u64 = "*(volatile uint64_t *)&stats.issued";
        fn record_index(r: *mut Record) -> c_uint = "(unsigned)(r - noct_records)";
        fn add_failure() -> i64 = "InterlockedIncrement64(&noct_failures)";
        fn add_lookup() -> i64 = "InterlockedIncrement64(&noct_looks)";
        fn read_count(at: Address, value: &mut u64) -> c_int = "created_read(at, value, 8)";
        fn inval_count() -> u64 = "noct_inval_count";
        fn accept_ui() -> c_int = "accept_ui()";
        fn clients() -> c_uint = "wire_clients";
        fn lookahead() -> c_uint = "wire_lookahead";
        fn present(slot: c_uint, tick: u64) -> c_int = "pilot_slot_present(slot, tick)";
        fn world_key(id: u64, class: &mut c_uint) -> u64 = "world_identity_key(id, class)";
        fn lock_ready() -> c_int = "noct_lock_ready";
        fn shown_at(i: c_uint) -> *const Shown = "&noct_ring[i]";
        fn lookup_at(i: c_uint) -> *const Lookup = "&noct_look_ring[i]";
        fn shown_count() -> i64 = "InterlockedCompareExchange64(&noct_rows, 0, 0)";
        fn lookup_count() -> i64 = "InterlockedCompareExchange64(&noct_looks, 0, 0)";
        fn stage_c() -> *const c_char = "noct_stage";
        fn builder_view() -> c_int = "InterlockedCompareExchange(&noct_builder_view, 0, 0)";
        fn view_ask_done() -> c_int = "noct_view_ask_done";
        fn set_view_ask_done(value: c_int) = "noct_view_ask_done = value";
        fn adapt_replay() -> c_int = "adapt_replay";
        fn mode() -> c_int = "noct_mode";
        fn installed() -> c_int = "noct_installed";
        fn issued() -> u64 = "stats.issued";
        fn delay() -> c_uint = "noct_delay";
        fn join_native_records() -> u64 = "noct_join_native_records";
        fn join_waited_ms() -> u64 = "noct_join_waited_ms";
        fn join_wait_left() -> u64 = "noct_join_wait_left";
        fn join_shown_added() -> u64 = "noct_join_shown_added";
        fn replay_inline() -> u64 = "noct_replay_inline";
        fn replay_unbuilt() -> u64 = "noct_replay_unbuilt";
        fn replay_inline_us() -> u64 = "noct_replay_inline_us";
        fn pops() -> u64 = "noct_pops";
        fn builds() -> u64 = "noct_builds";
        fn join_builds() -> u64 = "noct_join_builds";
        fn free_builds() -> u64 = "noct_free_builds";
        fn deferrals() -> u64 = "noct_deferrals";
        fn waited() -> u64 = "noct_waited";
        fn build_us() -> u64 = "noct_build_us";
        fn max_build_us() -> u64 = "noct_max_build_us";
        fn joins() -> u64 = "noct_joins";
        fn join_passes() -> u64 = "noct_join_passes";
        fn join_us() -> u64 = "noct_join_us";
        fn max_join_us() -> u64 = "noct_max_join_us";
        fn last_pending() -> u64 = "noct_last_pending";
        fn max_pending() -> u64 = "noct_max_pending";
        fn held_deferred() -> u64 = "noct_held_deferred";
        fn asks_held() -> u64 = "noct_asks_held";
        fn held() -> c_int = "noct_held";
        fn closed() -> c_int = "noct_closed";
        fn published() -> u64 = "noct_published";
        fn hides() -> u64 = "noct_hides";
        fn rerequests() -> u64 = "noct_rerequests";
        fn view_asks() -> u64 = "noct_view_asks";
        fn invalidations() -> u64 = "noct_invalidations";
        fn stale() -> u64 = "noct_stale";
        fn unrecorded() -> u64 = "noct_unrecorded";
        fn inline() -> u64 = "noct_inline";
        fn inline_us() -> u64 = "noct_inline_us";
        fn max_inline_us() -> u64 = "noct_max_inline_us";
        fn postponed() -> u64 = "noct_postponed";
        fn drain_us() -> u64 = "noct_drain_us";
        fn shown_index() -> u64 = "noct_shown_index";
        fn max_wait() -> u64 = "noct_max_wait";
        fn looks() -> i64 = "noct_looks";
        fn snapshot() -> c_int = "noct_snapshot";
        fn snap_count() -> c_uint = "noct_snap_count";
        fn snap_captured() -> u64 = "noct_snap_captured";
        fn snap_gone() -> u64 = "noct_snap_gone";
        fn snap_used() -> u64 = "noct_snap_used";
        fn snap_live() -> u64 = "noct_snap_live";
        fn snap_waits() -> u64 = "noct_snap_waits";
        fn snap_dropped() -> u64 = "noct_snap_dropped";
        fn snap_max_parts() -> u64 = "noct_snap_max_parts";
        fn snap_us() -> u64 = "noct_snap_us";
        fn snap_max_us() -> u64 = "noct_snap_max_us";
        fn main_view() -> c_int = "noct_main_view";
        fn rows() -> i64 = "noct_rows";
        fn restored() -> c_int = "noct_restored";
        fn failures() -> i64 = "noct_failures";
    }
    c_vars {
        stubs: Address = "noct_stubs";
        done: c_uint = "noct_done";
        marked_hides: u64 = "noct_join_marked_hides";
        shown_added_total: u64 = "noct_join_shown_added";
        waited_total: u64 = "noct_waited";
        build_duration: u64 = "noct_build_us";
        free_total: u64 = "noct_free_builds";
        joined_total: u64 = "noct_join_builds";
        deferred_total: u64 = "noct_deferrals";
        build_total: u64 = "noct_builds";
        pop_total: u64 = "noct_pops";
        held_deferred_total: u64 = "noct_held_deferred";
        asks_held_total: u64 = "noct_asks_held";
        join_duration: u64 = "noct_join_us";
        pass_total: u64 = "noct_join_passes";
        join_total: u64 = "noct_joins";
        inline_total: u64 = "noct_inline";
        unrecorded_total: u64 = "noct_unrecorded";
        stale_total: u64 = "noct_stale";
        invalidated_total: u64 = "noct_invalidations";
        rerequest_total: u64 = "noct_rerequests";
        view_ask_total: u64 = "noct_view_asks";
        hide_total: u64 = "noct_hides";
        published_total: u64 = "noct_published";
        postponed_total: u64 = "noct_postponed";
        inline_duration: u64 = "noct_inline_us";
        waits: [u64; NOCT_JOIN_WAITS] = "noct_join_waits";
        wait_count: c_uint = "noct_join_nwaits";
        extras: [u64; NOCT_JOIN_WAITS] = "noct_join_extra";
        extra_count: c_uint = "noct_join_nextra";
        swept: [u64; NOCT_LEAVE_COUNTS] = "noct_join_swept";
        #[thread_own] context: Context = "noct_ctx";
        #[thread_own] tls_snapshot_flag: c_int = "noct_tls_snapshot";
        #[thread_own] hash_buffer: [u8; NOCT_CHUNK_BYTES] = "noct_hash_buffer";
        shown_ring: [Shown; NOCT_RING] = "noct_ring";
        snapshots: [Snapshot; NOCT_SNAPS] = "noct_snaps";
        snapshots_used: c_uint = "noct_snap_count";
        queued: c_uint = "noct_snap_fresh_count";
        snapshot_keys: [u64; NOCT_FRESH] = "noct_snap_fresh";
        order: [Order; NOCT_ORDER] = "noct_order";
        slot_reports: [Report; GATE_CLIENTS_MAX] = "noct_slot_reports";
        next_index: u64 = "noct_next_index";
        local_w: u64 = "noct_local_w";
        keys_hash: u64 = "noct_keys_hash";
        agreed_total: u64 = "noct_agreed_total";
        silent: c_uint = "noct_silent";
        failure_stage: *const c_char = "noct_stage";
        records: [Record; NOCT_RECORDS] = "noct_records";
        record_count: c_uint = "noct_record_count";
        max_records: u64 = "noct_max_records";
        live: c_uint = "noct_live";
        hidden: [Hidden; NOCT_HIDDEN] = "noct_hidden";
        hidden_count: c_uint = "noct_hidden_count";
        max_hidden: u64 = "noct_max_hidden";
        invalidations_ring: [Invalidation; NOCT_INVALS] = "noct_invals";
        generation: u64 = "noct_gen";
        requested: u64 = "noct_requested";
        fresh: [u64; NOCT_FRESH] = "noct_fresh";
        fresh_count: c_uint = "noct_fresh_count";
        next_due: u64 = "noct_next_due";
        marks: [u64; NOCT_JOIN_MARKS] = "noct_join_marks";
        mark_count: c_uint = "noct_join_nmarked";
        frame_rows: [Lookup; NOCT_LOOK_FRAME] = "noct_look_frame";
        frame_count: c_uint = "noct_look_frame_count";
        look_overflow: u64 = "noct_look_overflow";
        look_ring: [Lookup; NOCT_LOOK_RING] = "noct_look_ring";
    }
    constants {
        #[c_define] NOCT_JOIN_MS = JOIN_MS;
        #[c_define] NOCT_STOP_REASON = STOP_REASON;
        #[c_define] NOCT_SITES = SITES;
        #[c_define] NOCT_BASE_SITES = BASE_SITES;
        #[c_define] NOCT_STUB_SIZE = STUB_BYTES;
        #[c_define] NOCT_DELAY_DEFAULT = DEFAULT_DELAY;
        #[c_define] NOCT_K_POP = POP;
        #[c_define] NOCT_K_BUILD = BUILD;
        #[c_define] NOCT_K_OCTREE = MAKE;
        #[c_define] NOCT_K_REQUEST = REQUEST;
        #[c_define] NOCT_K_INVALIDATE = INVALIDATE;
        #[c_define] NOCT_K_GET = GET;
        #[c_define] NOCT_K_EXISTING = EXISTING;
        #[c_define] NOCT_SLOT1 = x4::data::object_nav_octree_builder::proposed::function::COLLECT.rva;
        #[c_define = "X4_RVA_OBJECT_NAV_OCTREE_BUILDER_VTABLE_COLLECT"]
        NOCT_SLOT1_ENTRY = builder::proposed::site::VTABLE_COLLECT.rva;
        #[c_define] NOCT_LOOKUP = x4::data::component_registry::function::FIND_POSITIONAL_REF.rva;
        #[c_define] NOCT_APPEND = x4::data::ptr_transform_vector::function::EMPLACE_REALLOCATE.rva;
        #[c_define] NOCT_DUE_MAX = DUE_MAX;
        #[c_define] NOCT_JOIN_WAITS = NOCT_JOIN_WAITS;
        #[c_define] NOCT_LEAVE_COUNTS = NOCT_LEAVE_COUNTS;
        #[c_define] NOCT_GET = x4::data::nav_octree_cache::proposed::function::LOOKUP.rva;
        #[c_define] NOCT_CACHE = x4::data::nav_octree_cache::global::INSTANCE.rva;
        #[c_define] NOCT_POP = x4::data::nav_octree_cache::proposed::function::POP.rva;
        #[c_define] NOCT_BUILD = x4::data::nav_octree_cache::function::BUILD.rva;
        #[c_define] NOCT_OCTREE = x4::data::nav_octree_builder::proposed::function::MAKE.rva;
        #[c_define] NOCT_REQUEST = x4::data::nav_octree_cache::proposed::function::REQUEST.rva;
        #[c_define] NOCT_INVALIDATE = x4::data::nav_octree::proposed::function::INVALIDATE.rva;
        #[c_define] NOCT_EXISTING = x4::data::nav_octree_cache::proposed::function::FIND_BY_ROOT.rva;
        #[c_define] NOCT_L_MISS = MISS;
        #[c_define] NOCT_L_HIDDEN = HIDDEN;
        #[c_define] NOCT_L_VISIBLE = FOUND;
        #[c_define] NOCT_L_INVALIDATED = INVALIDATED;
        #[c_define] NOCT_CHUNK_BYTES = CHUNK_BYTES;
        #[c_define] NOCT_SNAPS = NOCT_SNAPS;
        #[c_define] NOCT_SNAP_PARTS = SCRATCH_PARTS;
        #[c_define = "X4_OBJECT_NAV_OCTREE_BUILDER_PART_SIZE"] NOCT_SNAP_ENTRY = size_of::<Part>();
        #[c_define = "X4_OBJECT_NAV_OCTREE_BUILDER_SIZE"] NOCT_BUILDER_SIZE = builder::proposed::SIZE;
        #[c_define] NOCT_S_FREE = EMPTY;
        #[c_define] NOCT_S_PENDING = PENDING;
        #[c_define] NOCT_S_CAPTURED = CAPTURED;
        #[c_define] NOCT_S_GONE = GONE;
        #[c_define] NOCT_ORDER = NOCT_ORDER;
        #[c_define] NOCT_REPORT_BITS = REPORT_BITS;
        #[c_define] NOCT_R_VISIBLE = VISIBLE;
        #[c_define] NOCT_RECORDS = NOCT_RECORDS;
        #[c_define] NOCT_HIDDEN = NOCT_HIDDEN;
        #[c_define] NOCT_INVALS = NOCT_INVALS;
        #[c_define] NOCT_FRESH = NOCT_FRESH;
        #[c_define] NOCT_JOIN_MARKS = NOCT_JOIN_MARKS;
        #[c_define] NOCT_LOOK_FRAME = NOCT_LOOK_FRAME;
        #[c_define = "UINT64_MAX"] NOCT_NEVER = NEVER;
        #[c_define] NOCT_R_FREE = FREE;
        #[c_define] NOCT_R_REQUESTED = REQUESTED;
        #[c_define] NOCT_R_BUILT = BUILT;
        #[c_define] NOCT_R_NOOP = NOOP;
        #[c_define] NOCT_OFF = OFF;
        #[c_define] NOCT_OBSERVE = OBSERVE;
        #[c_define] NOCT_SYNC = SYNC;
        #[c_define] NOCT_DEADLINE = DEADLINE;
        #[c_define] NOCT_AGREED = AGREED;
        #[c_define] NOCT_DELAY_MAX = MAX_DELAY;
        #[c_define] NOCT_REPORT_BYTES = REPORT_BYTES;
        #[c_define] NOCT_RING = SHOWN_ROWS;
        #[c_define] NOCT_LOOK_RING = LOOK_ROWS;
        GATE_CLIENTS_MAX = CLIENTS;
        PILOT_SLOTS = PILOTS;
        WORLD_KEY_NONE = KEY_NONE;
    }
    layouts {
        #[c_typedef] type noct_site = Redirect { rva: rva, target: target, op: op, kind: kind, pad: pad };
        #[c_typedef] type noct_join_entry = Assignment {
            index: index, id: id, assigned: assigned, flag: flag, agreed: agreed, shown: shown, live: live, pad: pad
        };
        #[c_typedef] type noct_join_hide = JoinKey { id: id, due: due, flag: flag, pad: pad };
        #[c_typedef] type noct_context = Context {
            key: key, gen: generation, serial: serial, pop_serial: pop_serial, has: has,
            valid: valid, built: built, pad: pad, existing: existing
        };
        #[c_typedef] type noct_snap = Snapshot {
            key: key, tick: tick, parts: parts, count: count, state: state, box: bounds, pad: pad
        };
        #[c_typedef] type noct_order_entry = Order {
            key: key, gen: generation, assigned: assigned, agreed: agreed, shown: shown, pad: pad
        };
        #[c_typedef] type noct_slot_report = Report { w: first, bits: bits, seen: seen, pad: pad };
        #[c_typedef] type noct_record = Record {
            key: key, due: due, gen: generation, us: micros, index: index, opened: opened, content: content,
            cells: cells, octree: octree, state: state, inlined: inlined, snapshot: snapshot, pad: pad
        };
        #[c_typedef] type noct_hidden_entry = Hidden { octree: octree, due: due, key: key };
        #[c_typedef] type noct_inval = Invalidation { id: id, serial: serial };
        #[c_typedef] type noct_row = Shown {
            tick: tick, id: id, us: micros, due: due, index: index, content: content, cells: cells,
            flag: flag, joined: joined, snapshot: snapshot, pad: pad
        };
        #[c_typedef] type noct_look = Lookup {
            tick: tick, id: id, count: count, site: site, flag: flag, ask: ask, result: result
        };
    }
}
