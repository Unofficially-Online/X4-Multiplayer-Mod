//! What the C unit sees of the UI inventory family while C code still reads it (tools/dev/rust_shell.py), and
//! what it asks of C: the UI guard, the UI replay, ui_faction's string copy, pilot native and pilot stock.
use core::ffi::{c_char, c_int, c_uint};

use x4::c::*;
use x4::state::CText;
use x4::{Address, Row, data};

use super::state::STATE;
use super::types::{
    ARM_WHY_BYTES, CALLS, DROP_EVENTS, DROP_WARES, DROP_WARES_MAX, KIND_DROP, KIND_DROP_PART, RECORD_ITEMS,
    RECORD_MAX, TAG_FALSE, TAG_NIL, TAG_NUMBER, TAG_STRING, TAG_TRUE, WARE_MAX,
};
use super::{
    claims_resolve, drops_encode, entries_find, inventory_arm, lua_export, records_write, scopes_set,
    status_write,
};

/// The longest event the UI replay stages (its UIREP_EVENT_MAX).
pub const EVENT_MAX: usize = 200;
/// A single queued event must fit beside the tick's other inputs.
pub const EVENT_FIT: usize = 160;
/// The longest string ui_faction's copy carries (its UIFAC_STRING_MAX); buffers hold one more byte.
pub const FACTION_STRING_MAX: usize = 254;
/// Slots 1..N (pilot_inputs' PILOT_SLOTS).
pub const PLAYER_SLOTS: u32 = 8;

/// X4's UIWareAmount, DropInventory's ware list entry (uiinv_ware_amount, 16 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WareAmount {
    /// The ware's id text.
    pub ware: *const c_char,
    /// How many.
    pub amount: i32,
}

/// A complete wire event of a drop (uiinv_drop_piece).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DropPiece {
    /// Valid bytes in the event.
    pub length: u32,
    /// The kind, item count and encoded arguments.
    pub data: [u8; EVENT_FIT],
}

/// Starting point for a batch validated before the first push.
pub const EMPTY_PIECE: DropPiece = DropPiece { length: 0, data: [0; EVENT_FIT] };

/// Where a refusal's reason goes (C's `const char **why`).
#[derive(Clone, Copy)]
struct Why(Word<usize>);

impl Why {
    /// The reason pointer C handed over; C writes through it without a check.
    fn from_c(why: *mut *const c_char) -> Self {
        Self(Word::from_c(why.cast::<usize>()).expect("why"))
    }

    /// C's `*why = "..."`.
    fn set(self, text: &'static core::ffi::CStr) {
        self.0.set(text.as_ptr() as usize);
    }
}

/// ui_faction's uifac_cstr: X4's C string at `s` copied into `out` with its length; false when unreadable or
/// longer than FACTION_STRING_MAX.
pub fn faction_cstr(s: Address, out: &mut [u8; FACTION_STRING_MAX + 1], length: &mut u32) -> bool {
    faction_cstr_raw(s, out.as_mut_ptr(), length) != 0
}

/// uirep_push(UIINV_OP_CLICK, data, n) of the whole slice.
pub fn push(data: &[u8]) -> c_int {
    push_raw(data.as_ptr(), data.len() as c_uint)
}

/// The recorded export `c`'s name (uiinv_calls[c].name, a C table tests read).
pub fn call_name(c: usize) -> CText {
    call_name_raw(c as c_uint)
}

/// The recorded export `c`'s argument letters (uiinv_calls[c].spec).
pub fn call_spec(c: usize) -> CText {
    call_spec_raw(c as c_uint)
}

/// The menu's answer to the recorded export `c` (uiinv_call_answer[c]).
pub fn call_answer(c: usize) -> u8 {
    call_answer_raw(c as c_uint)
}

/// The arming refusal's text "ui_inventory_<why>:<name>" written into the state's buffer (C's snprintf).
pub fn arm_why_write(why: CText, name: CText) {
    arm_why_write_raw(field_pointer::<[u8; ARM_WHY_BYTES], _>(&STATE.arm_why_text).cast::<u8>(), why, name);
}

/// The arming refusal's text as C's `const char *`.
pub fn arm_why_text() -> CText {
    CText::from_c(field_pointer::<[u8; ARM_WHY_BYTES], _>(&STATE.arm_why_text).cast::<c_char>())
}

