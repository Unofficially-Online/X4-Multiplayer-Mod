//! What the C unit sees of UI construct while C code still reads it (tools/dev/rust_shell.py), and what the module
//! asks of C: ui_build's record writer and reader, counters, claims and plot functions (ui_build is C), the
//! replay's component map and phase, the trade family's owner and factions, the pin table (ui_construct/
//! c_shared.h, C-owned); and the calls into X4 whose arguments are addresses of this module's buffers.
use core::ffi::{CStr, c_char, c_int, c_uint, c_void};

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{
    build_parent, build_task, component, component_definition, connection, construction_entry,
    construction_map_behavior, construction_plan, container, holo_map, lua, r#macro, macro_db, map_behavior,
    memory, object, station, upgrade_plan, x_lib_object,
};
use x4::facts::Slot;
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::*;
use super::{
    functions_arm, ids_restore, lua_export, names_read, pins_verify, plan_apply, plan_decode, plan_encode,
    script_encode, sequences_read,
};

/// ui_replay's family bit of the build claims (UIREP_FAMILY_BUILD).
pub const FAMILY_BUILD: u32 = 4096;

/// The object's class test through its vtable: (object, class id) -> byte.
type ClassTest = extern "C" fn(*mut c_void, c_uint) -> u8;
/// A container's planned sequence or NULL.
type PlannedOf = extern "C" fn(*mut c_void) -> *mut c_void;
/// The XLib reference interface's release.
type Release = extern "C" fn(*mut c_void);
/// A BuildTask's deleter: (task, flags).
type Delete = extern "C" fn(*mut c_void, c_uint);

/// X4's functions as bound (or the tests' stand-ins).
pub fn functions() -> Functions {
    STATE.functions.get()
}

/// The address of `value` as X4 gets it.
fn address_of<T>(value: &mut T) -> Address {
    Address::new(core::ptr::from_mut(value) as usize)
}

/// MacroDB find on `database` with the {name, length} view X4's own callers build.
pub fn call_find_macro(
    find: extern "C" fn(Address, Address, u64) -> Address,
    database: Address,
    name: &[u8],
) -> Address {
    let mut view: [usize; 2] = [name.as_ptr() as usize, name.len()];
    find(database, address_of(&mut view), 0)
}

/// GetConstructionMapItemLoadoutCounts2 into `counts`.
pub fn call_counts(
    counts_of: extern "C" fn(Address, u64, usize, u64, u64),
    counts: &mut Counts1,
    holomap: u64,
    index: usize,
) {
    counts_of(address_of(counts), holomap, index, 0, 0);
}

/// GetConstructionMapItemLoadout2 into `loadout` (its arrays are this module's capture buffers).
pub fn call_loadout(
    loadout_of: extern "C" fn(Address, u64, usize, u64, u64),
    loadout: &mut Loadout1,
    holomap: u64,
    index: usize,
) {
    loadout_of(address_of(loadout), holomap, index, 0, 0);
}

/// An upgrade plan is empty (the byte X4 answers).
pub fn call_upgrade_empty(empty: extern "C" fn(Address) -> u8, plan: Address) -> u8 {
    empty(plan)
}

/// The container's build context: NULL when X4 answers NULL or leaves it NULL.
pub fn call_build_context(
    context_of: extern "C" fn(Address, Address) -> Address,
    object: Address,
) -> Address {
    let mut context = Address::NULL;
    if context_of(object, address_of(&mut context)).is_null() { Address::NULL } else { context }
}

/// U::BuildTask's constructor with the holders of the station and the parent (X4 may change them): the task and
/// the holders as X4 left them.
pub fn call_build_task(
    construct: extern "C" fn(Address, Address, Address, Address, Address, u32, u64) -> Address,
    task: Address,
    object: Address,
    parent: Address,
    faction: Address,
    sequence: Address,
) -> (Address, Address, Address) {
    let (mut holder_object, mut holder_parent) = (object, parent);
    let task = construct(
        task,
        address_of(&mut holder_object),
        address_of(&mut holder_parent),
        faction,
        sequence,
        0,
        0,
    );
    (task, holder_object, holder_parent)
}

/// The class test at `slot` of `object`'s vtable (plain loads, as X4's own caller; `object` not NULL).
pub fn call_class_test(object: Address, slot: Slot, kind: u32) -> u8 {
    let pointer = object.value() as *mut c_void;
    x4::call::vtable_entry_of_live::<ClassTest>(pointer, slot)(pointer, kind)
}

