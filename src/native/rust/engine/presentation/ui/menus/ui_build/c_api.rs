//! What the C unit sees of UI build (tools/dev/rust_shell.py): the whole state under its C names (ui_construct and
//! the tests use it), the functions under their C names (the guard's claim handler, the record writer and reader,
//! the slot rules, the append, the step: ui_construct and the tests call them), the Lua methods; and what they ask
//! of C: the claims table (ui_build/c_shared.h, C-owned), the replay's queue, families and components, the guard's
//! table, arguments, trampolines and claims, ui_trade's faction scope, mission_owners' scope, ui_construct's plans,
//! the pins.
use core::ffi::{c_char, c_int, c_uint, c_void};

use crate::win_ffi::c_long;
use x4::c::*;
use x4::data::lua;
use x4::{Address, CText, Cell, Row};

use super::state::STATE;
use super::types::*;
use super::x4_needs;
use super::{
    arguments_encode, batch_check, batch_flush, calls_capture, claims_arm, claims_refuse, loadout_read,
    loadout_write, lua_export, parts_join, record_apply, record_read, record_write, refusal_note, rows_write,
};

/// A claim of the C table (C's `const uibuild_claim *`).
pub type ClaimRef = *const Claim;
/// No claim (C's NULL).
pub const NO_CLAIM: ClaimRef = core::ptr::null();

/// A claim as ui_build/c_shared.h lays it out (C's uibuild_claim); C owns the table.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Claim {
    /// The stock UI export's name.
    pub name: CText,
    /// Its family bit.
    pub family: c_uint,
    /// Its argument spec letters.
    pub spec: CText,
    /// What it answers.
    pub ret: u8,
    /// The menu's predicted answer.
    pub pred: u8,
    /// Which slots may use it.
    pub slots: u8,
    /// The argument that decides an inventory claim.
    pub arg: u8,
    /// The claim whose nonzero answer it runs after, NULL none.
    pub after: CText,
}

/// A record being written as C lays it out (C's uibuild_writer): bounds-checked, nothing lands in the open batch
/// until it is whole. C makes it (the capture's stack, ui_construct's script buffer) and starts it.
#[repr(C)]
pub struct Writer {
    /// The record's bytes (C's `unsigned char *b`).
    b: Address,
    /// Bytes written.
    pub n: c_uint,
    /// The room at `b`.
    pub capacity: c_uint,
    /// Why the record failed, NULL while it has not.
    pub why: CText,
    /// The batch's string literals so far.
    pub strings: c_uint,
    /// Each literal's place in the pool.
    pub string_at: [c_uint; STRINGS_MAX],
    /// The literals (C's `char *pool`, UIBUILD_BATCH_MAX bytes).
    pool: Address,
    /// The pool's bytes used.
    pub pool_length: c_uint,
}

impl Writer {
    /// A writer not yet started (the capture's stack writer before uibuild_writer_start).
    pub const fn unstarted() -> Writer {
        Writer {
            b: Address::NULL,
            n: 0,
            capacity: 0,
            why: CText::NULL,
            strings: 0,
            string_at: [0; STRINGS_MAX],
            pool: Address::NULL,
            pool_length: 0,
        }
    }

    /// Aimed at the module's record buffer and record pool (uibuild_writer_start's two pointers).
    pub fn aim(&mut self) {
        self.b = Address::new(STATE.record_buffer.as_ptr() as usize);
        self.pool = Address::new(STATE.record_pool.as_ptr() as usize);
    }

    /// Where the record's bytes are.
    pub fn record(&self) -> Address {
        self.b
    }

    /// The pool's first `n` bytes, read only.
    pub fn pool_view(&self, n: usize) -> &[u8] {
        refer_slice(self.pool.as_c().cast_const(), n)
    }

    /// The record's bytes, all `capacity` of them.
    pub fn bytes(&mut self) -> &mut [u8] {
        slice_mut(self.b.as_c(), self.capacity as usize)
    }

    /// The string pool.
    pub fn pool(&mut self) -> &mut [u8] {
        slice_mut(self.pool.as_c(), BATCH_MAX)
    }
}

/// The writer C handed over (a NULL writer faults in C; here it ends the process).
fn writer<'a>(w: *mut Writer) -> &'a mut Writer {
    slice_mut(w, 1).first_mut().expect("uibuild_writer")
}

/// A record being read as C lays it out (C's uibuild_reader): the batch check and the apply make one over one
/// record of a slot's received batch; ui_construct reads its plan through it.
#[repr(C)]
pub struct RecordReader {
    /// The record's bytes (C's `const unsigned char *b`).
    b: Address,
    /// Their count.
    pub n: c_uint,
    /// The next byte's place.
    pub at: c_uint,
    /// Why the read stopped, NULL while it has not.
    pub why: CText,
    /// The slot's received batch (C's `uibuild_rx *`): its string pool and the earlier records' answers.
    rx: Address,
    /// 1 at the run, 0 the check pass (it only walks).
    pub run: c_int,
}

impl RecordReader {
    /// The record's bytes, all `n` of them.
    pub fn bytes(&self) -> &'static [u8] {
        refer_slice(self.b.as_c().cast_const(), self.n as usize)
    }

    /// A reader over `n` bytes at `at` of the batch of the received batch at `rx`; `run` builds, else walks.
    pub fn over(rx: Address, at: usize, n: u32, run: bool) -> RecordReader {
        RecordReader { b: buf_address(rx, at), n, at: 0, why: CText::NULL, rx, run: flag(run) }
    }

    /// The slot's received batch (a NULL batch faults in C; here it ends the process).
    pub fn rx(&mut self) -> &mut Rx {
        slice_mut(self.rx.as_c().cast::<Rx>(), 1).first_mut().expect("uibuild_rx")
    }
}

/// A row into C's `what` buffer of a step, begun only where C begins one.
pub struct What {
    /// The buffer (C's `char *what`).
    out: *mut c_char,
    /// Its bytes.
    capacity: usize,
}

