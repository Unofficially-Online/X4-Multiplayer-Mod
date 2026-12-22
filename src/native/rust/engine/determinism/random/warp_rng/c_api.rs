//! What the C unit sees of warp RNG while C code still reads it (tools/dev/rust_shell.py): every variable the
//! tests and core/gate.c name, the functions they call, the Dispatch hook and the constructor's entry (its
//! C name for x4/thunk_emit.h's slot 2976: c_kept_hook.h), and the calls into the C neighbours (world
//! identities, the step trace's list, the thread classes, actor_all's step count, the scripts' slot swap).
use core::ffi::c_void;

use x4::c::{Opaque, Volatile, Word, c_char, c_int, c_uint};
use crate::win_ffi::c_long;
use x4::{Address, CText, Row};

use super::state::{STATE, State};
use super::types::{
    CTOR, CTOR_THUNK, DIRECTION, DISPATCH, DOMAIN, ENTRY, FRAME_BYTES, FRAME_SITE, FRAMES, FrameNote, GTRT,
    ORDINALS, OrdinalSlot, PLACE, POSTERS, Poster, RELS, RING, STOP_REASON, WATCH_RING, WarpRow, WatchRecord,
};
use super::{arm_install, dispatch_run, frame_note, lua_export, ordinal_count, poster_note, rows_write};

// ---- The constructor's entry: X4's registers rdi and r12 (the gate poster's ship and gate) into the state's
// two words, then the return-address entry of the body (C's naked wr_construct and wr_construct_c) ----

x4::register_note!(x4wrng_construct, STATE, State, regs, [rdi => 0, r12 => 1], x4wrng_construct_entry);
x4::return_address_hook!(x4wrng_construct_entry, poster_note::construct, 6);

// ---- The C neighbours ----

/// The portable key of the object with runtime ID `runtime` (0 for none; its class into `klass`).
pub fn world_identity_key(runtime: u64, klass: &mut c_uint) -> u64 {
    world_identity_key_c(runtime, klass)
}

/// The world identity map is installed (C's world_identity_installed).
pub fn world_identity_installed() -> bool {
    world_identity_installed_c() != 0
}

/// A saved ID in native_gate_step_trace's list (step_trace's st_key_watched).
pub fn st_key_watched(key: u64) -> bool {
    st_key_watched_c(key) != 0
}

/// The step trace's list is not empty (step_trace's st_watching).
pub fn st_watching() -> bool {
    st_watching_c() != 0
}

/// The calling thread's class (path_determinism's path_thread_class).
pub fn path_thread_class() -> c_uint {
    path_thread_class_c()
}

/// A thread class's name (path_determinism's path_thread_name).
pub fn path_thread_name(class: c_uint) -> CText {
    path_thread_name_c(class)
}

/// Generator steps from `from` to `to`; UNKNOWN_DRAWS when not known (actor_all_steps).
pub fn actor_all_steps(from: u64, to: u64) -> u32 {
    actor_all_steps_c(from, to)
}

