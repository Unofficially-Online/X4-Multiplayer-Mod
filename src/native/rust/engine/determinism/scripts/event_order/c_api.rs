//! Delivery, arming and status in the gate's C unit. The C tests and neighbours share every variable,
//! including the volatile counters and callbacks, with the Rust implementation.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::{c_char, c_int, c_uint};

use x4::c::{CVar, Opaque, Volatile, flag, refer, row};
use x4::data::{event_source, event_system, ui_element};
use x4::{Address, CText, Cell, tls};

use super::types::{
    CAPACITY, CREATED, Entry, Mark, NONE, ROW_TICKS_MAX, ROWS, RUNTIME, Row, Run, SAVED, STRIDE,
};
use super::{deliveries_apply, entry_install, lua_export, rows_record, runs_order, status_write, x4_needs};

/// Capacity of each array sharing the native batch's index space.
const EVENT_ORDER_CAPACITY: usize = CAPACITY;
/// Size of the published census ring.
const EVENT_ORDER_ROWS: usize = ROWS;
/// The identity registry's created class.
pub const KEY_CREATED: u32 = 1;
/// Initial class passed to the registry.
pub const KEY_NONE: u32 = 2;

/// The C arrays live for the life of the module. Mutate their elements through cells in place.
fn table<T: Copy, const N: usize>(var: &'static CVar<[T; N]>) -> &'static Cell<[T; N]> {
    refer(var.as_ptr().cast::<Cell<[T; N]>>()).expect("event order table")
}

/// Consecutive sources, subsequently sorted for one pass.
pub fn runs() -> &'static Cell<[Run; CAPACITY]> {
    table(&run_table)
}

/// The original slot values in their original order.
pub fn entries() -> &'static Cell<[Entry; CAPACITY]> {
    table(&entry_table)
}

/// One mark per batch slot, including any not yet delivered.
pub fn marks() -> &'static Cell<[Mark; CAPACITY]> {
    table(&mark_table)
}

/// The native ring, read only below its published cursor.
pub fn ring() -> &'static Cell<[Row; ROWS]> {
    table(&row_table)
}

/// Invalidate a slot without disturbing its previous due time or batch end.
pub fn clear_mark(index: usize) {
    marks().with_mut(|marks| marks[index].event = 0);
}

/// The saved word that receives the new displacement.
pub fn patch_address() -> Address {
    Address::new(patched_word.as_ptr() as usize)
}

/// Update the native unsigned counters with C's wraparound.
pub fn add(counter: &CVar<u64>, value: u64) {
    counter.set(counter.get().wrapping_add(value));
}

/// Refusal must not touch the caller's output buffer.
fn entry(index: u64, out: *mut c_char, capacity: usize) -> c_int {
    let Some(evicted) = status_write::evicted(index) else {
        return 0;
    };
    row(out, capacity, |r| status_write::entry(r, index, evicted))
}