/// The container's planned sequence through its vtable (`container` not NULL).
pub fn call_planned(container: Address) -> Address {
    let pointer = container.value() as *mut c_void;
    let planned =
        x4::call::vtable_entry_of_live::<PlannedOf>(pointer, container::slot::PLANNED_SEQUENCE)(pointer);
    Address::new(planned as usize)
}

/// The XLib reference interface's release at `interface`.
pub fn call_release(interface: Address) {
    let pointer = interface.value() as *mut c_void;
    x4::call::vtable_entry_of_live::<Release>(
        pointer,
        x_lib_object::proposed::slot::REFERENCE_INTERFACE_RELEASE,
    )(pointer);
}

/// The BuildTask's deleter with `flags`.
pub fn call_delete(task: Address, flags: u32) {
    let pointer = task.value() as *mut c_void;
    x4::call::vtable_entry_of_live::<Delete>(pointer, build_task::slot::DELETE)(pointer, flags);
}

/// The FNV fold of the stock records over `bytes` from `hash` (pilot_stock's pstk_fnv).
pub fn fnv(bytes: &[u8], hash: u64) -> u64 {
    fnv_c(bytes.as_ptr(), bytes.len(), hash)
}

/// The plot's size and centre into `out` through ui_build's plot functions.
pub fn plot_read(out: &mut [u32; PLOT_WORDS], container: u64) {
    plot_read_c(out.as_mut_ptr(), container);
}

/// X4's macro database pointer's cell (at the base the tests redirect).
pub fn macro_database_at() -> Address {
    image::address_in(image_base(), macro_db::global::INSTANCE.rva)
}

/// X4's construction ID counter (at the base the tests redirect).
pub fn id_counter_at() -> Address {
    image::address_in(image_base(), construction_plan::global::ENTRY_ID_COUNTER.rva)
}

/// X4's lock around the counter.
pub fn id_lock_at() -> Address {
    image::address_in(image_base(), construction_plan::global::ENTRY_ID_LOCK.rva)
}

/// The arena's start.
pub fn arena_at() -> Address {
    Address::new(STATE.arena.0.as_ptr() as usize)
}

/// Source entry `index` in X4's layout.
pub fn source_entry_at(index: usize) -> Address {
    Address::new(STATE.source.0.as_ptr() as usize).offset(index * ENTRY_BYTES)
}

/// The source entries' address vector.
pub fn source_entries_at() -> Address {
    Address::new(STATE.source_entries.as_ptr() as usize)
}

/// The bookmark index vector.
pub fn source_bookmarks_at() -> Address {
    Address::new(STATE.source_bookmarks.as_ptr() as usize)
}

/// The source sequence.
pub fn sequence_at() -> Address {
    Address::new(STATE.sequence.0.as_ptr() as usize)
}

/// Byte `at` of the split scripted plan (a NUL-terminated field).
pub fn spec_text_at(at: usize) -> Address {
    Address::new(STATE.spec_text.0.as_ptr() as usize).offset(at)
}

/// The capture's macro array `k`.
pub fn capture_macros_at(k: usize) -> Address {
    Address::new(STATE.capture_macros.as_ptr() as usize).offset(k * ARRAY_MAX * size_of::<Macro1>())
}

/// The capture's group array `k`.
pub fn capture_groups_at(k: usize) -> Address {
    Address::new(STATE.capture_groups.as_ptr() as usize).offset(k * ARRAY_MAX * size_of::<Group1>())
}

/// The capture's ammo array `k` (0 ammo, 1 units).
pub fn capture_ammo_at(k: usize) -> Address {
    Address::new(STATE.capture_ammo.as_ptr() as usize).offset(k * ARRAY_MAX * size_of::<Ammo>())
}

/// The capture's software array.
pub fn capture_software_at() -> Address {
    Address::new(STATE.capture_software.as_ptr() as usize)
}

/// The scripted plan's record writer (C's stack writer, here a state buffer of ui_build's writer's size).
pub fn script_writer() -> Writer {
    assert!(writer_bytes() <= WRITER_BYTES, "uibuild_writer is larger than the script writer's buffer");
    Writer(STATE.script_writer.0.as_ptr().cast())
}

/// Claim `claim` is refused for `slot`: its why (ui_build's uibuild_slot_refusal), None when it is not.
pub fn slot_refusal(claim: u32, slot: u32) -> Option<CText> {
    let mut why: *const c_char = core::ptr::null();
    if slot_refusal_c(claim, slot, &mut why) != 0 { Some(CText::from_c(why)) } else { None }
}

