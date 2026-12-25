//! What the C unit sees of pilot early (tools/dev/rust_shell.py): its entry points and its state under their
//! C names (the tests read and set them); the neighbours' C it reads and writes: the gate's start flag, pilot
//! inputs' switch, delay and held step, pilot_native's mode, pilot_stock's mask, frames, codec and staging,
//! the UI replay's frame and staging, the adaptive session's source and the wire's blobs. The rows' type and
//! the adaptive session's names stay C in both builds (pilot_early/types.h, pilot_early/c_shared.h).
use core::ffi::{c_char, c_int, c_uint};

use x4::c::*;
use x4::{Address, CText};

use super::early_arm::{configure, delay, ready};
use super::hex_read::unhex;
use super::inputs_stage::stage;
use super::ledger_note::{ledger_at, note};
use super::lua_export;
use super::state::STATE;
use super::status_write::status;
use super::types::{ABORT_BYTES, JOIN_ABORT, JOIN_VERSION, LedgerRow, ROWS, SECTION_JOIN};

/// pilot_inputs' PILOT_SLOTS: player slots 1..N.
pub const PILOT_SLOTS: usize = 8;
/// The ledger rows, C's name (PEARLY_ROWS).
pub const PEARLY_ROWS: usize = ROWS;
/// pilot_inputs' most input delay in ticks (PILOT_DELAY_MAX).
pub const DELAY_MAX: u64 = 30;
/// The wire's most clients (GATE_CLIENTS_MAX).
pub const CLIENTS_MAX: u32 = 8;
/// pilot_stock's FNV domain of its record and receipt hashes (PSTK_DOMAIN, "PSTOCK1V").
pub const STOCK_DOMAIN: u64 = 0x5053_544f_434b_3156;
/// Bytes of the record buffer pilot_stock decodes into (its pstk_record: 360 bytes, 8-aligned; checked at
/// use).
const RECORD_BYTES: usize = 384;

/// A buffer for one pilot_stock record (C's local pstk_record), read only through pilot_stock's own C names.
#[repr(C, align(8))]
struct RecordBuffer([u8; RECORD_BYTES]);

/// The gate has started (C's `used`): pilot early is fixed from then on.
pub fn used() -> bool {
    used_c() != 0
}

/// Whether a held stop dropped a pilot pass here since the session began (core/gate/split_hold.h).
pub fn pass_dropped() -> bool {
    pass_dropped_c() != 0
}

/// Pilot early is on (pilot_inputs' pilot_early).
pub fn early() -> bool {
    early_c() != 0
}

/// pilot_inputs' pilot_early set.
pub fn early_set(on: bool) {
    early_set_c(c_int::from(on));
}

/// pilot_native is armed in stock mode.
pub fn native_stock() -> bool {
    native_stock_c() != 0
}

/// Slot frame `i`'s tick (pstk_slot_frames[i].tick).
pub fn stock_slot_frame_tick(i: usize) -> u64 {
    stock_slot_frame_tick_c(c_uint::try_from(i).expect("slot frame"))
}

/// Slot frame `i`'s record hash (pstk_slot_frames[i].hash).
pub fn stock_slot_frame_hash(i: usize) -> u64 {
    stock_slot_frame_hash_c(c_uint::try_from(i).expect("slot frame"))
}

/// pilot_stock's FNV-1a 64 of `bytes` from `h` (pstk_fnv).
pub fn stock_fnv(bytes: &[u8], h: u64) -> u64 {
    stock_fnv_c(bytes.as_ptr(), bytes.len(), h)
}

/// pilot_inputs' held step (pilot_held) set.
pub fn held_set(held: bool) {
    held_set_c(c_int::from(held));
}

/// The record delay follows the step rate (pilot_delay_of is set).
pub fn delay_follows() -> bool {
    delay_follows_c() != 0
}

/// The adaptive session took this step's inputs (adapt_source_set).
pub fn source_set() -> bool {
    source_set_c() != 0
}

