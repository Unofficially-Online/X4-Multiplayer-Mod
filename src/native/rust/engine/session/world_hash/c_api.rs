//! What the C unit sees of the world census while C code still reads it (tools/dev/rust_shell.py): its tables,
//! SHA-256 streams, record files and WORLD_STATIC rows, the neighbours and the census reader, all by their C names.
use x4::c::*;
use crate::win_ffi::{c_long, c_ulong};
use x4::crt::CBlock;
use x4::data::{dock_movement_controller, universe, universe_id_map, zone};
use x4::{Address, CText, RunTable};

use super::super::world_nav::{
    MOTION_BYTES, RAW_BYTES, Resolver, Snapshot, TIMING_BYTES as NAV_TIMING_BYTES,
};
use super::rows_compare::compare;
use super::state::STATE;
use super::types::{
    BankPhase, CLASS_CACHE, CREATED_MAX, ClassCache, DATA_BYTES, DOMAINS, Data, Item, Job, NAV_PINS,
    PAGE_ROWS, Pin, RECORD_KEEP_MAX, RECORD_ROW, RECORD_ROWS_MAX, TIMING_BYTES, VIEW_DEPTH, WATCH_MAX, Watch,
};
use super::{
    banks_read, buffers_write, captures_compute, classes_read, index_build, lua_export, motion_read,
    nav_hash_compute, nav_pins_verify, objects_find, objects_read, records_write, rows_write, statics_write,
    tables_open, watches_set,
};

/// C's WORLD_HASH_DOMAINS (the roots array's length below is C's name).
const WORLD_HASH_DOMAINS: usize = DOMAINS;

/// A guarded read as the census reader (C: int (*)(const void *, void *, size_t)).
pub type ReaderFn = Option<extern "C" fn(*const void, *mut void, usize) -> c_int>;
/// Where WORLD_STATIC rows go when a capture completes (C: void (*)(const char *, int)).
pub type SinkFn = Option<extern "C" fn(*const c_char, c_int)>;
/// An object find of X4's shape (C: world_hash_find_fn): (map, runtime ID, mode) -> the object or NULL.
pub type FindFn = Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>;
/// A per-item observer of a capture (C: world_hash_member_note).
pub type ItemNote = Option<extern "C" fn(u64, *const Item, *mut u8)>;
/// X4's find as a C function.
type FindCall = extern "C" fn(*mut void, u64, c_uint) -> *mut void;

/// The dead zone's type (a temp zone's vtable) as C names it.
const DEAD_ZONE_TYPE: u32 = zone::global::VTABLE.rva;
/// g_Universe as C names it.
const UNIVERSE_RVA: u32 = universe::global::INSTANCE.rva;
/// The universe's camera anchor field as C names it.
const CAMERA_ANCHOR: usize = universe::proposed::CAMERA_ANCHOR;
/// The dock controller's vtable as the dock module names it.
const DOCK_VTABLE: u32 = dock_movement_controller::global::VTABLE.rva;

/// The navigation code pins (C: world_nav_pins): the code the schema-2 census reads (RVA, length, SHA-256).
pub const PINS: [Pin; NAV_PINS] = [
    Pin {
        rva: 0xea2a20,
        length: 537,
        sha: CText::of(c"d301bea94b279ddce92ced403bafdd17a90ed2eb83c5cc5944cf2ae600fc4a4f"),
    },
    Pin {
        rva: 0xea35e0,
        length: 1319,
        sha: CText::of(c"55ee34c5ef450f0f308b7c55a920eb84e65c03d6c5f8c84b0079d914eaec691c"),
    },
    Pin {
        rva: 0xea4e90,
        length: 925,
        sha: CText::of(c"866c1a72a063e9f56e225683d74d234b724b7e3c696bbb1bcc4e8b90282d4f50"),
    },
    Pin {
        rva: 0xea4a00,
        length: 375,
        sha: CText::of(c"c55b28f9e7b1f10a740d2436077b498e29a6940031da6d5d0c04afeeb8fba117"),
    },
    Pin {
        rva: 0xea4c08,
        length: 646,
        sha: CText::of(c"3bb6417ac6b4c5a53fb99185b685b514f7d431f64ea1bacfd035c9957e6e9ea7"),
    },
    Pin {
        rva: 0xeac530,
        length: 582,
        sha: CText::of(c"7b02058e82f6d8acf92e189f5982eae449af06dc045fcb41be1d182ea374267c"),
    },
    Pin {
        rva: 0xeac380,
        length: 421,
        sha: CText::of(c"f2175c1111b65cb926d637d544d2ab5b3c20626de01588df983387c797935865"),
    },
    Pin {
        rva: 0xe85368,
        length: 1360,
        sha: CText::of(c"4ffffa48ec9049508f62919f72914d5c88149a1e4a1f291a3b9fd0433a2e2e32"),
    },
    Pin {
        rva: 0xe8f250,
        length: 10613,
        sha: CText::of(c"ae0d8b729a39a75f83b1c3d783585f587de1cc2e5eff846620f2f0c482504f52"),
    },
    Pin {
        rva: 0xeac170,
        length: 123,
        sha: CText::of(c"8487d9a8922f92b790f68759933ac3011a10746f828a634ffc5fcb68ab24bd36"),
    },
];