impl What {
    /// The step's row buffer `buffer` (gate.ui_build_step's).
    pub fn of(buffer: &mut [u8]) -> What {
        What { out: buffer.as_mut_ptr().cast::<c_char>(), capacity: buffer.len() }
    }

    /// The row, begun (C's status_begin(what, capacity)).
    pub fn row(&self) -> Row<'static> {
        Row::begin_c(self.out, self.capacity)
    }
}

/// The address of slot index `index`'s received batch.
pub fn rx_address(index: usize) -> Address {
    Address::new(STATE.rx.as_ptr() as usize + index * size_of::<Rx>())
}

/// The received batch at `rx` (one of STATE.rx, or a test's): no other reference to it may be live.
pub fn rx_mut<'a>(rx: Address) -> &'a mut Rx {
    slice_mut(rx.as_c().cast::<Rx>(), 1).first_mut().expect("uibuild_rx")
}

/// The address of byte `at` of the batch of the received batch at `rx`.
pub fn buf_address(rx: Address, at: usize) -> Address {
    rx.offset(core::mem::offset_of!(Rx, buf) + at)
}

/// Claim `id` of C's table.
pub fn claim(id: u32) -> &'static Claim {
    refer(claim_entry(id)).expect("uibuild_claims")
}

/// Claim `id`'s spec letters.
pub fn claim_spec(id: u32) -> &'static [u8] {
    claim(id).spec.bytes().expect("uibuild_claim spec")
}

/// The test seam's entry answer as an address.
pub fn entry_address(entry: *mut c_void) -> Address {
    Address::new(entry as usize)
}

/// pilot_stock's FNV fold of `data` from `seed`.
pub fn fnv(data: &[u8], seed: u64) -> u64 {
    fnv_c(data.as_ptr(), data.len() as u32, seed)
}

/// The claim at `claim` (one of C's table), None for NULL.
pub fn claim_of(claim: ClaimRef) -> Option<&'static Claim> {
    refer(claim)
}

/// `claim`'s index in C's table.
pub fn claim_index(claim: &Claim) -> u32 {
    claim_index_c(claim)
}

/// `claim` runs in the slot's faction scope in factions mode (c_shared.h's scoped names).
pub fn claim_scoped(claim: &Claim) -> bool {
    claim_scoped_c(claim) != 0
}

/// `claim` moves people between ships or posts (c_shared.h's crew names).
pub fn claim_crew(claim: &Claim) -> bool {
    claim_crew_c(claim) != 0
}

/// The guard's argument `i` of the call saved at `frame` (ui_guard's uiguard_arg).
pub fn arg(frame: Address, i: usize) -> u64 {
    guard_arg(frame, i as u32)
}

/// X4's claimed function at guard index `index` called through the guard's trampoline with `a` (C calls through
/// the trampoline unguarded; a NULL trampoline faults in C, here it ends the process).
pub fn tramp_call(index: u32, a: &[u64; ARGS]) -> u64 {
    let call = tramp_of(index).as_c_fn::<TrampFn>().expect("uiguard_tramp");
    call(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11])
}

/// The confirm's plan (station `container`, `holomap`) into `w` (ui_construct's uicons_plan_out).
pub fn plan_out(w: &mut Writer, container: u64, holomap: u64) {
    plan_out_c(w, container, holomap);
}

/// The reason struct at `out` (`size` bytes) cleared, with the text at `text` as its first 8 bytes (C's memset and
/// memcpy into the menu's hidden struct).
pub fn struct_reason_out(out: Address, size: usize, text: u64) {
    slice_mut(out.as_c(), size).fill(0);
    out.store_plain::<u64>(text);
}

/// `n` bytes at `data` (a record's payload: the module's record buffer, the Lua record buffer, a test's bytes).
pub fn bytes_at(data: Address, n: usize) -> &'static [u8] {
    if n == 0 { &[] } else { refer_slice(data.as_c().cast_const(), n) }
}

/// Where slot index `index`'s faction ID is (its C string).
pub fn faction_id_address(index: usize) -> Address {
    Address::new(STATE.faction_id.as_ptr() as usize + index * FACTION_ID_BYTES)
}

/// Slot index `index`'s faction ID, the bytes before its zero.
pub fn faction_id_text(index: usize) -> &'static [u8] {
    cstr(faction_id_address(index).as_c().cast_const().cast::<c_char>()).unwrap_or_default()
}

/// ui_construct's apply of the received plan for slot `slot` on `station`: X4's answer; `skip` and `ran` as it
/// writes them.
pub fn plan_apply(slot: u32, station: u64, skip: &mut CText, ran: &mut c_int) -> u64 {
    let mut raw = skip.as_ptr();
    let answer = plan_apply_c(slot, station, &mut raw, ran);
    *skip = CText::from_c(raw);
    answer
}

/// GetBuildPlotSize / GetBuildPlotCenterOffset of `station` into the Coord3D at `out`.
pub fn coord_call(call: CoordFn, out: u64, station: u64) {
    let _ = call(Address::new(out as usize).as_c().cast::<c_void>(), station);
}

/// The C string at `address` (a pool literal), None for NULL.
pub fn text_at(address: u64) -> Option<&'static [u8]> {
    cstr(address as usize as *const c_char)
}

/// X4's reason text at `address`, at most `max` bytes, None for NULL (C's plain loads).
pub fn reason_text(address: u64, max: usize) -> Option<&'static [u8]> {
    cstr_bounded(address as usize as *const c_char, max)
}

/// The 8 bytes at `address` (C's memcpy from the hidden struct).
pub fn load_u64(address: u64) -> u64 {
    Address::new(address as usize).load_plain::<u64>()
}

/// The reader C handed over (a NULL reader faults in C; here it ends the process).
fn reader<'a>(r: *mut RecordReader) -> &'a mut RecordReader {
    slice_mut(r, 1).first_mut().expect("uibuild_reader")
}