x4::c_api! {
    module "determinism/scripts/event_order" prefix x4eorder;
    functions {
        fn event_order_time_key(bits: u64) -> u64 = runs_order::time_key(bits);
        fn event_order_tls() -> Opaque = Opaque::of_value(tls::x4_block().value());
        fn event_order_deliver_with(native: Option<extern "C" fn(Opaque, Opaque, f64)>, batch: Address,
                                    count_slot: *const Volatile<u64>, source: Opaque,
                                    event: Opaque, time: f64) =
            deliveries_apply::deliver_with(native, batch, Address::new(count_slot as usize),
                source, event, time);
        #[hook] fn event_order_deliver(source: Opaque, event: Opaque, time: f64) =
            deliveries_apply::deliver(source, event, time);
        fn event_order_swap(expected: u64, value: u64) -> c_int = flag(entry_install::swap(expected, value));
        fn event_order_restore() = entry_install::restore();
        fn event_order_pins() -> c_int = flag(x4_needs::pins());
        fn event_order_arm() -> c_int = flag(entry_install::arm());
        fn event_order_rows_arm_from(ticks: c_uint, from: u64) -> c_int = flag(rows_record::arm(ticks, from));
        fn event_order_rows_arm(ticks: c_uint) -> c_int = flag(rows_record::arm(ticks, 0));
        fn event_order_rows_ring() -> c_int = flag(rows_record::arm_ring());
        fn event_order_row(index: u64, out: *mut c_char, capacity: usize) -> c_int =
            entry(index, out, capacity);
        fn event_order_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::status);
    }
    lua {
        lua_event_order = lua_export::arm;
        lua_event_order_status = lua_export::status;
        lua_event_rows = lua_export::rows;
        lua_event_order_row = lua_export::entry;
    }
    imports {
        fn view_runs() -> u64 = "event_order_view_runs";
        fn add_view_runs(delta: u64) = "event_order_view_runs += delta";
        fn view_entries() -> u64 = "event_order_view_entries";
        fn add_view_entries(delta: u64) = "event_order_view_entries += delta";
        fn armed() -> c_int = "event_order_armed";
        fn publish_armed() = "InterlockedExchange(&event_order_armed, 1)";
        fn read_switch() = "event_order_read_switch()";
        fn rows_armed() -> c_int = "event_order_rows_armed";
        fn publish_rows() = "InterlockedExchange(&event_order_rows_armed, 1)";
        fn cursor() -> i64 = "event_order_row_cursor";
        fn publish_cursor(value: i64) = "InterlockedExchange64(&event_order_row_cursor, value)";
        fn published_cursor() -> i64 = "InterlockedCompareExchange64(&event_order_row_cursor, 0, 0)";
        fn failures() -> i64 = "event_order_failures";
        fn failure() = "InterlockedIncrement64(&event_order_failures)";
        fn stage() -> CText = "event_order_stage";
        fn set_stage(value: CText) = "event_order_stage = value";
        fn scope_enter() -> Address = "(unsigned char *)(void *)event_order_scope_enter";
        fn scope_leave() -> Address = "(unsigned char *)(void *)event_order_scope_leave";
        fn scope_forward() -> Address = "(unsigned char *)(void *)event_order_scope_forward";
        fn scope_after() -> Address = "(unsigned char *)(void *)event_order_scope_after";
        fn catch_up() -> Address = "(unsigned char *)(void *)event_order_catch_up";
        fn word_begin() -> Address = "(unsigned char *)(void *)event_order_word.begin";
        fn word_end() -> Address = "(unsigned char *)(void *)event_order_word.end";
        fn identity_installed() -> c_int = "world_identity_installed";
        fn world_key(runtime: u64, klass: *mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn rng_deliver(native: Option<extern "C" fn(Opaque, Opaque, f64)>, source: Opaque,
                       event: Opaque, due: f64) =
            "event_rng_deliver(native, source, event, due)";
    }
    c_vars {
        run_table: [Run; EVENT_ORDER_CAPACITY] = "event_order_runs";
        entry_table: [Entry; EVENT_ORDER_CAPACITY] = "event_order_entries";
        mark_table: [Mark; EVENT_ORDER_CAPACITY] = "event_order_marks";
        row_table: [Row; EVENT_ORDER_ROWS] = "event_order_ring";
        installed: c_int = "event_order_installed";
        restored: c_int = "event_order_restored";
        original_word: u64 = "event_order_original_word";
        patched_word: u64 = "event_order_patched_word";
        next: u64 = "event_order_next";
        now_source: Address = "event_order_now_source";
        now_event: Address = "event_order_now_event";
        marked: u64 = "event_order_marked";
        calls: u64 = "event_order_calls";
        passes: u64 = "event_order_passes";
        boot_passes: u64 = "event_order_boot_passes";
        total: u64 = "event_order_total";
        run_total: u64 = "event_order_run_total";
        local: u64 = "event_order_local";
        ties: u64 = "event_order_ties";
        local_ties: u64 = "event_order_local_ties";
        collisions: u64 = "event_order_collisions";
        moved: u64 = "event_order_moved";
        created: u64 = "event_order_created";
        saturated: u64 = "event_order_saturated";
        hash: u64 = "event_order_hash";
        last_count: c_uint = "event_order_last_count";
        last_runs: c_uint = "event_order_last_runs";
        rows_ticks: c_uint = "event_order_rows_ticks";
        rows_from: u64 = "event_order_rows_from";
        row_faults: u64 = "event_order_row_faults";
        by_source: c_uint = "event_order_by_source";
        split: u64 = "event_order_split";
    }
    constants {
        EVENT_ORDER_STRIDE = STRIDE;
        EVENT_ORDER_CAPACITY = CAPACITY;
        EVENT_ORDER_SITE = event_system::site::PROCESS_DUE_EVENTS_DELIVER_WORD.rva;
        EVENT_ORDER_RETURN = event_system::PROCESS_DUE_EVENTS_DELIVER_RETURN;
        EVENT_ORDER_DELIVER = event_source::function::DELIVER_EVENT.rva;
        EVENT_ORDER_BATCH = event_system::global::DUE_EVENT_BATCH.rva;
        EVENT_ORDER_COUNT = event_system::global::DUE_EVENT_BATCH_COUNT.rva;
        EVENT_ORDER_THUNK = x4_needs::DELIVERY_OFFSET;
        EVENT_ORDER_NATIVE_WORD = x4_needs::NATIVE_WORD;
        EVENT_ORDER_VIEW_LOCAL = ui_element::global::VTABLE.rva;
        EVENT_ORDER_ROWS = ROWS;
        EVENT_ORDER_ROW_TICKS_MAX = ROW_TICKS_MAX;
        EVENT_ORDER_SAVED = SAVED;
        EVENT_ORDER_RUNTIME = RUNTIME;
        EVENT_ORDER_NONE = NONE;
        EVENT_ORDER_CREATED = CREATED;
        WORLD_KEY_CREATED = KEY_CREATED;
        WORLD_KEY_NONE = KEY_NONE;
    }
    layouts {
        type event_order_run = Run {
            time: time, id: id, source: source, first: first, length: length, klass: klass, type: kind
        };
        type event_order_entry = Entry { source: source, event: event, time: time };
        type event_order_mark = Mark { event: event, time: time, end: end };
        type event_order_row_t = Row {
            id: id, due: due, now: now, pass: pass, slot: slot, tick: tick, source_type: source_type,
            event_type: event_type, phase: phase, klass: klass
        };
    }
    c_includes {
        "determinism/scripts/event_order/c_shared_hooks.h";
    }
}
