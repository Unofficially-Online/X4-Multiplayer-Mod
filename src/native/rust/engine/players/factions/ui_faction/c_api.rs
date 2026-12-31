//! What the C unit sees of the faction family while C code still reads it (tools/dev/rust_shell.py), and the
//! module's C neighbours (the UI replay, the UI guard, the trade family, player settings, faction present).
use core::ffi::c_void;

use x4::c::*;
use x4::{Address, CText, data};

use super::claims::COUNT as CLAIM_COUNT;
use super::state::{PIN_COUNT, STATE};
use super::types::{
    ARGS, ARRAY_MAX, Blacklist, Claim, DEPTH_MAX, FactionSetting, FightRule, KIND_BLACKLIST, KIND_FIGHT,
    KIND_NONE, KIND_TRADE, KINDS, Logo, Mapping, PAD_AGAIN, PART_DATA, PART_HEAD, PARTS_MAX, PLACE,
    PRED_TOKEN, PRED_TRUE, PRED_VOID, Pin, RECORD_MAX, RET_BOOL, RET_ID, RET_LUA, RET_VOID, RING, RX_IDLE,
    RX_PARTS, RX_READY, Refusal, Rx, STR_NULL, STRING_MAX, Supply, TOKEN, TOKEN_MASK, TOKENS, TREE_MAX,
    TradeRule, Weapon,
};
use super::x4_needs::{FLAGS, FLEET_COMPANY, FLEET_UNITS, FLEETS, NOTIFICATION_MANAGER};
use super::{
    claims_encode, faction_arm, fleets_find, lua_export, passes_verify, pins_verify, receipt_write,
    records_apply, records_decode, status_write, tokens_resolve, view_set,
};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS).
pub const PLAYER_SLOTS: u32 = 8;
/// An event's bytes the replay's queue takes (ui_replay's UIREP_EVENT_FIT).
pub const REPLAY_EVENT_FIT: u32 = 160;
/// An event's bytes at most (ui_replay's UIREP_EVENT_MAX).
pub const REPLAY_EVENT_MAX: u32 = 200;
/// The replay queue's events (ui_replay's UIREP_QUEUE).
pub const REPLAY_QUEUE: u32 = crate::presentation::ui::replay::ui_replay::QUEUE_CAPACITY;
/// A component reference's bytes (ui_replay's UIREP_REF).
pub const REPLAY_REF: u32 = 12;
/// The UI guard's entries at most (ui_guard's UIGUARD_MAX).
pub const GUARD_ENTRIES_MAX: u32 = 320;
/// The guard entry kind of an FFI export (ui_guard's UIGUARD_FFI).
pub const GUARD_KIND_FFI: u32 = 0;
/// The guard's group of X4's readers (ui_guard's UIGUARD_G_READS).
pub const GUARD_GROUP_READS: u32 = 15;
/// The faction family's bit (pilot_inputs' UIREP_FAMILY_FACTION).
pub const FAMILY_FACTION: u32 = 32768;
/// The Lua-run op of a part (ui_replay's UIFAC_OP_PART).
pub const OP_PART: u32 = 0x5a;

/// C's `const uifac_pin *` (the pin table checked).
pub type PinTablePointer = *const Pin;
/// C's `void *(*entry)(unsigned claim)` (a test's stand-in for where a claimed function is).
pub type EntryFn = Option<extern "C" fn(c_uint) -> *mut c_void>;

/// The pin table's rows as C points at them (uifac_pin_tab, uifac_pin_count).
pub fn pin_entries() -> &'static [Pin] {
    let (table, count) = (STATE.pin_table_at.get(), STATE.pin_count.get() as usize);
    // C reads uifac_pin_tab[0] whenever the count is not 0: a NULL table faults there.
    assert!(count == 0 || !table.is_null(), "uifac_pin_tab");
    refer_slice(table, count)
}

/// Where a test's stand-in says a claimed function is; None without a stand-in (uifac_fn.entry).
pub fn entry_stand_in(claim: u32) -> Option<Address> {
    let entry = STATE.entry_fn.get()?;
    Some(Address::new(entry(claim) as usize))
}

/// The decode arena's address.
pub fn arena_address() -> Address {
    Address::new(field_pointer::<[u8; super::types::ARENA_BYTES], _>(&STATE.arena.bytes) as usize)
}