/// The address of byte `offset` of the arena.
pub fn arena_address(offset: usize) -> Address {
    Address::new(STATE.arena.0.as_ptr() as usize + offset)
}

/// The address of byte `offset` of `x`'s string pool.
pub fn pool_address(x: &Rx, offset: usize) -> Address {
    Address::new(x.pool.as_ptr() as usize + offset)
}

/// The hidden struct's room of the decode's 'h'.
pub fn hidden_address() -> Address {
    Address::new(STATE.hidden.0.as_ptr() as usize)
}

/// The hidden struct's room zeroed.
pub fn hidden_clear() {
    STATE.hidden.0.fill(0);
}

/// A component reference out of a record resolved (ui_replay's uirep_resolve): 1 resolved (`runtime`), 0 gone, -1
/// the identities differ.
pub fn resolve(reference: &[u8; REF_BYTES], runtime: &mut u64) -> c_int {
    resolve_c(reference.as_ptr(), runtime)
}

/// A plan record out of `r` into ui_construct's received plan (ui_construct's uicons_gplan).
pub fn plan_read(r: &mut RecordReader) {
    let _ = plan_read_c(r);
}

/// An array read's block as C's `void *`, its count through `count`.
fn array_out(block: (Address, u32), count: *mut u32) -> *mut c_void {
    put(count, block.1);
    block.0.as_c().cast::<c_void>()
}

/// The component reference of runtime ID `id` (ui_replay's uirep_put_ref) into `reference`.
pub fn reference_of(reference: &mut [u8; REF_BYTES], id: u64) {
    reference_c(reference.as_mut_ptr(), id);
}

/// The claims of C's table (an array length by its C name).
const UIBUILD_CLAIMS: usize = CLAIMS;
/// The guard's table size.
const UIGUARD_MAX: usize = GUARD_MAX;
/// A slot's faction ID with its zero.
const UIBUILD_FACTION_ID_BYTES: usize = FACTION_ID_BYTES;
/// The player slots.
const PILOT_SLOTS: usize = SLOTS;
/// The refusals' ring.
const UIBUILD_RING: usize = RING;
/// The largest batch.
const UIBUILD_BATCH_CAP: usize = BATCH_CAP;
/// The most records of one batch.
const UIBUILD_RECORDS_CAP: usize = RECORDS_CAP;
/// The most string literals of one batch.
const UIBUILD_STRINGS_CAP: usize = STRINGS_CAP;
/// The reader's arena.
const UIBUILD_ARENA_BYTES: usize = ARENA_BYTES;
/// UIBUILD_PLOT_SIZE as the facts have it.
const PLOT_SIZE: u32 = lua::proposed::function::GET_BUILD_PLOT_SIZE.rva;
/// UIBUILD_PLOT_CENTER as the facts have it.
const PLOT_CENTER: u32 = lua::proposed::function::GET_BUILD_PLOT_CENTER_OFFSET.rva;

/// The text in a static text buffer of the module, as C's `const char *` sees it.
pub fn buffer_text<const N: usize>(buffer: &Cell<[u8; N]>) -> CText {
    CText::from_c(buffer.as_ptr().cast::<c_char>())
}

/// `body` with the caller's `why` (C's `const char **`): read when there is one, written back only when changed
/// (C writes only on those paths; a NULL `why` written faults as C's).
fn with_why<R>(why: *mut *const c_char, body: impl FnOnce(&mut CText) -> R) -> R {
    let before = refer(why.cast_const()).copied().unwrap_or(core::ptr::null());
    let mut text = CText::from_c(before);
    let answer = body(&mut text);
    if text.as_ptr() != before {
        put(why, text.as_ptr());
    }
    answer
}

/// `n` bytes at `data` (a part, from the replay or a test).
fn bytes_of<'a>(data: *const u8, n: c_uint) -> &'a [u8] {
    if n == 0 { &[] } else { refer_slice(data, n as usize) }
}

/// A part into the replay's queue as UIBUILD_OP_PART: nonzero when it was queued.
pub fn push_part(part: &[u8]) -> c_int {
    push_part_c(part.as_ptr(), part.len() as u32)
}

/// The FNV fold of slot index `slot`'s batch bytes from `seed` (pilot_stock's pstk_fnv).
pub fn batch_hash(slot: usize, seed: u64) -> u64 {
    batch_hash_c(slot as u32, seed)
}

/// Hex `text` into `out`: the byte count, None when it is not hex or too long.
pub fn unhex(text: &[u8], out: &mut [u8]) -> Option<u32> {
    let mut n = 0u32;
    let ok = unhex_c(text.as_ptr(), text.len(), out.as_mut_ptr(), out.len() as u32, &mut n);
    if ok != 0 { Some(n) } else { None }
}

/// Hex `text` into the Lua record buffer: the byte count, None when it is not hex or too long.
pub fn unhex_record(text: &[u8]) -> Option<u32> {
    STATE.lua_record.with_mut(|out| unhex(text, out))
}

/// Lua record `id` of the Lua record buffer's first `n` bytes into the open batch: nonzero when in, else `why`.
pub fn add_lua(id: u32, n: u32, scoped: bool, why: &mut CText) -> c_int {
    let data = Address::new(STATE.lua_record.as_ptr() as usize);
    flag(calls_capture::add_lua(id, data, n, scoped, why))
}

/// `length` bytes at `payload` in hex (pilot_hex) in the step's hex buffer (C's static buffer: valid until the
/// next step).
pub fn hex_of(payload: Address, length: c_uint) -> &'static [u8] {
    let hex = STATE.lua_hex.as_ptr().cast::<u8>();
    hex_c(payload, length, hex.cast::<c_char>());
    refer_slice(hex.cast_const(), 2 * length as usize)
}

/// A scripted plan of `spec` for station `runtime` (ui_construct): nonzero when captured, else `why`.
pub fn script_plan(runtime: u64, spec: &[u8], why: &mut CText) -> c_int {
    let mut raw = why.as_ptr();
    let answer = script_plan_c(runtime, spec.as_ptr(), &mut raw);
    *why = CText::from_c(raw);
    answer
}

