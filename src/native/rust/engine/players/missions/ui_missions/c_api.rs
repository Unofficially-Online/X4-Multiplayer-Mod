//! What the C unit sees of the UI missions module while C code still reads it (tools/dev/rust_shell.py), and what
//! it asks of C: the UI replay, the UI guard, pilot stock's hex codec, missions per player, conversation owners,
//! the MD media's interaction sequence, the name tables kept in C (ui_missions/c_shared.h).
use core::ffi::{c_char, c_int, c_uint, c_void};

use crate::win_ffi::c_long;
use x4::c::*;
use x4::lua::Lua;
use x4::state::CText;
use x4::{Address, Row, data};

use super::references_resolve::Resolved;
use super::state::STATE;
use super::types;
use super::types::{
    ABORT, ACTIVE, BRIEFING_START, BRIEFING_STOP, C_ANSWER, C_BACK, C_CANCEL, C_HIRE_MONEY, C_PROCEED,
    C_RETURN, C_SELECT, C_START, C_SUB, C_UNSUSPEND, CLAIM_WHY_BYTES, CONV_GLOBALS, CONV_KINDS, INTERACT,
    KINDS, PIN_WHY_BYTES, RAW_OFFERS_MAX, REF, RING, TEXTURE_BYTES, TEXTURE_MAX, has_identity,
};
use super::{
    calls_encode, cues_find, events_verify, kinds_find, lua_export, managers_read, missions_apply,
    missions_arm, persons_hand, pins_verify, references_encode, references_resolve, rows_write, status_write,
};
use crate::determinism::scripts::md::cue_name;

/// The longest event the UI replay stages (its UIREP_EVENT_MAX).
pub const EVENT_MAX: usize = 200;
/// The UI replay's op of a mission event (UIREP_OP_MISSION).
pub const OP_MISSION: u32 = 0x48;
/// The UI replay's op of an events family call, SignalObject among them (UIREP_OP_LUA_GLOBAL).
pub const OP_SIGNAL: u32 = 0x47;
/// The UI replay's op of a conversation event (UIREP_OP_CONVERSATION).
pub const OP_CONVERSATION: u32 = 0x49;
/// The UI replay's family bit 'missions' (UIREP_FAMILY_MISSIONS).
pub const FAMILY_MISSIONS: u32 = 2048;
/// The UI replay's family bit 'conversation' (UIREP_FAMILY_CONVERSATION).
pub const FAMILY_CONVERSATION: u32 = 16384;
/// The UI guard's group 'missions', a bit number (UIGUARD_G_MISSIONS).
pub const GROUP_MISSIONS: u32 = 8;
/// The UI guard's group 'conversation', a bit number (UIGUARD_G_CONVERSATION).
pub const GROUP_CONVERSATION: u32 = 10;
/// Slots 1..N (pilot_inputs' PILOT_SLOTS).
pub const PLAYER_SLOTS: u32 = 8;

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

/// uirep_push(op, data, n) of the whole slice: 1 staged, 0 refused (the replay noted why).
pub fn push(op: u32, data: &[u8]) -> c_int {
    push_raw(op, data.as_ptr(), data.len() as c_uint)
}

/// The mission export `k`'s name: uimis_exports[k].name, a C table tests read; the handover's (persons_hand), which is
/// no entry there; "?" for a number that names none, so no number reads past the table.
pub fn export_name(k: u8) -> CText {
    match k {
        types::PERSON => CText::of(persons_hand::NAME),
        _ if usize::from(k) < KINDS => export_name_raw(c_uint::from(k)),
        _ => CText::of(c"?"),
    }
}

/// The conversation global `k`'s name (uimis_conv_names[k], a C table tests read).
pub fn conversation_name(k: u8) -> CText {
    conversation_name_raw(c_uint::from(k))
}

/// The runtime ID of the object `reference` (REF bytes) names on this PC, 0 when it is not here, another one has its ID or
/// it was sent without its identity.
pub fn component_here(reference: &[u8]) -> u64 {
    let (mut runtime, mut component) = (0, Address::NULL);
    if has_identity(reference) && component_raw(reference.as_ptr(), &mut runtime, &mut component) == 1 {
        runtime
    } else {
        0
    }
}

/// The reference of the object with runtime ID `runtime`, None when it is not here or has no identity to travel with.
pub fn component_reference(runtime: u64) -> Option<[u8; REF]> {
    let mut reference = [0; REF];
    put_ref_raw(reference.as_mut_ptr(), runtime);
    (runtime != 0 && component_here(&reference) == runtime).then_some(reference)
}