/// A C string's address as a value (an argument for X4).
pub fn text_address(text: CText) -> Address {
    Address::new(text.as_ptr() as usize)
}

/// The C string at an address of ours (the arena), NULL for 0.
pub fn text_at(at: Address) -> CText {
    CText::from_c(at.value() as *const c_char)
}

/// A state text buffer as C's `const char *`.
fn buffer_text<const N: usize>(buffer: &x4::Cell<[u8; N]>) -> CText {
    CText::from_c(field_pointer::<[u8; N], _>(buffer).cast::<c_char>())
}

/// The missing claim's text (arm_using's static).
pub fn missing_text() -> CText {
    buffer_text(&STATE.missing)
}

/// The failed pin's text (arm's static).
pub fn pin_why_text() -> CText {
    buffer_text(&STATE.pin_why)
}

/// The run's faction ID (the Lua run's static).
pub fn self_text() -> CText {
    buffer_text(&STATE.self_text)
}

/// The Lua half's verdict (the Lua run's static).
pub fn verdict_text() -> CText {
    buffer_text(&STATE.verdict)
}

/// The Lua run's answer, kept for uirep_async_fail.
pub fn what_text() -> CText {
    buffer_text(&STATE.what)
}

/// pstk_fnv over `bytes` from `h`.
pub fn fnv(bytes: &[u8], h: u64) -> u64 {
    fnv_c(bytes.as_ptr(), bytes.len(), h)
}

/// pstk_unhex of Lua's text into `out`; its length into `n`.
pub fn unhex(text: &[u8], out: &mut [u8], n: &mut u32) -> c_int {
    unhex_c(text.as_ptr().cast(), text.len(), out.as_mut_ptr(), out.len() as c_uint, n)
}

/// uirep_push of one event.
pub fn push(op: u32, data: &[u8]) -> c_int {
    push_c(op, data.as_ptr(), data.len() as c_uint)
}

/// uirep_put_ref of a runtime ID into a reference.
pub fn put_ref(out: &mut [u8; 12], runtime: u64) {
    put_ref_c(out.as_mut_ptr(), runtime);
}

/// uirep_get_ref of a reference: the runtime ID, its check into `check`.
pub fn get_ref(reference: &[u8; 12], check: &mut u32) -> u64 {
    get_ref_c(reference.as_ptr(), check)
}

/// uirep_resolve of a reference: 1 resolved (`runtime`), 0 gone, -1 the identities differ.
pub fn resolve(reference: &[u8; 12], runtime: &mut u64) -> c_int {
    let mut component: *mut u8 = core::ptr::null_mut();
    resolve_c(reference.as_ptr(), runtime, &mut component)
}

/// uiguard_empty_record: the struct the claimed call answers with, empty, where its caller wants it.
pub fn empty_record(index: u32, frame: Address) -> u64 {
    empty_record_c(index, frame.value() as *const u64)
}

/// uiguard_arg: the claimed call's argument `i` from the guard's frame.
pub fn guard_arg(frame: Address, i: u32) -> u64 {
    guard_arg_c(frame.value() as *const u64, i)
}

/// pss_entity_own: a settings scope's values of the player entity.
pub fn settings_entity_own(flags: &mut [u8; 3], loadout: &mut u32) -> c_int {
    settings_entity_own_c(flags.as_mut_ptr(), loadout)
}

/// pss_frame_text into the rest of a receipt.
pub fn settings_frame_text(out: &mut [u8]) -> c_int {
    settings_frame_text_c(out.as_mut_ptr().cast(), out.len())
}

/// An out-parameter C writes through unchecked: NULL ends the process as C's write would fault.
fn out_param<T>(pointer: *mut T, name: &str) -> *mut T {
    assert!(!pointer.is_null(), "{name}");
    pointer
}

/// uifac_claim_decide's arguments for the module.
fn claim_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int {
    claims_encode::claim_decide(index, Address::new(frame as usize), Word::from_c(ret))
}

/// The caller's bytes; None for a NULL pointer, which the module faults on where C reads it.
fn given_bytes<'a>(data: *const u8, n: c_uint) -> Option<&'a [u8]> {
    if data.is_null() { None } else { Some(refer_slice(data, n as usize)) }
}