/// The wire is adaptive (wire_adaptive).
pub fn wire_adaptive() -> bool {
    wire_adaptive_c() != 0
}

/// Client `i`'s input blob as hex text (blob_inputs[i]).
pub fn blob_input(i: u32) -> &'static [u8] {
    blob_input_c(i).bytes().expect("blob_inputs")
}

/// pilot_stock decodes `p` and stages it for slot `slot` at `now` (pstk_decode, then pstk_stage): None
/// refused, else the record's ledger when it has one.
pub fn stock_decode_stage(slot: u32, p: &[u8], now: u64) -> Option<Option<u32>> {
    assert!(record_bytes() <= RECORD_BYTES, "pilot_early: pstk_record outgrew the buffer");
    let mut buffer = RecordBuffer([0; RECORD_BYTES]);
    let r = Address::new(buffer.0.as_mut_ptr() as usize);
    let size = c_uint::try_from(p.len()).expect("section size");
    if stock_decode_c(p.as_ptr(), size, r) == 0 || stock_stage_c(slot, p.as_ptr(), size, now) == 0 {
        return None;
    }
    let mut ledger = 0;
    Some((record_ledger_c(r, &mut ledger) != 0).then_some(ledger))
}

/// The UI replay stages section `p` for slot `slot` at `now` (uirep_stage; its why is not read).
pub fn ui_stage(slot: u32, p: &[u8], now: u64) -> bool {
    ui_stage_c(slot, p.as_ptr(), c_uint::try_from(p.len()).expect("section size"), now) != 0
}

/// pearly_unhex for C: C checks the length first, then reads `text` pair by pair (a NULL there faults) and
/// writes `*n` only on success.
fn unhex_c(text: *const c_char, length: usize, out: *mut u8, capacity: usize, n: *mut c_uint) -> c_int {
    if !length.is_multiple_of(2) || length / 2 > capacity {
        return 0;
    }
    assert!(!text.is_null() || length == 0, "pearly_unhex: text");
    assert!(!out.is_null() || length == 0, "pearly_unhex: out");
    let Some(count) = unhex(slice(text.cast::<u8>(), length), slice_mut(out, length / 2)) else {
        return 0;
    };
    assert!(!n.is_null(), "pearly_unhex: n");
    put(n, c_uint::try_from(count).expect("pairs"));
    1
}

/// pearly_ledger_at for C: `*out` written on success only (a NULL there faults).
fn ledger_at_c(tick: u64, out: *mut u32) -> c_int {
    let Some(hash) = ledger_at(tick) else {
        return 0;
    };
    assert!(!out.is_null(), "pearly_ledger_at: out");
    put(out, hash);
    1
}

/// pearly_stage for C: a refusal's name into `*why` (a NULL there faults).
fn stage_c(tick: u64, why: *mut CText) -> c_int {
    match stage(tick) {
        Ok(()) => 1,
        Err(name) => {
            assert!(!why.is_null(), "pearly_stage: why");
            put(why, name);
            0
        }
    }
}

