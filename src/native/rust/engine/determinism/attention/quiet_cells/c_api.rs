//! What the C unit sees of quiet cells while C code still reads it (the region camera, the tests), its calls into
//! X4 (through the tests' replacements when set) and what it asks of the region camera's C (its store readers,
//! its facts table RCF_*, its vtable entry read).
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::c::*;
use crate::win_ffi::c_long;
use x4::{Address, CText};

use super::state::STATE;
use super::types::*;
use super::{entries_verify, generate_filter, lua_export, module_arm, status_write};

/// C's QC_LEVELS by its C name (an array length).
const QC_LEVELS: usize = LEVELS;

/// An entry's map of fields: its head (C's QC_E_MAP).
pub const ENTRY_MAP: usize = 0x10;
/// The map's size (C's QC_E_COUNT).
pub const ENTRY_COUNT: usize = 0x38;
/// The second map (C's QC_E_MAP2).
pub const ENTRY_MAP2: usize = 0x8a0;
/// The entry's zone word (C's QC_E_ZONE).
pub const ENTRY_ZONE: usize = 0x8e0;
/// The entry's CRITICAL_SECTION (C's QC_E_LOCK).
pub const ENTRY_LOCK: usize = 0x8f0;
/// The region camera's store entry size (C's RC_FS_ENTRY).
pub const STORE_ENTRY_BYTES: usize = 0x920;

// X4 layout numbers quiet_cells.h writes inline (facts owed in port_attention.facts).
/// A map head's root node (head +8).
pub const MAP_ROOT: usize = 8;
/// A map node's left child.
pub const NODE_LEFT: usize = 8;
/// A map node's right child.
pub const NODE_RIGHT: usize = 0x10;
/// A map node's key.
pub const NODE_KEY: usize = 0x20;
/// The second map's size, from the map's head.
pub const MAP2_COUNT: usize = 0x28;
/// A store's leftmost level (the tree's header is the store).
pub const STORE_FIRST_LEVEL: usize = 0x20;
/// A store level's key (an int).
pub const LEVEL_KEY: usize = 0x20;
/// A store level's entries: begin.
pub const LEVEL_ENTRIES: usize = 0x28;
/// A store level's entries: end.
pub const LEVEL_ENTRIES_END: usize = 0x30;
/// The region's vtable entry answering its bounds (byte offset, as rc_fill_slot takes it).
pub const REGION_BOUNDS_SLOT: u32 = 0x1498;
/// The field's vtable entry answering whether it makes objects.
pub const FIELD_MAKES_SLOT: u32 = 0xe0;
/// The field's vtable entry answering its size.
pub const FIELD_SIZE_SLOT: u32 = 0x20;
/// Bytes of a radii row (five floats).
pub const RADII_ROW_BYTES: usize = 0x14;
/// A radii row's radius.
pub const RADII_ROW_RADIUS: usize = 4;
/// A radii row's level (an int).
pub const RADII_ROW_LEVEL: usize = 0x10;

/// A test's count of a level's entries (C's qc_count_test).
pub type CountTest = extern "C" fn(i32) -> c_uint;
/// X4's region transform(region, &rows, NULL, 0) (C's qc_transform_fn).
pub type TransformFn = extern "C" fn(Opaque, Opaque, Opaque, u32) -> Opaque;
/// X4's generation call for an entry (C's qc_generate_fn).
pub type GenerateFn = extern "C" fn(Opaque, Opaque, Opaque, Opaque, Opaque, u32, u8) -> u64;
/// A region's bounds answer (C's qc_bounds_fn).
type BoundsFn = extern "C" fn(Address) -> Address;
/// A field's makes-objects answer (C's qc_makes_fn).
type MakesFn = extern "C" fn(Address) -> u8;
/// A field's size answer (C's qc_size_fn).
type SizeFn = extern "C" fn(Address) -> f32;