/// The script module's name at `at` into `out` through npc_string_with and this module's reader: false when
/// unreadable.
pub fn module_name(at: usize, out: &mut [u8; 96]) -> bool {
    module_name_raw(at, out.as_mut_ptr().cast::<c_char>(), out.len()) != 0
}

/// MD::Cue's vtable in this image.
pub fn cue_vtable() -> usize {
    x4::image::address(data::cue::global::VTABLE.rva).value()
}

/// A static cue's path key, the same on every PC (determinism/scripts/md/cue_name), None when it has none.
pub fn static_key(at: usize) -> Option<u64> {
    cue_name::path_key(Reader::GATE.0.expect("read_local"), cue_vtable(), at)
}

/// A static cue's path in words into `out`: its length.
pub fn static_path(at: usize, out: &mut [u8]) -> Option<usize> {
    cue_name::path_text(Reader::GATE.0.expect("read_local"), cue_vtable(), at, out)
}

/// A Lua call's first number argument through the reader set at arming, None when the Lua state (a guard
/// argument) is NULL or no reader is set.
pub fn read_lua_number(state: u64) -> Option<f64> {
    let state = Opaque::of_value(state as usize);
    if state.is_null() {
        return None;
    }
    STATE.lua_number.get().map(|number| number(state, 1))
}

/// The capture's reader of a Lua call's number argument, handed to arming (uimis_lua_tonumber).
pub extern "C" fn lua_tonumber(state: Opaque, index: c_int) -> f64 {
    Lua::from_c(state.value() as *mut c_void).number(index)
}

/// StartBriefing's texture argument read at most TEXTURE_MAX + 1 bytes far (C's strnlen), None for NULL.
pub fn texture_text(at: u64) -> Option<&'static [u8]> {
    cstr_bounded(at as usize as *const c_char, TEXTURE_MAX + 1)
}

/// The briefing texture buffer's address, StartBriefing's first argument.
pub fn texture_address() -> u64 {
    field_pointer::<[u8; TEXTURE_BYTES], _>(&STATE.texture) as usize as u64
}

/// The claim refusal's text as C's `const char *`.
pub fn claim_why_text() -> CText {
    CText::from_c(field_pointer::<[u8; CLAIM_WHY_BYTES], _>(&STATE.claim_why_text).cast::<c_char>())
}

/// The pin refusal's text as C's `const char *`.
pub fn pin_why_text() -> CText {
    CText::from_c(field_pointer::<[u8; PIN_WHY_BYTES], _>(&STATE.pin_why_text).cast::<c_char>())
}

/// pstk_unhex of Lua's text (NULL when absent) into `out`: false when it is no hex of at most out's length.
pub fn unhex<const N: usize>(text: Option<&[u8]>, out: &mut [u8; N], n: &mut u32) -> bool {
    let (at, length) = match text {
        Some(text) => (text.as_ptr().cast::<c_char>(), text.len()),
        None => (core::ptr::null(), 0),
    };
    unhex_raw(at, length, out.as_mut_ptr(), N as c_uint, n) != 0
}

/// pilot_hex of a reference into `out`: 24 hex digits and a 0.
pub fn hex(input: &[u8; REF], out: &mut [u8; 2 * REF + 1]) {
    hex_raw(input.as_ptr(), REF as c_uint, out.as_mut_ptr().cast::<c_char>());
}

/// strtoull(text, NULL, 10) of Lua's text (Lua keeps a 0 after every string).
pub fn parse_decimal(text: &[u8]) -> u64 {
    parse_decimal_raw(text.as_ptr().cast::<c_char>())
}

/// The guard's question for a claimed entry (uiguard_claim's handler).
fn claim_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int {
    flag(calls_encode::encode_claimed(index, Address::new(frame as usize), Word::from_c(ret).expect("ret")))
}

/// uimis_put_cue: the reference into C's 12-byte buffer, written only when the ID names a readable cue.
fn put_cue(out: *mut u8, id: u64) -> c_int {
    let mut reference = [0u8; REF];
    if !references_encode::encode_reference(&mut reference, id) {
        return 0;
    }
    let out: &mut [u8; REF] = slice_mut(out, REF).try_into().expect("out");
    *out = reference;
    1
}

/// uimis_resolve: C's 12 bytes resolved, the ID into `*id` (0 first, as C).
fn resolve(input: *const u8, id: *mut u64) -> c_int {
    let id = Word::from_c(id).expect("id");
    id.set(0);
    let input: &[u8; REF] = slice(input, REF).try_into().expect("in");
    let mut value = 0u64;
    let resolved: Resolved = references_resolve::resolve_reference(input, &mut value);
    id.set(value);
    resolved.as_c()
}