// ---- what the module calls ----

/// The census reader (C: world_hash_reader; the guarded copy unless a test set another).
pub fn reader() -> Reader {
    Reader(STATE.tables.reader.get())
}

/// The default reader: C's sample_read, the guarded copy of the probe's samplers.
pub extern "C" fn sample_reader(source: *const void, dest: *mut void, bytes: usize) -> c_int {
    sample_read_c(source, dest, bytes)
}

/// Call `find` (a test's or X4's) for `id`; NULL for no find.
pub fn find_call(find: FindFn, map: Address, id: u64, mode: u32) -> Address {
    match find {
        Some(find) => Address::new(find(map.as_c().cast(), id, mode) as usize),
        None => Address::NULL,
    }
}

/// X4's own object find (universe_id_map::Find).
pub fn x4_find() -> FindFn {
    Some(universe_id_map::function::FIND.as_c_fn::<FindCall>())
}

/// A stock slot's controller vtable as the one it stands for (players/slots: pslot_canonical_vtable).
pub fn canonical_vtable(vtable: usize) -> usize {
    canonical_vtable_c(vtable)
}

/// The portable key of a runtime ID, 0 without one (world_identity_portable).
#[allow(dead_code)]
pub fn portable_key(runtime: u64) -> u64 {
    portable_c(runtime)
}

/// world_nav's held-still snapshot of `controller` by the census reader and portable keys; the stage names
/// the failed check.
pub fn nav_capture(object: Address, controller: Address, runtime: u64, snapshot: &mut Snapshot) -> bool {
    is(nav_capture_c(object.value(), controller.value(), runtime, (snapshot as *mut Snapshot).cast()))
}

/// The same for the nav-only hash: references resolved by `resolve`, the nav stage naming the failed check.
pub fn nav_capture_with(
    resolve: Resolver,
    object: Address,
    controller: Address,
    runtime: u64,
    snapshot: &mut Snapshot,
) -> bool {
    is(nav_capture_hash_c(
        resolve,
        object.value(),
        controller.value(),
        runtime,
        (snapshot as *mut Snapshot).cast(),
    ))
}

/// world_nav's encoding of a snapshot into the timing and motion preimages and the raw bytes.
pub fn nav_encode(
    snapshot: &Snapshot,
    timing: &mut [u8; NAV_TIMING_BYTES],
    motion: &mut [u8; MOTION_BYTES],
    raw: &mut [u8; RAW_BYTES],
    flags: &mut u32,
) {
    nav_encode_c(
        (snapshot as *const Snapshot).cast(),
        timing.as_mut_ptr(),
        motion.as_mut_ptr(),
        raw.as_mut_ptr(),
        flags as *mut u32,
    );
}

/// The dock controllers' state text into `out` (determinism/flight/dock.h).
pub fn dock_state(controller: Address, object: Address, out: &mut [u8; 512]) -> bool {
    is(dock_state_c(controller.value(), object.value(), out.as_mut_ptr().cast()))
}

/// The dock code's pins hold (determinism/flight/dock.h).
pub fn dock_pins() -> bool {
    is(dock_pins_c())
}

/// The shield's stored fields as the capture reads them (canonical clock when on).
pub fn shield_state_at(object: Address, out: &mut [u8; 192]) -> bool {
    is(shield_at_c(object.value(), out.as_mut_ptr().cast()))
}

/// The shield's stored fields now (the WORLD_HEALTH row).
pub fn shield_state_now(object: Address, out: &mut [u8; 192]) -> bool {
    is(shield_now_c(object.value(), out.as_mut_ptr().cast()))
}

/// Shields in canonical form (native_gate_world_hash_shields).
pub fn shield_canonical() -> bool {
    is(shield_canonical_c())
}

/// The canonical shield clock of this tick.
pub fn shield_time_set(now: f64) {
    shield_time_set_c(now);
}

