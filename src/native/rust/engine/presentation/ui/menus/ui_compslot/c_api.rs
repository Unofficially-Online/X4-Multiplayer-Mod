//! What the C unit sees of UI compslot while C code still reads it (tools/dev/rust_shell.py), the C types it hands
//! to X4, and the module's calls through C function pointers (X4's code, the guard's trampolines, tests' stand-ins).
use core::ffi::{CStr, c_char, c_void};

use crate::win_ffi::{c_long, c_ulong};
use x4::c::*;
use x4::{Address, CText};

use super::chair_check;
use super::chair_pick;
use super::crate_open;
use super::state::STATE;
use super::types::{
    MODE_APPLY, MODE_PASS, MODE_PEEK, NAME_MAX, SHADOW_SLOTS, TYPE_MAX, WAY_CLICK, WAY_HIDDEN,
};
use super::{
    classes_read, clicks_encode, clicks_resolve, compslot_arm, events_apply, groups_settle, lift_decide,
    parts_apply, performs_filter, seats_resolve, status_write, x4_needs,
};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS).
pub const SLOTS: u32 = 8;
/// The bytes of a reference in an event (ui_replay's UIREP_REF).
pub const REF: usize = 12;
/// pilot_foot's PFOOT_SEAT_CLICK: a GET_UP that is a seat's click.
pub const SEAT_CLICK: u32 = 1;

/// The UI message of an id (X4's lookup).
pub type MessageFn = extern "C" fn(u32) -> *mut u8;
/// GetMessageDetails3(out, id).
pub type DetailsFn = extern "C" fn(*mut MessageDetails, u32) -> *mut MessageDetails;
/// X4's lua_tonumber(L, index).
pub type LuaNumberFn = extern "C" fn(*mut c_void, c_int) -> f64;
/// GetControlPanelInfo(out, slot).
pub type PanelInfoFn = extern "C" fn(*mut c_void, *const c_void) -> *mut c_void;
/// A Lua C function (the guard's trampoline of PerformAction).
pub type LuaFn = extern "C" fn(*mut c_void) -> c_int;
/// A test's class test of a component.
pub type ZoneFn = extern "C" fn(*mut u8) -> c_int;
/// TransportPlayerToTarget(UIComponentSlot *).
pub type TransportFn = extern "C" fn(*const c_void);
/// StartControlPanelHack(UIComponentSlot *, paneltypeid).
pub type HackFn = extern "C" fn(*const c_void, *const c_char);
/// A test's GetControlPanelInfo answer: the panel's type is a hack.
pub type IsHackFn = extern "C" fn(u64, *const c_char) -> c_int;
/// TeleportPlayerTo(ship, allowcontrolling, instant, force).
pub type TeleportFn = extern "C" fn(u64, u8, u8, u8) -> u8;
/// A test's "X4's player sits".
pub type CanonSeatedFn = extern "C" fn() -> c_int;
/// PerformCompSlotPlayerAction(UIComponentSlot *, index).
pub type ExportFn = extern "C" fn(*const SlotArg, u32) -> u8;
/// A container's perform(index).
pub type PerformFn = extern "C" fn(*mut c_void, c_uint) -> u8;

/// X4's UIComponentSlot: the export's argument (uics_slot_arg).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SlotArg {
    /// The component's runtime id.
    pub component: u64,
    /// The connection's name.
    pub connection: *const c_char,
}

impl SlotArg {
    /// A slot of a component and the NUL-terminated name in `name` (the caller keeps `name` alive for the call).
    pub fn of(component: u64, name: &[u8]) -> Self {
        debug_assert!(name.contains(&0));
        Self { component, connection: name.as_ptr().cast() }
    }

    /// A slot of a component and a C string (C's `{component, connection}`).
    pub fn of_ctext(component: u64, connection: CText) -> Self {
        Self { component, connection: connection.as_ptr() }
    }

    /// A slot of a component and a literal name.
    pub fn of_text(component: u64, name: &'static CStr) -> Self {
        Self { component, connection: name.as_ptr() }
    }
}

/// GetMessageDetails3's answer (uics_message_details).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MessageDetails {
    /// The point of interest.
    pub poi: u64,
    /// The component's runtime id.
    pub component: u64,
    /// The message's type text.
    pub kind: *const c_char,
    /// The connection's name.
    pub connection: *const c_char,
    /// Flags.
    pub flags: [u8; 8],
}

impl MessageDetails {
    /// All zero (C's memset).
    pub const ZERO: Self =
        Self { poi: 0, component: 0, kind: core::ptr::null(), connection: core::ptr::null(), flags: [0; 8] };

    /// The connection name's address in X4's memory.
    pub fn connection(&self) -> Address {
        Address::new(self.connection as usize)
    }
}

/// Where an apply's reason goes (C's `const char **why`).
#[derive(Clone, Copy)]
pub struct Why(Word<usize>);

impl Why {
    /// The reason pointer C handed over; C writes through it without a check.
    fn from_c(why: *mut *const c_char) -> Self {
        Self(Word::from_c(why.cast::<usize>()).expect("why"))
    }

    /// C's `*why = "..."`.
    pub fn set(self, text: &'static CStr) {
        self.0.set(text.as_ptr() as usize);
    }
}

/// The address of a buffer of ours, for code that reads it as it reads X4's memory (C passes its local arrays).
pub fn buffer_address(buffer: &[u8]) -> Address {
    Address::new(buffer.as_ptr() as usize)
}

/// A NUL-terminated buffer of ours as the C string C hands on.
pub fn buffer_text(buffer: &[u8]) -> CText {
    debug_assert!(buffer.contains(&0));
    CText::from_c(buffer.as_ptr().cast())
}

/// The address of X4's code `address` as the C function `F`, None for NULL.
pub fn code<F: x4::facts::CFn>(address: Address) -> Option<F> {
    address.as_c_fn()
}