x4::c_api! {
    module "players/input/pilot_early" prefix x4pearly;
    state {
        pearly_rows: [LedgerRow; PEARLY_ROWS] = STATE.rows;
        pearly_state: u64 = STATE.state;
        pearly_staged: u64 = STATE.staged;
        pearly_ui: u64 = STATE.ui;
        pearly_checked: u64 = STATE.checked;
        pearly_unchecked: u64 = STATE.unchecked;
        pearly_same_step: u64 = STATE.same_step;
        pearly_helds: u64 = STATE.helds;
        pearly_gones: u64 = STATE.gones;
        pearly_why: CText = STATE.why;
    }
    functions {
        fn pearly_unhex(text: *const c_char, length: usize, out: *mut u8, capacity: usize,
                        n: *mut c_uint) -> c_int = unhex_c(text, length, out, capacity, n);
        fn pearly_configure(on: c_int) -> c_int = flag(configure(on != 0));
        fn pearly_ready() -> c_int = flag(ready());
        #[early] fn pearly_ledger_at(tick: u64, out: *mut u32) -> c_int = ledger_at_c(tick, out);
        fn pearly_note(tick: u64) = note(tick);
        fn pearly_delay(tick: u64) = delay(tick);
        fn pearly_stage(tick: u64, why: *mut CText) -> c_int = stage_c(tick, why);
        fn pearly_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status);
    }
    lua {
        lua_pilot_early = lua_export::pilot_early;
        lua_pilot_early_status = lua_export::pilot_early_status;
    }
    imports {
        fn used_c() -> c_int = "used != 0";
        fn early_c() -> c_int = "pilot_early != 0";
        fn pass_dropped_c() -> c_int = "gate_split.dropped != 0";
        fn early_set_c(on: c_int) = "(void)(pilot_early = on)";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn native_stock_c() -> c_int = "pnat_armed && pnat_mode == PNAT_MODE_STOCK";
        fn stock_slot_mask() -> c_uint = "pstk_slot_mask";
        fn ui_frame_tick() -> u64 = "uirep_frame_tick";
        fn ui_frame_hash() -> u64 = "uirep_frame_hash";
        fn stock_frame_hash() -> u64 = "pstk_frame_hash";
        fn stock_slot_frame_tick_c(i: c_uint) -> u64 = "pstk_slot_frames[i].tick";
        fn stock_slot_frame_hash_c(i: c_uint) -> u64 = "pstk_slot_frames[i].hash";
        fn stock_fnv_c(b: *const u8, n: usize, h: u64) -> u64 = "pstk_fnv(b, n, h)";
        fn held_set_c(held: c_int) = "(void)(pilot_held = held)";
        fn delay_follows_c() -> c_int = "pilot_delay_of != NULL";
        fn source_set_c() -> c_int = "adapt_source_set != 0";
        fn source() -> u64 = "adapt_source";
        fn delay_ticks() -> c_uint = "pilot_delay";
        fn delay_set(delay: c_uint) = "(void)(pilot_delay = delay)";
        fn stock_first_apply() -> u64 = "pstk_first_apply";
        fn wire_adaptive_c() -> c_int = "wire_adaptive != 0";
        fn wire_clients() -> c_uint = "wire_clients";
        fn lookahead() -> c_uint = "wire_lookahead";
        fn abort_apply(slot: c_uint, tick: u64, lookahead: c_uint) -> c_int =
            "pilot_abort_apply(slot, tick, lookahead)";
        fn blob_input_c(i: c_uint) -> CText = "blob_inputs[i]";
        fn record_bytes() -> usize = "sizeof(pstk_record)";
        fn stock_decode_c(p: *const u8, size: c_uint, r: Address) -> c_int =
            "pstk_decode(p, size, (pstk_record *)r)";
        fn stock_stage_c(slot: c_uint, p: *const u8, size: c_uint, now: u64) -> c_int =
            "pstk_stage(slot, p, size, now)";
        fn record_ledger_c(r: Address, ledger: *mut u32) -> c_int =
            "((const pstk_record *)r)->has_ledger ? (*ledger = ((const pstk_record *)r)->ledger, 1) : 0";
        fn ui_stage_c(slot: c_uint, p: *const u8, size: c_uint, now: u64) -> c_int =
            "uirep_stage(slot, p, size, now, &(const char *){\"-\"})";
    }
    constants {
        PEARLY_ROWS = ROWS;
        PILOT_DELAY_MAX = DELAY_MAX;
        GATE_CLIENTS_MAX = CLIENTS_MAX;
        PSTK_DOMAIN = STOCK_DOMAIN;
        PEARLY_SECTION_JOIN = SECTION_JOIN;
        PEARLY_JOIN_VERSION = JOIN_VERSION;
        PEARLY_JOIN_ABORT = JOIN_ABORT;
        PEARLY_ABORT_BYTES = ABORT_BYTES;
    }
    layouts {
        type pearly_row = LedgerRow { tick: tick, hash: hash };
    }
}