x4::c_api! {
    module "determinism/attention/quiet_cells" prefix x4qc;
    state {
        qc_mode: c_int = STATE.mode;
        qc_fault: Volatile<c_long> = STATE.fault;
        qc_epoch: Volatile<i64> = STATE.epoch;
        qc_cache: Cache = STATE.cache;
        qc_levels: [Level; QC_LEVELS] = STATE.levels;
        qc_every_region: c_int = STATE.every_region;
        qc_count_test: Option<extern "C" fn(i32) -> c_uint> = STATE.count_test;
        qc_asked: Volatile<i64> = STATE.asked;
        qc_quiet: Volatile<i64> = STATE.quiet;
        qc_skipped: Volatile<i64> = STATE.skipped;
        qc_active: Volatile<i64> = STATE.active;
        qc_active_same: Volatile<i64> = STATE.active_same;
        qc_bad: Volatile<i64> = STATE.bad;
        qc_builds: Volatile<i64> = STATE.builds;
        qc_no_reader: Volatile<i64> = STATE.no_reader;
        qc_no_room: Volatile<i64> = STATE.no_room;
        qc_no_list: Volatile<i64> = STATE.no_list;
        qc_field_reads: Volatile<i64> = STATE.field_reads;
        qc_most_regions: Volatile<c_long> = STATE.most_regions;
        qc_most_fields: Volatile<c_long> = STATE.most_fields;
        qc_busy: Volatile<c_long> = STATE.busy;
        qc_contended: Volatile<i64> = STATE.contended;
        qc_transform_test: Option<extern "C" fn(Opaque, Opaque, Opaque, u32) -> Opaque> = STATE.transform_test;
    }
    functions {
        fn qc_reset() = module_arm::arm_reset();
        fn qc_new_pass() = module_arm::pass_new();
        fn qc_generate(native: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque, Opaque, u32, u8) -> u64>,
                       reader: c_int, entry: Opaque, centre: Opaque, list: Opaque, sector: Opaque, regions: Opaque,
                       size: u32, flag: u8, result: *mut u64) -> c_int = {
            let call = generate_filter::Call {
                native,
                entry: address(entry),
                centre: address(centre),
                list: address(list),
                sector: address(sector),
                regions: address(regions),
                size,
                flag,
            };
            generate_filter::generate_filter(&call, reader != 0, result_word(result)) as c_int
        };
        fn qc_state(entry: Address, out: *mut EntrySnapshot) = {
            let snapshot = entries_verify::entry_snapshot(entry);
            Word::from_c(out).expect("qc_state s").set(snapshot);
        };
        fn qc_state_same(a: *const EntrySnapshot, b: *const EntrySnapshot) -> c_int =
            flag(entries_verify::snapshots_same(refer(a).expect("qc_state_same a"), refer(b).expect("qc_state_same b")));
        fn qc_status(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, capacity);
            status_write::status_write(&mut row)
        };
    }
    lua {
        lua_quiet_cells_status = lua_export::quiet_cells_status;
    }
    imports {
        fn store_gave_way() -> i64 = "rc_fs_gave_way";
        fn current_store() -> Address = "rc_fs_store_of((unsigned)rc_fs_current)";
        fn store_level_next(level: Address) -> Address = "rc_fill_next(level)";
        fn fill_slot(object: Address, offset: c_uint) -> Address = "rc_fill_slot(object, offset)";
        fn transform_native() -> Address = "X4P(RCF_QUIET_TRANSFORM)";
        fn list_lock_test() -> Address = "(unsigned char *)qc_list_lock_test";
        fn list_lock_native() -> Address = "X4P(RCF_QUIET_LIST_LOCK)";
        fn radii_test() -> Address = "(unsigned char *)(uintptr_t)qc_radii_test";
        fn radii_global() -> Address = "X4P(RC_FILL_RADII)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
    }
    constants {
        QC_OFF = mode::OFF;
        QC_CHECK = mode::CHECK;
        QC_SKIP = mode::SKIP;
        QC_REGIONS = REGIONS;
        QC_FIELDS = FIELDS;
        QC_KEYS = KEYS;
        QC_LEVELS = LEVELS;
        QC_E_MAP = ENTRY_MAP;
        QC_E_COUNT = ENTRY_COUNT;
        QC_E_MAP2 = ENTRY_MAP2;
        QC_E_ZONE = ENTRY_ZONE;
        QC_E_LOCK = ENTRY_LOCK;
        RC_FS_ENTRY = STORE_ENTRY_BYTES;
    }
    layouts {
        type qc_cache_t = Cache { epoch: epoch, gave_way: gave_way, begin: begin, end: end, usable: usable, regions: regions, fields: fields, levels: levels };
        type qc_level_t = Level { s: s, all: all, close: close, camera: camera, reach: reach, any: any, near_by: near_by };
        type qc_state_t = EntrySnapshot { zone: zone, count: count, count2: count2, keys: keys, key: key };
    }
}