/// X4's message of an id (uics_message_fn).
pub fn message(f: MessageFn, id: u32) -> Address {
    Address::new(f(id) as usize)
}

/// X4's GetMessageDetails3 into `details` (uics_details_fn).
pub fn details(f: DetailsFn, details: &mut MessageDetails, id: u32) {
    let _ = f(details, id);
}

/// X4's lua_tonumber of the Lua state at `lua`.
pub fn lua_number(f: LuaNumberFn, lua: Address, index: c_int) -> f64 {
    f(lua.as_c().cast(), index)
}

/// X4's GetControlPanelInfo into `info` for `slot`.
pub fn panel_info(f: PanelInfoFn, info: &mut [u64], slot: &SlotArg) {
    let _ = f(info.as_mut_ptr().cast(), core::ptr::from_ref(slot).cast());
}

/// The guard's trampoline of a Lua function, called with the Lua state.
pub fn lua_call(f: LuaFn, lua: Address) -> c_int {
    f(lua.as_c().cast())
}

/// A test's class test of a component.
pub fn zone_test(f: ZoneFn, component: Address) -> c_int {
    f(component.as_c())
}

/// TransportPlayerToTarget(&target).
pub fn transport(f: TransportFn, target: &SlotArg) {
    f(core::ptr::from_ref(target).cast());
}

/// StartControlPanelHack(&target, type) with the NUL-terminated `kind`.
pub fn hack(f: HackFn, target: &SlotArg, kind: &[u8]) {
    f(core::ptr::from_ref(target).cast(), kind.as_ptr().cast());
}

/// A test's "the panel is a hack" for a connection name (NUL-terminated).
pub fn ishack_test(f: IsHackFn, component: u64, connection: &[u8]) -> c_int {
    f(component, connection.as_ptr().cast())
}

/// The export through its trampoline.
pub fn export(f: ExportFn, slot: &SlotArg, index: u32) -> u8 {
    f(slot, index)
}

/// A container's perform through the hook's trampoline.
pub fn perform(f: PerformFn, container: Address, index: c_uint) -> u8 {
    f(container.as_c().cast(), index)
}

/// The answer of a seat's check at slot 1's apply: yes (uics_possible_yes; X4 calls it through the shadow vtable).
extern "C" fn possible_yes(_action: *mut c_void, _component: *mut c_void) -> u8 {
    1
}

/// The seat check's address that answers yes, for the shadow vtable.
pub fn possible_yes_address() -> u64 {
    possible_yes as extern "C" fn(*mut c_void, *mut c_void) -> u8 as usize as u64
}

/// The address of the shadow copy's word 1, where the action's vtable pointer points during a seat's apply.
pub fn shadow_vtable_address() -> Address {
    Address::new(field_pointer::<[u64; 1 + SHADOW_SLOTS], _>(&STATE.shadow.words) as usize).offset(8)
}

/// uirep_put_ref into the first REF bytes of `out`.
pub fn put_ref(out: &mut [u8], runtime: u64) {
    assert!(out.len() >= REF, "uirep_put_ref out");
    put_ref_raw(out.as_mut_ptr(), runtime);
}

/// uirep_push(UICS_OP, data, n) of the whole slice.
pub fn push(data: &[u8]) -> c_int {
    push_raw(data.as_ptr(), data.len() as c_uint)
}

/// uirep_resolve of an event's data.
pub fn resolve(data: &[u8], runtime: &mut u64, component: &mut Address) -> c_int {
    resolve_raw(data.as_ptr(), runtime, component)
}

/// The compslot part continuing the UI_REPLAY row at `out` (status_continue), answering status_end.
fn status_continue(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = x4::Row::continue_c(out, capacity);
    status_write::status(&mut row);
    row.end()
}

/// The decide entries' common C shape: the frame as an Address and `ret` C writes without a check.
fn decide(
    index: c_uint,
    frame: *const u64,
    ret: *mut u64,
    body: fn(u32, Address, Word<u64>) -> c_int,
) -> c_int {
    body(index, Address::new(frame as usize), Word::from_c(ret).expect("ret"))
}

/// An event's bytes as far as uics_run reads them: the name's length byte says how far, a hack's type follows.
fn event_bytes<'a>(data: *const u8) -> &'a [u8] {
    let head = refer_slice(data, REF + 6);
    let at = REF + 6 + usize::from(head[REF + 5]);
    let class = u32::from_le_bytes([head[REF + 1], head[REF + 2], head[REF + 3], head[REF + 4]]);
    if class == classes_read::CLASS_HACK {
        let typed = usize::from(refer_slice(data, at + 1)[at]);
        return refer_slice(data, at + 1 + typed);
    }
    refer_slice(data, at)
}

/// A C string argument read as C's loops read it: at most `max` bytes, NULL as NULL.
fn text_arg(from: *const c_char) -> Address {
    Address::new(from as usize)
}

/// The name buffer C hands to uics_name (`char name[UICS_NAME_MAX + 1]`).
fn name_buffer<'a>(name: *mut c_char) -> &'a mut [u8; NAME_MAX + 1] {
    x4::ffi::slice_mut(name.cast::<u8>(), NAME_MAX + 1).try_into().expect("name")
}