/// The open capture finds through world_hash_find_live.
pub fn find_live_select() {
    STATE.capture.find.set(Some(c_functions::world_hash_find_live));
}

/// WORLD_STATIC rows go to the crash note.
pub fn static_sink_set() {
    STATE.statics.sink.set(crash_note_c());
}

/// Hand `text` (the rows) to a WORLD_STATIC sink.
pub fn sink_call(sink: SinkFn, buffer: Option<CBlock<c_char>>, used: usize) {
    if let (Some(sink), Some(buffer)) = (sink, buffer) {
        sink(buffer.as_ptr(), used as c_int);
    }
}

/// Call a per-item observer with the row (a copy the capture stores back) and its object.
pub fn note_call(note: ItemNote, tick: u64, item: &Item, object: Address) {
    if let Some(note) = note {
        note(tick, item, object.as_c());
    }
}

/// The created rows taken up through the open capture's find.
pub fn created_capture_rows(map: Address) -> bool {
    is(created_rows_c(map.value()))
}

/// Created identities are on (determinism/creation/world_created.h).
pub fn created_enabled() -> bool {
    is(created_enabled_c())
}

/// The runtime ID of created object `id`, 0 without one.
pub fn created_runtime_of(id: u64) -> u64 {
    created_runtime_c(id)
}

/// Take a hot joiner's `rows` of the session's created objects into the created table; the count or -1.
pub fn created_take_rows(rows: &[u64]) -> i32 {
    take_rows_c(rows.as_ptr(), rows.len() as u32)
}

/// A hot joiner's rows of the session's gone objects.
pub fn gone_keys() -> &'static [u64] {
    let mut count = 0u32;
    let keys = gone_keys_c(&mut count);
    refer_slice(keys, count as usize)
}

/// The created objects whose row the session held at the join's tick.
pub fn row_keys() -> &'static [u64] {
    let mut count = 0u32;
    let keys = row_keys_c(&mut count);
    refer_slice(keys, count as usize)
}

/// The portable identities table exists.
pub fn identities_ready() -> bool {
    is(identities_ready_c())
}

/// Identities in the table.
pub fn identity_count() -> i64 {
    identity_count_c()
}

/// Slots of the identities table.
pub fn identity_capacity() -> u32 {
    identity_capacity_c()
}

/// Slot `i`'s runtime ID (0 free).
pub fn identity_runtime(i: u32) -> u64 {
    identity_runtime_c(i)
}

/// Slot `i`'s saved key.
pub fn identity_saved(i: u32) -> u64 {
    identity_saved_c(i)
}

/// C's hash_ok over `size` bytes at `at` in place.
pub fn pin_ok(at: Address, size: u32, sha: CText) -> bool {
    is(pin_ok_c(at, size, sha))
}

/// The resident navigation prefixes are original or the exact thunks.
pub fn live_prefixes() -> bool {
    is(live_prefixes_c())
}

/// The travel snapshot's hash of the code at `rva` as X4 has it before the snapshot's patch.
pub fn unpatched_hash(rva: u32, length: u32, sha: CText) -> bool {
    is(unpatched_hash_c(rva, length, sha))
}

/// The portable key resolver world_nav takes.
pub fn portable_resolver() -> Resolver {
    resolver_c()
}

/// The Lua call comes on the UI thread.
pub fn accept_ui() -> bool {
    is(accept_ui_c())
}

/// The session runs, booted, with portable identities installed.
pub fn boot_ready() -> bool {
    is(boot_ready_c())
}

/// The step's issued tick.
pub fn issued_tick() -> u64 {
    issued_c()
}

/// The UI thread's ID.
pub fn ui_thread() -> u32 {
    ui_thread_c()
}

/// status_row's answer for a row named `name` of length `n` in `out`.
pub fn status_done(name: &'static core::ffi::CStr, out: &mut [u8], n: i32) -> i32 {
    status_done_c(CText::of(name), out.as_mut_ptr().cast(), out.len(), n)
}

/// The census table's row pointer for C (C: world_hash_item_at): NULL without the table.
fn item_pointer(index: u32) -> *mut Item {
    let tables = &STATE.tables;
    let (table, at) = if STATE.census.created_count.get() != 0 && index >= STATE.census.count.get() {
        (tables.created.get(), index - STATE.census.count.get())
    } else {
        (tables.items.get(), index)
    };
    table.map_or(core::ptr::null_mut(), |table| table.as_ptr().wrapping_add(at as usize))
}