/// uimis_conv_state: both out-values written as C writes them.
fn conv_state(state: *mut c_int, current: *mut c_int) -> c_int {
    let state = Word::from_c(state).expect("state");
    let current = Word::from_c(current).expect("current");
    let (mut s, mut c) = (0, 0);
    let ok = managers_read::read_conversation(&mut s, &mut c);
    state.set(s);
    current.set(c);
    flag(ok)
}

/// uimis_event_ok: 1, or 0 and `*why`.
fn event_ok(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int {
    match events_verify::verify_event(slot, op, slice(data, n as usize)) {
        Ok(()) => 1,
        Err(reason) => {
            Why::from_c(why).set(reason);
            0
        }
    }
}

/// uimis_run in a C buffer of `capacity` bytes.
fn run(slot: c_uint, data: *const u8, n: c_uint, what: *mut c_char, capacity: usize) -> c_int {
    missions_apply::apply_mission(slot, slice(data, n as usize), slice_mut(what.cast::<u8>(), capacity))
}

/// A row function's buffer as a slice (a status function's C contract).
fn text_out<'a>(out: *mut c_char, capacity: usize) -> &'a mut [u8] {
    slice_mut(out.cast::<u8>(), capacity)
}

/// uimis_raw_offers into C's buffer (NULL allowed when cap == 0).
fn raw_offers_c(out: *mut u64, cap: c_uint) -> c_int {
    if out.is_null() || cap == 0 {
        return managers_read::read_raw_offers(&mut []);
    }
    managers_read::read_raw_offers(slice_mut(out, cap as usize))
}

x4::c_api! {
    module "players/missions/ui_missions" prefix x4uimis;
    state {
        uimis_fn: [Option<extern "C" fn(u64, u64, u64) -> u64>; 6] = STATE.functions;
        uimis_lua_number: Option<extern "C" fn(Opaque, c_int) -> f64> = STATE.lua_number;
        uimis_armed: c_int = STATE.armed;
        uimis_why: CText = STATE.why;
        uimis_row_head: c_uint = STATE.row_head;
        uimis_row_tail: c_uint = STATE.row_tail;
        uimis_pins_checked: c_int = STATE.pins_checked;
        uimis_answers: Volatile<i64> = STATE.counts.answers;
        uimis_captured: [Volatile<i64>; 6] = STATE.counts.captured;
        uimis_conv_captured: [Volatile<i64>; 9] = STATE.counts.conv_captured;
        uimis_applied: Volatile<i64> = STATE.counts.applied;
        uimis_gone: Volatile<i64> = STATE.counts.gone;
        uimis_unmapped: Volatile<i64> = STATE.counts.unmapped;
        uimis_rows_lost: Volatile<i64> = STATE.counts.rows_lost;
        uimis_offer_talks: Volatile<i64> = STATE.counts.offer_talks;
        uimis_offer_monitor: c_int = STATE.offer_monitor;
    }
    functions {
        fn uimis_send_dialog(kind: c_uint) -> c_int = flag(calls_encode::send_dialog(kind));
        fn uimis_read(from: *const c_void, to: *mut c_void, n: usize) -> c_int =
            (Reader::GATE.0.expect("read_local"))(from, to, n);
        fn uimis_cue(id: u64) -> Address = cues_find::cue(id);
        fn uimis_put_cue(out: *mut u8, id: u64) -> c_int = put_cue(out, id);
        fn uimis_resolve(input: *const u8, id: *mut u64) -> c_int = resolve(input, id);
        fn uimis_manager(rva: c_uint) -> Address = managers_read::read_manager(rva);
        fn uimis_raw_offers(out: *mut u64, cap: c_uint) -> c_int = raw_offers_c(out, cap);
        fn uimis_conv_state(state: *mut c_int, current: *mut c_int) -> c_int = conv_state(state, current);
        fn uimis_conv_kind_of(name: *const c_char) -> c_uint = kinds_find::find_conversation_kind(CText::from_c(name));
        fn uimis_guard(name: *const c_char, lua: c_int, frame: *const u64, ret: *mut u64) -> c_int =
            flag(calls_encode::encode_call(CText::from_c(name), lua != 0, Address::new(frame as usize), Word::from_c(ret).expect("ret")));
        fn uimis_claim(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int = claim_decide(index, frame, ret);
        fn uimis_claim_entries() -> c_int = flag(missions_arm::arm_entries());
        fn uimis_event_ok(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            event_ok(slot, op, data, n, why);
        fn uimis_run(slot: c_uint, data: *const u8, n: c_uint, what: *mut c_char, capacity: usize) -> c_int =
            run(slot, data, n, what, capacity);
        fn uimis_pins() -> c_int = flag(pins_verify::verify_pins());
        fn uimis_ready() -> c_int = flag(missions_arm::verify_ready());
        fn uimis_arm(number: Option<extern "C" fn(Opaque, c_int) -> f64>) -> c_int = flag(missions_arm::arm(number));
        fn uimis_rows_text(out: *mut c_char, capacity: usize) -> c_int =
            rows_write::write_rows_text(text_out(out, capacity));
        fn uimis_frame_text(out: *mut c_char, capacity: usize) -> c_int =
            status_write::write_frame_text(text_out(out, capacity));
        fn uimis_state_text(out: *mut c_char, capacity: usize) -> c_int =
            status_write::write_state(&mut Row::begin_c(out, capacity));
        fn uimis_status(out: *mut c_char, capacity: usize) -> c_int =
            status_write::write_status(&mut Row::begin_c(out, capacity));
    }
    lua {
        lua_ui_missions = lua_export::ui_missions;
        lua_ui_missions_push = lua_export::ui_missions_push;
        lua_ui_missions_run = lua_export::ui_missions_run;
        lua_ui_missions_cue_ref = lua_export::ui_missions_cue_ref;
        lua_ui_missions_cue_resolve = lua_export::ui_missions_cue_resolve;
        lua_ui_missions_frame = lua_export::ui_missions_frame;
        lua_ui_missions_state = lua_export::ui_missions_state;
        lua_ui_missions_status = lua_export::ui_missions_status;
        lua_ui_missions_rows = lua_export::ui_missions_rows;
        lua_raw_mission_offers = lua_export::raw_mission_offers;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn image_base() -> Address = "pnat_base";
        fn replay_armed() -> c_int = "uirep_armed";
        fn families() -> c_uint = "uirep_families";
        fn has_find() -> c_int = "(uirep_fn.find != NULL)";
        fn find(map: Address, id: u64) -> Address = "(unsigned char *)uirep_fn.find((void *)map, id, 0)";
        fn push_raw(op: c_uint, data: *const u8, length: c_uint) -> c_int = "uirep_push(op, data, length)";
        fn note_refusal(what: CText, why: CText) = "uirep_note_refusal(what, why)";
        fn stale_bump() = "(void)InterlockedIncrement64(&uirep_stale)";
        fn replaying() -> c_long = "InterlockedCompareExchange(&uirep_replaying, 0, 0)";
        fn async_fail(why: CText) = "uirep_async_fail(why)";
        fn guard_armed() -> c_int = "uiguard_armed";
        fn guard_groups() -> c_uint = "uiguard_groups";
        fn guard_count() -> c_uint = "uiguard_count";
        fn guard_max() -> c_uint = "UIGUARD_MAX";
        fn entry_name(index: c_uint) -> CText = "uiguard_tab[index].name";
        fn entry_is_lua(index: c_uint) -> c_int = "(uiguard_tab[index].kind == UIGUARD_LUA)";
        fn claim(index: c_uint) -> c_int = "uiguard_claim(index, uimis_claim)";
        fn unclaim() = "uiguard_unclaim(uimis_claim)";
        fn claim_why() -> CText = "uiguard_claim_why";
        fn guard_arg(frame: Address, i: c_uint) -> u64 = "uiguard_arg((const uint64_t *)(void *)frame, i)";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn played_slots() -> c_uint = "pilot_slots_played((uint64_t)stats.issued)";
        fn unhex_raw(text: *const c_char, length: usize, out: *mut u8, capacity: c_uint, n: &mut u32) -> c_int = "pstk_unhex(text, length, out, capacity, n)";
        fn hex_raw(input: *const u8, size: c_uint, out: *mut c_char) = "pilot_hex(input, size, out)";
        fn missions_per_player() -> c_int = "mpp_armed";
        fn local_slot() -> c_uint = "mpp_local_slot()";
        fn mission_owner(id: u64) -> c_uint = "mpp_mission_owner(id)";
        fn slot_dead(slot: c_uint) -> c_int = "pilot_slots[slot - 1].dead != 0";
        fn call_enter(slot: c_uint) -> c_int = "mpp_call_enter(slot)";
        fn call_leave(slot: c_uint) -> c_int = "mpp_call_leave(slot)";
        fn course_end(slot: c_uint) = "mpp_course_end(slot)";
        fn one_enter() -> c_uint = "mpp_a1_enter(0)";
        fn one_leave() = "mpp_a1_leave()";
        fn conversation_owners() -> c_int = "cvo_armed";
        fn owner_may(slot: c_uint) -> c_int = "cvo_may(slot)";
        fn talk_is_free() -> c_int = "cvo_free()";
        fn talk_clicked_since(tick: u64) -> c_uint = "cvo_clicked_since(tick)";
        fn next_talk_alone(slot: c_uint) = "cvo_next_alone(slot)";
        fn talk_is_alone(slot: c_uint) -> c_int = "cvo_alone(slot)";
        fn interaction_seq(id: c_int) -> c_uint = "mdv_interaction_seq(id)";
        fn offer_interaction(id: c_int) -> u64 = "mdv_offer_interaction(id)";
        fn module_name_raw(at: usize, out: *mut c_char, capacity: usize) -> c_int = "npc_string_with(uimis_read, at, out, capacity)";
        fn mix(x: u64) -> u64 = "lockstep_mix(x)";
        fn issued() -> u64 = "(uint64_t)stats.issued";
        fn set_pin_failed(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn pin_failed() -> c_uint = "pin_failed_rva";
        fn export_name_raw(k: c_uint) -> CText = "uimis_exports[k].name";
        fn conversation_name_raw(k: c_uint) -> CText = "uimis_conv_names[k]";
        fn put_ref_raw(out: *mut u8, runtime: u64) = "uirep_put_ref(out, runtime)";
        fn component_raw(reference: *const u8, runtime: &mut u64, component: &mut Address) -> c_int = "uirep_resolve(reference, runtime, component)";
        fn parse_decimal_raw(text: *const c_char) -> u64 = "(uint64_t)strtoull(text, NULL, 10)";
    }
    constants {
        UIMIS_ABORT = ABORT;
        UIMIS_ACTIVE = ACTIVE;
        UIMIS_INTERACT = INTERACT;
        UIMIS_BRIEFING_START = BRIEFING_START;
        UIMIS_BRIEFING_STOP = BRIEFING_STOP;
        UIMIS_KINDS = KINDS;
        UIMIS_C_START = C_START;
        UIMIS_C_SUB = C_SUB;
        UIMIS_C_PROCEED = C_PROCEED;
        UIMIS_C_RETURN = C_RETURN;
        UIMIS_C_CANCEL = C_CANCEL;
        UIMIS_C_UNSUSPEND = C_UNSUSPEND;
        UIMIS_C_SELECT = C_SELECT;
        UIMIS_C_BACK = C_BACK;
        UIMIS_CONV_KINDS = CONV_KINDS;
        UIMIS_CONV_GLOBALS = CONV_GLOBALS;
        UIMIS_C_ANSWER = C_ANSWER;
        UIMIS_C_SKIPLINE = types::C_SKIPLINE;
        UIMIS_C_OFFER = types::C_OFFER;
        UIMIS_C_HIRE_MONEY = C_HIRE_MONEY;
        UIMIS_REF = REF;
        UIMIS_TEXTURE_MAX = TEXTURE_MAX;
        UIMIS_RING = RING;
        UIMIS_OP_MISSION = OP_MISSION;
        UIMIS_OP_CONVERSATION = OP_CONVERSATION;
        UIREP_EVENT_MAX = EVENT_MAX;
        UIREP_FAMILY_MISSIONS = FAMILY_MISSIONS;
        UIREP_FAMILY_CONVERSATION = FAMILY_CONVERSATION;
        UIGUARD_G_MISSIONS = GROUP_MISSIONS;
        UIGUARD_G_CONVERSATION = GROUP_CONVERSATION;
        PILOT_SLOTS = PLAYER_SLOTS;
        UIMIS_MISSION_MANAGER = data::mission_manager::global::INSTANCE.rva;
        UIMIS_OFFERS = data::mission_manager::OFFERS;
        UIMIS_OFFER_SIZE = data::mission_offer::proposed::SIZE;
        UIMIS_RAW_OFFERS_MAX = RAW_OFFERS_MAX;
        UIMIS_MISSIONS = data::mission_manager::MISSIONS;
        UIMIS_MISSION_SIZE = data::mission_entry::proposed::SIZE;
        UIMIS_CONVERSATION_MANAGER = data::conversation_manager::global::INSTANCE.rva;
        UIMIS_CONV_STATE = data::conversation_manager::STATE;
        UIMIS_CONV_CURRENT = data::conversation_manager::CURRENT;
        UIMIS_CUE_DEFINITION = data::cue::DEFINITION;
        UIMIS_DEFINITION_MODULE = data::cue_definition::proposed::MODULE;
        UIMIS_MODULE_NAME = data::script_module::proposed::NAME;
        UIREP_MAP = data::universe_id::global::MAP.rva;
        SCRIPT_RNG_CUE_VT = data::cue::global::VTABLE.rva;
    }
}