/// ui_build's flush of the open batch for `reason`.
pub fn flush(reason: &'static CStr) {
    flush_c(CText::of(reason));
}

/// ui_build's record writer (C's `uibuild_writer *`).
#[derive(Clone, Copy)]
pub struct Writer(*mut BuildWriter);

impl Writer {
    /// The record is refused: its why is set.
    pub fn failed(self) -> bool {
        !writer_why(self.0).is_null()
    }

    /// Why the record is refused, NULL none.
    pub fn why(self) -> CText {
        writer_why(self.0)
    }

    /// The record is refused for `why`.
    pub fn set_why(self, why: &'static CStr) {
        set_writer_why(self.0, CText::of(why));
    }

    /// A byte.
    pub fn u8(self, value: u32) {
        put_u8(self.0, value);
    }

    /// Two bytes.
    pub fn u16(self, value: u32) {
        put_u16(self.0, value);
    }

    /// Four bytes.
    pub fn u32(self, value: u32) {
        put_u32(self.0, value);
    }

    /// Eight bytes.
    pub fn u64(self, value: u64) {
        put_u64(self.0, value);
    }

    /// The C text at `text` (NULL allowed when `nullable`).
    pub fn text_at(self, text: Address, nullable: bool) {
        put_string(self.0, text, flag(nullable));
    }

    /// The text in `name` (NUL-terminated).
    pub fn name(self, name: &Name, nullable: bool) {
        put_string(self.0, Address::new(name.as_ptr() as usize), flag(nullable));
    }

    /// An array's count as the record carries it (ui_build's uibuild_count: refuses one too large).
    pub fn count(self, value: u64) -> u32 {
        put_count(value, self.0)
    }

    /// An ammo list (ui_build's uibuild_ammo_out).
    pub fn ammo(self, at: Address, count: u32) {
        put_ammo(self.0, at, count);
    }

    /// A component by runtime ID.
    pub fn component(self, id: u64, optional: bool) {
        put_component(self.0, id, flag(optional));
    }

    /// The bytes written (C's w->n).
    pub fn written(self) -> usize {
        writer_length(self.0) as usize
    }

    /// The texts in the batch's string pool (C's w->strings).
    pub fn pooled(self) -> usize {
        writer_strings(self.0) as usize
    }

    /// The record's bytes (C's w->b).
    pub fn bytes_at(self) -> Address {
        writer_at(self.0)
    }

    /// The bytes from `n` on are taken back.
    pub fn take_back(self, n: usize) {
        writer_rewind(self.0, n as u32);
    }

    /// The bytes from `n` on and the refusal are taken back.
    pub fn take_back_refusal(self, n: usize) {
        writer_clear(self.0, n as u32);
    }

    /// A new record.
    pub fn start(self) {
        writer_start(self.0);
    }

    /// The record into the open batch as claim `claim`'s call: >0 in, 0 refused, <0 full.
    pub fn append(self, claim: u32) -> c_int {
        append_c(claim, self.0)
    }
}

/// ui_build's record reader (C's `uibuild_reader *`).
#[derive(Clone, Copy)]
pub struct Reader(*mut BuildReader);

impl Reader {
    /// The record stopped: its why is set.
    pub fn failed(self) -> bool {
        !reader_why(self.0).is_null()
    }

    /// The record stops for `why`.
    pub fn set_why(self, why: &'static CStr) {
        set_reader_why(self.0, CText::of(why));
    }

    /// The run (true) or the check pass.
    pub fn run(self) -> bool {
        reader_run(self.0) != 0
    }

    /// A byte.
    pub fn g8(self) -> u32 {
        get_u8(self.0)
    }

    /// Two bytes.
    pub fn g16(self) -> u32 {
        get_u16(self.0)
    }

    /// Four bytes.
    pub fn g32(self) -> u32 {
        get_u32(self.0)
    }

    /// Eight bytes.
    pub fn g64(self) -> u64 {
        get_u64(self.0)
    }

    /// A text (the batch's), NULL when `nullable` and none.
    pub fn text(self, nullable: bool) -> CText {
        get_string(self.0, flag(nullable))
    }

    /// A text as the pointer X4's records hold.
    pub fn text_at(self, nullable: bool) -> Address {
        Address::new(self.text(nullable).as_ptr() as usize)
    }

    /// An ammo list from the batch arena: its array and count.
    pub fn ammo(self) -> (Address, u32) {
        let mut count = 0u32;
        let at = get_ammo(self.0, &mut count);
        (at, count)
    }
}

