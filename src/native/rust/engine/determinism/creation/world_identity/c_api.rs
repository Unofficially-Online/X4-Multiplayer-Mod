//! What the C unit sees of the world identities while C code still reads them (tools/dev/rust_shell.py): the
//! hubs every neighbour and test reads and writes by name, the functions under their C prototypes,
//! gate.key_of; and what they ask of C: the created lookup, the hot joiner's import, the captures, the boot
//! phase.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::{Opaque, Volatile, c_int, c_uint, flag, put};
use crate::win_ffi::c_long;
use x4::data::save_import;

use super::state::{
    CALLS, COUNT, CREATED_GENERATION, EPOCH, FAILURES, INSTALLED, LATE, ORIGINAL_WORD, PATCHED_WORD,
    PORTABLE_CREATED, RESTORED, REV_BUILD_US, REV_BUILDS, REV_HITS, REV_N, REV_WALKS, SEALED, SEALED_WRITES,
    TABLE,
};
use super::types::{
    CACHE_ENTRIES, CACHE_SLABS, CAPACITY, CacheSlab, Entry, ImportFn, KEY_CREATED, KEY_NONE, KEY_SAVED,
    PROBES,
};
use super::{
    caches_read, entry_patch, ids_record, import_observe, keys_compute, lua_export, reverse_find, table_seal,
    text_parse,
};

/// The created ID of `runtime`, 0 when none (world_created's created_lookup).
pub fn created_lookup(runtime: u64) -> u64 {
    created_lookup_c(runtime)
}

/// A hot joiner's note of a saved object's ID (session/join/join_ids.h).
pub fn join_ids_imported(object: Opaque, saved: u64) {
    join_ids_imported_c(object, saved);
}

/// A hot joiner's load is importing (session/join/join.h).
pub fn join_import_active() -> bool {
    join_import_active_c() != 0
}

/// The hot joiner records the session's portable key for the save's `saved` instead; `portable` gets it (also
/// when it answers false, as C's out-parameter).
pub fn join_import(saved: u64, runtime: u64, portable: &mut u64) -> bool {
    join_import_c(saved, runtime, portable) != 0
}

/// The snapshot import's capture of a recorded object (session/world_hash).
pub fn snapshot_import_capture(object: Opaque, runtime: u64, saved: u64) {
    snapshot_import_capture_c(object, runtime, saved);
}

/// The portable transport's capture of a recorded object (core/net/portable_windows.h).
pub fn portable_import_capture(object: Opaque, runtime: u64, saved: u64) {
    portable_import_capture_c(object, runtime, saved);
}

/// The save is loading: boot mode, between the load's start and the first live frame.
pub fn loading() -> bool {
    loading_c() != 0
}

/// C's world_identity_parse: the saved ID into `out` (untouched on failure).
fn parse_c(source: Opaque, out: *mut u64) -> c_int {
    match text_parse::parse(x4::Address::new(source.value())) {
        Some(saved) => {
            put(out, saved);
            1
        }
        None => 0,
    }
}

/// C's world_id_cache_here: the calling thread's slab, NULL when none.
fn cache_here_c() -> *mut CacheSlab {
    caches_read::cache_here().map_or(core::ptr::null_mut(), |(slab, _)| core::ptr::from_ref(slab).cast_mut())
}

/// C's world_id_cache_counts into its three out-parameters.
fn cache_counts_c(hits: *mut u64, misses: *mut u64, slabs: *mut c_uint) {
    let (all_hits, all_misses, in_use) = caches_read::cache_counts();
    put(hits, all_hits);
    put(misses, all_misses);
    put(slabs, in_use);
}

/// C's world_identity_key: the key, its class into `klass`.
fn key_c(runtime: u64, klass: *mut c_uint) -> u64 {
    let (key, class) = keys_compute::key(runtime);
    put(klass, class);
    key
}

/// C's world_identity_observe with a test's or the thunk's original.
fn observe_c(original: Option<ImportFn>, object: Opaque, source: Opaque, loading: c_int) -> u8 {
    import_observe::observe(original.expect("world_identity_observe: original"), object, source, loading != 0)
}