/// The planned sequence's entry count (ui_construct's uicons_entries).
pub fn entry_count(planned: Address) -> usize {
    let mut count = 0usize;
    entries_c(planned, &mut count);
    count
}

/// Some(slot k's paint theme pointer) when player_settings is armed and slot k is ready, else None.
pub fn slot_paint_theme(slot: u32) -> Option<Address> {
    let mut raw: *mut c_void = core::ptr::null_mut();
    if slot_paint_theme_c(slot, &mut raw) != 0 { Some(Address::new(raw as usize)) } else { None }
}

x4::c_api! {
    module "presentation/ui/menus/ui_build" prefix x4ubld;
    state {
        uibuild_armed: c_int = STATE.armed;
        uibuild_factions: c_int = STATE.factions;
        uibuild_arm_why: CText = STATE.arm_why;
        uibuild_guard_of: [u16; UIBUILD_CLAIMS] = STATE.guard_of;
        uibuild_claim_at: [*const Claim; UIGUARD_MAX] = STATE.claim_at;
        uibuild_faction_id: [[c_char; UIBUILD_FACTION_ID_BYTES]; PILOT_SLOTS] = STATE.faction_id;
        uibuild_fn: Fns = STATE.fns;
        uibuild_ring: [Refusal; UIBUILD_RING] = STATE.ring;
        uibuild_ring_head: c_uint = STATE.ring_head;
        uibuild_ring_tail: c_uint = STATE.ring_tail;
        uibuild_captured: Volatile<i64> = STATE.captured;
        uibuild_refused: Volatile<i64> = STATE.refused;
        uibuild_batches_out: Volatile<i64> = STATE.batches_out;
        uibuild_parts_out: Volatile<i64> = STATE.parts_out;
        uibuild_dropped: Volatile<i64> = STATE.dropped;
        uibuild_parts_in: Volatile<i64> = STATE.parts_in;
        uibuild_torn: Volatile<i64> = STATE.torn;
        uibuild_batches_in: Volatile<i64> = STATE.batches_in;
        uibuild_records_ran: Volatile<i64> = STATE.records_ran;
        uibuild_records_skipped: Volatile<i64> = STATE.records_skipped;
        uibuild_lua_records: Volatile<i64> = STATE.lua_records;
        uibuild_checks: Volatile<i64> = STATE.checks;
        uicons_captured: Volatile<i64> = STATE.plan_captured;
        uicons_refused: Volatile<i64> = STATE.plan_refused;
        uicons_ran: Volatile<i64> = STATE.plan_ran;
        uicons_valid: Volatile<i64> = STATE.plan_valid;
        uicons_skipped: Volatile<i64> = STATE.plan_skipped;
        uicons_cid_rewound: Volatile<i64> = STATE.plan_ids_rewound;
        uicons_cid_rewinds: Volatile<i64> = STATE.plan_ids_rewinds;
        uicons_last_why: CText = STATE.plan_last_why;
        uibuild_own_scopes: Volatile<i64> = STATE.own_scopes;
        uibuild_open: [u8; UIBUILD_BATCH_CAP] = STATE.open;
        uibuild_open_length: c_uint = STATE.open_length;
        uibuild_open_records: c_uint = STATE.open_records;
        uibuild_open_strings: c_uint = STATE.open_strings;
        uibuild_open_claim: [u8; UIBUILD_RECORDS_CAP] = STATE.open_claim;
        uibuild_open_string_at: [c_uint; UIBUILD_STRINGS_CAP] = STATE.open_string_at;
        uibuild_open_pool: [c_char; UIBUILD_BATCH_CAP] = STATE.open_pool;
        uibuild_open_pool_length: c_uint = STATE.open_pool_length;
        uibuild_seq: u8 = STATE.seq;
        uibuild_flushing: c_int = STATE.flushing;
        uibuild_record_buffer: [u8; UIBUILD_BATCH_CAP] = STATE.record_buffer;
        uibuild_record_pool: [c_char; UIBUILD_BATCH_CAP] = STATE.record_pool;
        uibuild_tokens: [u64; UIBUILD_RECORDS_CAP] = STATE.tokens;
        uibuild_own_enter: Option<extern "C" fn(c_uint) -> c_int> = STATE.own_enter;
        uibuild_own_leave: Option<extern "C" fn(c_uint) -> c_int> = STATE.own_leave;
        uibuild_rx_slot: [Rx; PILOT_SLOTS] = STATE.rx;
        uibuild_frame_tick: u64 = STATE.frame_tick;
        uibuild_frame_hash: u64 = STATE.frame_hash;
        uibuild_frame_batches: c_uint = STATE.frame_batches;
        uibuild_arena: [u8; UIBUILD_ARENA_BYTES] = STATE.arena.0;
        uibuild_arena_used: c_uint = STATE.arena_used;
        uicons_cid_on: c_int = STATE.cid_on;
        uicons_ready: c_int = STATE.construct_ready;
    }
    functions {
        fn uibuild_note(what: *const c_char, why: *const c_char) =
            refusal_note::note(CText::from_c(what), CText::from_c(why));
        fn uibuild_flush(reason: *const c_char) -> c_int = {
            let _ = reason;
            flag(batch_flush::flush())
        };
        fn uibuild_before_push(op: c_uint) = batch_flush::before_push(op);
        fn uibuild_part_head() -> c_uint = batch_flush::part_head();
        fn uibuild_event_ok(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int = {
            let _ = slot;
            with_why(why, |why| flag(parts_join::event_ok(op, bytes_of(data, n), why)))
        };
        fn uibuild_part(slot: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            with_why(why, |why| match parts_join::part(slot, bytes_of(data, n), why) {
                parts_join::Part::Whole => 1,
                parts_join::Part::More => 0,
                parts_join::Part::Torn => -1,
                parts_join::Part::Stop => -2,
            });
        fn uibuild_lua_done(slot: c_uint, ok: c_int) -> c_int = flag(parts_join::lua_done(slot, ok != 0));
        fn uibuild_frame_text(tick: u64, out: *mut c_char, capacity: usize) -> c_int =
            rows_write::frame_text(&mut Row::begin_c(out, capacity), tick);
        fn uibuild_refusals_text(out: *mut c_char, capacity: usize) -> c_int =
            rows_write::refusals_text(slice_mut(out.cast::<u8>(), capacity));
        fn uibuild_status(out: *mut c_char, capacity: usize) -> c_int =
            rows_write::status(&mut Row::begin_c(out, capacity));
        fn uibuild_put(w: *mut Writer, data: *const c_void, n: c_uint) =
            record_write::put(writer(w), bytes_of(data.cast::<u8>(), n));
        fn uibuild_u8(w: *mut Writer, v: c_uint) = record_write::u8(writer(w), v);
        fn uibuild_u16(w: *mut Writer, v: c_uint) = record_write::u16(writer(w), v);
        fn uibuild_u32(w: *mut Writer, v: u32) = record_write::u32(writer(w), v);
        fn uibuild_u64(w: *mut Writer, v: u64) = record_write::u64(writer(w), v);
        fn uibuild_read_string(s: *const c_char, out: *mut c_char, length: *mut c_uint) -> c_int = {
            let mut text: record_write::Text = [0; _];
            match record_write::string_read(Address::new(s as usize), &mut text) {
                Some(n) => {
                    slice_mut(out.cast::<u8>(), n).copy_from_slice(&text[..n]);
                    put(length, n as c_uint);
                    1
                }
                None => 0,
            }
        };
        fn uibuild_string(w: *mut Writer, s: *const c_char, nullable: c_int) =
            record_write::string(writer(w), Address::new(s as usize), nullable != 0);
        fn uibuild_read(p: *const c_void, out: *mut c_void, n: usize, w: *mut Writer) -> c_int =
            flag(record_write::read_bytes(Address::new(p as usize), slice_mut(out.cast::<u8>(), n), writer(w)));
        fn uibuild_component(w: *mut Writer, id: u64, optional: c_int) =
            record_write::component(writer(w), id, optional != 0);
        fn uibuild_count(value: u64, w: *mut Writer) -> c_uint = record_write::count(value, writer(w));
        fn uibuild_macro2_out(w: *mut Writer, array: *const Macro2, n: u32) =
            loadout_write::macro2_write(writer(w), Address::new(array as usize), n);
        fn uibuild_group2_out(w: *mut Writer, array: *const Group2, n: u32) =
            loadout_write::group2_write(writer(w), Address::new(array as usize), n);
        fn uibuild_ammo_out(w: *mut Writer, array: *const Ammo, n: u32) =
            loadout_write::ammo_write(writer(w), Address::new(array as usize), n);
        fn uibuild_loadout_out(w: *mut Writer, p: *const c_void) =
            loadout_write::loadout_write(writer(w), Address::new(p as usize));
        fn uibuild_xfer2_out(w: *mut Writer, array: *const Transfer2, n: u32) =
            loadout_write::transfer2_write(writer(w), Address::new(array as usize), n);
        fn uibuild_typeids_out(w: *mut Writer, array: *const TypeId, n: u32) =
            loadout_write::type_ids_write(writer(w), Address::new(array as usize), n);
        fn uibuild_g8(r: *mut RecordReader) -> c_uint = record_read::u8(reader(r));
        fn uibuild_g16(r: *mut RecordReader) -> c_uint = record_read::u16(reader(r));
        fn uibuild_g32(r: *mut RecordReader) -> u32 = record_read::u32(reader(r));
        fn uibuild_g64(r: *mut RecordReader) -> u64 = record_read::u64(reader(r));
        fn uibuild_gbytes(r: *mut RecordReader, out: *mut c_void, n: c_uint) = {
            let out = if out.is_null() { None } else { Some(slice_mut(out.cast::<u8>(), n as usize)) };
            record_read::bytes(reader(r), out, n);
        };
        fn uibuild_alloc(r: *mut RecordReader, n: usize) -> *mut c_void =
            record_read::alloc(reader(r), n).as_c().cast::<c_void>();
        fn uibuild_gstring(r: *mut RecordReader, nullable: c_int) -> *const c_char =
            record_read::string(reader(r), nullable != 0).as_c().cast_const().cast::<c_char>();
        fn uibuild_gcomponent(r: *mut RecordReader, record: c_uint, out: *mut u64, gone: *mut c_int) -> c_int = {
            let mut mark = 0;
            let (answer, value) = record_read::component(reader(r), record, &mut mark);
            put(out, value);
            if mark != 0 {
                put(gone, mark);
            }
            answer
        };
        fn uibuild_gmacro2(r: *mut RecordReader, count: *mut u32) -> *mut c_void =
            array_out(loadout_read::macro2_read(reader(r)), count);
        fn uibuild_ggroup2(r: *mut RecordReader, count: *mut u32) -> *mut c_void =
            array_out(loadout_read::group2_read(reader(r)), count);
        fn uibuild_gammo(r: *mut RecordReader, count: *mut u32) -> *mut c_void =
            array_out(loadout_read::ammo_read(reader(r)), count);
        fn uibuild_gxfer2(r: *mut RecordReader, count: *mut u32) -> *mut c_void =
            array_out(loadout_read::transfer2_read(reader(r)), count);
        fn uibuild_gtypeids(r: *mut RecordReader, count: *mut u32) -> *mut c_void =
            array_out(loadout_read::type_ids_read(reader(r)), count);
        fn uibuild_batch_ok(x: *mut Rx, why: *mut *const c_char) -> c_int =
            with_why(why, |why| flag(batch_check::batch_ok(Address::new(x as usize), why)));
        fn uibuild_fold(x: *mut Rx, result: u64, ran: c_uint) = record_apply::fold(Address::new(x as usize), result, ran);
        fn uibuild_step(slot: c_uint, tick: u64, what: *mut c_char, capacity: usize, lua: *mut c_uint, payload: *mut *const u8, length: *mut c_uint, why: *mut *const c_char, scope: *mut c_int) -> c_int = {
            let step = record_apply::step(slot, tick, &What { out: what, capacity });
            put(scope, step.scope);
            if step.lua_set {
                put(lua, step.lua);
                put(payload, step.payload.as_c().cast_const());
                put(length, step.length);
            }
            if step.answer < 0 {
                put(why, step.why.as_ptr());
            }
            step.answer
        };
        fn uibuild_xmm(frame: *const u64, i: c_uint) -> u32 = arguments_encode::xmm(Address::new(frame as usize), i);
        fn uibuild_slot_refusal(c: *const Claim, slot: c_uint, arg: u64, why: *mut *const c_char) -> c_int =
            with_why(why, |why| flag(claims_refuse::slot_refusal(claim_of(c).expect("uibuild_claim"), slot, arg, why)));
        fn uibuild_other_ship(c: *const Claim, a: *const u64, slot: c_uint) -> c_int = {
            let a = refer_slice(a, ARGS).try_into().expect("uibuild_other_ship arguments");
            flag(claims_refuse::other_ship(claim_of(c).expect("uibuild_claim"), a, slot))
        };
        fn uibuild_append(kind: c_uint, id: c_uint, flags: c_uint, payload: *const u8, length: c_uint, strings: *mut Writer) -> c_int = {
            let strings = refer(strings.cast_const());
            calls_capture::append(kind, id, flags, Address::new(payload as usize), length, strings)
        };
        fn uibuild_writer_start(w: *mut Writer) = calls_capture::writer_start(writer(w));
        fn uibuild_claim_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int =
            match calls_capture::claim_decide(index, Address::new(frame as usize)) {
                Some(answer) => {
                    put(ret, answer);
                    1
                }
                None => 0,
            };
        fn uibuild_add_lua(id: c_uint, payload: *const u8, length: c_uint, scoped: c_int, why: *mut *const c_char) -> c_int =
            with_why(why, |why| flag(calls_capture::add_lua(id, Address::new(payload as usize), length, scoped != 0, why)));
        fn uibuild_capture_plot(station_id: u64, sector_id: u64, plot_box: *const u8, transform: *const u8) -> c_int =
            flag(calls_capture::capture_plot(station_id, sector_id, Address::new(plot_box as usize), Address::new(transform as usize)));
        fn uibuild_pins() -> c_int = flag(claims_arm::pins());
        fn uibuild_arm_using(factions: c_int) -> c_int = claims_arm::arm_using(factions);
        fn uibuild_faction_ids(csv: *const c_char) -> c_int = flag(claims_arm::faction_ids(cstr(csv)));
    }
    lua {
        lua_ui_build = lua_export::ui_build;
        lua_ui_build_add = lua_export::ui_build_add;
        lua_ui_build_flush = lua_export::ui_build_flush;
        lua_ui_build_part = lua_export::ui_build_part;
        lua_ui_build_step = lua_export::ui_build_step;
        lua_ui_build_lua_done = lua_export::ui_build_lua_done;
        lua_ui_build_plan = lua_export::ui_build_plan;
        lua_ui_build_planned = lua_export::ui_build_planned;
        lua_ui_build_plot = lua_export::ui_build_plot;
        lua_ui_build_frame = lua_export::ui_build_frame;
        lua_ui_build_status = lua_export::ui_build_status;
        lua_ui_build_refusals = lua_export::ui_build_refusals;
    }
    imports {
        fn command_note(slot: u32, id: u64) = "mpp_cmd_note(slot, id)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn ui_thread() -> u32 = "(uint32_t)ui_thread";
        fn tick() -> u64 = "(uint64_t)stats.issued";
        fn families() -> u32 = "(uint32_t)uirep_families";
        fn replay_armed() -> c_int = "uirep_armed";
        fn replaying() -> c_long = "InterlockedCompareExchange(&uirep_replaying, 0, 0)";
        fn queue_room() -> u32 = "(uint32_t)(UIREP_QUEUE - uirep_queue_count)";
        fn push_part_c(data: *const u8, n: u32) -> c_int = "uirep_push(UIBUILD_OP_PART, data, n)";
        fn async_fail(why: CText) = "uirep_async_fail(why)";
        fn component_of(runtime: u64) -> Address = "(unsigned char *)uirep_component(runtime)";
        fn task_mark(id: u64, player_as: *const u8) -> u32 = "uibuild_task_mark(id, (const char *)player_as)";
        fn check_of(runtime: u64) -> u64 = "(uint64_t)uirep_check_of(runtime)";
        fn reference_c(reference: *mut u8, runtime: u64) = "uirep_put_ref(reference, runtime)";
        fn guard_armed() -> c_int = "uiguard_armed";
        fn guard_installed() -> c_int = "uiguard_installed";
        fn guard_count() -> u32 = "(uint32_t)uiguard_count";
        fn guard_entry_names(index: u32, claim: u32) -> c_int = "(int)(uiguard_tab[index].kind == UIGUARD_FFI && !strcmp(uiguard_tab[index].name, uibuild_claims[claim].name))";
        fn unclaim_all() = "uiguard_unclaim(uibuild_claim_decide)";
        fn claim_guard(index: u32) -> c_int = "uiguard_claim(index, uibuild_claim_decide)";
        fn claim_why() -> CText = "uiguard_claim_why";
        fn claim_name(claim: u32) -> CText = "uibuild_claims[claim].name";
        fn claim_family(claim: u32) -> u32 = "(uint32_t)uibuild_claims[claim].family";
        fn claim_entry(claim: u32) -> *const Claim = "&uibuild_claims[claim]";
        fn is_plan_claim(what: CText) -> c_int = "!strcmp(what, UIBUILD_PLAN_CLAIM)";
        fn pin_count() -> u32 = "(uint32_t)UIBUILD_PINS";
        fn pin_holds(i: u32) -> c_int = "hash_ok(X4P(uibuild_pin_table[i].rva), uibuild_pin_table[i].size, uibuild_pin_table[i].sha)";
        fn pin_rva(i: u32) -> u32 = "uibuild_pin_table[i].rva";
        fn set_pin_failed(rva: u32) = "(void)(pin_failed_rva = rva)";
        fn pin_failed() -> u32 = "(uint32_t)pin_failed_rva";
        fn construct_pins() -> c_int = "uicons_pins()";
        fn construct_bind() = "uicons_bind_image()";
        fn construct_reset() = "uicons_reset()";
        fn cid_counter() -> u64 = "(uint64_t)*uicons_cid_counter()";
        fn is_container(object: Address) -> c_int = "uicons_is(object, UICONS_IS_CLASS_SLOT, UICONS_CLASS_CONTAINER)";
        fn planned(object: Address) -> Address = "(unsigned char *)uicons_planned(object)";
        fn entries_c(planned: Address, count: *mut usize) = "(void)uicons_entries(planned, count)";
        fn fingerprint(planned: Address) -> u64 = "uicons_fingerprint(planned)";
        fn script_plan_c(runtime: u64, spec: *const u8, why: *mut *const c_char) -> c_int = "uicons_script_plan(runtime, (const char *)spec, why)";
        fn unhex_c(text: *const u8, length: usize, out: *mut u8, capacity: u32, n: *mut u32) -> c_int = "pstk_unhex((const char *)text, length, out, capacity, n)";
        fn hex_c(data: Address, n: u32, out: *mut c_char) = "pilot_hex(data, n, out)";
        fn batch_hash_c(slot: u32, seed: u64) -> u64 = "pstk_fnv(uibuild_rx_slot[slot].buf, uibuild_rx_slot[slot].length, seed)";
        fn resolve_c(reference: *const u8, runtime: *mut u64) -> c_int = "uirep_resolve(reference, runtime, &(unsigned char *){NULL})";
        fn plan_read_c(r: *mut RecordReader) -> c_int = "uicons_gplan(r)";
        fn lua_family(id: u32) -> u32 = "(uint32_t)uibuild_lua_family[id]";
        fn guard_entry(claim: u32) -> Address = "(unsigned char *)X4B(pnat_base, uiguard_tab[uibuild_guard_of[claim]].rva)";
        fn fnv_c(data: *const u8, n: u32, seed: u64) -> u64 = "pstk_fnv(data, n, seed)";
        fn trade_wanted() -> c_int = "uitrade_wanted()";
        fn scope_enter(slot: u32) -> c_int = "uitrade_scope_enter(slot)";
        fn scope_leave() -> c_int = "uitrade_scope_leave()";
        fn call_enter(slot: u32) -> c_int = "mpp_call_enter(slot)";
        fn expect_push(slot: u32, name: CText) -> u64 = "mpp_expect_push(slot, name)";
        fn expect_cancel(token: u64) = "mpp_expect_cancel(token)";
        fn call_leave(slot: u32) -> c_int = "mpp_call_leave(slot)";
        fn plan_apply_c(slot: u32, station: u64, skip: *mut *const c_char, ran: *mut c_int) -> u64 = "uicons_apply(slot, station, skip, ran)";
        fn plan_base() -> u64 = "uicons_rx_base()";
        fn guard_arg(frame: Address, i: u32) -> u64 = "uiguard_arg((const uint64_t *)frame, i)";
        fn guard_size(index: u32) -> u32 = "(uint32_t)uiguard_tab[index].size";
        fn guard_check_only(index: u32) -> c_int = "(int)uiguard_tab[index].checkonly";
        fn tramp_of(index: u32) -> Address = "(unsigned char *)uiguard_tramp[index]";
        fn capture_slot() -> u32 = "(uint32_t)pstk_capture_slot";
        fn own_armed() -> c_int = "mpp_armed";
        fn other_slot_ship(runtime: u64, slot: u32) -> c_int = "uirep_other_slot_ship(runtime, slot)";
        fn ship_held_other(runtime: u64, slot: u32) -> c_int = "uirep_ship_held_other(runtime, slot)";
        fn slot_faction(slot: u32) -> Address = "(unsigned char *)uitrade_slot_faction(slot)";
        fn player_faction() -> Address = "(unsigned char *)*uitrade_player_faction()";
        fn unit_company(number: u64) -> Address = "(unsigned char *)uifac_unit_company(number)";
        fn owner_of(object: Address) -> Address = "(unsigned char *)uitrade_owner(object)";
        fn claim_index_c(claim: *const Claim) -> u32 = "(uint32_t)(claim - uibuild_claims)";
        fn claim_scoped_c(claim: *const Claim) -> c_int = "uibuild_claim_scoped(claim)";
        fn claim_crew_c(claim: *const Claim) -> c_int = "uibuild_claim_crew(claim)";
        fn plan_out_c(w: *mut Writer, container: u64, holomap: u64) = "uicons_plan_out(w, container, holomap)";
        fn plot_pins() -> c_int = "uibuild_plot_pins()";
        fn plot_install() -> c_int = "uibuild_plot_install()";
        fn plot_run(station: u64, sector: u64, plot_box: *const u8, transform: *const u8) =
            "uibuild_plot_run(station, sector, plot_box, transform)";
        fn player_object() -> Address = "pnat_player()";
        fn slot_paint_theme_c(slot: c_uint, out: *mut *mut c_void) -> c_int =
            "pss_slot_paint_theme(slot, out)";
    }
    constants {
        UIBUILD_TASKS = x4_needs::TASKS;
        UIBUILD_TASK_STRIDE = x4_needs::TASK_STRIDE;
        UIBUILD_TASK_LISTS = x4_needs::TASK_LISTS;
        UIBUILD_TASK_MAX = x4_needs::TASK_MAX;
        UIBUILD_PART_HEAD = PART_HEAD;
        UIREP_EVENT_FIT = EVENT_FIT;
        UIREP_EVENT_MAX = EVENT_MAX;
        UIBUILD_PART_DATA = PART_DATA;
        UIBUILD_PARTS_MAX = PARTS_MAX;
        UIBUILD_BATCH_MAX = BATCH_MAX;
        UIBUILD_BATCH_CAP = BATCH_CAP;
        UIBUILD_VERSION = VERSION;
        UIBUILD_HEAD = HEAD;
        UIBUILD_RECORDS_MAX = RECORDS_MAX;
        UIBUILD_RECORDS_CAP = RECORDS_CAP;
        UIBUILD_STRINGS_MAX = STRINGS_MAX;
        UIBUILD_STRINGS_CAP = STRINGS_CAP;
        UIBUILD_RING = RING;
        UIBUILD_LUA_MAX = LUA_MAX;
        UIBUILD_KIND_PLOT = KIND_PLOT;
        UIBUILD_PLOT_BOX_BYTES = PLOT_BOX_BYTES;
        UIBUILD_PLOT_XFORM_BYTES = PLOT_XFORM_BYTES;
        UIBUILD_FACTION_ID = FACTION_ID;
        UIBUILD_FACTION_ID_BYTES = FACTION_ID_BYTES;
        UIBUILD_ARENA_BYTES = ARENA_BYTES;
        UIBUILD_CLAIMS = CLAIMS;
        PILOT_SLOTS = SLOTS;
        UIGUARD_MAX = GUARD_MAX;
        UIREP_QUEUE = QUEUE;
        UIBUILD_OP_PART = OP_PART;
        UIREP_FAMILY_BUILD = FAMILY_BUILD;
        UIREP_FAMILY_ASSETS = FAMILY_ASSETS;
        UIBUILD_FAMILIES = FAMILIES;
        UIBUILD_RX_IDLE = RX_IDLE;
        UIBUILD_RX_PARTS = RX_PARTS;
        UIBUILD_RX_READY = RX_READY;
        UIBUILD_RX_LUA = RX_LUA;
        UIBUILD_RECORD_HEAD = RECORD_HEAD;
        UIBUILD_STRING_MAX = STRING_MAX;
        UIBUILD_ARRAY_MAX = ARRAY_MAX;
        UIBUILD_STR_NEW = STR_NEW;
        UIBUILD_STR_NULL = STR_NULL;
        UIBUILD_REF_ZERO = REF_ZERO;
        UIBUILD_REF_ID = REF_ID;
        UIBUILD_REF_RESULT = REF_RESULT;
        UIBUILD_ARGS = ARGS;
        UIBUILD_FLAG_AFTER = FLAG_AFTER;
        UIBUILD_FLAG_SCOPED = FLAG_SCOPED;
        UIBUILD_RET_VOID = RET_VOID;
        UIBUILD_RET_BOOL = RET_BOOL;
        UIBUILD_RET_U64 = RET_U64;
        UIBUILD_RET_REASON = RET_REASON;
        UIBUILD_RET_STRUCT_REASON = RET_STRUCT_REASON;
        UIBUILD_SLOTS_INVENTORY = SLOTS_INVENTORY;
        UIBUILD_SLOTS_INVENTORY_ARG = SLOTS_INVENTORY_ARG;
        UIBUILD_SLOTS_TASK6_PAINT = SLOTS_TASK6_PAINT;
        UIBUILD_PLAYER_PAINT = PLAYER_PAINT;
        UIBUILD_PRED_TRUE = PRED_TRUE;
        UIBUILD_PRED_CHECK = PRED_CHECK;
        UIBUILD_PRED_TOKEN = PRED_TOKEN;
        UIBUILD_PRED_BIND = PRED_BIND;
        UIBUILD_TOKEN = TOKEN;
        UIREP_REF = REF_BYTES;
        UIBUILD_PLOT_SIZE = PLOT_SIZE;
        UIBUILD_PLOT_CENTER = PLOT_CENTER;
    }
    layouts {
        type uibuild_fns = Fns { entry: entry, plot_size: plot_size, plot_center: plot_center };
        type uibuild_refusal = Refusal { tick: tick, what: what, why: why };
        type uibuild_rx = Rx {
            state: state, seq: seq, count: count, next: next, length: length, buf: buf, at: at, record: record,
            records: records, results: results, ran: ran, strings: strings, string_at: string_at, pool: pool,
            pool_length: pool_length, hash: hash,
        };
        type uibuild_claim = Claim {
            name: name, family: family, spec: spec, ret: ret, pred: pred, slots: slots, arg: arg, after: after,
        };
        type uibuild_writer = Writer {
            b: b, n: n, capacity: capacity, why: why, strings: strings, string_at: string_at, pool: pool,
            pool_length: pool_length,
        };
        type uibuild_wsetting = WeaponSetting { ammo: ammo, mode: mode };
        type uibuild_macro2 = Macro2 { macro: macro_name, type: kind, slot: slot, optional: optional, setting: setting };
        type uibuild_group2 = Group2 {
            macro: macro_name, path: path, group: group, count: count, optional: optional, setting: setting,
        };
        type uibuild_ammo = Ammo { macro: macro_name, amount: amount, optional: optional };
        type uibuild_software = Software { ware: ware };
        type uibuild_vmacro = VirtualMacro { macro: macro_name, optional: optional };
        type uibuild_crewdata = CrewData { role: role, count: count, optional: optional };
        type uibuild_xfer2 = Transfer2 { role: role, seed: seed, amount: amount, price: price };
        type uibuild_typeid = TypeId { id: id, type: kind };
        type uibuild_reader = RecordReader { b: b, n: n, at: at, why: why, rx: rx, run: run };
        type uibuild_actor = Actor { entity: entity, personcontrollable: person_controllable, seed: seed };
        type uibuild_xfer = Transfer { role: role, seed: seed, amount: amount };
    }
    c_includes {
        // Kept C part: native HoloMap build-plot move hook (apply_build_plot_placement).
        "presentation/ui/menus/ui_build/c_kept_plot.h";
    }
}
