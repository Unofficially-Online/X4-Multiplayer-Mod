//! What the C unit sees of the field scan while C code still reads it (the region camera's stub, arm and Lua
//! switch; the tests), and what it asks of C: the region camera's function table RCF_*, the kept C part (the
//! capsule lists on the process heap), the fault names and the status helpers.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use crate::win_ffi::c_long;
use x4::c::*;
use x4::data::{field_generate_frame, random, spline_tube};
use x4::{Address, CText};

use super::state::STATE;
use super::types::*;
use super::{contexts_find, density_filter, lua_export, module_arm, status_write};

/// C's FSC_CTXS by its C name (an array length).
const FSC_CTXS: usize = CONTEXTS;
/// C's FSC_ODDS by its C name (an array length).
const FSC_ODDS: usize = odd::KINDS;

// X4 layout numbers field_scan writes inline (facts owed in port_attention.facts).
/// A boundary's or a shape's vtable slot asked for its test (slot 1).
pub const SHAPE_TEST_SLOT: usize = 1;
/// A boundary's vtable slot "contains" (slot 6).
pub const CONTAINS_SLOT: usize = 6;
/// A field's vtable slot answering its offset (slot 20).
pub const FIELD_OFFSET_SLOT: usize = 20;
/// A field's vtable slot "leaves candidates near the arrival out" (slot 27).
pub const FIELD_NEAR_SLOT: usize = 27;
/// A field's region (field +0x10).
pub const FIELD_REGION: usize = 0x10;
/// A one-shape boundary's shape (boundary +8).
pub const BOUNDARY_SHAPE: usize = 8;
/// A shape's first point a (shape +8, three floats).
pub const SHAPE_A: usize = 8;
/// A sphere's radius (shape +0x18).
pub const SPHERE_RADIUS: usize = 0x18;
/// A capsule's second point b (shape +0x18, three floats).
pub const CAPSULE_B: usize = 0x18;
/// A capsule's radius (shape +0x28).
pub const CAPSULE_RADIUS: usize = 0x28;
/// The falloff's including boundaries: begin (+0x28), end (+0x30).
pub const FALLOFF_INCLUDED: usize = 0x28;
/// The including boundaries' end.
pub const FALLOFF_INCLUDED_END: usize = 0x30;
/// The falloff's excluding boundaries: begin (+0x40), end (+0x48).
pub const FALLOFF_EXCLUDED: usize = 0x40;
/// The excluding boundaries' end.
pub const FALLOFF_EXCLUDED_END: usize = 0x48;
/// The region space's move (falloff +0x60, three floats).
pub const FALLOFF_MOVE: usize = 0x60;
/// The region space's rows (falloff +0x70, 0x10 apart).
pub const FALLOFF_ROTATION: usize = 0x70;
/// Bytes from one row of a space to the next.
pub const ROW_STRIDE: usize = 0x10;
/// A capsule group's capsules' end (group +0x10; the begin is the fact capsule_group SHAPES).
pub const GROUP_SHAPES_END: usize = 0x10;

/// X4's region density(region, point) (C's fsc_native_fn).
pub type NativeFn = extern "C" fn(Opaque, *mut f32) -> f32;

