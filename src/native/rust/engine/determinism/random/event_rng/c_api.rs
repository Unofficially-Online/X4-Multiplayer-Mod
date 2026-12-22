//! What the C unit sees of event RNG while C code still reads it (tools/dev/rust_shell.py).
use x4::c::{Opaque, Volatile, Word, c_char, c_int, c_uint};
use crate::win_ffi::c_long;
use x4::data::{container, random, update_trade_offers_event};
use x4::{Address, Row};

use super::types::{self, RING, RowCells};
use super::{lua_export, rows_log, scope_set, session_arm, state::STATE, status_write};

/// Where the delivering thread's word is: C's `uint64_t *(*event_rng_word)(void)` (tests swap in their own).
pub type WordSource = Option<extern "C" fn() -> *mut u64>;

/// The calling thread's X4 random word (C's event_rng_tls_word): NULL when the thread has no X4 block.
pub extern "C" fn thread_word() -> *mut u64 {
    x4::tls::random_word_address().as_c().cast::<u64>()
}

/// The word the current source answers (C's `event_rng_word()`); None for C's NULL.
pub fn word() -> Option<Word<u64>> {
    let source = STATE.word_source.get().expect("event_rng_word callback");
    Word::from_c(source())
}

/// Eight bytes at `at` through the neighbour's guarded sample read; None when unreadable.
pub fn sample_u64(at: Address) -> Option<u64> {
    let mut value = 0u64;
    if sample_read(at, &mut value, 8) != 0 { Some(value) } else { None }
}

/// The 9.00 RVA of a pointer inside X4's image, else NO_RVA (C's event_rng_rva).
pub fn rva_in_image(pointer: u64) -> u32 {
    let base = x4::image::base() as usize as u64;
    let end = x4::image::b(x4::image::base(), x4::data::image::rva::END) as usize as u64;
    if base != 0 && pointer >= base && pointer < end {
        x4::image::rva900((pointer as usize).wrapping_sub(base as usize)) as u32
    } else {
        types::NO_RVA
    }
}

/// World identity's class "none" as a u32.
pub fn world_key_none() -> u32 {
    world_key_none_c()
}

/// The neighbour's identity key of a runtime ID (world_identity.h); writes the class.
pub fn world_identity_key(runtime: u64, klass: &mut u32) -> u64 {
    world_identity_key_c(runtime, klass)
}

/// World identities are installed (a needs check at arming).
pub fn world_identity_installed() -> bool {
    world_identity_installed_c() != 0
}

