//! What the C unit sees of anim clock while C code still reads it (tools/dev/rust_shell.py): the state under its C
//! names (the kept C parts count, arm, install and write the hold rows; tests set the seams and read the counters),
//! the rules the kept advance and catch-up ask, the rows, and the neighbours: anim_listeners (the local context),
//! view_points (the presentation scope), render_rng (the slot), render_shots (the registry), world_identity.
use core::ffi::c_void;
use core::ptr;

use crate::win_ffi::c_long;
use x4::c::{SRWLOCK, Volatile, c_char, c_int, c_uint, put, refer, row};
use x4::{CText, Row};

use super::definition_keep::{self, Entry, store};
use super::state::STATE;
use super::types::{
    DEF_TYPES, DEFINITIONS, DOCK_VT, Definition, HOLD_RING, HoldRow, LISTENER_STATE_SLOT, PRODUCTION_VT,
    SEQ_CACHED_TIME, SEQ_OWNER, SEQ_SLOT6, STATE_TRANSITIONS, TRANSITION, TRANSITION_EVENTS,
    TRANSITION_TRIGGERS, TRIGGER_EVENT, UNIT_DEFINITION, UNIT_NEXT, UNIT_WAIT_BEGIN, UNIT_WAIT_END, WEAPONS,
};
use super::{context_find, hold_rules, lua_export, status_write};

/// A test's context (C: animc_local_test).
pub type LocalTest = extern "C" fn() -> c_uint;
/// A test's registry (C: animc_owner_test).
pub type OwnerTest = extern "C" fn(u64) -> *mut u8;

/// The object of a live runtime ID (render_shots' rshot_live); 0 none.
pub fn registry_live(id: u64) -> usize {
    registry_live_c(id)
}

/// anim_listeners' local context (render, camera, cache build), 0 none.
pub fn listeners_context() -> u32 {
    listeners_context_c()
}

/// The frame thread's ID (C's ui_thread).
pub fn ui_thread() -> u32 {
    ui_thread_c()
}

/// A presentation scope is open (pres_open, interlocked).
pub fn presentation_open() -> c_long {
    presentation_open_c()
}

/// The render pass runs in its slot (render_rng_in_slot, interlocked).
pub fn render_in_slot() -> c_long {
    render_in_slot_c()
}

/// The render pass inside a presentation scope (VIEW_UI_PRESENT).
pub fn view_present() -> u32 {
    view_present_c()
}

/// The portable key of a runtime ID and its class (world_identity_key).
pub fn world_identity_key(runtime: u64, key_class: &mut u32) -> u64 {
    world_identity_key_c(runtime, key_class)
}

/// The class of no key (WORLD_KEY_NONE).
pub fn world_key_none() -> u32 {
    world_key_none_c()
}

/// The kept C arm (animc_arm: pins, the hold lock and ring, the stubs and the patches).
pub fn arm(rule: c_int) -> bool {
    arm_c(rule) != 0
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// srow_done of the ANIM_CLOCK row in `out` with the status answer: the length to push.
pub fn status_done(out: &mut [u8], answer: c_int) -> c_int {
    srow_done_c(c"anim_clock_status".as_ptr(), out.as_mut_ptr().cast(), out.len(), answer)
}

/// C's entry lookup: the kept entry, `spare` filled with the reading when the table is full, or NULL.
fn entry_c(unit: *const c_void, spare: *mut Definition) -> *mut Definition {
    match definition_keep::entry(unit as usize) {
        None => ptr::null_mut(),
        Some(Entry::Kept(kept)) => ptr::from_ref(kept).cast_mut(),
        Some(Entry::Spare(reading)) => {
            if let Some(out) = refer(spare.cast_const()) {
                store(out, &reading);
            }
            spare
        }
    }
}

/// C's hold rule: the answer, and the kept definition (or NULL) into `held` when C asks for it.
fn local_hold_c(unit: *mut c_void, function: u64, held: *mut *mut Definition) -> c_int {
    let mut kept = None;
    let why = hold_rules::local_hold(unit as usize, function, &mut kept);
    if !held.is_null() {
        put(held, kept.map_or(ptr::null_mut(), |definition| ptr::from_ref(definition).cast_mut()));
    }
    why
}

/// A row text into C's buffer.
fn row_text_c(out: *mut c_char, capacity: usize, text: impl FnOnce(&mut Row) -> c_int) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    text(&mut row)
}