/// The table's order as C's qsort comparator (C: world_hash_compare).
fn compare_c(a: *const void, b: *const void) -> c_int {
    let a = refer(a.cast::<Item>()).expect("a");
    let b = refer(b.cast::<Item>()).expect("b");
    compare(a, b)
}

/// world_nav_hash_core: the hash into `out` when it succeeds.
fn nav_hash_core_c(find: FindFn, map: *mut void, resolve: Resolver, out: *mut u8) -> c_int {
    match nav_hash_compute::compute(find, Address::new(map as usize), resolve) {
        Some(raw) => {
            slice_mut(out, 32).copy_from_slice(&raw);
            1
        }
        None => 0,
    }
}

/// world_record_arm: the prefix is a C string.
fn record_arm_c(prefix: *const c_char, keep: c_uint) -> c_int {
    match CText::from_c(prefix).bytes() {
        Some(prefix) => flag(records_write::arm(prefix, keep)),
        None => 0,
    }
}

// ---- what C calls ----

/// A record C passes (NULL ends the process as C's fault would).
fn record_mut<'a, T>(pointer: *mut T, name: &str) -> &'a mut T {
    slice_mut(pointer, 1).first_mut().expect(name)
}

/// The caller's four domain buffers.
fn domains<'a>(data: *mut Data) -> &'a mut [Data; DOMAINS] {
    slice_mut(data, DOMAINS).try_into().expect("data")
}

/// world_hash_add: the bytes are read only when they fit.
fn add_c(buffer: *mut Data, data: *const void, length: c_uint) -> c_int {
    let buffer = record_mut(buffer, "buffer");
    if length as usize > DATA_BYTES - buffer.length as usize {
        return 0;
    }
    flag(buffers_write::add(buffer, refer_slice(data.cast::<u8>(), length as usize)))
}

/// world_hash_motion: `flags` may be the item's own flags (the row's call passes &item->flags).
fn motion_c(
    object: *mut void,
    controller: *mut u8,
    motion: *mut Data,
    timing: *mut Data,
    flags: *mut c_uint,
    item: *mut Item,
) -> c_int {
    let object = Address::new(object as usize);
    let controller = Address::new(controller as usize);
    let motion = record_mut(motion, "motion");
    let timing = record_mut(timing, "timing");
    let flags_in_item =
        !item.is_null() && flags as usize == item as usize + core::mem::offset_of!(Item, flags);
    if flags_in_item {
        let item = record_mut(item, "item");
        let mut value = item.flags;
        let ok = motion_read::motion(object, controller, motion, timing, &mut value, Some(&mut *item));
        item.flags = value;
        return flag(ok);
    }
    let item = if item.is_null() { None } else { Some(record_mut(item, "item")) };
    flag(motion_read::motion(object, controller, motion, timing, record_mut(flags, "flags"), item))
}

/// world_hash_watch_add: the text is read only when it has the key's 16 characters.
fn watch_add_c(text: *const c_char, length: usize) -> c_int {
    let text = if text.is_null() {
        None
    } else {
        Some(refer_slice(text.cast::<u8>(), if length == 16 { 16 } else { 0 }))
    };
    flag(watches_set::add(text, length))
}

/// world_spread_step with C's out flag.
#[allow(clippy::too_many_arguments)]
fn spread_step_c(
    tick: u64,
    first: u64,
    publish: u64,
    finish: c_int,
    schema: c_uint,
    find: FindFn,
    published: *mut c_int,
) -> c_int {
    let out = record_mut(published, "published");
    *out = 0;
    let mut done = false;
    let ok = captures_compute::spread_step(tick, first, publish, finish != 0, schema, find, &mut done);
    *out = c_int::from(done);
    flag(ok)
}

/// world_nav_hash: the text when it fits.
fn nav_hash_c(tick: u64, out: *mut c_char, capacity: usize) -> c_int {
    match rows_write::nav_hash(tick) {
        Some(raw) => {
            let n = row_length(out, capacity, |row| rows_write::nav_text(row, tick, &raw));
            flag(n > 0 && (n as usize) < capacity)
        }
        None => 0,
    }
}

/// world_nav_status: the row's length when it fits, else 0.
fn nav_status_c(out: *mut c_char, capacity: usize) -> c_int {
    let n = row_length(out, capacity, rows_write::nav_status);
    if n > 0 && (n as usize) < capacity { n } else { 0 }
}