/// DropInventory's arguments into `out` (UIREP_EVENT_MAX bytes, the callers' buffers): the length, or 0 with
/// `*why` written.
fn drop_event(
    lockbox: *const c_char,
    wares: *const WareAmount,
    count: u64,
    out: *mut u8,
    why: *mut *const c_char,
) -> c_uint {
    let out = slice_mut(out, EVENT_MAX);
    match drops_encode::drop_event(Address::new(lockbox as usize), Address::new(wares as usize), count, out) {
        Ok(n) => n as c_uint,
        Err(reason) => {
            Why::from_c(why).set(reason);
            0
        }
    }
}

/// Encode the full selection in the caller's piece array, reporting the same reason as capture.
fn drop_events(
    lockbox: *const c_char,
    wares: *const WareAmount,
    count: u64,
    out: *mut DropPiece,
    why: *mut *const c_char,
) -> c_uint {
    let lockbox = Address::new(lockbox as usize);
    let wares = Address::new(wares as usize);
    match drops_encode::drop_events(lockbox, wares, count, slice_mut(out, DROP_EVENTS)) {
        Ok(n) => n as c_uint,
        Err(reason) => {
            Why::from_c(why).set(reason);
            0
        }
    }
}

/// Closes a click's scope: `*lost` written, the record's rows answered.
fn scope_end(lost: *mut c_int) -> *const c_char {
    let answer = scopes_set::end();
    Word::from_c(lost).expect("lost").set(answer);
    field_pointer::<[c_char; RECORD_MAX], _>(&STATE.record).cast_const().cast::<c_char>()
}

/// The status row in a C buffer: what status_length answers.
fn status(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    status_write::status(&mut row);
    row.length()
}