x4::c_api! {
    module "presentation/ui/menus/ui_compslot" prefix x4uics;
    state {
        uics_on: c_int = STATE.arming.on;
        uics_armed: c_int = STATE.arming.armed;
        uics_index: c_uint = STATE.arming.export_index;
        uics_transport_index: c_uint = STATE.arming.transport_index;
        uics_action_index: c_uint = STATE.arming.action_index;
        uics_hack_index: c_uint = STATE.arming.hack_index;
        uics_teleport_index: c_uint = STATE.arming.teleport_index;
        uics_hack_pinned: c_int = STATE.arming.hack_pinned;
        uics_seat_pinned: c_int = STATE.arming.seat_pinned;
        uics_message_fn: Option<extern "C" fn(u32) -> *mut u8> = STATE.functions.message;
        uics_details_fn: Option<extern "C" fn(*mut MessageDetails, u32) -> *mut MessageDetails> = STATE.functions.details;
        uics_lua_number: Option<extern "C" fn(*mut c_void, c_int) -> f64> = STATE.functions.lua_number;
        uics_panel_info_fn: Option<extern "C" fn(*mut c_void, *const c_void) -> *mut c_void> = STATE.functions.panel_info;
        uics_mode: Volatile<c_long> = STATE.call.mode;
        uics_thread: c_ulong = STATE.call.thread;
        uics_seen: u32 = STATE.call.seen;
        uics_expected: u32 = STATE.call.expected;
        uics_seen_position: c_int = STATE.call.seen_position;
        uics_ran: c_int = STATE.call.ran;
        uics_did: c_int = STATE.call.did;
        uics_last: u32 = STATE.call.last;
        uics_shadow: [u64; 20] = STATE.shadow.words;
        uics_shadow_action: Address = STATE.shadow.action;
        uics_talk: u64 = STATE.talk;
        uics_hint_slot: c_uint = STATE.hint_slot;
        uics_hint_tick: u64 = STATE.hint_tick;
        uics_captured: Volatile<i64> = STATE.counts.captured;
        uics_refused: Volatile<i64> = STATE.counts.refused;
        uics_applied: Volatile<i64> = STATE.counts.applied;
        uics_stale: Volatile<i64> = STATE.counts.stale;
        uics_passed: Volatile<i64> = STATE.counts.passed;
        uics_peeks: Volatile<i64> = STATE.counts.peeks;
        uics_faults: Volatile<i64> = STATE.counts.faults;
        uics_scans: Volatile<i64> = STATE.counts.scans;
        uics_crate_stale: Volatile<i64> = STATE.counts.crate_stale;
        uics_crate_applied: Volatile<i64> = STATE.counts.crate_applied;
        uics_consoles: Volatile<i64> = STATE.counts.consoles;
        uics_seat_clicks: Volatile<i64> = STATE.counts.seat_clicks;
        uics_seat_whys: Volatile<i64> = STATE.counts.seat_whys;
        uics_seat_picks: Volatile<i64> = STATE.counts.seat_picks;
        uics_instant: Volatile<i64> = STATE.counts.instant;
        uics_menus: Volatile<i64> = STATE.counts.menus;
        uics_transports: Volatile<i64> = STATE.counts.transports;
        uics_travels: Volatile<i64> = STATE.counts.travels;
        uics_goto_captured: Volatile<i64> = STATE.counts.goto_captured;
        uics_goto_refused: Volatile<i64> = STATE.counts.goto_refused;
        uics_goto_applied: Volatile<i64> = STATE.counts.goto_applied;
        uics_goto_stale: Volatile<i64> = STATE.counts.goto_stale;
        uics_goto_suits: Volatile<i64> = STATE.counts.goto_suits;
        uics_goto_suit_on: c_int = STATE.arming.goto_suit_on;
        uics_hack_menus: Volatile<i64> = STATE.counts.hack_menus;
        uics_hack_refused: Volatile<i64> = STATE.counts.hack_refused;
        uics_hack_captured: Volatile<i64> = STATE.counts.hack_captured;
        uics_hack_applied: Volatile<i64> = STATE.counts.hack_applied;
        uics_hack_stale: Volatile<i64> = STATE.counts.hack_stale;
        uics_seat_forced: Volatile<i64> = STATE.counts.seat_forced;
        uics_seat_plain: Volatile<i64> = STATE.counts.seat_plain;
        uics_other_seats: Volatile<i64> = STATE.counts.other_seats;
        uics_posts_aboard: Volatile<i64> = STATE.counts.posts_aboard;
        uics_talks: Volatile<i64> = STATE.counts.talks;
        uics_talks_taken: Volatile<i64> = STATE.counts.talks_taken;
        uics_bomb_applied: Volatile<i64> = STATE.counts.bomb_applied;
        uics_bomb_stale: Volatile<i64> = STATE.counts.bomb_stale;
        uics_switch_applied: Volatile<i64> = STATE.counts.switch_applied;
        uics_switch_stale: Volatile<i64> = STATE.counts.switch_stale;
        uics_switch_refused: Volatile<i64> = STATE.counts.switch_refused;
        uics_lua_original: Option<extern "C" fn(*mut c_void) -> c_int> = STATE.seams.lua_original;
        uics_zone_test: Option<extern "C" fn(*mut u8) -> c_int> = STATE.seams.zone;
        uics_transport_test: Option<extern "C" fn(*const c_void)> = STATE.seams.transport;
        uics_hack_test: Option<extern "C" fn(*const c_void, *const c_char)> = STATE.seams.hack;
        uics_ishack_test: Option<extern "C" fn(u64, *const c_char) -> c_int> = STATE.seams.ishack;
        uics_teleport_test: Option<extern "C" fn(u64, u8, u8, u8) -> u8> = STATE.seams.teleport;
        uics_canon_seated_test: Option<extern "C" fn() -> c_int> = STATE.seams.canon_seated;
        uics_export_test: Option<extern "C" fn(*const SlotArg, u32) -> u8> = STATE.seams.export;
        uics_perform_test: [Option<extern "C" fn(*mut c_void, c_uint) -> u8>; 2] = STATE.seams.perform;
        uics_post_seated_test: Option<extern "C" fn() -> c_int> = STATE.seams.post_seated;
        uics_pilot_position_test: c_int = STATE.seams.pilot_position;
    }
    functions {
        fn uics_arm() -> c_int = compslot_arm::arm();
        fn uics_status(out: *mut c_char, capacity: usize) -> c_int = status_continue(out, capacity);
        fn uics_hooks_wanted() -> c_int = STATE.arming.on.raw();
        fn uics_verdict(slot: c_uint, klass: u32) -> c_uint = classes_read::verdict(slot, klass);
        fn uics_slot_performs(klass: u32) -> c_int = flag(classes_read::slot_performs(klass));
        fn uics_crate_run(slot: c_uint, object: Address) -> CText = crate_open::run(slot, object);
        fn uics_is_bomb(klass: u32) -> c_int = flag(classes_read::is_bomb(klass));
        fn uics_is_switch(klass: u32) -> c_int = flag(classes_read::is_switch(klass));
        fn uics_under(component: *const u8, ship: *const u8) -> c_int = flag(classes_read::under(Address::new(component as usize), Address::new(ship as usize)));
        fn uics_action(container: Address, index: c_uint, multi: c_int) -> Address =
            classes_read::action(container, index, multi != 0);
        fn uics_action_class(action: Address) -> u32 = classes_read::action_class(action);
        fn pflift_duration(seconds: f64) -> f64 = lift_decide::duration(seconds);
        fn pflift_rider(k: c_uint, ship_id: u64, now: f64, presser: c_uint) -> c_int =
            i32::from(lift_decide::rider(k, ship_id, now, presser));
        fn pflift_decide(k: c_uint, old: Address, room: Address, now: f64, placed: c_int, x: f32, z: f32) -> c_int =
            i32::from(lift_decide::hold(k, old, room, now, (placed != 0).then_some((x, z))));
        fn uics_entry_int(entry: *const u8, at: c_uint) -> c_int =
            parts_apply::entry_int(Address::new(entry as usize), at);
        fn uics_entry_set(entry: Address, at: c_uint, value: c_int) = parts_apply::entry_set(entry, at, value);
        fn uics_transporter_rest(player: Address, component: Address, connection: Address) -> c_int =
            i32::from(parts_apply::transporter_rest(player, component, connection));
        fn uics_transporter_rest_all(from: Address, source: Address, to: Address, target: Address) -> c_uint =
            parts_apply::rest_all([from, source, to, target]);
        fn uics_entry_rest(entry: Address, state: c_int) = parts_apply::entry_rest(entry, state);
        fn uics_group_member(record: Address, other: Address, none: c_int) -> c_int =
            i32::from(groups_settle::member(record, other, none));
        fn uics_memory_rest(player: Address) -> c_uint = groups_settle::update(player);
        fn uics_group_rest_all(component: Address, record: Address) -> c_uint =
            groups_settle::after_press(component, record);
        fn uics_part_press(presser: Address, p1: Address, component: Address, record: Address, name: CText) -> CText =
            parts_apply::press(presser, p1, component, record, name);
        fn uics_part_record(component: Address, name: CText) -> Address = parts_apply::record(component, name);
        fn uics_part_run(slot: c_uint, component: Address, name: CText) -> CText =
            parts_apply::run(slot, component, name);
        fn uics_class(container: *mut u8, index: c_uint, multi: c_int) -> u32 = classes_read::class(Address::new(container as usize), index, multi);
        fn uics_container_kind(container: *mut u8) -> c_int = classes_read::container_kind(Address::new(container as usize));
        fn uics_is_zone(component: *mut u8) -> c_int = flag(classes_read::is_zone(Address::new(component as usize)));
        fn uics_name(from: *const c_char, name: *mut c_char) -> usize = classes_read::name(text_arg(from), name_buffer(name));
        fn uics_seat_term_at(k: c_uint, klass: u32, component: *const u8, position: c_int) -> *const c_char =
            seats_resolve::seat_term_at(k, klass, Address::new(component as usize), position).as_ptr();
        fn uics_seat_term(k: c_uint, klass: u32, component: *const u8) -> *const c_char = seats_resolve::seat_term(k, klass, Address::new(component as usize)).as_ptr();
        fn uics_seat_note(term: *const c_char, k: c_uint, component: *const u8) = seats_resolve::seat_note(CText::from_c(term), k, Address::new(component as usize));
        fn uics_slot_seat(k: c_uint, klass: u32, component: *const u8) -> c_int =
            flag(seats_resolve::seat_term(k, klass, Address::new(component as usize)).is_null());
        fn uics_other_slot_seat(component: *const u8) -> c_int = flag(seats_resolve::other_slot_seat(Address::new(component as usize)));
        fn uics_post_aboard_ok() -> c_int = flag(seats_resolve::post_aboard_ok());
        fn uics_slot_airlock(k: c_uint, klass: u32, component: *const u8) -> c_int = flag(seats_resolve::slot_airlock(k, klass, Address::new(component as usize)));
        fn uics_slot_terminal(k: c_uint, klass: u32, component: *const u8) -> c_int = flag(clicks_encode::slot_terminal(k, klass, Address::new(component as usize)));
        fn uics_local_workbench(k: c_uint, klass: u32) -> c_int = flag(clicks_encode::local_workbench(k, klass));
        fn uics_local_scan(k: c_uint, klass: u32) -> c_int = flag(clicks_encode::local_scan(k, klass));
        fn uics_seat_gap2(walker: *const f32, chair: *const f32, bounds: *const f32) -> f32 =
            chair_check::gap2(refer_slice(walker, 16), refer_slice(chair, 16), refer_slice(bounds, 8));
        fn uics_seat_why(k: c_uint, player: Address, sit: *mut *const c_char, text: *mut c_char, capacity: usize, picked: *mut c_int) -> CText = {
            let (reason, term, position) = chair_check::why(k, player, text, capacity);
            put(sit, term.as_ptr());
            put(picked, position);
            reason
        };
        fn uics_seat_hover(player: *mut u8) = chair_pick::hover(Address::new(player as usize));
        fn uics_seat_hint_take() -> c_int = flag(chair_pick::take());
        fn uics_seat_pick(player: *mut u8) = chair_pick::click(Address::new(player as usize));
        fn uics_seat_carried(k: c_uint, component: *const u8) -> c_int = flag(seats_resolve::seat_carried(k, Address::new(component as usize)));
        fn uics_seat_record_at(position: c_int, fallback: c_int, carried: c_int) -> c_int = flag(clicks_encode::seat_record_at(position, fallback != 0, carried != 0));
        fn uics_seat_record(carried: c_int) -> c_int = flag(clicks_encode::seat_record(carried != 0));
        fn uics_hack_question(component: u64, connection: *const c_char) -> c_int = flag(clicks_encode::hack_question(component, text_arg(connection)));
        fn uics_talk_click(slot: c_uint, walking: c_int, klass: u32, action: *mut u8, person: u64) -> c_int = flag(clicks_encode::talk_click(slot, is(walking), klass, Address::new(action as usize), person));
        fn uics_talk_take() -> u64 = clicks_encode::talk_take();
        fn uics_perform_single(container: *mut c_void, index: c_uint) -> u8 = performs_filter::perform(0, Address::new(container as usize), index);
        fn uics_perform_multi(container: *mut c_void, index: c_uint) -> u8 = performs_filter::perform(1, Address::new(container as usize), index);
        fn uics_perform_seat(original: Option<extern "C" fn(*mut c_void, c_uint) -> u8>, container: *mut u8, index: c_uint, multi: c_int) -> u8 = performs_filter::perform_seat(original, Address::new(container as usize), index, multi);
        fn uics_shadow_restore() = performs_filter::shadow_restore();
        fn uics_call(mode: c_long, component: u64, connection: *const c_char, index: u32, expected: u32) -> c_int = flag(performs_filter::call(mode, component, CText::from_c(connection), index, expected));
        fn uics_claim_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int = decide(index, frame, ret, clicks_resolve::claim_decide);
        fn uics_action_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int = decide(index, frame, ret, clicks_resolve::action_decide);
        fn uics_transport_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int = decide(index, frame, ret, clicks_resolve::transport_decide);
        fn uics_teleport_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int = decide(index, frame, ret, clicks_resolve::teleport_decide);
        fn uics_hack_decide(index: c_uint, frame: *const u64, ret: *mut u64) -> c_int = decide(index, frame, ret, clicks_resolve::hack_decide);
        fn uics_goto_suited(k: c_uint) -> c_int = flag(clicks_resolve::goto_suited(k));
        fn uics_goto_may(k: c_uint, capture: c_int) -> c_int = flag(clicks_resolve::goto_may(k, is(capture)));
        fn uics_goto_run(slot: c_uint, runtime: u64, force: u8, why: *mut *const c_char) -> c_int = flag(clicks_resolve::goto_run(slot, runtime, force, Why::from_c(why)));
        fn uics_event_ok(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int = flag(events_apply::event_ok(slot, op, refer_slice(data, n as usize), Why::from_c(why)));
        fn uics_bomb_run(slot: c_uint, runtime: u64, name: *const c_char, action: c_uint, klass: u32, why: *mut *const c_char) -> c_int = flag(events_apply::bomb_run(slot, runtime, CText::from_c(name), action, klass, Why::from_c(why)));
        fn uics_switch_run(slot: c_uint, runtime: u64, name: *const c_char, action: c_uint, klass: u32, why: *mut *const c_char) -> c_int = flag(events_apply::switch_run(slot, runtime, CText::from_c(name), action, klass, Why::from_c(why)));
        fn uics_run(slot: c_uint, data: *const u8, why: *mut *const c_char) -> c_int = flag(events_apply::run(slot, event_bytes(data), Why::from_c(why)));
    }
    imports {
        fn lift_press(player: Address, ship: Address, entry: Address, name: CText) = "pflift_press(player, ship, entry, name)";
        fn lift_ground(k: c_uint) -> u64 = "pflift_ground_ship[k]";
        fn lift_sample(k: c_uint) -> f64 = "pflift_ground_at[k]";
        fn lift_until(k: c_uint) -> f64 = "pflift[k].until";
        fn lift_room(k: c_uint) -> Address = "pflift[k].room";
        fn lift_anchored(k: c_uint) -> c_int = "pflift[k].anchored";
        fn lift_x(k: c_uint) -> f32 = "pflift[k].x";
        fn lift_z(k: c_uint) -> f32 = "pflift[k].z";
        fn lift_anchor(k: c_uint, x: f32, z: f32) = "pflift_anchor(k, x, z)";
        fn lift_clear(k: c_uint, off: c_int) = "pflift_clear(k, off)";
        fn lift_hold_add() = "(void)InterlockedIncrement64(&pflift_held)";
        fn lift_on() -> c_int = "pflift_on";
        fn lift_windows() -> i64 = "pflift_windows";
        fn lift_moved() -> i64 = "pflift_moved";
        fn lift_held() -> i64 = "pflift_held";
        fn lift_ended() -> i64 = "pflift_ended";
        fn lift_why() -> CText = "pflift_why";
        fn lift_forced() -> i64 = "pflift_forced";
        fn lift_future() -> i64 = "pflift_future";
        fn lift_native() -> i64 = "pflift_native";
        fn lift_timed() -> i64 = "pflift_timed";
        fn lift_untimed() -> i64 = "pflift_untimed";
        fn lift_hull_on() -> c_int = "pflift_hull_on";
        fn lift_floor_on() -> c_int = "pflift_floor_on";
        fn lift_floor_used() -> i64 = "pflift_floor_used";
        fn lift_floor_changed() -> i64 = "pflift_floor_changed";
        // X4LS_LIFT_MODULE (C's pflift_press: a carrier's hangar platform)
        fn lift_module_on() -> c_int = "pflift_module_on";
        fn lift_module_rides() -> i64 = "pflift_module_rides";
        fn lift_module_missed() -> i64 = "pflift_module_missed";
        // X4LS_DOOR_REST (groups_settle.rs door_rest)
        fn door_rest_on() -> c_int = "uics_door_rest_on";
        fn door_opened() -> i64 = "uics_door_opened";
        fn door_closed() -> i64 = "uics_door_closed";
        fn door_busy() -> i64 = "uics_door_busy";
        fn door_rested(opened: c_int) = "(void)InterlockedIncrement64(opened ? &uics_door_opened : &uics_door_closed)";
        fn door_held() = "(void)InterlockedIncrement64(&uics_door_busy)";
        fn group_none(none: *mut c_int) -> c_int = "uics_group_none(none)";
        fn group_after_on() -> c_int = "uics_group_after_on";
        fn group_update_on() -> c_int = "uics_group_update_on";
        fn group_calls() -> i64 = "uics_group_calls";
        fn group_rested() -> i64 = "uics_group_rested";
        fn update_rested() -> i64 = "uics_update_rested";
        fn group_cuts() -> i64 = "uics_group_cuts";
        fn group_call() = "(void)InterlockedIncrement64(&uics_group_calls)";
        fn group_add(n: c_uint) = "(void)InterlockedAdd64(&uics_group_rested, (LONG64)n)";
        fn update_add(n: c_uint) = "(void)InterlockedAdd64(&uics_update_rested, (LONG64)n)";
        fn group_cut() = "(void)InterlockedIncrement64(&uics_group_cuts)";
        fn parts_arm() = "uics_parts_arm()";
        fn parts_on() -> c_int = "uics_parts_on";
        fn menu_kind(klass: u32) -> c_int = "uics_menu_kind(klass)";
        fn open_crate(open: Address, object: Address, player: Address) -> c_int = "uics_crate_call(open, object, player)";
        fn part_player(k: c_uint) -> Address = "uics_slot_player(k)";
        fn part_entry(player: Address, component: Address, record: Address) -> Address =
            "uics_part_entry(player, component, record)";
        fn part_docked(component: Address, record: Address) -> c_int = "uics_part_docked(component, record)";
        fn can_toggle() -> c_int = "uics_can_toggle()";
        fn toggle(player: Address, component: Address, record: Address) -> c_int =
            "uics_toggle(player, component, record)";
        fn has_record_test() -> c_int = "uics_part_record_test != NULL";
        fn record_test(component: Address, name: CText) -> Address = "uics_part_record_test(component, name)";
        fn part_pressed() -> i64 = "uics_part_pressed";
        fn part_pressed_add() = "(void)InterlockedIncrement64(&uics_part_pressed)";
        fn part_toggled() -> i64 = "uics_part_toggled";
        fn part_toggled_add() = "(void)InterlockedIncrement64(&uics_part_toggled)";
        fn part_moving() -> i64 = "uics_part_moving";
        fn part_moving_add() = "(void)InterlockedIncrement64(&uics_part_moving)";
        fn part_ended() -> i64 = "uics_part_ended";
        fn part_ended_add() = "(void)InterlockedIncrement64(&uics_part_ended)";
        fn part_undocked() -> i64 = "uics_part_undocked";
        fn part_undocked_add() = "(void)InterlockedIncrement64(&uics_part_undocked)";
        fn part_none() -> i64 = "uics_part_none";
        fn part_none_add() = "(void)InterlockedIncrement64(&uics_part_none)";
        fn part_p1() -> i64 = "uics_part_p1";
        fn part_p1_add() = "(void)InterlockedIncrement64(&uics_part_p1)";
        fn shadow_vtable() -> Address = "(unsigned char *)uics_shadow_vtable";
        fn set_shadow_vtable(vtable: Address) = "(void)(uics_shadow_vtable = (uint64_t *)vtable)";
        fn replay_armed() -> c_int = "uirep_armed";
        fn replay_refuse(why: CText) -> c_int = "uirep_refuse(why)";
        fn capture_now() -> c_int = "uirep_capture_now()";
        fn component_of(runtime: u64) -> Address = "uirep_component(runtime)";
        fn put_ref_raw(out: *mut u8, runtime: u64) = "uirep_put_ref(out, runtime)";
        fn push_raw(data: *const u8, length: c_uint) -> c_int = "uirep_push(UICS_OP, data, length)";
        fn resolve_raw(data: *const u8, runtime: &mut u64, component: &mut Address) -> c_int = "uirep_resolve(data, runtime, component)";
        fn hook_trampoline(multi: c_uint) -> Address = "(unsigned char *)(void *)uirep_stride(multi ? UIREP_H_CS_MULTI : UIREP_H_CS_SINGLE)";
        fn guard_max() -> c_uint = "UIGUARD_MAX";
        fn guard_count() -> c_uint = "uiguard_count";
        fn guard_entry_is(index: c_uint, ffi: c_int, name: CText) -> c_int = "(uiguard_tab[index].kind == (ffi ? UIGUARD_FFI : UIGUARD_LUA) && uiguard_tab[index].name && !strcmp(uiguard_tab[index].name, name))";
        fn guard_selected(index: c_uint) -> c_int = "uiguard_selected(&uiguard_tab[index])";
        fn guard_claim_why() -> CText = "uiguard_claim_why";
        fn guard_arg(frame: Address, i: c_uint) -> u64 = "uiguard_arg((const uint64_t *)(void *)frame, i)";
        fn guard_trampoline(index: c_uint) -> Address = "(unsigned char *)uiguard_tramp[index]";
        fn guard_detail(text: CText) = "(void)snprintf(uiguard_detail, sizeof(uiguard_detail), \"%s\", text)";
        fn guard_detail_class(klass: u32) = "(void)snprintf(uiguard_detail, sizeof(uiguard_detail), \"action/class%x\", klass)";
        fn guard_detail_clear() = "(void)(uiguard_detail[0] = 0)";
        fn guard_detail_seat(term: CText, seen: c_int, pilot: c_int, here: u64, at: u64) = "(void)snprintf(uiguard_detail, sizeof(uiguard_detail), \"seat/%s/pos%d.%d/here%llx/at%llx\", term, seen, pilot, (unsigned long long)here, (unsigned long long)at)";
        fn claim_export(index: c_uint) -> c_int = "uiguard_claim(index, uics_claim_decide)";
        fn claim_action(index: c_uint) -> c_int = "uiguard_claim(index, uics_action_decide)";
        fn claim_transport(index: c_uint) -> c_int = "uiguard_claim(index, uics_transport_decide)";
        fn claim_teleport(index: c_uint) -> c_int = "uiguard_claim(index, uics_teleport_decide)";
        fn claim_hack(index: c_uint) -> c_int = "uiguard_claim(index, uics_hack_decide)";
        fn claimed_export(index: c_uint) -> c_int = "(index < UIGUARD_MAX && uiguard_claimed[index] && uiguard_claim_by[index] == uics_claim_decide)";
        fn claimed_action(index: c_uint) -> c_int = "(index < UIGUARD_MAX && uiguard_claimed[index] && uiguard_claim_by[index] == uics_action_decide)";
        fn claimed_transport(index: c_uint) -> c_int = "(index < UIGUARD_MAX && uiguard_claimed[index] && uiguard_claim_by[index] == uics_transport_decide)";
        fn claimed_teleport(index: c_uint) -> c_int = "(index < UIGUARD_MAX && uiguard_claimed[index] && uiguard_claim_by[index] == uics_teleport_decide)";
        fn claimed_hack(index: c_uint) -> c_int = "(index < UIGUARD_MAX && uiguard_claimed[index] && uiguard_claim_by[index] == uics_hack_decide)";
        // the two teleport keys (c_kept_teleport.h)
        fn go_ask(place: u64) = "uics_go_ask(place)";
        fn go_clear() = "(void)uics_go_take()";
        fn capturing() -> c_int = "pstk_capturing";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn company_enter(k: c_uint) -> c_int = "mpp_faction_enter(k)";
        fn company_leave(k: c_uint) = "mpp_faction_leave(k)";
        fn chair_part(element: Address, position: *mut c_int) -> Address = "uics_pick_interactable(element, position)";
        fn chair_owner(object: Address) -> Address = "uics_owner_of(object)";
        fn chair_occupant(component: Address, ship: Address, out: *mut *mut u8) -> c_int = "uics_pilot_occupant(component, ship, out)";
        fn chair_distance(k: c_uint, component: Address, part: Address) -> f32 = "uics_seat_distance2(k, component, part)";
        fn chair_format(text: *mut c_char, capacity: usize, why: CText, hit: f32, pick: u64, position: c_int, pilot: c_int, occupant: u64, owned: c_int, sit: CText, gap: f32) =
            "uics_chair_format(text, capacity, why, hit, pick, position, pilot, occupant, owned, sit, gap)";
        fn chair_arm(pinned: c_int) = "uics_chair_arm(pinned)";
        fn chair_enabled() -> c_int = "uics_seat_pick_on";
        fn hover_check(k: c_uint, player: Address) -> c_int = "uics_chair_probe(k, player, NULL, 0)";
        fn chair_ship(k: c_uint) -> Address = "pfslot_ship_at(k, 1)";
        fn click_check(k: c_uint, player: Address) -> c_int = "uics_chair_probe(k, player, uics_seat_why_text, sizeof(uics_seat_why_text))";
        fn chair_text() -> CText = "uics_seat_why_text";
        fn event_count() -> c_uint = "pstk_build.count";
        fn is_seat(i: c_uint) -> c_int = "pstk_build.events[i].kind == PSTK_ACTION && pstk_build.events[i].id == PFOOT_GET_UP && (pstk_build.events[i].value & 0xffu) == PFOOT_SEAT_CLICK";
        fn replace_seat(i: c_uint, value: u32) = "(void)(pstk_build.events[i].value = value)";
        fn seat_click_record(value: u32) -> c_int = "pstk_record_event(PSTK_ACTION, PFOOT_GET_UP, value)";
        // the pilot's seat as the clicking player's PC had it (c_kept_seat.h)
        fn seat_word(position: c_int, carried: c_int) -> u32 = "uics_seat_word(position, carried)";
        fn seat_tell(klass: u32, action: c_uint, component: Address) -> c_uint = "uics_seat_tell(klass, action, component)";
        fn seat_heard(klass: u32, action: c_uint, component: Address) -> c_uint = "uics_seat_heard(klass, action, component)";
        fn seat_way() -> c_int = "uics_seat_way()";
        fn seat_hide(action: Address) -> c_int = "uics_seat_hide(action)";
        fn seat_unhide() = "uics_seat_unhide()";
        // a seat in another ship than the slot's own (c_kept_seat.h)
        fn seat_walked(position: c_int, fallback: c_int, carried: c_int) -> c_int = "uics_seat_walked(position, fallback, carried)";
        fn seat_walked_run(k: c_uint, ship: Address, name: CText, length: c_uint) -> c_int = "uics_seat_walked_run(k, ship, name, length)";
        fn seat_walked_count(which: c_int) -> i64 = "uics_walked_count(which)";
        fn own_walking() -> c_int = "pfslot_own_walking()";
        fn walking_fpc(k: c_uint) -> Address = "pfslot_walking_fpc(k)";
        fn canon_seated() -> c_int = "pfslot_canon_seated()";
        fn is_class(component: Address, class: c_int, slot: c_uint) -> c_int = "pfslot_is(component, class, slot)";
        fn ship_here(k: c_uint) -> Address = "pfslot_ship_here(k)";
        fn ship_aboard(k: c_uint) -> Address = "pfslot_ship_aboard(k)";
        fn carrier(k: c_uint) -> Address = "pfslot_carrier(k)";
        fn sit_term(k: c_uint, here: Address) -> CText = "pfslot_sit_term(k, here)";
        fn may_post(k: c_uint, here: Address) -> c_int = "pfslot_may_post(k, here)";
        fn ship_of(component: Address) -> Address = "pfslot_ship_of(component)";
        fn slot_runtime(k: c_uint) -> u64 = "pslots[k].runtime";
        fn slot_ship(k: c_uint) -> Address = "pslots[k].ship";
        fn ship_given(k: c_uint, ship: Address) -> c_int = "uitrade_ship_given(k, ship)";
        fn slot_seated(k: c_uint) -> c_int = "(int)pslots[k].seated";
        fn player_one() -> Address = "pslot_p1";
        fn input_slot_count() -> c_uint = "pilot_slot_count";
        fn input_slot_resolved(i: c_uint) -> c_int = "(int)pilot_slots[i].resolved";
        fn input_slot_object(i: c_uint) -> Address = "(unsigned char *)pilot_slots[i].object";
        fn vehicle_may(k: c_uint) -> c_int = "pvehk_may(k)";
        fn vehicle_ask(k: c_uint, tick: u64) -> c_int = "pvehk_ask(k, tick)";
        fn vehicle_allow(tick: u64) = "pveh_allow(tick)";
        fn transport_installed() -> c_int = "pftr_installed";
        fn transport_note(slot: c_uint, runtime: u64) -> Address =
            "(unsigned char *)(void *)pftr_note(slot, runtime)";
        // the press across X4's export (c_kept_booth.h: the snapshots, a second player's locked booth doors)
        fn booth_before(slot: c_uint, to: Address, name: CText) =
            "(void)(pftr_pressing = pftr_before(slot, to, name))";
        fn booth_after(slot: c_uint, wait: Address) =
            "pftr_after(slot, &pftr_pressing, (pftr_wait *)(void *)wait)";
        fn teleport_live() -> c_int = "(ptele_armed && ptele_installed && !ptele_failed)";
        fn suited_one() -> c_int = "(pdeath_armed && pveh_in_suit && !pilot_slots[0].dead)";
        fn suited_slot(k: c_uint) -> c_int = "(pvehk_suited(k) && ptele_board_on() && !ptele_slots[k].board)";
        fn death_armed() -> c_int = "pdeath_armed";
        fn image_base() -> Address = "pnat_base";
        fn native_live() -> c_int = "pnat_is_live()";
        fn issued() -> u64 = "stats.issued";
    }
    constants {
        UICS_CLASS_TRIGGER = parts_apply::TRIGGER;
        UICS_CLASS_DOOR = parts_apply::DOOR;
        UICS_TEMPLATE = parts_apply::TEMPLATE;
        UICS_TEMPLATE_RECORDS = parts_apply::RECORDS;
        UICS_RECORD_SIZE = parts_apply::SIZE;
        UICS_RECORD_HASH = parts_apply::HASH;
        UICS_CLASS_CRATE = crate_open::CRATE;
        UICS_CLASS_LOCKBOX = crate_open::LOCKBOX;
        UICS_CLASS_LASER_TOWER = x4_needs::LASER_TOWER;
        UICS_CLASS_NAV_BEACON = x4_needs::NAV_BEACON;
        UICS_CLASS_RESOURCE_PROBE = x4_needs::RESOURCE_PROBE;
        UICS_CLASS_SATELLITE = x4_needs::SATELLITE;
        UICS_CLASS_SWITCHABLE = x4_needs::SWITCHABLE;
        UICS_CLASS_MATCH_SPEED = x4_needs::MATCH_SPEED;
        UICS_CRATE_OPEN = crate_open::OPEN;
        UICS_CRATE_OPEN_SLOT = crate_open::SLOT;
        UICS_CRATE_WARES = crate_open::WARES;
        UICS_CRATE_MONEY = crate_open::MONEY;
        UICS_CRATE_DATA = crate_open::DATA;
        UICS_ENTRY_STATE = parts_apply::ENTRY;
        UICS_ENTRY_QUEUED = parts_apply::ENTRY + 4;
        UICS_ENTRY_COUNT = parts_apply::ENTRY + 8;
        UICS_ENTRY_LOCKED = groups_settle::LOCKED;
        UICS_RECORD_GROUP = groups_settle::GROUP;
        UICS_MEMORY = groups_settle::MEMORY;
        UICS_MEMORY_LISTS = groups_settle::LISTS;
        UICS_MEMORY_STRIDE = groups_settle::STRIDE;
        UICS_MEMORY_BOUND = groups_settle::BOUND;
        UICS_ENTRY_TIMES = parts_apply::TIMES;
        UICS_NAME_MAX = NAME_MAX;
        UICS_TYPE_MAX = TYPE_MAX;
        UICS_SHADOW_SLOTS = SHADOW_SLOTS;
        UICS_PASS = MODE_PASS;
        UICS_PEEK = MODE_PEEK;
        UICS_APPLY = MODE_APPLY;
        UICS_SEAT_CLICK = WAY_CLICK;
        UICS_SEAT_HIDDEN = WAY_HIDDEN;
        UIREP_REF = REF;
        PILOT_SLOTS = SLOTS;
        PFOOT_SEAT_CLICK = SEAT_CLICK;
    }
    layouts {
        type uics_slot_arg = SlotArg { component: component, connection: connection };
        type uics_message_details = MessageDetails { poi: poi, component: component, type: kind, connection: connection, flags: flags };
    }
    c_includes {
        "presentation/ui/menus/ui_compslot/c_kept_entries.h";
        "presentation/ui/menus/ui_compslot/c_kept_menus.h";
        "presentation/ui/menus/ui_compslot/c_kept_crate.h";
        "presentation/ui/menus/ui_compslot/c_kept_seat.h";
        "presentation/ui/menus/ui_compslot/group_view.h";
        "presentation/ui/menus/ui_compslot/chair_probe.h";
    }
}