x4::c_api! {
    module "presentation/render/anim_clock" prefix x4animc;
    state {
        animc_installed: c_int = STATE.installed;
        animc_why: CText = STATE.why;
        animc_check_why: CText = STATE.check_why;
        animc_calls: Volatile<i64> = STATE.calls;
        animc_earlier: Volatile<i64> = STATE.earlier;
        animc_later: Volatile<i64> = STATE.later;
        animc_same: Volatile<i64> = STATE.same;
        animc_native: Volatile<i64> = STATE.native;
        animc_held: Volatile<i64> = STATE.held;
        animc_local: Volatile<i64> = STATE.local;
        animc_local_events: Volatile<i64> = STATE.local_events;
        animc_events_passed: Volatile<i64> = STATE.events_passed;
        animc_catchups: Volatile<i64> = STATE.catchups;
        animc_caught: Volatile<i64> = STATE.caught;
        animc_picks: Volatile<i64> = STATE.picks;
        animc_picks_local: Volatile<i64> = STATE.picks_local;
        animc_forwarded: Volatile<i64> = STATE.forwarded;
        animc_loops_skipped: Volatile<i64> = STATE.loops_skipped;
        animc_local_test: Option<extern "C" fn() -> c_uint> = STATE.local_test;
        animc_present_render: c_int = STATE.present_render;
        animc_hold_ring: *mut HoldRow = STATE.hold_ring;
        animc_hold_rows: Volatile<i64> = STATE.hold_rows;
        animc_local_rule: c_int = STATE.local_rule;
        animc_rest: c_int = STATE.rest;
        animc_rests: Volatile<i64> = STATE.rests;
        animc_definitions: [Definition; 4096] = STATE.definitions;
        animc_definition_order: [u16; 4096] = STATE.definition_order;
        animc_definition_count: c_uint = STATE.definition_count;
        animc_definitions_lock: SRWLOCK = STATE.definitions_lock;
        animc_owner_test: Option<extern "C" fn(u64) -> *mut u8> = STATE.owner_test;
    }
    functions {
        fn animc_context() -> c_uint = context_find::context();
        fn animc_uncache(sequence: *mut u8) = hold_rules::uncache(sequence as usize);
        fn animc_waits_for_next(unit: *mut c_void) -> c_int =
            c_int::from(hold_rules::waits_for_next(unit as usize));
        fn animc_held_class(vt: u32) -> c_int = c_int::from(hold_rules::held_class(vt));
        fn animc_definition_entry(unit: *const c_void, spare: *mut Definition) -> *mut Definition =
            entry_c(unit, spare);
        fn animc_local_hold(unit: *mut c_void, function: u64, held: *mut *mut Definition) -> c_int =
            local_hold_c(unit, function, held);
        fn animc_hold_row_text(index: u64, out: *mut c_char, cap: usize) -> c_int =
            row_text_c(out, cap, |row| status_write::hold_row_text(index, row));
        fn animc_definition_row_text(index: c_uint, out: *mut c_char, cap: usize) -> c_int =
            row_text_c(out, cap, |row| status_write::definition_row_text(index, row));
        fn animc_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_anim_clock = lua_export::anim_clock;
        lua_anim_clock_present = lua_export::anim_clock_present;
        lua_anim_clock_rest = lua_export::anim_clock_rest;
        lua_anim_clock_status = lua_export::anim_clock_status;
        lua_anim_clock_hold_row = lua_export::anim_clock_hold_row;
        lua_anim_clock_def_row = lua_export::anim_clock_def_row;
    }
    imports {
        fn registry_live_c(id: u64) -> usize = "(uintptr_t)rshot_live(id)";
        fn listeners_context_c() -> c_uint = "animl_local_context()";
        fn ui_thread_c() -> u32 = "ui_thread";
        fn presentation_open_c() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn render_in_slot_c() -> c_long = "InterlockedCompareExchange(&render_rng_in_slot, 0, 0)";
        fn view_present_c() -> c_uint = "VIEW_UI_PRESENT";
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn world_key_none_c() -> c_uint = "WORLD_KEY_NONE";
        fn arm_c(rule: c_int) -> c_int = "animc_arm(rule)";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn srow_done_c(name: *const c_char, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
    }
    constants {
        ANIMC_SEQ_SLOT6 = SEQ_SLOT6;
        ANIMC_UNIT_WAIT_BEGIN = UNIT_WAIT_BEGIN;
        ANIMC_UNIT_WAIT_END = UNIT_WAIT_END;
        ANIMC_SEQ_CACHED_TIME = SEQ_CACHED_TIME;
        ANIMC_UNIT_NEXT = UNIT_NEXT;
        ANIMC_UNIT_DEFINITION = UNIT_DEFINITION;
        ANIMC_LISTENER_STATE_SLOT = LISTENER_STATE_SLOT;
        ANIMC_STATE_TRANSITIONS = STATE_TRANSITIONS;
        ANIMC_TRANSITION = TRANSITION;
        ANIMC_TRANSITION_TRIGGERS = TRANSITION_TRIGGERS;
        ANIMC_TRANSITION_EVENTS = TRANSITION_EVENTS;
        ANIMC_TRIGGER_EVENT = TRIGGER_EVENT;
        ANIMC_DEFINITIONS = DEFINITIONS;
        ANIMC_DEF_TYPES = DEF_TYPES;
        ANIMC_SEQ_OWNER = SEQ_OWNER;
        ANIMC_WEAPONS = WEAPONS;
        ANIMC_DOCK_VT = DOCK_VT;
        ANIMC_PRODUCTION_VT = PRODUCTION_VT;
        ANIMC_HOLD_RING = HOLD_RING;
    }
    layouts {
        type animc_definition_t = Definition {
            definition: definition,
            begin: begin,
            end: end,
            first_key: first_key,
            states: states,
            type_count: type_count,
            types: types,
            owner_vt: owner_vt,
            takes: takes,
            holds: holds,
            passed: passed,
        };
        type animc_hold_row = HoldRow {
            tick: tick,
            owner: owner,
            end_bits: end_bits,
            kind: kind,
            context: context,
            count: count,
            classes: classes,
            frames: frames,
        };
    }
    c_includes {
        "presentation/render/anim_clock/c_kept_advance.h";
        "presentation/render/anim_clock/c_kept_catch_up.h";
        "presentation/render/anim_clock/c_kept_install.h";
    }
}
