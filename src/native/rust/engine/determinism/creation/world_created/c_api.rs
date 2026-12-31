//! What the C unit sees of world created while C code still reads it (tools/dev/rust_shell.py), and what it asks
//! of C: the gate's state, the identities, the class bitmaps, the crash note sink. The hook X4 calls
//! (created_assign) stays C in world_created/c_kept.h: it reads its own return address.
use crate::win_ffi::{c_long, c_ulong};
use x4::c::*;
use x4::data::{id_base, universe_id_map};
use x4::{Address, CText, Row};

use super::state::STATE;
use super::types::*;
use super::{
    frame_resolve, ids_compute, live_find, load_resolve, lua_export, notes_record, reads_guard, rows_capture,
    session_arm, status_write,
};
use live_find::By;

/// X4's object find (C's world_hash_find_fn): (map, runtime ID, mode) -> the object or NULL.
pub type FindFn = extern "C" fn(*mut void, u64, c_uint) -> *mut void;
/// The load stacks sink (C's `void (*)(const char *, int)`: crash_note_write).
pub type Sink = extern "C" fn(*const c_char, c_int);

/// A find and its map, as C passes them to the boundary, the seal and the capture.
pub struct Finder {
    /// The find (a test's or X4's).
    find: Option<FindFn>,
    /// The map it searches.
    map: Address,
}

impl Finder {
    /// A find with its map, NULL maps included (the capture calls it unchecked, as C).
    pub fn with(find: Option<FindFn>, map: *mut void) -> Finder {
        Finder { find, map: Address::new(map as usize) }
    }

    /// A find with its map; None for a NULL map (C's `!map` checks).
    pub fn of(find: Option<FindFn>, map: *mut void) -> Option<Finder> {
        (!map.is_null()).then(|| Finder::with(find, map))
    }

    /// X4's UniverseIDMap find with `map`; None for a NULL map.
    pub fn x4(map: Address) -> Option<Finder> {
        (!map.is_null())
            .then(|| Finder { find: Some(universe_id_map::function::FIND.as_c_fn::<FindFn>()), map })
    }

    /// The object `runtime` names, NULL when none (C's `find(map, runtime, 4)`; a NULL find ends the process).
    pub fn find(&self, runtime: u64) -> Address {
        let find = self.find.expect("find");
        Address::new(find(self.map.as_c().cast(), runtime, FIND_MODE) as usize)
    }
}

/// A vtable's eight class words (session/world_hash's world_class_words); None when unreadable.
pub fn class_words(vtable: usize) -> Option<[u32; 8]> {
    let mut words = [0u32; 8];
    is(class_words_c(vtable, words.as_mut_ptr())).then_some(words)
}

/// Whether class words hold class `klass` (world_class_has).
pub fn class_has(words: &[u32; 8], klass: u32) -> bool {
    is(class_has_c(words.as_ptr(), klass))
}

/// The excluded classes, in C's order (created_excluded_classes).
pub fn excluded_classes() -> impl Iterator<Item = u32> {
    (0..excluded_count()).map(|i| excluded_class(i))
}

/// The return addresses above the load note's frames (C's unwind_capture(2, CREATED_LOAD_FRAMES)); the count.
pub fn capture_frames(frames: &mut [u64; LOAD_FRAMES]) -> u32 {
    let mut raw = [core::ptr::null_mut::<void>(); LOAD_FRAMES];
    let n = x4::stack::capture(2, &mut raw);
    for (out, frame) in frames.iter_mut().zip(&raw[..n]) {
        *out = *frame as usize as u64;
    }
    n as u32
}

/// Write `text` to the load stacks sink.
pub fn sink_write(sink: Sink, text: &[u8]) {
    sink(text.as_ptr().cast(), text.len() as c_int);
}

/// Publish the live table to the C variable created_live (C neighbours read it there).
pub fn live_set(table: Option<x4::OwnTable<Live, LIVE>>) {
    live_publish(table.map_or(core::ptr::null_mut(), |table| table.as_ptr()));
}

/// A C out-parameter C writes (NULL ends the process).
fn out_ref<'a, T>(out: *mut T) -> &'a mut T {
    slice_mut(out, 1).first_mut().expect("out-parameter")
}