x4::c_api! {
    module "determinism/attention/field_scan" prefix x4fsc;
    state {
        fsc_mode: c_int = STATE.mode;
        fsc_fault: Volatile<c_long> = STATE.fault;
        fsc_ctxs: [Context; FSC_CTXS] = STATE.contexts;
        fsc_native_test: Option<extern "C" fn(Opaque, *mut f32) -> f32> = STATE.native_test;
        fsc_full_whole: Volatile<i64> = STATE.full_whole;
        fsc_full_numbers: Volatile<i64> = STATE.full_numbers;
        fsc_fines: Volatile<i64> = STATE.fines;
        fsc_fine_boxed: Volatile<i64> = STATE.fine_boxed;
        fsc_fine_marked: Volatile<i64> = STATE.fine_marked;
        fsc_built: Volatile<i64> = STATE.built;
        fsc_grids: Volatile<i64> = STATE.grids;
        fsc_flats: Volatile<i64> = STATE.flats;
        fsc_no_class: Volatile<i64> = STATE.no_class;
        fsc_no_negative: Volatile<i64> = STATE.no_negative;
        fsc_no_geometry: Volatile<i64> = STATE.no_geometry;
        fsc_no_field: Volatile<i64> = STATE.no_field;
        fsc_no_many: Volatile<i64> = STATE.no_many;
        fsc_no_full: Volatile<i64> = STATE.no_full;
        fsc_bad_verdict: Volatile<i64> = STATE.bad_verdict;
        fsc_bad_chain: Volatile<i64> = STATE.bad_chain;
        fsc_bad_counter: Volatile<i64> = STATE.bad_counter;
        fsc_bad_frame: Volatile<i64> = STATE.bad_frame;
        fsc_bad_position: Volatile<i64> = STATE.bad_position;
        fsc_contended: Volatile<i64> = STATE.contended;
        fsc_fault_index: Volatile<i64> = STATE.fault_index;
        fsc_fault_count: Volatile<i64> = STATE.fault_count;
        fsc_odd: [Volatile<c_long>; FSC_ODDS] = STATE.odd;
    }
    functions {
        fn fsc_reset() = module_arm::arm_reset();
        fn fsc_step(s: u64) -> u64 = chain_step(s);
        fn fsc_sum(at: usize, highest: c_int) -> u64 = contexts_sum_at(at, highest != 0);
        fn fsc_mine() -> *mut Context = match contexts_find::context_mine() {
            Some(i) => field_pointer(&STATE.contexts[i]),
            None => core::ptr::null_mut(),
        };
        fn fsc_density(region: Opaque, point: *mut f32, sp: *mut u8, field: *const u8) -> f32 = {
            let call = density_filter::Call {
                region,
                point: Opaque::of_value(point as usize),
                at: Address::new(point as usize),
                sp: Address::new(sp as usize),
                field: Address::new(field as usize),
            };
            density_filter::density_filter(&call)
        };
        fn fsc_status(out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, capacity);
            status_write::status_write(&mut row)
        };
    }
    lua {
        lua_field_scan_status = lua_export::field_scan_status;
    }
    imports {
        fn sphere_test() -> Address = "X4P(RCF_SPHERE_TEST)";
        fn capsule_test() -> Address = "X4P(RCF_CAPSULE_TEST)";
        fn box_test() -> Address = "X4P(RCF_BOX_TEST)";
        fn tube_contains() -> Address = "X4P(RCF_TUBE_CONTAINS)";
        fn group_test() -> Address = "X4P(RCF_GROUP_TEST)";
        fn shape_contains() -> Address = "X4P(RCF_SHAPE_CONTAINS)";
        fn field_true() -> Address = "X4P(RCF_FIELD_TRUE)";
        fn field_false() -> Address = "X4P(RCF_FIELD_FALSE)";
        fn field_offset_own() -> Address = "X4P(RCF_FIELD_OFFSET_OWN)";
        fn field_offset_none() -> Address = "X4P(RCF_FIELD_OFFSET_NONE)";
        fn field_offset_fog() -> Address = "X4P(RCF_FIELD_OFFSET_FOG)";
        fn field_offset_cloud() -> Address = "X4P(RCF_FIELD_OFFSET_CLOUD)";
        fn region_density() -> Address = "X4P(RCF_REGION_DENSITY)";
        fn shapes_free() = "fsc_shapes_free()";
        fn room_make(context: c_uint, shapes: usize) -> c_int = "fsc_room(&fsc_ctxs[context], shapes)";
        fn fault_name(fault: c_long) -> CText = "fsc_fault_names[fault]";
        fn accept_ui() -> c_int = "accept_ui()";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
    }
    constants {
        FSC_A = random::proposed::PCG_MULTIPLIER;
        FSC_C = random::proposed::PCG_INCREMENT;
        FSC_F_LOCAL = field_generate_frame::proposed::CANDIDATE_STATE;
        FSC_F_COUNTER = field_generate_frame::proposed::INDEX;
        FSC_F_COUNT = field_generate_frame::proposed::COUNT;
        FSC_F_ORIGIN = field_generate_frame::proposed::ORIGIN;
        FSC_F_COPY = field_generate_frame::proposed::CHAIN_COPY;
        FSC_F_CHAIN = field_generate_frame::proposed::CHAIN_STATE;
        FSC_F_EXT_Z = field_generate_frame::proposed::EXTENT_Z;
        FSC_F_ROWS = field_generate_frame::proposed::ROWS;
        FSC_F_EXT_X = field_generate_frame::proposed::EXTENT_X;
        FSC_F_EXT_Y = field_generate_frame::proposed::EXTENT_Y;
        FSC_F_ARRIVAL = field_generate_frame::proposed::ARRIVAL_EXCLUSION;
        FSC_EXACT = EXACT;
        FSC_SHAPES_MAX = SHAPES_MAX;
        FSC_INCLUDED = INCLUDED;
        FSC_GROUPS = GROUPS;
        FSC_GRID_BITS = GRID_BITS;
        FSC_GRID = GRID;
        FSC_MARKS = MARKS;
        FSC_FINE_MIN = FINE_MIN;
        FSC_CTXS = CONTEXTS;
        FSC_AUDIT = AUDIT;
        FSC_MIN = MIN_CANDIDATES;
        FSC_TUBE_GROUP = spline_tube::proposed::CAPSULE_GROUP;
        FSC_OFF = mode::OFF;
        FSC_CHECK = mode::CHECK;
        FSC_SKIP = mode::SKIP;
        FSC_FAULT_FRAME = fault::FRAME;
        FSC_FAULT_CHAIN = fault::CHAIN;
        FSC_FAULT_COUNTER = fault::COUNTER;
        FSC_FAULT_VERDICT = fault::VERDICT;
        FSC_FAULT_POSITION = fault::POSITION;
        FSC_FAULTS = fault::KINDS;
        FSC_WHY_OTHER = why::OTHER;
        FSC_WHY_FIELD = why::FIELD;
        FSC_WHY_FULL = why::FULL;
        FSC_WHYS = why::KINDS;
        FSC_ODD_CONTAINS = odd::CONTAINS;
        FSC_ODD_SHAPE = odd::SHAPE;
        FSC_ODD_GROUP = odd::GROUP;
        FSC_ODD_PIECE = odd::PIECE;
        FSC_ODD_OFFSET = odd::OFFSET;
        FSC_ODD_NEAR = odd::NEAR;
        FSC_ODDS = odd::KINDS;
        FSC_B_OTHER = boundary::OTHER;
        FSC_B_SHAPE = boundary::SHAPE;
        FSC_B_BOX = boundary::BOX;
        FSC_B_TUBE = boundary::TUBE;
    }
    layouts {
        type fsc_shape_t = Shape { a: a, d: d, dd: dd, r2: r2, reach: reach, lo: lo, hi: hi, group: group };
        type fsc_group_t = Group { m: m, b: b, scale: scale, size: size, extent: extent, eps: eps, col: col, base: base, w: w, wn: wn, boxed: boxed };
        type fsc_ctx_t = Context { owner: owner, body: body, region: region, field: field, count: count, frame: frame, origin: origin, ext_z: ext_z, have: have, usable: usable, prefilter: prefilter, gridded: gridded, shapes: shapes, groups: groups, room: room, shape: shape, group: group, lo0: lo0, hi0: hi0, step: step, eps: eps, slab: slab, grid: grid, counter: counter, state: state, anchored: anchored, audited: audited, f0: f0, point0: point0, worst: worst, predicted: predicted, stop: stop, stop_state: stop_state, calls: calls, small: small, idle: idle, rejected: rejected, scans: scans, skipped: skipped, handed: handed, longest: longest, checked: checked, would_skip: would_skip, position_ppm: position_ppm, grid_checked: grid_checked, grid_would_skip: grid_would_skip, fine: fine, fine_checked: fine_checked, fine_would_skip: fine_would_skip, why: why, idle_by: idle_by, idle_out: idle_out };
    }
    c_includes {
        "determinism/attention/field_scan/c_kept.h";
        "determinism/attention/field_scan/c_kept_room.h";
    }
}