x4::c_api! {
    module "presentation/ui/menus/ui_construct" prefix x4ucon;
    state {
        uicons_fn: Functions = STATE.functions;
    }
    functions {
        fn uicons_std_string(at: *const u8, out: *mut c_char, length: *mut c_uint) -> c_int = {
            let mut name: Name = [0; _];
            let read = names_read::std_string(Address::new(at as usize), &mut name);
            if read.written != 0 {
                slice_mut(out.cast::<u8>(), read.written).copy_from_slice(&name[..read.written]);
            }
            match read.length {
                Some(n) => {
                    put(length, n as c_uint);
                    1
                }
                None => 0,
            }
        };
        fn uicons_name_hash(name: *const c_char, length: c_uint) -> u64 =
            names_read::name_hash(refer_slice(name.cast::<u8>(), length as usize));
        fn uicons_connection(macro_at: *mut c_void, name: *const c_char, length: c_uint) -> *mut c_void = {
            let name = if length == 0 { &[][..] } else { refer_slice(name.cast::<u8>(), length as usize) };
            names_read::find_connection(Address::new(macro_at as usize), name).value() as *mut c_void
        };
        fn uicons_entries(sequence: *mut c_void, count: *mut usize) -> *mut *mut c_void = {
            let (begin, n) = sequences_read::entries(Address::new(sequence as usize));
            put(count, n);
            begin.value() as *mut *mut c_void
        };
        fn uicons_index_of(entries: *mut *mut c_void, count: usize, entry: *mut c_void) -> c_uint =
            sequences_read::index_of(Address::new(entries as usize), count, Address::new(entry as usize));
        fn uicons_is(object: *mut c_void, slot: c_uint, kind: c_uint) -> c_int =
            flag(sequences_read::is(Address::new(object as usize), Slot(slot), kind));
        fn uicons_planned(container: *mut c_void) -> *mut c_void =
            sequences_read::planned(Address::new(container as usize)).value() as *mut c_void;
        fn uicons_fingerprint(sequence: *mut c_void) -> u64 =
            sequences_read::fingerprint(Address::new(sequence as usize));
        fn uicons_plan_out(w: *mut BuildWriter, container: u64, holomap: u64) =
            plan_encode::plan_write(Writer(w), container, holomap);
        fn uicons_gplan(r: *mut BuildReader) -> c_int = flag(plan_decode::plan_read(Reader(r)));
        fn uicons_rx_base() -> u64 = plan_decode::base();
        fn uicons_apply(slot: c_uint, container: u64, skip: *mut *const c_char, ran: *mut c_int) -> u64 = {
            let _ = slot;
            let (value, done, why) = plan_apply::apply(container);
            if let Some(why) = why {
                put(skip, why.as_ptr());
            }
            put(ran, flag(done));
            value
        };
        fn uicons_script_plan(container: u64, spec: *const c_char, why: *mut *const c_char) -> c_int =
            match script_encode::script_plan(container, CText::from_c(spec)) {
                Ok(()) => 1,
                Err(reason) => {
                    put(why, reason.as_ptr());
                    0
                }
            };
        fn uicons_cid_ui(enter: c_int) = ids_restore::ui_move(enter != 0);
        fn uicons_cid_probe(on: c_int) = ids_restore::probe(on != 0);
        fn uicons_pins() -> c_int = flag(pins_verify::pins());
        fn uicons_bind_image() = functions_arm::bind();
        fn uicons_reset() = functions_arm::reset();
    }
    lua {
        lua_runtime_ids_probe = lua_export::runtime_ids_probe;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn ui_thread() -> u32 = "(uint32_t)ui_thread";
        fn image_base() -> Address = "pnat_base";
        fn ready() -> c_int = "uicons_ready";
        fn ids_on() -> c_int = "uicons_cid_on";
        fn build_armed() -> c_int = "uibuild_armed";
        fn factions() -> c_int = "uibuild_factions";
        fn replay_stopped() -> c_int = "(int)(uirep_stopped != 0)";
        fn families() -> u32 = "(uint32_t)uirep_families";
        fn capture_now() -> c_int = "uirep_capture_now()";
        fn probe_frame() -> c_long = "InterlockedCompareExchange(&rid_probe_frame, 0, 0)";
        fn exchange_probe_frame(on: c_long) -> c_long = "InterlockedExchange(&rid_probe_frame, on)";
        fn codes_probe(on: c_long) = "uicode_probe(on)";
        fn needs_probe(on: c_long) = "ul_need_probe(on)";
        fn capture_slot() -> u32 = "(uint32_t)pstk_capture_slot";
        fn component_of(runtime: u64) -> Address = "(unsigned char *)uirep_component(runtime)";
        fn owner_of(object: Address) -> Address = "(unsigned char *)uitrade_owner(object)";
        fn player_faction() -> Address = "(unsigned char *)*uitrade_player_faction()";
        fn slot_faction(slot: u32) -> Address = "(unsigned char *)uitrade_slot_faction(slot)";
        fn fnv_c(data: *const u8, n: usize, hash: u64) -> u64 = "pstk_fnv(data, n, hash)";
        fn plot_ready() -> c_int = "(int)(uibuild_fn.plot_size && uibuild_fn.plot_center)";
        fn plot_read_c(out: *mut u32, container: u64) = "(void)(uibuild_fn.plot_size(out, container), uibuild_fn.plot_center(out + 3, container))";
        fn claim_count() -> u32 = "(uint32_t)UIBUILD_CLAIMS";
        fn claim_is_plan(claim: u32) -> c_int = "!strcmp(uibuild_claims[claim].name, UIBUILD_PLAN_CLAIM)";
        fn slot_refusal_c(claim: u32, slot: u32, why: *mut *const c_char) -> c_int = "uibuild_slot_refusal(&uibuild_claims[claim], slot, 0, why)";
        fn note(claim: u32, why: CText) = "uibuild_note(uibuild_claims[claim].name, why)";
        fn open_records() -> u32 = "(uint32_t)uibuild_open_records";
        fn flush_c(reason: CText) = "(void)uibuild_flush(reason)";
        fn count_build_captured() = "(void)InterlockedIncrement64(&uibuild_captured)";
        fn count_captured() = "(void)InterlockedIncrement64(&uicons_captured)";
        fn count_ran() = "(void)InterlockedIncrement64(&uicons_ran)";
        fn count_valid() = "(void)InterlockedIncrement64(&uicons_valid)";
        fn add_ids_rewound(n: u64) = "(void)InterlockedExchangeAdd64(&uicons_cid_rewound, (LONG64)n)";
        fn count_ids_rewind() = "(void)InterlockedIncrement64(&uicons_cid_rewinds)";
        fn counters_clear() = "(void)(uicons_captured = uicons_refused = uicons_ran = uicons_valid = uicons_skipped = 0)";
        fn set_last_why(why: CText) = "(void)(uicons_last_why = why)";
        fn ids_counters_clear() = "(void)(uicons_cid_rewound = uicons_cid_rewinds = 0)";
        fn pin_count() -> u32 = "(uint32_t)UICONS_PINS";
        fn pin_holds(i: u32) -> c_int = "hash_ok(X4P(uicons_pin_table[i].rva), uicons_pin_table[i].size, uicons_pin_table[i].sha)";
        fn pin_rva(i: u32) -> u32 = "uicons_pin_table[i].rva";
        fn set_pin_failed(rva: u32) = "(void)(pin_failed_rva = rva)";
        fn parse_unsigned(text: Address) -> u32 = "(uint32_t)strtoul((const char *)text, NULL, 10)";
        fn parse_float(text: Address) -> f32 = "strtof((const char *)text, NULL)";
        fn writer_bytes() -> usize = "sizeof(uibuild_writer)";
        fn writer_start(w: *mut BuildWriter) = "uibuild_writer_start(w)";
        fn writer_why(w: *mut BuildWriter) -> CText = "w->why";
        fn set_writer_why(w: *mut BuildWriter, why: CText) = "(void)(w->why = why)";
        fn writer_length(w: *mut BuildWriter) -> u32 = "(uint32_t)w->n";
        fn writer_strings(w: *mut BuildWriter) -> u32 = "(uint32_t)w->strings";
        fn writer_at(w: *mut BuildWriter) -> Address = "w->b";
        fn writer_rewind(w: *mut BuildWriter, n: u32) = "(void)(w->n = n)";
        fn writer_clear(w: *mut BuildWriter, n: u32) = "(void)(w->why = NULL, w->n = n)";
        fn put_u8(w: *mut BuildWriter, value: u32) = "uibuild_u8(w, value)";
        fn put_u16(w: *mut BuildWriter, value: u32) = "uibuild_u16(w, value)";
        fn put_u32(w: *mut BuildWriter, value: u32) = "uibuild_u32(w, value)";
        fn put_u64(w: *mut BuildWriter, value: u64) = "uibuild_u64(w, value)";
        fn put_string(w: *mut BuildWriter, text: Address, nullable: c_int) = "uibuild_string(w, (const char *)text, nullable)";
        fn put_count(value: u64, w: *mut BuildWriter) -> u32 = "uibuild_count(value, w)";
        fn put_ammo(w: *mut BuildWriter, at: Address, n: u32) = "uibuild_ammo_out(w, (const uibuild_ammo *)(void *)at, n)";
        fn put_component(w: *mut BuildWriter, id: u64, optional: c_int) = "uibuild_component(w, id, optional)";
        fn append_c(claim: u32, w: *mut BuildWriter) -> c_int = "uibuild_append('N', claim, 0, w->b, w->n, w)";
        fn reader_why(r: *mut BuildReader) -> CText = "r->why";
        fn set_reader_why(r: *mut BuildReader, why: CText) = "(void)(r->why = why)";
        fn reader_run(r: *mut BuildReader) -> c_int = "r->run";
        fn get_u8(r: *mut BuildReader) -> u32 = "uibuild_g8(r)";
        fn get_u16(r: *mut BuildReader) -> u32 = "uibuild_g16(r)";
        fn get_u32(r: *mut BuildReader) -> u32 = "uibuild_g32(r)";
        fn get_u64(r: *mut BuildReader) -> u64 = "uibuild_g64(r)";
        fn get_string(r: *mut BuildReader, nullable: c_int) -> CText = "uibuild_gstring(r, nullable)";
        fn get_ammo(r: *mut BuildReader, count: *mut u32) -> Address = "(unsigned char *)uibuild_gammo(r, count)";
    }
    constants {
        UICONS_PLAN_VERSION = PLAN_VERSION;
        UICONS_ENTRIES_MAX = ENTRIES_MAX;
        UICONS_NONE = NONE;
        UICONS_BASE_NONE = BASE_NONE;
        UICONS_FNV = FNV_BASIS;
        UICONS_F_FIXED = F_FIXED;
        UICONS_F_FLAG = F_FLAG;
        UICONS_F_BOOKMARK = F_BOOKMARK;
        UICONS_F_LOADOUT = F_LOADOUT;
        UIBUILD_STRING_MAX = STRING_MAX;
        UIBUILD_ARRAY_MAX = ARRAY_MAX;
        UIREP_FAMILY_BUILD = FAMILY_BUILD;
        UICONS_ENTRY_SIZE = ENTRY_BYTES;
        UICONS_SEQUENCE_SIZE = SEQUENCE_BYTES;
        UICONS_BUILD_TASK_SIZE = TASK_BYTES;
        UICONS_HOLOMAP_OF = FACT_HOLOMAP_OF;
        UICONS_BEHAVIOR = FACT_BEHAVIOR;
        UICONS_BEHAVIOR_KIND = FACT_BEHAVIOR_KIND;
        UICONS_BEHAVIOR_SEQUENCE = FACT_BEHAVIOR_SEQUENCE;
        UICONS_MACRO_LOOKUP = FACT_MACRO_LOOKUP;
        UICONS_MACRO_DB = FACT_MACRO_DB;
        UICONS_MACRO_NAME = FACT_MACRO_NAME;
        UICONS_MACRO_DEF = FACT_MACRO_DEF;
        UICONS_DEF_CONNECTIONS = FACT_DEF_CONNECTIONS;
        UICONS_CONNECTION_SIZE = FACT_CONNECTION_SIZE;
        UICONS_CONNECTION_HASH = FACT_CONNECTION_HASH;
        UICONS_CONNECTION_NAME = FACT_CONNECTION_NAME;
        UICONS_E_ID = FACT_E_ID;
        UICONS_E_MACRO = FACT_E_MACRO;
        UICONS_E_CONNECTION = FACT_E_CONNECTION;
        UICONS_E_PRED = FACT_E_PRED;
        UICONS_E_PRED_CONNECTION = FACT_E_PRED_CONNECTION;
        UICONS_E_TRANSFORM = FACT_E_TRANSFORM;
        UICONS_E_UPGRADE = FACT_E_UPGRADE;
        UICONS_E_FIXED = FACT_E_FIXED;
        UICONS_E_FLAG = FACT_E_FLAG;
        UICONS_E_BOOKMARK = FACT_E_BOOKMARK;
        UICONS_PLANNED_SLOT = FACT_PLANNED_SLOT;
        UICONS_IS_CLASS_SLOT = FACT_IS_CLASS_SLOT;
        UICONS_IS_DERIVED_SLOT = FACT_IS_DERIVED_SLOT;
        UICONS_CLASS_CONTAINER = FACT_CLASS_CONTAINER;
        UICONS_CLASS_BUILD_PARENT = FACT_CLASS_BUILD_PARENT;
        UICONS_PARENT = FACT_PARENT;
        UICONS_REFS = FACT_REFS;
        UICONS_BUILD_CONTEXT = FACT_BUILD_CONTEXT;
        UICONS_ALLOCATE = FACT_ALLOCATE;
        UICONS_BUILD_TASK = FACT_BUILD_TASK;
        UICONS_UPGRADE_EMPTY = FACT_UPGRADE_EMPTY;
        UICONS_UPGRADE_INIT = FACT_UPGRADE_INIT;
        UICONS_UPGRADE_FREE = FACT_UPGRADE_FREE;
        UICONS_UPGRADE_FROM = FACT_UPGRADE_FROM;
        UICONS_LOADOUT = FACT_LOADOUT;
        UICONS_LOADOUT_COUNTS = FACT_LOADOUT_COUNTS;
        UICONS_STATION_VTABLE = FACT_STATION_VTABLE;
        UICONS_PLANNED_FN = FACT_PLANNED_FN;
        UICONS_OWNER_SLOT = FACT_OWNER_SLOT;
        UICONS_OWNER_FN = FACT_OWNER_FN;
        UICONS_CID_COUNTER = FACT_CID_COUNTER;
        UICONS_CID_LOCK = FACT_CID_LOCK;
    }
    layouts {
        type uicons_fns = Functions {
            holomap: holomap, macro: find_macro, counts: counts, loadout: loadout, upgrade_empty: upgrade_empty,
            upgrade_init: upgrade_init, upgrade_free: upgrade_free, upgrade_from: upgrade_from,
            build_context: build_context, allocate: allocate, build_task: build_task,
        };
        type uicons_macro1 = Macro1 { macro: macro_name, type: kind, slot: slot, optional: optional };
        type uicons_group1 = Group1 { macro: macro_name, path: path, group: group, count: count, optional: optional };
        type uibuild_ammo = Ammo { macro: macro_name, amount: amount, optional: optional };
    }
    c_includes {
        // Kept C part: X4's ID counter and its lock as C pointers (ui_build's receipt and the tests).
        "presentation/ui/menus/ui_construct/c_kept.h";
    }
    opaque {
        type uibuild_writer = BuildWriter;
        type uibuild_reader = BuildReader;
    }
}