x4::c_api! {
    module "session/world_hash" prefix x4whash;
    state {
        world_hash_watches: [Watch; 64] = STATE.watches;
        world_hash_watch_count: c_uint = STATE.watch_count;
        world_hash_count: c_uint = STATE.census.count;
        world_hash_created_count: c_uint = STATE.census.created_count;
        world_hash_changes: c_uint = STATE.census.changes;
        world_hash_alive: c_uint = STATE.census.alive;
        world_hash_class_unknown: c_uint = STATE.census.class_unknown;
        world_hash_motion_unknown: c_uint = STATE.census.motion_unknown;
        world_hash_parent_unknown: c_uint = STATE.census.parent_unknown;
        world_hash_tick: u64 = STATE.census.tick;
        world_hash_scans: u64 = STATE.census.scans;
        world_hash_failures: u64 = STATE.census.failures;
        world_hash_failure_id: u64 = STATE.census.failure_id;
        world_hash_schema: c_uint = STATE.census.schema;
        world_hash_stage: *const c_char = STATE.census.stage;
        world_hash_dead_zones: u64 = STATE.census.dead_zones;
        world_hash_dead_skipped: u64 = STATE.census.dead_skipped;
        world_classes: [ClassCache; 512] = STATE.classes.cache;
        world_class_count: c_uint = STATE.classes.count;
        world_hash_member_note: Option<extern "C" fn(u64, *const Item, *mut u8)> = STATE.hooks.member_note;
        world_hash_find_raw: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void> = STATE.hooks.find_raw;
        world_health_find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void> = STATE.hooks.health_find;
        world_capture_find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void> = STATE.capture.find;
        world_capture_total: c_uint = STATE.capture.total;
        world_capture_next: c_uint = STATE.capture.next;
        world_capture_watch: c_uint = STATE.capture.watch;
        world_capture_last: u64 = STATE.capture.last_tick;
        world_capture_is_open: c_int = STATE.capture.is_open;
        world_view_anchor: *mut u8 = STATE.capture.view_anchor;
        world_view_left: u64 = STATE.capture.view_left;
        world_banks_before: BankPhase = STATE.capture.banks_before;
        world_banks_after: BankPhase = STATE.capture.banks_after;
        world_spread_cancels: u64 = STATE.spread.cancels;
        world_spread_first: u64 = STATE.spread.first;
        world_spread_publish: u64 = STATE.spread.publish;
        world_spread_cycles: u64 = STATE.spread.cycles;
        world_spread_early: u64 = STATE.spread.early;
        world_spread_parts: u64 = STATE.spread.parts;
        world_spread_part_us: u64 = STATE.spread.part_us;
        world_spread_part_max_us: u64 = STATE.spread.part_max_us;
        world_spread_cycle_max_us: u64 = STATE.spread.cycle_max_us;
        world_spread_sum_us: u64 = STATE.spread.sum_us;
        world_spread_cycle_us: u64 = STATE.spread.cycle_us;
        world_hash_items: Option<RunTable<Item>> = STATE.tables.items;
        world_hash_created: Option<RunTable<Item>> = STATE.tables.created;
        world_hash_changed: Option<RunTable<u32>> = STATE.tables.changed;
        world_hash_gone_added: c_uint = STATE.tables.gone_added;
        world_hash_gone_dupes: c_uint = STATE.tables.gone_dupes;
        world_hash_rows_taken: u64 = STATE.tables.rows_taken;
        world_hash_rows_left_out: c_uint = STATE.tables.rows_left_out;
        world_hash_reader: Option<extern "C" fn(*const void, *mut void, usize) -> c_int> = STATE.tables.reader;
        world_hash_summary: [c_char; 768] = STATE.tables.summary;
        world_hash_state: [c_char; 384] = STATE.tables.state_text;
        world_sha_algorithm: *mut void = STATE.sha.algorithm;
        world_sha_row: *mut void = STATE.sha.row;
        world_sha_roots: [*mut void; WORLD_HASH_DOMAINS] = STATE.sha.roots;
        world_static_nticks: c_uint = STATE.statics.tick_count;
        world_static_sink: Option<extern "C" fn(*const c_char, c_int)> = STATE.statics.sink;
        world_static_buffer: Option<CBlock<c_char>> = STATE.statics.buffer;
        world_static_used: usize = STATE.statics.used;
        world_static_capacity: usize = STATE.statics.capacity;
        world_nav_index: Option<RunTable<u32>> = STATE.nav.index;
        world_nav_index_count: c_uint = STATE.nav.index_count;
        world_nav_gone: u64 = STATE.nav.gone;
        world_nav_moved: u64 = STATE.nav.moved;
        world_nav_stage: CText = STATE.nav.stage;
        world_nav_pins: [Pin; 10] = STATE.nav.pins;
        world_record_prefix: [u16; 260] = STATE.record.prefix;
        world_record_prefix_length: c_uint = STATE.record.prefix_length;
        world_record_keep: c_uint = STATE.record.keep;
        world_record_writes: u64 = STATE.record.writes;
        world_record_last_rows: u64 = STATE.record.last_rows;
        world_record_last_bytes: u64 = STATE.record.last_bytes;
        world_record_stage: CText = STATE.record.stage;
        world_record_full_next: Volatile<c_long> = STATE.record.full_next;
        world_record_full_writes: u64 = STATE.record.full_writes;
        world_record_job: Job = STATE.record.job;
        world_record_thread: *mut void = STATE.record.thread;
    }
    functions {
        fn world_hash_init() -> c_int = flag(tables_open::init());
        fn world_hash_item_at(index: c_uint) -> *mut Item = item_pointer(index);
        fn world_hash_compare(a: *const void, b: *const void) -> c_int = compare_c(a, b);
        fn world_nav_layout_pins() -> c_int = flag(nav_pins_verify::pins_verify());
        fn world_nav_hash_core(find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>, map: *mut void,
                               resolve: Option<extern "C" fn(u64) -> u64>, out: *mut u8) -> c_int =
            nav_hash_core_c(find, map, resolve, out);
        fn world_nav_index_rebuild(total: c_uint) -> c_int = flag(index_build::rebuild(total));
        fn world_static_add(tick: u64) -> c_int = flag(statics_write::tick_add(tick));
        fn world_static_banks(object: *mut u8, out: *mut c_char, capacity: usize) =
            statics_write::banks_write(Address::new(object as usize), slice_mut(out.cast::<u8>(), capacity));
        fn world_record_arm(prefix: *const c_char, keep: c_uint) -> c_int = record_arm_c(prefix, keep);
        fn world_record_write(tick: u64) -> c_int = flag(records_write::write(tick));
        fn world_record_first_whole() -> c_int = flag(records_write::first_whole());
        fn world_record_status(out: *mut c_char, capacity: usize) -> c_int =
            records_write::status(slice_mut(out.cast::<u8>(), capacity));
        fn world_record_text(out: *mut c_char, capacity: usize, rows: *mut c_uint) -> usize =
            records_write::text_write(slice_mut(out.cast::<u8>(), capacity), slice_mut(rows, 1).first_mut());
        fn world_record_join() = records_write::join();
        fn world_record_row(item: *const Item, out: *mut c_char) =
            records_write::row_write(refer(item).expect("item"), slice_mut(out.cast::<u8>(), RECORD_ROW));
        fn world_banks_read(phase: *mut BankPhase) -> c_int = flag(banks_read::read(record_mut(phase, "phase")));
        fn world_hash_watch_add(text: *const c_char, length: usize) -> c_int = watch_add_c(text, length);
        fn world_hash_add(b: *mut Data, data: *const void, length: c_uint) -> c_int = add_c(b, data, length);
        fn world_hash_read(b: *mut Data, source: *const void, length: c_uint) -> c_int =
            flag(buffers_write::read(record_mut(b, "buffer"), reader(), Address::new(source as usize), length as usize));
        fn world_class_words(vtable: usize, words: *mut u32) -> c_int =
            flag(classes_read::words(vtable, slice_mut(words, 8).try_into().expect("words")));
        fn world_class_has(words: *const u32, klass: c_uint) -> c_int =
            flag(classes_read::has(refer_slice(words, 8).try_into().expect("words"), klass));
        fn world_class_flags(vtable: usize) -> c_uint = classes_read::flags(vtable);
        fn world_hash_reference(runtime: u64, flags: *mut c_uint) -> u64 =
            motion_read::reference(runtime, record_mut(flags, "flags"));
        fn world_hash_vectors(b: *mut Data, source: *const void, vectors: c_uint) -> c_int =
            flag(motion_read::vectors(record_mut(b, "buffer"), Address::new(source as usize), vectors));
        fn world_hash_motion(object: *mut void, controller: *mut u8, motion: *mut Data,
                             timing: *mut Data, flags: *mut c_uint, item: *mut Item) -> c_int =
            motion_c(object, controller, motion, timing, flags, item);
        fn world_dead_zone(kind: c_uint, parent: *const void, saved: u64) -> c_int =
            flag(objects_read::dead_zone(kind, parent.is_null(), saved));
        fn world_hash_record(item: *mut Item, data: *mut Data, object: *mut u8) -> c_int =
            flag(objects_read::record(record_mut(item, "item"), domains(data), Address::new(object as usize)));
        fn world_view_anchor_read() = objects_find::view_anchor_read();
        fn world_hash_find_live(map: *mut void, id: u64, mode: c_uint) -> *mut void =
            objects_find::find_live(Address::new(map as usize), id, mode).as_c().cast();
        fn world_capture_shield_time() -> c_int = flag(captures_compute::shield_time());
        fn world_capture_open(tick: u64, schema: c_uint, find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>, spread: c_int) -> c_int =
            flag(captures_compute::open(tick, schema, find, spread != 0));
        fn world_hash_capture_with(tick: u64, schema: c_uint, find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>) -> c_int =
            flag(captures_compute::capture_with(tick, schema, find));
        fn world_hash_capture(tick: u64, schema: c_uint) -> c_int = flag(captures_compute::capture(tick, schema));
        fn world_spread_step(tick: u64, first: u64, publish: u64, finish: c_int, schema: c_uint,
                             find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>, published: *mut c_int) -> c_int =
            spread_step_c(tick, first, publish, finish, schema, find, published);
        fn world_spread_status(out: *mut c_char, capacity: usize) -> c_int = row_length(out, capacity, rows_write::spread_status);
        fn world_nav_hash(tick: u64, out: *mut c_char, capacity: usize) -> c_int = nav_hash_c(tick, out, capacity);
        fn world_nav_status(out: *mut c_char, capacity: usize) -> c_int = nav_status_c(out, capacity);
        fn world_health_row(index: c_uint, tick: u64, out: *mut c_char, size: usize) -> c_int =
            rows_write::health_row(index, tick, slice_mut(out.cast::<u8>(), size));
        fn world_controller_row(index: c_uint, tick: u64, out: *mut c_char, size: usize) -> c_int =
            rows_write::controller_row(index, tick, slice_mut(out.cast::<u8>(), size));
    }
    lua {
        lua_world_watch = lua_export::watch;
        lua_world_detail = lua_export::detail;
        lua_world_controller = lua_export::controller;
        lua_world_health = lua_export::health;
        lua_world_banks = lua_export::banks;
        lua_world_capture = lua_export::capture_v1;
        lua_world_capture_spread = lua_export::capture_spread;
        lua_world_spread_status = lua_export::spread_status_row;
        lua_world_record = lua_export::record;
        lua_world_record_write = lua_export::record_write_row;
        lua_world_record_first_whole = lua_export::record_first_whole;
        lua_world_record_status = lua_export::record_status_row;
        lua_world_capture_nav_v2 = lua_export::capture_nav_v2;
        lua_world_nav_hash = lua_export::nav_hash_row;
        lua_world_nav_status = lua_export::nav_status_row;
        lua_world_static = lua_export::static_rows;
        lua_world_page = lua_export::page;
    }
    imports {
        fn sample_read_c(source: *const void, dest: *mut void, bytes: usize) -> c_int = "sample_read(source, dest, bytes)";
        fn canonical_vtable_c(vtable: usize) -> usize = "pslot_canonical_vtable(vtable)";
        fn portable_c(runtime: u64) -> u64 = "world_identity_portable(runtime)";
        fn resolver_c() -> Option<extern "C" fn(u64) -> u64> = "world_identity_portable";
        fn nav_capture_c(object: usize, controller: usize, runtime: u64, s: *mut u8) -> c_int =
            "world_nav_capture(world_hash_reader, world_identity_portable, (uintptr_t)image, object, controller, runtime, (world_nav_snapshot *)s, &world_hash_stage)";
        fn nav_capture_hash_c(resolve: Option<extern "C" fn(u64) -> u64>, object: usize, controller: usize, runtime: u64, s: *mut u8) -> c_int =
            "world_nav_capture(world_hash_reader, resolve, (uintptr_t)image, object, controller, runtime, (world_nav_snapshot *)s, &world_nav_stage)";
        fn nav_encode_c(s: *const u8, timing: *mut u8, motion: *mut u8, raw: *mut u8, flags: *mut c_uint) =
            "world_nav_encode((const world_nav_snapshot *)s, timing, motion, raw, flags)";
        fn dock_state_c(controller: usize, object: usize, out: *mut c_char) -> c_int =
            "dock_controller_state((unsigned char *)controller, (void *)object, out)";
        fn dock_pins_c() -> c_int = "dock_state_pins()";
        fn shield_at_c(object: usize, out: *mut c_char) -> c_int =
            "shield_state_at((unsigned char *)object, out, shield_canonical ? &shield_canonical_now : NULL)";
        fn shield_now_c(object: usize, out: *mut c_char) -> c_int = "shield_state((unsigned char *)object, out)";
        fn shield_canonical_c() -> c_int = "shield_canonical";
        fn shield_time_set_c(now: f64) = "(void)(shield_canonical_now = now)";
        fn crash_note_c() -> Option<extern "C" fn(*const c_char, c_int)> = "crash_note_write";
        fn created_rows_c(map: usize) -> c_int =
            "created_capture_rows(world_capture_find, (void *)map, world_hash_created, &world_hash_created_count, WORLD_HASH_CREATED_MAX)";
        fn created_enabled_c() -> c_int = "created_enabled()";
        fn created_runtime_c(id: u64) -> u64 = "created_runtime_of(id)";
        fn take_rows_c(keys: *const u64, nkeys: u32) -> c_int =
            "created_take_rows(keys, nkeys, world_hash_created, &world_hash_created_count, WORLD_HASH_CREATED_MAX)";
        fn gone_keys_c(count: *mut u32) -> *const u64 =
            "({ const uint64_t *keys = NULL; *count = join_gone_keys(&keys); keys; })";
        fn row_keys_c(count: *mut u32) -> *const u64 =
            "({ const uint64_t *keys = NULL; *count = join_row_keys(&keys); keys; })";
        fn identities_ready_c() -> c_int = "(world_identities != NULL)";
        fn identity_count_c() -> i64 = "world_identity_count";
        fn identity_capacity_c() -> u32 = "WORLD_IDENTITY_CAPACITY";
        fn identity_runtime_c(i: u32) -> u64 = "world_identities[i].runtime";
        fn identity_saved_c(i: u32) -> u64 = "world_identities[i].saved";
        fn pin_ok_c(at: Address, size: u32, sha: CText) -> c_int = "hash_ok(at, size, sha)";
        fn live_prefixes_c() -> c_int = "world_nav_live_prefixes()";
        fn unpatched_hash_c(rva: c_uint, length: c_ulong, sha: CText) -> c_int =
            "tsnap_unpatched_hash(rva, length, sha)";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn boot_ready_c() -> c_int = "(stats.active && boot_mode && boot_phase == 3 && world_identity_installed)";
        fn issued_c() -> u64 = "stats.issued";
        fn ui_thread_c() -> u32 = "ui_thread";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, n: c_int) -> c_int = "srow_done(name, out, capacity, n)";
    }
    constants {
        WORLD_HASH_CREATED_MAX = CREATED_MAX;
        WORLD_HASH_DOMAINS = DOMAINS;
        WORLD_HASH_PAGE = PAGE_ROWS;
        WORLD_TIMING_BYTES = TIMING_BYTES;
        WORLD_HASH_WATCH_MAX = WATCH_MAX;
        WORLD_RECORD_KEEP_MAX = RECORD_KEEP_MAX;
        WORLD_VIEW_DEPTH = VIEW_DEPTH;
        WORLD_DEAD_ZONE_TYPE = DEAD_ZONE_TYPE;
        WORLD_UNIVERSE = UNIVERSE_RVA;
        WORLD_CAMERA_ANCHOR = CAMERA_ANCHOR;
        DOCK_CONTROLLER_VTABLE = DOCK_VTABLE;
        MAX_PATH = lua_export::MAX_PATH;
        WORLD_RECORD_ROW = RECORD_ROW;
        WORLD_RECORD_ROWS_MAX = RECORD_ROWS_MAX;
    }
    layouts {
        type world_hash_item = Item { runtime: runtime, saved: saved, parent: parent, type: r#type, flags: flags,
            ctl: ctl, hash: hash, timing: timing, timing_length: timing_length, nav_raw: nav_raw,
            nav_raw_length: nav_raw_length, raw_hull: raw_hull, raw_shield: raw_shield,
            raw_shield_changed: raw_shield_changed, raw: raw };
        type world_hash_data = Data { data: data, length: length };
        type world_hash_watch = Watch { saved: saved, runtime: runtime, object: object, data: data };
        type world_class_cache = ClassCache { vtable: vtable, flags: flags };
        type world_bank_phase = BankPhase { read: read, write: write };
        type world_nav_pin = Pin { rva: rva, length: length, sha: sha };
        type world_record_job_t = Job { buffer: buffer, head: head, length: length, rows: rows, full: full,
            path: path, kpath: kpath, ok: ok };
    }
}

/// The class cache's size as C declares it.
const _: () = assert!(CLASS_CACHE == 512);