x4::c_api! {
    module "players/inventory/ui_inventory" prefix x4uiinv;
    state {
        uiinv_drop_index: c_uint = STATE.drop_index;
        uiinv_call_index: [c_uint; 11] = STATE.call_index;
        uiinv_armed: c_int = STATE.armed;
        uiinv_scope_open: c_int = STATE.scope_open;
        uiinv_record_lost: c_int = STATE.record_lost;
        uiinv_record: [c_char; 20480] = STATE.record;
        uiinv_record_length: c_uint = STATE.record_length;
        uiinv_why: CText = STATE.why;
        uiinv_drops_captured: Volatile<i64> = STATE.counts.drops_captured;
        uiinv_drops_refused: Volatile<i64> = STATE.counts.drops_refused;
        uiinv_drop_parts: Volatile<i64> = STATE.counts.drop_parts;
        uiinv_scopes: Volatile<i64> = STATE.counts.scopes;
        uiinv_recorded: Volatile<i64> = STATE.counts.recorded;
        uiinv_lost: Volatile<i64> = STATE.counts.lost;
    }
    functions {
        fn uiinv_arm() -> c_int = flag(inventory_arm::arm());
        fn uiinv_scope_begin() -> c_int = flag(scopes_set::begin());
        fn uiinv_scope_end(lost: *mut c_int) -> *const c_char = scope_end(lost);
        fn uiinv_claim_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int =
            claims_resolve::claim_decide(index, Address::new(frame as usize), Word::from_c(ret).expect("ret"));
        fn uiinv_drop_event(lockbox: *const c_char, wares: *const WareAmount, count: u64, out: *mut u8, why: *mut *const c_char) -> c_uint =
            drop_event(lockbox, wares, count, out, why);
        fn uiinv_drop_events(lockbox: *const c_char, wares: *const WareAmount, count: u64, out: *mut DropPiece, why: *mut *const c_char) -> c_uint =
            drop_events(lockbox, wares, count, out, why);
        fn uiinv_record_call(c: c_uint, frame: *const u64) -> c_int =
            flag(records_write::record_call(c as usize, Address::new(frame as usize)));
        fn uiinv_entry_of(name: *const c_char) -> c_uint = entries_find::entry_of(CText::from_c(name));
        fn uiinv_status(out: *mut c_char, capacity: usize) -> c_int = status(out, capacity);
    }
    lua {
        lua_ui_inventory = lua_export::ui_inventory;
        lua_ui_inventory_scope = lua_export::ui_inventory_scope;
        lua_ui_inventory_player = lua_export::ui_inventory_player;
        lua_ui_inventory_status = lua_export::ui_inventory_status;
        lua_ui_inventory_kinds = lua_export::ui_inventory_kinds;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn inventory_kinds() -> c_uint = "UIINV_KINDS";
        fn ui_thread() -> c_uint = "ui_thread";
        fn native_live() -> c_int = "pnat_is_live()";
        fn image_base() -> Address = "pnat_base";
        fn capturing() -> c_int = "pstk_capturing";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn missions_per_player() -> c_int = "mpp_armed";
        fn replay_armed() -> c_int = "uirep_armed";
        fn queue_fits(n: c_uint) -> c_int = "uirep_queue_count + n <= UIREP_QUEUE";
        fn inventory_family() -> c_int = "((uirep_families & UIREP_FAMILY_INVENTORY) != 0)";
        fn push_raw(data: *const u8, length: c_uint) -> c_int = "uirep_push(UIINV_OP_CLICK, data, length)";
        fn note_refusal(what: CText, why: CText) = "uirep_note_refusal(what, why)";
        fn slot_player(slot: c_uint) -> Address = "(unsigned char *)uirep_slot_player(slot)";
        fn guard_armed() -> c_int = "uiguard_armed";
        fn guard_count() -> c_uint = "uiguard_count";
        fn guard_max() -> c_uint = "UIGUARD_MAX";
        fn guard_entry_is(index: c_uint, name: CText) -> c_int = "(uiguard_tab[index].kind == UIGUARD_FFI && uiguard_tab[index].name && !strcmp(uiguard_tab[index].name, name))";
        fn guard_arg(frame: Address, i: c_uint) -> u64 = "uiguard_arg((const uint64_t *)(void *)frame, i)";
        fn claim(index: c_uint) -> c_int = "uiguard_claim(index, uiinv_claim_decide)";
        fn unclaim() = "uiguard_unclaim(uiinv_claim_decide)";
        fn claim_why() -> CText = "uiguard_claim_why";
        fn faction_cstr_raw(s: Address, out: *mut u8, length: &mut u32) -> c_int = "uifac_cstr((const char *)s, (char *)out, length)";
        fn call_name_raw(c: c_uint) -> CText = "uiinv_calls[c].name";
        fn call_spec_raw(c: c_uint) -> CText = "uiinv_calls[c].spec";
        fn call_answer_raw(c: c_uint) -> u8 = "uiinv_call_answer[c]";
        fn arm_why_write_raw(out: *mut u8, why: CText, name: CText) = "(void)snprintf((char *)out, 96, \"ui_inventory_%s:%s\", why, name)";
    }
    constants {
        UIINV_KIND_DROP = KIND_DROP;
        UIINV_KIND_DROP_PART = KIND_DROP_PART;
        UIINV_DROP_WARES_MAX = DROP_WARES_MAX;
        UIINV_DROP_EVENTS = DROP_EVENTS;
        UIINV_TAG_FALSE = TAG_FALSE;
        UIINV_TAG_TRUE = TAG_TRUE;
        UIREP_EVENT_FIT = EVENT_FIT;
        UIINV_WARE_MAX = WARE_MAX;
        UIINV_DROP_WARES = DROP_WARES;
        UIINV_TAG_NIL = TAG_NIL;
        UIINV_TAG_NUMBER = TAG_NUMBER;
        UIINV_TAG_STRING = TAG_STRING;
        UIINV_CALLS = CALLS;
        UIINV_RECORD_MAX = RECORD_MAX;
        UIINV_RECORD_ITEMS = RECORD_ITEMS;
        UIREP_EVENT_MAX = EVENT_MAX;
        UIFAC_STRING_MAX = FACTION_STRING_MAX;
        PILOT_SLOTS = PLAYER_SLOTS;
        PNAT_UNIVERSE = data::universe::global::INSTANCE.rva;
        UIREP_ID = data::component::RUNTIME_ID.offset;
    }
    layouts {
        type uiinv_ware_amount = WareAmount { ware: ware, amount: amount };
        type uiinv_drop_piece = DropPiece { length: length, data: data };
    }
}