/// X4's density for its candidate: the test's function, else X4's (C's native(region, point); unchecked).
pub fn density_native(region: Opaque, point: Opaque) -> f32 {
    let native: NativeFn =
        STATE.native_test.get().unwrap_or_else(|| region_density().as_c_fn().expect("RCF_REGION_DENSITY"));
    native(region, point.value() as *mut f32)
}

/// Every thread context's u64 at byte `at`: their sum, or the highest (C's fsc_sum; volatile reads).
pub fn contexts_sum_at(at: usize, highest: bool) -> u64 {
    let mut total = 0u64;
    for context in &STATE.contexts {
        let v = Address::new(field_pointer(context) as usize).offset(at).load_plain::<u64>();
        total = if highest { if v > total { v } else { total } } else { total.wrapping_add(v) };
    }
    total
}

/// The capsule list of thread context `index` as records (C's c->shape[0 .. room)).
pub fn shapes_of(index: usize) -> &'static [Shape] {
    let context = &STATE.contexts[index];
    refer_slice(context.shape.get().value() as *const Shape, context.room.get() as usize)
}

/// Room for `shapes` capsules in context `index`'s list, grown on the heap by the kept C part (C's fsc_room).
pub fn room(index: usize, shapes: usize) -> bool {
    room_make(index as c_uint, shapes) != 0
}

/// C's srow_done over a Rust buffer: the length to push, 0 for none.
pub fn status_done(name: CText, out: &mut [u8], answer: c_int) -> c_int {
    status_done_c(name, out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}