/// WarpEvent's Dispatch slot from `expected` to `value` (the scripts lane's script_rng_slot_swap).
pub fn slot_swap(expected: Address, value: Address) -> bool {
    slot_swap_c(expected, value) != 0
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// C's wr_hex into C's buffer of `2 * n + 1` characters.
fn hex_c(out: *mut c_char, bytes: *const u8, n: c_uint) {
    let put = |at: usize, digit: u8| {
        Word::from_c(out.cast::<u8>().wrapping_add(at)).expect("wr_hex: out").set(digit);
    };
    let bytes = x4::c::refer_slice(bytes, n as usize);
    for (i, byte) in bytes.iter().enumerate() {
        let [high, low] = rows_write::hex_pair(*byte);
        put(2 * i, high);
        put(2 * i + 1, low);
    }
    put(2 * bytes.len(), 0);
}

/// C's wr_run with a test's original, word and thread block.
#[allow(clippy::too_many_arguments)]
fn run_c(
    original: Option<extern "C" fn(Opaque, Opaque, Opaque, f64)>,
    rng: *mut u64,
    tls: *const u8,
    event: Opaque,
    listener: Opaque,
    arg: Opaque,
    time: f64,
) {
    let original = original.expect("wr_run: original");
    dispatch_run::run(original, Word::from_c(rng), Address::new(tls as usize), event, listener, arg, time);
}

x4::c_api! {
    module "determinism/random/warp_rng" prefix x4wrng;
    state {
        wr_regs: [Volatile<*mut c_void>; 2] = STATE.regs;
        wr_mode: c_int = STATE.mode;
        wr_installed: c_int = STATE.installed;
        wr_restored: c_int = STATE.restored;
        wr_ctor_installed: c_int = STATE.ctor_installed;
        wr_active: Volatile<c_long> = STATE.active;
        wr_calls: Volatile<i64> = STATE.calls;
        wr_failures: Volatile<i64> = STATE.failures;
        wr_rows: Volatile<i64> = STATE.rows;
        wr_constructed: Volatile<i64> = STATE.constructed;
        wr_attributed: u64 = STATE.attributed;
        wr_posters: [Poster; 4096] = STATE.posters;
        wr_ctor_override: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque, u8, u8) -> Opaque> =
            STATE.ctor_override;
        wr_admitted: u64 = STATE.admitted;
        wr_keyed: u64 = STATE.keyed;
        wr_unmapped: u64 = STATE.unmapped;
        wr_foreign: u64 = STATE.foreign;
        wr_outside: u64 = STATE.outside;
        wr_full: u64 = STATE.full;
        wr_drew: u64 = STATE.drew;
        wr_draws: u64 = STATE.draws;
        wr_unknown: u64 = STATE.unknown;
        wr_tick: u64 = STATE.tick;
        wr_slots: [OrdinalSlot; 512] = STATE.slots;
        wr_ring: [WarpRow; 4096] = STATE.ring;
        wr_original_override: Option<extern "C" fn(Opaque, Opaque, Opaque, f64)> = STATE.original_override;
        wr_stage: CText = STATE.stage;
        wr_gtrt_override: Option<extern "C" fn(Opaque, Opaque, f64, Opaque, u8) -> Opaque> = STATE.gtrt_override;
        wr_gtrt_ok: c_int = STATE.gtrt_ok;
        wr_watches: Volatile<i64> = STATE.watches;
        wr_framed: Volatile<i64> = STATE.framed;
        wr_frame_ok: c_int = STATE.frame_ok;
    }
    functions {
        #[hook] fn wr_dispatch(event: Opaque, listener: Opaque, arg: Opaque, time: f64) =
            dispatch_run::dispatch(event, listener, arg, time);
        fn wr_run(original: Option<extern "C" fn(Opaque, Opaque, Opaque, f64)>, rng: *mut u64, tls: *const u8,
            event: Opaque, listener: Opaque, arg: Opaque, time: f64) =
            run_c(original, rng, tls, event, listener, arg, time);
        fn wr_construct_run(original: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque, u8, u8) -> Opaque>,
            ret: usize, event: Opaque, space: Opaque, transform: Opaque, record: Opaque, a: u8, b: u8) -> Opaque =
            poster_note::construct_run(original.expect("wr_construct_run: original"), ret, event, space,
                transform, record, a, b);
        fn wr_take_poster(event: *const c_void) -> Poster = poster_note::take_poster(event as usize);
        fn wr_poster_slot(event: *const c_void) -> c_uint = poster_note::poster_slot(event as usize);
        fn wr_ordinal(key: u64) -> u32 = ordinal_count::ordinal(key);
        fn wr_frame_note(event: *const c_void, transform: *const u8) =
            frame_note::note(event as usize, Address::new(transform as usize));
        fn wr_hex(out: *mut c_char, bytes: *const u8, n: c_uint) = hex_c(out, bytes, n);
        fn wr_row(index: u64, out: *mut c_char, cap: usize) -> c_int =
            rows_write::row_write(index, &mut Row::begin_c(out, cap));
        fn wr_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, rows_write::status_write);
        fn wr_pins() -> c_int = x4::c::flag(arm_install::pins());
        fn wr_owned() -> c_int = x4::c::flag(arm_install::owned());
        fn wr_arm(mode: c_int) -> c_int = x4::c::flag(arm_install::arm(mode));
        fn wr_check() -> c_int = x4::c::flag(arm_install::check());
        fn wr_restore() = arm_install::restore();
    }
    lua {
        lua_warp_rng = lua_export::warp_rng;
        lua_warp_rng_status = lua_export::warp_rng_status;
        lua_warp_rng_row = lua_export::warp_rng_row;
    }
    imports {
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn world_identity_installed_c() -> c_int = "world_identity_installed";
        fn st_key_watched_c(key: u64) -> c_int = "st_key_watched(key)";
        fn st_watching_c() -> c_int = "st_watching()";
        fn path_thread_class_c() -> c_uint = "(unsigned)path_thread_class()";
        fn path_thread_name_c(class: c_uint) -> CText = "path_thread_name(class)";
        fn actor_all_steps_c(from: u64, to: u64) -> u32 = "actor_all_steps(from, to)";
        fn slot_swap_c(expected: Address, value: Address) -> c_int =
            "script_rng_slot_swap(WR_ENTRY, expected, value)";
        fn accept_ui_c() -> c_int = "accept_ui()";
    }
    constants {
        WR_ENTRY = ENTRY;
        WR_DISPATCH = DISPATCH;
        WR_PLACE = PLACE;
        WR_DIRECTION = DIRECTION;
        WR_CTOR = CTOR;
        WR_CTOR_THUNK = CTOR_THUNK;
        WR_FRAME_SITE = FRAME_SITE;
        WR_GTRT = GTRT;
        WR_POSTERS = POSTERS;
        WR_DOMAIN = DOMAIN;
        WR_ORDINALS = ORDINALS;
        WR_RING = RING;
        WR_STOP_REASON = STOP_REASON;
        WR_WATCH_RING = WATCH_RING;
        WR_FRAME_BYTES = FRAME_BYTES;
        WR_FRAMES = FRAMES;
        WR_RELS = RELS;
    }
    layouts {
        type wr_row_t = WarpRow {
            tick: tick, key: key, space: space, natural: natural, word: word, ordinal: ordinal, draws: draws,
            klass: klass, flag: flag, direction: direction, keyed: keyed, time: time, now: now, zone: zone,
            posted: posted, site: site, thread: thread, kind: kind, watch: watch
        };
        type wr_watch_t = WatchRecord {
            transform: transform, record: record, pointed: pointed, frame: frame, own: own, up: up, rel: rel,
            has_transform: has_transform, has_record: has_record, has_pointed: has_pointed,
            has_frame: has_frame, has_own: has_own, has_up: has_up, parent: parent, grand: grand, ids: ids,
            rel_mask: rel_mask
        };
        type wr_frame_t = FrameNote {
            event: event, tick: tick, bytes: bytes, rel: rel, rel_mask: rel_mask, ids: ids
        };
        type wr_slot_t = OrdinalSlot { key: key, count: count };
        type wr_poster_t = Poster { event: event, tick: tick, site: site, thread: thread };
    }
    c_includes {
        "determinism/random/warp_rng/c_shared_filter.h";
        "determinism/random/warp_rng/c_kept_hook.h";
    }
}