/// uifac_event_ok's arguments for the module.
fn event_ok(op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int {
    let mut text = CText::NULL;
    let ok = records_decode::event_ok(op, given_bytes(data, n), n, &mut text);
    if !ok {
        put(out_param(why, "uifac_event_ok why"), text.as_ptr());
    }
    flag(ok)
}

/// uifac_part's arguments for the module.
fn part(slot: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int {
    let mut text = CText::NULL;
    let why = out_param(why, "uifac_part why");
    let r = records_decode::part(slot, given_bytes(data, n), n, &mut text);
    put(why, text.as_ptr());
    r
}

/// uifac_ready_subject's arguments for the module.
fn ready_subject(slot: c_uint, name: *mut *const c_char, runtime: *mut u64) -> c_int {
    let mut text = CText::NULL;
    let mut id = 0u64;
    let runtime = out_param(runtime, "uifac_ready_subject runtime");
    let name = out_param(name, "uifac_ready_subject name");
    let r = records_decode::ready_subject(slot, &mut text, &mut id);
    put(runtime, id);
    put(name, text.as_ptr());
    r
}

/// uifac_run's arguments for the module.
fn run(
    slot: c_uint,
    faction: *const c_char,
    refused: *const c_char,
    what: *mut c_char,
    capacity: usize,
) -> c_int {
    // C's first status_word writes through `what` whenever the capacity is not 0.
    assert!(capacity == 0 || !what.is_null(), "uifac_run what");
    let what = slice_mut(what.cast::<u8>(), capacity);
    records_apply::apply(slot, CText::from_c(faction), CText::from_c(refused), what)
}

/// uifac_frame_text's arguments for the module.
fn frame_text(out: *mut c_char, capacity: usize, with_hash: c_int) -> c_int {
    // C's first snprintf writes through `out` whenever the capacity is not 0 (declared: after the slot reads).
    assert!(capacity == 0 || !out.is_null(), "uifac_frame_text out");
    receipt_write::frame_text(slice_mut(out.cast::<u8>(), capacity), with_hash != 0)
}

/// uifac_cstr's arguments for the module (callers pass UIFAC_STRING_MAX + 1 bytes).
fn cstr(s: *const c_char, out: *mut c_char, length: *mut c_uint) -> c_int {
    let out = slice_mut(out.cast::<u8>(), STRING_MAX as usize + 1);
    let out: &mut [u8; STRING_MAX as usize + 1] = out.try_into().expect("uifac_cstr out");
    let mut n = 0u32;
    let ok = claims_encode::cstr(Address::new(s as usize), out, &mut n);
    if ok {
        put(out_param(length, "uifac_cstr length"), n);
    }
    flag(ok)
}

x4::c_api! {
    module "players/factions/ui_faction" prefix x4uifac;
    state {
        uifac_arm_why: CText = STATE.arm_why;
        uifac_armed: c_int = STATE.armed;
        uifac_captured: Volatile<i64> = STATE.captured;
        uifac_claims: [Claim; 57] = STATE.claims;
        uifac_guard_of: [u16; 57] = STATE.guard_of;
        uifac_hash: u64 = STATE.hash;
        uifac_manager_rva: [c_uint; 4] = STATE.manager_rva;
        uifac_map: [Mapping; 256] = STATE.map;
        uifac_map_count: c_uint = STATE.map_count;
        uifac_map_next: c_uint = STATE.map_next;
        uifac_pin_count: c_uint = STATE.pin_count;
        uifac_pin_tab: *const Pin = STATE.pin_table_at;
        uifac_pin_table: [Pin; 12] = STATE.pin_table;
        uifac_pins_checked: c_int = STATE.pins_checked;
        uifac_rx_slot: [Rx; 8] = STATE.rx;
        uifac_token_seq: c_uint = STATE.token_seq;
        uifac_view_open: c_int = STATE.view_open;
        uifac_view_saved: *mut c_void = STATE.view_saved;
        uifac_view_settings: c_int = STATE.view_settings;
        uifac_views_nested: Volatile<i64> = STATE.views_nested;
        uifac_why: CText = STATE.why;
    }
    functions {
        fn uifac_arm_using() -> c_int = flag(faction_arm::arm_using());
        fn uifac_claim_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int =
            claim_decide(index, frame, ret);
        fn uifac_event_ok(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            { let _ = slot; event_ok(op, data, n, why) };
        fn uifac_frame_text(out: *mut c_char, capacity: usize, with_hash: c_int) -> c_int =
            frame_text(out, capacity, with_hash);
        fn uifac_is_token(v: i32) -> c_int = flag(tokens_resolve::is_token(v));
        fn uifac_part(slot: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            part(slot, data, n, why);
        fn uifac_pass(tick: u64) -> c_int = flag(passes_verify::pass(tick));
        fn uifac_pins() -> c_int = flag(pins_verify::pins());
        fn uifac_unit_company(number: u64) -> *mut c_void =
            fleets_find::unit_company(number).map_or(0, |company| company.value()) as *mut c_void;
        fn uifac_player_faction() -> *mut c_void = view_set::player_faction().value() as *mut c_void;
        fn uifac_ready() -> c_int = flag(faction_arm::ready());
        fn uifac_ready_subject(slot: c_uint, name: *mut *const c_char, runtime: *mut u64) -> c_int =
            ready_subject(slot, name, runtime);
        fn uifac_refusals_text(out: *mut c_char, capacity: usize) -> c_int =
            receipt_write::refusals_text(slice_mut(out.cast::<u8>(), capacity));
        fn uifac_run(slot: c_uint, faction: *const c_char, refused: *const c_char, what: *mut c_char,
                     capacity: usize) -> c_int = run(slot, faction, refused, what, capacity);
        fn uifac_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn uifac_view_enter() -> c_int = view_set::enter();
        fn uifac_view_leave() -> c_int = view_set::restore();
        fn uifac_cstr(s: *const c_char, out: *mut c_char, length: *mut c_uint) -> c_int = cstr(s, out, length);
    }
    lua {
        lua_ui_faction_pins = lua_export::ui_faction_pins;
        lua_ui_faction = lua_export::ui_faction;
        lua_ui_faction_part = lua_export::ui_faction_part;
        lua_ui_faction_run = lua_export::ui_faction_run;
        lua_ui_faction_frame = lua_export::ui_faction_frame;
        lua_ui_faction_state = lua_export::ui_faction_state;
        lua_ui_faction_status = lua_export::ui_faction_status;
        lua_ui_faction_refusals = lua_export::ui_faction_refusals;
        lua_ui_faction_view = lua_export::ui_faction_view;
    }
    imports {
        fn issued() -> u64 = "stats.issued";
        fn ui_thread() -> c_uint = "ui_thread";
        fn image_base() -> Address = "pnat_base";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn fnv_c(b: *const u8, n: usize, h: u64) -> u64 = "pstk_fnv(b, n, h)";
        fn unhex_c(text: *const c_char, length: usize, out: *mut u8, capacity: c_uint, n: *mut c_uint) -> c_int =
            "pstk_unhex(text, length, out, capacity, n)";
        fn families() -> c_uint = "uirep_families";
        fn replay_armed() -> c_int = "uirep_armed";
        fn replaying() -> c_int = "(int)InterlockedCompareExchange(&uirep_replaying, 0, 0)";
        fn replay_stopped() -> c_int = "uirep_stopped";
        fn local_phase() -> c_int = "uirep_local_phase()";
        fn queue_count() -> c_uint = "uirep_queue_count";
        fn push_c(op: c_uint, data: *const u8, length: c_uint) -> c_int = "uirep_push(op, data, length)";
        fn answerer() -> c_uint = "uirep_answerer()";
        fn take_made() -> c_uint = "uirep_take_made()";
        fn mute_slot(slot: c_int) -> c_int = "uirep_mute_slot(slot)";
        fn owners_word() -> c_int = "uirep_owners_word";
        fn owner_of(component: Address) -> Address = "uitrade_owner(component)";
        fn component_of(runtime: u64) -> Address = "uirep_component(runtime)";
        fn check_of(runtime: u64) -> u32 = "uirep_check_of(runtime)";
        fn put_ref_c(out: *mut u8, runtime: u64) = "uirep_put_ref(out, runtime)";
        fn get_ref_c(input: *const u8, check: *mut u32) -> u64 = "uirep_get_ref(input, check)";
        fn resolve_c(data: *const u8, runtime: *mut u64, component: *mut *mut u8) -> c_int =
            "uirep_resolve(data, runtime, component)";
        fn async_fail(why: CText) = "uirep_async_fail(why)";
        fn orders_seen() -> u32 = "uirep_q_own_applied()";
        fn order_place(slot: c_uint, subject: u64, place: u32, seen: u32) -> u32 =
            "uirep_q_map(slot, subject, place, seen)";
        fn guard_armed() -> c_int = "uiguard_armed";
        fn guard_installed() -> c_int = "uiguard_installed";
        fn guard_count() -> c_uint = "uiguard_count";
        fn guard_kind(i: c_uint) -> c_uint = "uiguard_tab[i].kind";
        fn guard_group(i: c_uint) -> c_uint = "uiguard_tab[i].group";
        fn guard_name(i: c_uint) -> CText = "uiguard_tab[i].name";
        fn guard_rva(i: c_uint) -> c_uint = "uiguard_tab[i].rva";
        fn guard_arg_c(frame: *const u64, i: c_uint) -> u64 = "uiguard_arg(frame, i)";
        fn empty_record_c(index: c_uint, frame: *const u64) -> u64 = "uiguard_empty_record(index, frame)";
        fn guard_claim(index: c_uint) -> c_int = "uiguard_claim(index, uifac_claim_decide)";
        fn guard_unclaim() = "uiguard_unclaim(uifac_claim_decide)";
        fn guard_claim_why() -> CText = "uiguard_claim_why";
        fn slot_faction(slot: c_uint) -> Address = "uitrade_slot_faction(slot)";
        fn player_faction() -> Address = "*uitrade_player_faction()";
        fn set_player_faction(faction: Address) = "(void)(*uitrade_player_faction() = faction)";
        fn trade_scope_enter(slot: c_uint) -> c_int = "uitrade_scope_enter(slot)";
        fn trade_scope_leave() -> c_int = "uitrade_scope_leave()";
        fn trade_scope_open() -> c_int = "uitrade_scope_open";
        fn trade_pins() -> c_int = "uitrade_pins()";
        fn present_open() -> c_int = "fpres_open";
        fn present_canonical() -> Address = "fpres_canonical";
        fn present_sim_slot() -> c_uint = "fpres_sim_slot";
        fn present_sim_saved() -> Address = "fpres_sim_saved";
        fn settings_armed() -> c_int = "pss_armed";
        fn settings_why() -> CText = "pss_why";
        fn settings_slot_ready(slot: c_uint) -> c_int = "pss_slot_ready(slot)";
        fn settings_apply_enter(slot: c_uint) -> c_int = "pss_apply_enter(slot)";
        fn settings_apply_leave(commit: c_int) -> c_int = "pss_apply_leave(commit)";
        fn settings_view_enter(slot: c_uint) -> c_int = "pss_view_enter(slot)";
        fn settings_view_leave() -> c_int = "pss_view_leave()";
        fn settings_pass(tick: u64) -> c_int = "pss_pass(tick)";
        fn settings_frame_text_c(out: *mut c_char, capacity: usize) -> c_int = "pss_frame_text(out, capacity)";
        fn settings_entity_own_c(flags: *mut u8, loadout: *mut u32) -> c_int = "pss_entity_own(flags, loadout)";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        UIREP_EVENT_FIT = REPLAY_EVENT_FIT;
        UIREP_EVENT_MAX = REPLAY_EVENT_MAX;
        UIREP_QUEUE = REPLAY_QUEUE;
        UIREP_REF = REPLAY_REF;
        UIGUARD_MAX = GUARD_ENTRIES_MAX;
        UIGUARD_FFI = GUARD_KIND_FFI;
        UIGUARD_G_READS = GUARD_GROUP_READS;
        UIREP_FAMILY_FACTION = FAMILY_FACTION;
        UIFAC_OP_PART = OP_PART;
        UIFAC_PART_HEAD = PART_HEAD;
        UIFAC_PART_DATA = PART_DATA;
        UIFAC_PARTS_MAX = PARTS_MAX;
        UIFAC_RECORD_MAX = RECORD_MAX;
        UIFAC_STRING_MAX = STRING_MAX;
        UIFAC_STR_NULL = STR_NULL;
        UIFAC_ARRAY_MAX = ARRAY_MAX;
        UIFAC_ARGS = ARGS;
        UIFAC_PLACE = PLACE;
        UIFAC_TOKEN = TOKEN;
        UIFAC_TOKEN_MASK = TOKEN_MASK;
        UIFAC_TOKENS = TOKENS;
        UIFAC_RING = RING;
        UIFAC_TREE_MAX = TREE_MAX;
        UIFAC_DEPTH_MAX = DEPTH_MAX;
        UIFAC_K_NONE = KIND_NONE;
        UIFAC_K_BLACKLIST = KIND_BLACKLIST;
        UIFAC_K_FIGHT = KIND_FIGHT;
        UIFAC_K_TRADE = KIND_TRADE;
        UIFAC_KINDS = KINDS;
        UIFAC_PAD_AGAIN = PAD_AGAIN;
        UIFAC_RET_VOID = RET_VOID;
        UIFAC_RET_BOOL = RET_BOOL;
        UIFAC_RET_ID = RET_ID;
        UIFAC_RET_LUA = RET_LUA;
        UIFAC_PRED_VOID = PRED_VOID;
        UIFAC_PRED_TRUE = PRED_TRUE;
        UIFAC_PRED_TOKEN = PRED_TOKEN;
        UIFAC_RX_IDLE = RX_IDLE;
        UIFAC_RX_PARTS = RX_PARTS;
        UIFAC_RX_READY = RX_READY;
        UIFAC_CLAIMS = CLAIM_COUNT;
        UIFAC_PIN_COUNT = PIN_COUNT;
        UIFAC_M_HEADER = data::rule_manager::proposed::TREE_HEADER;
        UIFAC_M_ROOT = data::rule_manager::proposed::TREE_ROOT.offset;
        UIFAC_M_LEFTMOST = data::rule_manager::proposed::TREE_LEFTMOST.offset;
        UIFAC_M_SIZE = data::rule_manager::proposed::RULE_COUNT.offset;
        UIFAC_N_LEFT = data::x4_tree_node::LEFT;
        UIFAC_N_RIGHT = data::x4_tree_node::RIGHT;
        UIFAC_N_KEY = data::x4_tree_node::KEY;
        UIFAC_N_VALUE = data::x4_tree_node::VALUE;
        UIFAC_NOTIFY = NOTIFICATION_MANAGER;
        UIFAC_NOTIFY_FLAGS = FLAGS;
        UIFAC_FLEETS = FLEETS;
        UIFAC_FLEET_COMPANY = FLEET_COMPANY;
        UIFAC_FLEET_UNITS = FLEET_UNITS[0];
        UIFAC_FLEET_UNITS_END = FLEET_UNITS[1];
        UIFAC_GAME = data::universe::global::INSTANCE.rva;
        UIFAC_GAME_PLAYER = data::universe::PLAYER.offset;
        UIFAC_E_SHIPS_WAIT = data::player::SHIPS_WAIT;
        UIFAC_E_TAXI_WAITS = data::player::TAXI_WAITS;
        UIFAC_E_LOOP_RESERVE = data::player::TRADE_LOOP_CARGO_RESERVATION;
        UIFAC_E_LOADOUT = data::player::GLOBAL_LOADOUT_LEVEL.offset;
    }
    layouts {
        type uifac_claim = Claim { name: name, spec: spec, ret: ret, pred: pred, kind: kind, entity: entity,
                                   subject: subject };
        type uifac_pin = Pin { rva: rva, size: size, sha: sha };
        type uifac_refusal = Refusal { tick: tick, what: what, why: why };
        type uifac_mapping = Mapping { token: token, id: id, kind: kind };
        type uifac_rx = Rx { state: state, seq: seq, count: count, next: next, length: length, claim: claim,
                             subject_at: subject_at, token: token, buf: buf };
        type uifac_blacklist = Blacklist { id: id, r#type: kind, name: name, usemacrowhitelist: use_macro_whitelist,
                                           nummacros: macro_count, macros: macros,
                                           usefactionwhitelist: use_faction_whitelist, numfactions: faction_count,
                                           factions: factions, relation: relation, hazardous: hazardous };
        type uifac_fsetting = FactionSetting { faction: faction, civilian: civilian, military: military };
        type uifac_fightrule = FightRule { id: id, name: name, numfactions: faction_count, factions: factions };
        type uifac_traderule = TradeRule { id: id, name: name, numfactions: faction_count, factions: factions,
                                           iswhitelist: is_whitelist };
        type uifac_logo = Logo { file: file, icon: icon, ispersonal: is_personal };
        type uifac_supply = Supply { r#macro: macro_name, amount: amount };
        type uifac_weapon = Weapon { id: id, name: name, active: is_active };
    }
}