x4::c_api! {
    module "determinism/creation/world_identity" prefix x4wid;
    hubs {
        world_identities: *mut Entry = TABLE;
        world_identity_calls: Volatile<i64> = CALLS;
        world_identity_count: Volatile<i64> = COUNT;
        world_identity_failures: Volatile<i64> = FAILURES;
        world_identity_late: Volatile<i64> = LATE;
        world_identity_sealed_writes: Volatile<i64> = SEALED_WRITES;
        world_identity_sealed: Volatile<c_long> = SEALED;
        world_identity_original_word: u64 = ORIGINAL_WORD;
        world_identity_patched_word: u64 = PATCHED_WORD;
        world_identity_installed: c_int = INSTALLED;
        world_identity_restored: c_int = RESTORED;
        world_identity_rev_builds: Volatile<i64> = REV_BUILDS;
        world_identity_rev_hits: Volatile<i64> = REV_HITS;
        world_identity_rev_walks: Volatile<i64> = REV_WALKS;
        world_identity_rev_build_us: Volatile<i64> = REV_BUILD_US;
        world_identity_rev_n: u32 = REV_N;
        world_id_epoch: Volatile<i64> = EPOCH;
        world_portable_created: Volatile<c_long> = PORTABLE_CREATED;
        world_created_generation: Volatile<i64> = CREATED_GENERATION;
    }
    functions {
        fn world_identity_parse(source: Opaque, out: *mut u64) -> c_int = parse_c(source, out);
        fn world_identity_bucket(runtime: u64) -> c_uint = ids_record::bucket(runtime) as c_uint;
        fn world_id_cache_here() -> *mut CacheSlab = cache_here_c();
        fn world_identity_record(runtime: u64, saved: u64) -> c_int =
            flag(ids_record::record(runtime, saved));
        fn world_identity_lookup(runtime: u64) -> u64 = ids_record::lookup(runtime);
        fn world_identity_prefetch(runtime: u64) = ids_record::prefetch(runtime);
        fn world_id_cache_counts(hits: *mut u64, misses: *mut u64, slabs: *mut c_uint) =
            cache_counts_c(hits, misses, slabs);
        fn world_key_portable() -> c_int = flag(keys_compute::portable());
        fn world_identity_key(runtime: u64, klass: *mut c_uint) -> u64 = key_c(runtime, klass);
        fn world_identity_generation() -> u64 = keys_compute::generation();
        fn world_identity_rev_valid() -> c_int = flag(reverse_find::valid());
        fn world_identity_reverse(saved: u64) -> u64 = reverse_find::reverse(saved);
        fn world_identity_runtime_of(saved: u64) -> u64 = reverse_find::runtime_of(saved);
        fn world_identity_seal() = table_seal::seal();
        fn world_identity_observe(original: Option<extern "C" fn(Opaque, Opaque) -> u8>, object: Opaque,
            source: Opaque, loading: c_int) -> u8 = observe_c(original, object, source, loading);
        #[hook] fn world_identity_import(object: Opaque, source: Opaque) -> u8 =
            import_observe::import(object, source);
        fn world_identity_swap(expected: u64, value: u64) -> c_int = flag(entry_patch::swap(expected, value));
        fn world_identity_restore() = entry_patch::restore();
        fn world_identity_install() -> c_int = flag(entry_patch::install());
    }
    lua {
        lua_key_of = lua_export::key_of;
    }
    imports {
        fn created_lookup_c(runtime: u64) -> u64 = "created_lookup(runtime)";
        fn join_ids_imported_c(object: Opaque, saved: u64) = "join_ids_imported(object, saved)";
        fn join_import_active_c() -> c_int = "join_import_active()";
        fn join_import_c(saved: u64, runtime: u64, portable: &mut u64) -> c_int =
            "join_import(saved, runtime, portable)";
        fn snapshot_import_capture_c(object: Opaque, runtime: u64, saved: u64) =
            "snapshot_import_capture(object, runtime, saved)";
        fn portable_import_capture_c(object: Opaque, runtime: u64, saved: u64) =
            "portable_import_capture(object, runtime, saved)";
        fn loading_c() -> c_int = "boot_mode && boot_phase > 0 && boot_phase < 3";
    }
    constants {
        WORLD_IDENTITY_ENTRY = save_import::proposed::function::COMPONENT_ID.rva;
        WORLD_IDENTITY_CAPACITY = CAPACITY;
        WORLD_IDENTITY_PROBES = PROBES;
        WORLD_ID_CACHE_SLABS = CACHE_SLABS;
        WORLD_ID_CACHE_ENTRIES = CACHE_ENTRIES;
        WORLD_KEY_SAVED = KEY_SAVED;
        WORLD_KEY_CREATED = KEY_CREATED;
        WORLD_KEY_NONE = KEY_NONE;
    }
    layouts {
        type world_identity_entry = Entry { runtime: runtime, saved: saved };
        type world_id_cache_slab = CacheSlab { entries: entries, epoch: epoch, count: count, table: table,
            hits: hits, misses: misses };
    }
}