/// UICONS_HOLOMAP_OF as the facts have it.
const FACT_HOLOMAP_OF: u32 = holo_map::proposed::function::HOLOMAP_FROM_ID.rva;
/// UICONS_BEHAVIOR.
const FACT_BEHAVIOR: usize = holo_map::HOLOMAP_BEHAVIOR;
/// UICONS_BEHAVIOR_KIND.
const FACT_BEHAVIOR_KIND: u32 = map_behavior::proposed::slot::IS_KIND.0;
/// UICONS_BEHAVIOR_SEQUENCE.
const FACT_BEHAVIOR_SEQUENCE: usize = construction_map_behavior::SEQUENCE;
/// UICONS_MACRO_LOOKUP.
const FACT_MACRO_LOOKUP: u32 = macro_db::proposed::function::FIND.rva;
/// UICONS_MACRO_DB.
const FACT_MACRO_DB: u32 = macro_db::global::INSTANCE.rva;
/// UICONS_MACRO_NAME.
const FACT_MACRO_NAME: usize = r#macro::NAME;
/// UICONS_MACRO_DEF.
const FACT_MACRO_DEF: usize = r#macro::DEFINITION;
/// UICONS_DEF_CONNECTIONS.
const FACT_DEF_CONNECTIONS: usize = component_definition::proposed::CONNECTIONS;
/// UICONS_CONNECTION_SIZE.
const FACT_CONNECTION_SIZE: u32 = connection::proposed::SIZE;
/// UICONS_CONNECTION_HASH.
const FACT_CONNECTION_HASH: usize = connection::ID;
/// UICONS_CONNECTION_NAME.
const FACT_CONNECTION_NAME: usize = connection::NAME;
/// UICONS_E_ID.
const FACT_E_ID: usize = construction_entry::proposed::ID;
/// UICONS_E_MACRO.
const FACT_E_MACRO: usize = construction_entry::proposed::MACRO;
/// UICONS_E_CONNECTION.
const FACT_E_CONNECTION: usize = construction_entry::proposed::CONNECTION;
/// UICONS_E_PRED.
const FACT_E_PRED: usize = construction_entry::proposed::PREDECESSOR;
/// UICONS_E_PRED_CONNECTION.
const FACT_E_PRED_CONNECTION: usize = construction_entry::proposed::PREDECESSOR_CONNECTION;
/// UICONS_E_TRANSFORM.
const FACT_E_TRANSFORM: usize = construction_entry::proposed::TRANSFORM;
/// UICONS_E_UPGRADE.
const FACT_E_UPGRADE: usize = construction_entry::proposed::UPGRADE_PLAN;
/// UICONS_E_FIXED.
const FACT_E_FIXED: usize = construction_entry::proposed::FIXED;
/// UICONS_E_FLAG.
const FACT_E_FLAG: usize = construction_entry::proposed::FLAG;
/// UICONS_E_BOOKMARK.
const FACT_E_BOOKMARK: usize = construction_entry::proposed::BOOKMARK;
/// UICONS_PLANNED_SLOT.
const FACT_PLANNED_SLOT: u32 = container::slot::PLANNED_SEQUENCE.0;
/// UICONS_IS_CLASS_SLOT (the exact class test).
const FACT_IS_CLASS_SLOT: u32 = component::slot::IS_REAL_CLASS.0;
/// UICONS_IS_DERIVED_SLOT (the class-or-derived test).
const FACT_IS_DERIVED_SLOT: u32 = component::slot::IS_CLASS.0;
/// UICONS_CLASS_CONTAINER.
const FACT_CLASS_CONTAINER: u32 = container::proposed::CLASS_CONTAINER;
/// UICONS_CLASS_BUILD_PARENT.
const FACT_CLASS_BUILD_PARENT: u32 = build_parent::proposed::CLASS_BUILD_PARENT;
/// UICONS_PARENT.
const FACT_PARENT: usize = component::PARENT.offset;
/// UICONS_REFS.
const FACT_REFS: usize = x_lib_object::proposed::XLIB_REFERENCE_COUNT;
/// UICONS_BUILD_CONTEXT.
const FACT_BUILD_CONTEXT: u32 = container::proposed::function::BUILD_CONTEXT.rva;
/// UICONS_ALLOCATE.
const FACT_ALLOCATE: u32 = memory::function::ALLOCATE.rva;
/// UICONS_BUILD_TASK.
const FACT_BUILD_TASK: u32 = build_task::proposed::function::CONSTRUCT_3AA1D0.rva;
/// UICONS_UPGRADE_EMPTY.
const FACT_UPGRADE_EMPTY: u32 = upgrade_plan::proposed::rva::IS_EMPTY;
/// UICONS_UPGRADE_INIT.
const FACT_UPGRADE_INIT: u32 = upgrade_plan::proposed::rva::INIT;
/// UICONS_UPGRADE_FREE.
const FACT_UPGRADE_FREE: u32 = upgrade_plan::proposed::function::FREE.rva;
/// UICONS_UPGRADE_FROM.
const FACT_UPGRADE_FROM: u32 = upgrade_plan::proposed::function::FROM_LOADOUT.rva;
/// UICONS_LOADOUT.
const FACT_LOADOUT: u32 = lua::proposed::function::GET_CONSTRUCTION_MAP_ITEM_LOADOUT2.rva;
/// UICONS_LOADOUT_COUNTS.
const FACT_LOADOUT_COUNTS: u32 = lua::proposed::function::GET_CONSTRUCTION_MAP_ITEM_LOADOUT_COUNTS2.rva;
/// UICONS_STATION_VTABLE.
const FACT_STATION_VTABLE: u32 = station::global::VTABLE.rva;
/// UICONS_PLANNED_FN.
const FACT_PLANNED_FN: u32 = container::proposed::function::PLANNED_SEQUENCE.rva;
/// UICONS_OWNER_SLOT.
const FACT_OWNER_SLOT: u32 = component::slot::OWNER.0;
/// UICONS_OWNER_FN.
const FACT_OWNER_FN: u32 = object::proposed::pin::GET_TRUE_OWNER.rva;
/// UICONS_CID_COUNTER.
const FACT_CID_COUNTER: u32 = construction_plan::global::ENTRY_ID_COUNTER.rva;
/// UICONS_CID_LOCK.
const FACT_CID_LOCK: u32 = construction_plan::global::ENTRY_ID_LOCK.rva;