/// A C `void *` as an address.
fn address(pointer: Opaque) -> Address {
    Address::new(pointer.value())
}

/// An address as C's `void *`.
fn opaque(address: Address) -> Opaque {
    Opaque::of_value(address.value())
}

/// The caller's result word (C writes it unchecked: NULL faults here as there, when it is written).
fn result_word(result: *mut u64) -> ResultWord {
    ResultWord(result)
}

/// Where qc_generate writes X4's answer (C's `uint64_t *result`).
pub struct ResultWord(*mut u64);

impl ResultWord {
    /// C's `*result = value`.
    pub fn set(&self, value: u64) {
        Word::from_c(self.0).expect("qc_generate result").set(value);
    }
}

/// X4's generation call for the entry (C's native(entry, centre, list, sector, regions, size, flag); unchecked).
pub fn generate_native(call: &generate_filter::Call) -> u64 {
    let native = call.native.expect("qc_generate native");
    native(
        opaque(call.entry),
        opaque(call.centre),
        opaque(call.list),
        opaque(call.sector),
        opaque(call.regions),
        call.size,
        call.flag,
    )
}

/// The region transform the pass uses: the test's, else X4's (C's choice before the region loop).
pub fn region_transform_function() -> TransformFn {
    STATE.transform_test.get().unwrap_or_else(|| transform_native().as_c_fn().expect("RCF_QUIET_TRANSFORM"))
}

/// The transform's sixteen floats: position, then the three rows (C's `_Alignas(16) float t[16]`).
#[repr(C, align(16))]
pub struct TransformRows(pub [f32; 16]);

/// X4's transform of `region` into `rows` (C's transform(region, t, NULL, 0); its answer unused).
pub fn region_transform(function: TransformFn, region: Address, rows: &mut TransformRows) {
    let rows = Opaque::of_value(core::ptr::from_mut(rows) as usize);
    let _ = function(opaque(region), rows, Opaque::NULL, 0);
}

/// The region's bounds (extent, then centre: eight floats) from its vtable (C's qc_bounds_fn call).
pub fn region_bounds(region: Address) -> Address {
    let bounds: BoundsFn = fill_slot(region, REGION_BOUNDS_SLOT).as_c_fn().expect("region bounds entry");
    bounds(region)
}

/// The field makes objects (C's qc_makes_fn call; any nonzero byte).
pub fn field_makes(field: Address) -> bool {
    let makes: MakesFn = fill_slot(field, FIELD_MAKES_SLOT).as_c_fn().expect("field makes entry");
    makes(field) != 0
}

/// The field's size (C's qc_size_fn call).
pub fn field_size(field: Address) -> f32 {
    let size: SizeFn = fill_slot(field, FIELD_SIZE_SLOT).as_c_fn().expect("field size entry");
    size(field)
}

/// The lock of the regions' field lists: the test's, else X4's.
pub fn list_lock() -> Address {
    let test = list_lock_test();
    if test.is_null() { list_lock_native() } else { test }
}

/// The radii table's {begin, end} pair: the test's, else the one X4's global points at (one read of it).
pub fn radii_table() -> Address {
    let test = radii_test();
    if test.is_null() { radii_global().load_plain::<Address>() } else { test }
}

/// C's srow_done over a Rust buffer: the length to push, 0 for none.
pub fn status_done(name: CText, out: &mut [u8], answer: c_int) -> c_int {
    status_done_c(name, out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}