/// The live index C hands over, which is the one `by_id` names (every caller passes created_by_runtime with 0).
fn index_of(index: *const u32, by: By) -> Index {
    let table = by.index();
    assert!(core::ptr::eq(index, table.as_ptr()), "created_index_slot: the index of by_id");
    table
}

/// A live index's table type.
type Index = super::state::Index;

x4::c_api! {
    module "determinism/creation/world_created" prefix x4wc;
    state {
        created_pending: *mut Note = STATE.pending;
        created_pending_count: c_uint = STATE.pending_count;
        created_pending_room: c_uint = STATE.pending_room;
        created_grown: c_uint = STATE.grown;
        created_most: c_uint = STATE.most;
        created_most_tick: u64 = STATE.most_tick;
        created_live_count: c_uint = STATE.live_count;
        created_by_runtime: *mut u32 = STATE.by_runtime;
        created_by_id: *mut u32 = STATE.by_id;
        created_lock: SRWLOCK = STATE.lock;
        created_classes: [ClassEntry; 1024] = STATE.classes;
        created_row_cursor: Volatile<i64> = STATE.row_cursor;
        created_armed: Volatile<c_long> = STATE.armed;
        created_recording: Volatile<c_long> = STATE.recording;
        created_rows_armed: Volatile<c_long> = STATE.rows_armed;
        created_installed: c_int = STATE.installed;
        created_restored: c_int = STATE.restored;
        created_original_word: u64 = STATE.original_word;
        created_patched_word: u64 = STATE.patched_word;
        created_calls: Volatile<i64> = STATE.calls;
        created_noted: Volatile<i64> = STATE.noted;
        created_unreadable: Volatile<i64> = STATE.unreadable;
        created_pending_overflow: Volatile<i64> = STATE.pending_overflow;
        created_frames: u64 = STATE.frames;
        created_assigned: u64 = STATE.assigned;
        created_retired: u64 = STATE.retired;
        created_transient: u64 = STATE.transient;
        created_other: u64 = STATE.other;
        created_excluded: u64 = STATE.excluded;
        created_foreign_main: u64 = STATE.foreign_main;
        created_foreign_other: u64 = STATE.foreign_other;
        created_orphans: u64 = STATE.orphans;
        created_macro_unknown: u64 = STATE.macro_unknown;
        created_connected: u64 = STATE.connected;
        created_rehash: u64 = STATE.rehash;
        created_imported: u64 = STATE.imported;
        created_duplicate: u64 = STATE.duplicate;
        created_digest: u64 = STATE.digest;
        created_last_assigned: c_uint = STATE.last_assigned;
        created_peak: c_uint = STATE.peak;
        created_stage: CText = STATE.stage;
        created_load: *mut Note = STATE.load;
        created_load_armed: Volatile<c_long> = STATE.load_armed;
        created_load_recording: Volatile<c_long> = STATE.load_recording;
        created_load_noted: Volatile<i64> = STATE.load_noted;
        created_load_overflow: Volatile<i64> = STATE.load_overflow;
        created_load_candidates: u64 = STATE.load_candidates;
        created_load_foreign: u64 = STATE.load_foreign;
        created_load_assigned: u64 = STATE.load_assigned;
        created_load_threads: c_uint = STATE.load_threads;
        created_load_done: c_int = STATE.load_done;
        created_load_skipped: c_int = STATE.load_skipped;
        created_load_unkeyed: u64 = STATE.load_unkeyed;
    }
    functions {
        fn created_read(source: *const void, dest: *mut void, bytes: usize) -> c_int =
            flag(reads_guard::read_bytes(Address::new(source as usize), slice_mut(dest.cast::<u8>(), bytes)));
        fn created_enabled() -> c_int = flag(live_find::enabled());
        fn created_key(parent: u64, r#type: u32, r#macro: u64) -> u64 = ids_compute::key(parent, r#type, r#macro);
        fn created_make_id(tick: u64, key: u64, ordinal: u32, salt: u32) -> u64 =
            ids_compute::make_id(tick, key, ordinal, salt);
        fn created_text_hash(text: *const c_char) -> u64 = ids_compute::text_hash(cstr(text).expect("text"));
        fn created_home(key: u64) -> c_uint = ids_compute::home(key, INDEX) as c_uint;
        fn created_index_slot(index: *const u32, by_id: c_int, key: u64) -> c_uint =
            live_find::index_slot(index_of(index, By::from_c(by_id)), By::from_c(by_id), key);
        fn created_find_runtime(runtime: u64) -> u64 = live_find::find_runtime(runtime);
        fn created_find_id(id: u64) -> u64 = live_find::find_id(id);
        fn created_live_add(runtime: u64, id: u64, tick: u32) -> c_int = {
            let added = live_find::live_add(runtime, id, tick);
            if added {
                frame_resolve::request_full_sweep();
            }
            flag(added)
        };
        fn created_live_remove(position: c_uint) = live_find::live_remove(position);
        fn created_lookup(runtime: u64) -> u64 = live_find::lookup(runtime);
        fn created_runtime_of(id: u64) -> u64 = live_find::runtime_of(id);
        fn world_identity_portable(runtime: u64) -> u64 = live_find::portable(runtime);
        fn created_thread_class() -> c_uint = reads_guard::thread_class();
        fn created_note_with(object: Opaque, thread: c_uint) =
            notes_record::note_with(Address::new(object.value()), thread);
        fn created_load_note(object: Opaque) = notes_record::load_note(Address::new(object.value()));
        fn created_assign_execute(original: Option<extern "C" fn(Opaque) -> u64>, object: Opaque) -> u64 =
            notes_record::assign_execute(Address::new(object.value()), || original.expect("original")(object));
        fn created_classify(vtable: usize) -> c_uint = frame_resolve::classify(vtable);
        fn created_frame_with(tick: u64, find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>, map: *mut void) -> c_int =
            flag(frame_resolve::frame_with(tick, Finder::of(find, map).as_ref()));
        fn created_frame(tick: u64) -> c_int = flag(session_arm::frame(tick));
        fn created_load_resolve_with(find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>, map: *mut void) -> c_int =
            flag(load_resolve::load_resolve_with(Finder::of(find, map).as_ref()));
        fn created_capture_rows(find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>, map: *mut void, items: *mut CaptureItem, count: *mut c_uint,
            capacity: c_uint) -> c_int = {
            let count = out_ref(count);
            let items = slice_mut(items, capacity as usize);
            flag(rows_capture::capture_rows(&Finder::with(find, map), items, count))
        };
        fn created_take_rows(keys: *const u64, nkeys: u32, items: *mut CaptureItem, count: *mut c_uint,
            capacity: c_uint) -> c_int = {
            let count = out_ref(count);
            let items = slice_mut(items, capacity as usize);
            rows_capture::take_rows(refer_slice(keys, nkeys as usize), items, count)
        };
        fn created_pins() -> c_int = flag(session_arm::pins());
        fn created_allocate(rows: c_int) -> c_int = flag(session_arm::allocate(rows != 0));
        fn created_arm(rows: c_int) -> c_int = flag(session_arm::arm(rows != 0));
        fn created_load_arm() -> c_int = flag(session_arm::load_arm());
        fn created_begin_with(find: Option<extern "C" fn(*mut void, u64, c_uint) -> *mut void>, map: *mut void) -> c_int =
            flag(session_arm::begin_with(Finder::of(find, map).as_ref()));
        fn created_begin() -> c_int = flag(session_arm::begin());
        fn created_stop() = session_arm::stop();
        fn portable_created_arm() -> c_int = flag(session_arm::portable_arm());
        fn created_restore() = session_arm::restore();
        fn created_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn created_row_text(index: u64, out: *mut c_char, capacity: usize) -> c_int =
            match status_write::row_ready(index) {
                Some(cursor) => row(out, capacity, |row: &mut Row<'_>| status_write::row_fields(index, cursor, row)),
                None => 0,
            };
    }
    lua {
        lua_runtime_of = lua_export::runtime_of_key;
        lua_created_identities = lua_export::created_identities;
        lua_portable_created = lua_export::portable_created;
        lua_created_load = lua_export::created_load;
        lua_created_identities_status = lua_export::created_identities_status;
        lua_created_row = lua_export::created_row;
        lua_created_identity = lua_export::created_identity;
        lua_created_runtime = lua_export::created_runtime;
    }
    imports {
        fn keep_live_alias() = "SESSION_BUFFER(created_live)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn stats_active() -> c_int = "stats.active != 0";
        fn stats_issued() -> u64 = "(uint64_t)stats.issued";
        fn boot_mode() -> c_int = "boot_mode != 0";
        fn boot_phase() -> c_int = "boot_phase != 0";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn main_thread() -> c_ulong = "main_thread";
        fn thunk_present() -> c_int = "thunk != NULL";
        fn world_identity_installed() -> c_int = "world_identity_installed != 0";
        fn world_identities_present() -> c_int = "world_identities != NULL";
        fn world_identity_lookup(runtime: u64) -> u64 = "world_identity_lookup(runtime)";
        fn world_identity_runtime_of(key: u64) -> u64 = "world_identity_runtime_of(key)";
        fn session_unkeyed(runtime: u64) -> c_int = "join_import_active() && join_unmapped_has(runtime)";
        fn class_words_c(vtable: usize, words: *mut u32) -> c_int = "world_class_words(vtable, words)";
        fn class_has_c(words: *const u32, klass: c_uint) -> c_int = "world_class_has(words, klass)";
        fn excluded_count() -> c_uint =
            "(unsigned)(sizeof(created_excluded_classes) / sizeof(*created_excluded_classes))";
        fn excluded_class(i: c_uint) -> c_uint = "created_excluded_classes[i]";
        fn generation_bump() = "(void)InterlockedIncrement64(&world_created_generation)";
        fn generation() -> i64 = "world_created_generation";
        fn portable_created() -> c_int = "world_portable_created";
        fn portable_created_set() = "(void)InterlockedExchange(&world_portable_created, 1)";
        fn live_publish(table: *mut Live) = "(void)(created_live = table)";
        fn failures_bump() = "(void)InterlockedIncrement64(&created_failures)";
        fn failures_now() -> i64 = "InterlockedCompareExchange64(&created_failures, 0, 0)";
        fn failures() -> i64 = "created_failures";
        fn crash_note_sink() -> Option<extern "C" fn(*const c_char, c_int)> = "crash_note_write";
    }
    constants {
        CREATED_ENTRY = id_base::proposed::function::ASSIGN_NEW_ID.rva;
        CREATED_THUNK = CREATED_SLOT_OFFSET;
        CREATED_BIT = CREATED_BIT;
        CREATED_ORPHAN = ORPHAN;
        CREATED_TICK_SHIFT = TICK_SHIFT;
        CREATED_TICK_LIMIT = TICK_LIMIT;
        CREATED_HASH_MASK = HASH_MASK;
        CREATED_PENDING = PENDING;
        CREATED_NOTES = NOTES;
        CREATED_LIVE = LIVE;
        CREATED_INDEX = INDEX;
        CREATED_BATCH_MAP = BATCH_MAP;
        CREATED_LOG = LOG;
        CREATED_SALTS = SALTS;
        CREATED_DOMAIN = DOMAIN;
        CREATED_CLASS_CACHE = CLASS_CACHE;
        CREATED_STOP_REASON = STOP_REASON;
        CREATED_LOAD_NOTES = LOAD_NOTES;
        CREATED_LOAD_MAX = LOAD_MAX;
        CREATED_LOAD_THREADS = LOAD_THREADS;
        CREATED_MOVEWORKER = THREAD_MOVEWORKER;
        CREATED_MAIN = THREAD_MAIN;
        CREATED_OTHER = THREAD_OTHER;
        CREATED_KIND_COMPONENT = KIND_COMPONENT;
        CREATED_KIND_EXCLUDED = KIND_EXCLUDED;
        CREATED_KIND_OTHER = KIND_OTHER;
        CREATED_ROW_ASSIGN = ROW_ASSIGN;
        CREATED_ROW_RETIRE = ROW_RETIRE;
        CREATED_ROW_FOREIGN = ROW_FOREIGN;
    }
    layouts {
        type created_note_t = Note { runtime: runtime, thread: thread, reserved: reserved };
        type created_live_t = Live { runtime: runtime, created: created, tick: tick, captured: captured };
        type created_class_t = ClassEntry { vtable: vtable, kind: kind };
        type world_hash_item = CaptureItem { runtime: runtime, saved: saved, parent: parent, type: r#type,
            flags: flags, ctl: ctl, hash: hash, timing: timing, timing_length: timing_length, nav_raw: nav_raw,
            nav_raw_length: nav_raw_length, raw_hull: raw_hull, raw_shield: raw_shield,
            raw_shield_changed: raw_shield_changed, raw: raw };
    }
    c_includes {
        "determinism/creation/world_created/c_kept.h";
    }
}