/// The session seed of one draw (core/seed_core.h).
pub fn lockstep_seed(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 {
    lockstep_seed_c(domain, tick, actor, stream, ordinal, detail)
}

/// The session mixer (core/seed_core.h).
pub fn lockstep_mix(x: u64) -> u64 {
    lockstep_mix_c(x)
}

/// A status method may answer now (core/gate.c).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// event_order has armed its delivery redirect.
pub fn event_order_armed() -> bool {
    event_order_armed_c() != 0
}

/// event_order's redirect is installed.
pub fn event_order_installed() -> bool {
    event_order_installed_c() != 0
}

x4::c_api! {
    module "determinism/random/event_rng" prefix x4evrng;
    state {
        event_rng_armed: Volatile<c_long> = STATE.armed;
        event_rng_mode: c_int = STATE.mode;
        event_rng_stage: *const c_char = STATE.stage;
        event_rng_calls: u64 = STATE.counts.calls;
        event_rng_keyed: u64 = STATE.counts.keyed;
        event_rng_local: u64 = STATE.counts.local;
        event_rng_drawn: u64 = STATE.counts.drawn;
        event_rng_draws: u64 = STATE.counts.draws;
        event_rng_unknown: u64 = STATE.counts.unknown;
        event_rng_boot: u64 = STATE.counts.boot;
        event_rng_boot_keyed: u64 = STATE.counts.boot_keyed;
        event_rng_trade: u64 = STATE.counts.trade;
        event_rng_trade_drawn: u64 = STATE.counts.trade_drawn;
        event_rng_trade_draws: u64 = STATE.counts.trade_draws;
        event_rng_keyset: u64 = STATE.counts.keyset;
        event_rng_drawset: u64 = STATE.counts.drawset;
        event_rng_unreadable: u64 = STATE.counts.unreadable;
        event_rng_foreign: Volatile<i64> = STATE.foreign;
        event_rng_failures: Volatile<i64> = STATE.failures;
        event_rng_unwound: Volatile<i64> = STATE.unwound;
        event_rng_depth: c_uint = STATE.depth;
        event_rng_all_from: u64 = STATE.window_from;
        event_rng_all_to: u64 = STATE.window_to;
        event_rng_ring: *mut RowCells = STATE.ring;
        event_rng_rows: Volatile<i64> = STATE.rows;
        event_rng_word: Option<extern "C" fn() -> *mut u64> = STATE.word_source;
    }
    functions {
        fn event_rng_deliver(native: Option<extern "C" fn(Opaque, Opaque, f64)>, source: Opaque, event: Opaque, due: f64) =
            scope_set::deliver(native.expect("native delivery"), source, event, due);
        fn event_rng_seed(tick: u64, key: u64, klass: c_uint, etype: u32, due: u64) -> u64 =
            scope_set::seed_compute(tick, key, klass, etype, due);
        fn event_rng_window(from: u64, to: u64) -> c_int = x4::c::flag(rows_log::window_set(from, to));
        fn event_rng_arm(mode: c_int, order_installed: c_int) -> c_int =
            x4::c::flag(session_arm::arm(types::Mode(mode), order_installed != 0));
        fn event_rng_check(order_owned: c_int) -> c_int = x4::c::flag(session_arm::check(order_owned != 0));
        fn event_rng_stop() = session_arm::stop();
        fn event_rng_pins() -> c_int = x4::c::flag(session_arm::pins_verify());
        fn event_rng_reset() = session_arm::counters_reset();
        fn event_rng_row(index: u64, out: *mut c_char, capacity: usize) -> c_int = {
            let mut row = Row::begin_c(out, capacity);
            status_write::row_write(index, &mut row)
        };
        fn event_rng_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, status_write::status_write);
    }
    lua {
        lua_event_rng = lua_export::event_rng;
        lua_event_rng_status = lua_export::event_rng_status;
        lua_event_rng_row = lua_export::event_rng_row;
    }
    imports {
        fn sample_read(source: Address, dest: &mut u64, bytes: usize) -> c_int = "sample_read(source, dest, bytes)";
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn world_key_none_c() -> c_uint = "WORLD_KEY_NONE";
        fn world_identity_installed_c() -> c_int = "world_identity_installed";
        fn lockstep_seed_c(domain: u64, tick: u64, actor: u64, stream: u64, ordinal: u64, detail: u64) -> u64 =
            "lockstep_seed(domain, tick, actor, stream, ordinal, detail)";
        fn lockstep_mix_c(x: u64) -> u64 = "lockstep_mix(x)";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn event_order_armed_c() -> c_int = "event_order_armed";
        fn event_order_installed_c() -> c_int = "event_order_installed";
    }
    constants {
        EVENT_RNG_DOMAIN = types::DOMAIN;
        EVENT_RNG_STOP_REASON = types::STOP_REASON;
        EVENT_RNG_STEP_CAP = types::STEP_CAP;
        EVENT_RNG_RING = RING;
        EVENT_RNG_TRADE_EVENT = update_trade_offers_event::global::VTABLE.rva;
        EVENT_RNG_RESCHEDULE = container::proposed::function::RESCHEDULE_TRADE_OFFERS_UPDATE.rva;
        EVENT_RNG_FLOAT_RANGE = random::proposed::pin::FLOAT_RANGE_WHOLE.rva;
        EVENT_RNG_OFF = types::Mode::OFF.0;
        EVENT_RNG_OBSERVE = types::Mode::OBSERVE.0;
        EVENT_RNG_KEY = types::Mode::KEY.0;
    }
    layouts {
        type event_rng_row_t = RowCells {
            ready: ready, tick: tick, key: key, due: due, entry: entry, stype: source_type, etype: event_type,
            draws: draws, klass: key_class, keyed: keyed
        };
    }
}
