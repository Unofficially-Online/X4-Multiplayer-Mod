//! What the C unit sees of the UI replay while C code still reads it (tools/dev/rust_shell.py), and what the
//! replay's Rust parts ask of C: the arming and the families (players/input), the slots' presence, the call hooks'
//! table and specs (hooks.h, sites.h), X4's portable IDs (uirep_fn), the other families' rules and status parts, and
//! the counters of the parts that stay C, the slots' ships and posts and X4's GetNumOrders for the queue editor.
//! The parts not in Rust stay C (presentation/ui/replay/ui_replay/*.h, included through
//! presentation/ui/replay/ui_replay_parts.h after the switch).
use core::ffi::c_void;

use crate::win_ffi::{c_long, c_ulong};
use x4::c::*;
use x4::guard::FrameWalk;
use x4::hook::Code;
use x4::{Address, CText, Ordering, Row, data};

use super::components_describe::{Place, PosRot};
use super::state::{ActivityTellFn, MenuHoldFn, RouteFn, STATE};
use super::types::*;
use super::{
    activities_adapt, activities_capture, calls_capture, components_describe, events_push, frames_run,
    hooks_install, natives_apply, passes_run, pins_verify, queue_capture, queue_run, receipts_write,
    refs_encode, refusals_note, replays_arm, routes_walk, sections_stage, sections_take, sections_verify,
    ships_check, status_write, targets_stub,
};

/// X4's GetNumOrders(controllable) (C's uirep_num_orders_override in the tests).
pub type NumOrdersFn = extern "C" fn(u64) -> u32;
/// The ship slot k's player holds a post on (C's uirep_post_ship_test).
pub type PostShipFn = extern "C" fn(c_uint) -> *mut u8;

/// Where a refusal's reason goes (C's `const char **why`); the other families write it themselves.
#[derive(Clone, Copy)]
pub struct Why(Word<usize>);

impl Why {
    /// The reason pointer C handed over; C writes through it without a check.
    fn from_c(why: *mut *const c_char) -> Self {
        Self(Word::from_c(why.cast::<usize>()).expect("why"))
    }

    /// C's `*why = text`.
    pub fn set(self, text: CText) {
        self.0.set(text.as_ptr() as usize);
    }

    /// The pointer, for another family's rule.
    fn as_c(self) -> *mut *const c_char {
        self.0.as_ptr().cast()
    }

    /// The reason as it stands (C's `*why`).
    fn text(self) -> *const c_char {
        self.0.get() as *const c_char
    }
}

/// The replay's stop with the reason (uirep_fail): always false.
pub fn fail(why: Why) -> bool {
    replays_arm::fail(CText::from_c(why.text()))
}

/// The object of a runtime ID (uirep_component, apply.h).
pub fn component_of(runtime: u64) -> Address {
    natives_apply::component(runtime)
}

/// The generic call spec of hook `hook`: its argument letters and what it answers (uirep_spec_of, sites.h).
pub fn call_spec(hook: u32) -> Option<(&'static [u8], u32)> {
    if !is(spec_known_c(hook)) {
        return None;
    }
    Some((spec_text_c(hook).bytes().unwrap_or_default(), spec_returns_c(hook)))
}

/// The cinematic camera hook `kind`'s calls from its activate.
pub fn cine_calls(kind: u32) -> i64 {
    STATE.calls.cine_calls[kind as usize].load(Ordering::SeqCst)
}

/// The cinematic camera's repeats not sent.
pub fn cine_repeats() -> i64 {
    STATE.calls.cine_repeats.load(Ordering::SeqCst)
}

/// Calls naming another player's ship, refused at capture.
pub fn other_ship_refused() -> i64 {
    STATE.calls.other_ship_refused.load(Ordering::SeqCst)
}

/// Calls naming another player's ship, skipped at the apply.
pub fn other_ship_skipped() -> i64 {
    STATE.calls.other_ship_skipped.load(Ordering::SeqCst)
}

/// The address of a captured call's place as its argument word (the call's frame keeps it while it is read).
pub fn place_word(place: &Place) -> u64 {
    core::ptr::from_ref(place) as usize as u64
}

/// The address of the apply's vector argument `i` as its argument word.
pub fn vector_word(i: usize) -> u64 {
    STATE.apply.vectors.as_ptr().cast::<Vector>().wrapping_add(i) as usize as u64
}

/// The address of the apply's text argument `i` as its argument word.
pub fn text_word(i: usize) -> u64 {
    let first = STATE.apply.strings.as_ptr().cast::<u8>();
    first.wrapping_add(i * (STRING_MAX + 1)) as usize as u64
}

/// Whether X4's map lookup is known (uirep_fn.find).
pub fn x4_find_known() -> bool {
    is(x4_find_known_c())
}

/// Whether X4's GetComponentClass is known (uirep_fn.class_of).
pub fn x4_class_of_known() -> bool {
    is(x4_class_of_known_c())
}

/// Whether X4's GetContextByClass is known (uirep_fn.context).
pub fn x4_context_known() -> bool {
    is(x4_context_known_c())
}

/// X4's sector of a runtime ID (GetContextByClass(id, "sector", 0)); faults reach the caller's guard.
pub fn x4_sector_of(id: u64) -> u64 {
    x4_context_c(id, CText::of(c"sector"))
}

/// Whether X4's GetPositionalOffset is known (uirep_fn.position).
pub fn x4_position_known() -> bool {
    is(x4_position_known_c())
}

/// X4's place of a runtime ID in a space's frame (GetPositionalOffset(id, space)); faults reach the caller's guard.
pub fn x4_position(id: u64, space: u64) -> PosRot {
    let mut at = [0f32; 6];
    x4_position_c(id, space, at.as_mut_ptr());
    PosRot { x: at[0], y: at[1], z: at[2], yaw: at[3], pitch: at[4], roll: at[5] }
}

/// Whether X4's soft target clear is known (uirep_fn.target_clear).
pub fn x4_target_clear_known() -> bool {
    is(x4_target_clear_known_c())
}

/// Slot k's scope opened (pslot_enter through uirep_fn.enter).
pub fn x4_enter(k: u32) -> bool {
    is(x4_enter_c(k))
}

/// Slot k's scope closed (pslot_leave through uirep_fn.leave).
pub fn x4_leave(k: u32) -> bool {
    is(x4_leave_c(k))
}

/// Whether the death hold is armed (players/slots/pilot_death's pdeath_armed).
pub fn death_armed() -> bool {
    is(death_armed_c())
}

/// A walking slot's key through its airlock (pilot_death's pvehk_home_key): true when it took the key.
pub fn home_key(slot: u32, input: u32) -> bool {
    is(home_key_c(slot, input))
}

/// Rebuild a validated construction map event in the caller's replay scope.
pub fn plan_run(slot: u32, data: &[u8], why: Why) -> bool {
    is(plan_run_c(slot, data.as_ptr(), why.as_c()))
}

/// Construction map capture and apply counters.
pub fn plan_status(part: &mut [u8]) -> c_int {
    plan_status_c(part.as_mut_ptr().cast(), part.len())
}

/// The component slots' event run (presentation/ui/menus/ui_compslot's uics_run); false = stop with `why`.
pub fn compslot_run(slot: u32, data: &[u8], why: Why) -> bool {
    is(compslot_run_c(slot, data.as_ptr(), why.as_c()))
}

/// Whether pilot slot `i` (slot i + 1) resolved its ship (pilot_slots[i].resolved).
pub fn slot_resolved(i: u32) -> bool {
    is(slot_resolved_c(i))
}

/// Eight bytes of an image region in slot k's store at a 9.00 RVA (uirep_store_read, frame.h: C in both builds).
pub fn store_read_u64(k: u32, rva: u32) -> Option<u64> {
    let mut bytes = [0u8; 8];
    is(store_read_c(k, rva, bytes.as_mut_ptr(), 8)).then(|| u64::from_ne_bytes(bytes))
}

/// A call's eight argument words at C's pointer, read only.
fn args_of(a: *const u64) -> [u64; ARGS] {
    let place = slice(a.cast::<u8>(), ARGS * 8);
    core::array::from_fn(|i| u64::from_ne_bytes(place[i * 8..i * 8 + 8].try_into().expect("argument")))
}

/// A call's eight argument words at C's pointer, run by `body` and written back whole.
fn args_through(a: *mut u64, body: impl FnOnce(&mut [u64; ARGS]) -> u64) -> u64 {
    let mut args = args_of(a);
    let answer = body(&mut args);
    let place = slice_mut(a.cast::<u8>(), ARGS * 8);
    for (i, arg) in args.iter().enumerate() {
        place[i * 8..i * 8 + 8].copy_from_slice(&arg.to_ne_bytes());
    }
    answer
}

/// C's uirep_resolve: 1 resolved, 0 gone; the runtime ID and the object written.
fn resolve_c(bytes: *const u8, runtime: *mut u64, object: *mut *mut u8) -> c_int {
    let (resolved, id, found) = natives_apply::resolve(reference(bytes));
    Word::from_c(runtime).expect("runtime").set(id);
    Word::from_c(object.cast::<usize>()).expect("component").set(found.value());
    match resolved {
        natives_apply::Resolved::Found(..) => 1,
        natives_apply::Resolved::Gone => 0,
    }
}

/// Whether this slot's player is present at `tick` (pilot_slot_present(stats.slot, tick)).
pub fn own_slot_present(tick: u64) -> bool {
    is(own_slot_present_c(tick))
}

/// Whether slot `slot`'s player is present at `tick` (pilot_slot_present).
pub fn slot_present(slot: u32, tick: u64) -> bool {
    is(slot_present_c(slot, tick))
}

/// Whether the UI replay is armed (uirep_armed).
pub fn armed() -> bool {
    is(armed_c())
}

/// Whether this client records its own slot's input (pstk_capturing).
pub fn capturing() -> bool {
    is(capturing_c())
}

/// Whether slot 1's canonical player and X4's image are known (pslot_p1, pnat_base).
pub fn p1_known() -> bool {
    is(p1_known_c())
}

/// Whether X4's own player holds a control position (pfslot_canon_seated).
pub fn p1_seated() -> bool {
    is(p1_seated_c())
}

/// Whether slot k's player is seated (pslots[k].seated).
pub fn slot_seated(k: u32) -> bool {
    is(slot_seated_c(k))
}

/// Whether slot k's player walks (pslots[k].walking).
pub fn slot_walking(k: u32) -> bool {
    is(slot_walking_c(k))
}

/// Whether missions per player are armed (mpp_armed): slots 2+ apply the events family in their own scope.
pub fn mpp_armed() -> bool {
    is(mpp_armed_c())
}

/// Whether a stop held out of sync dropped the pilot pass of `tick` (core/gate/split_hold_pilot.h).
pub fn split_dropped(tick: u64) -> bool {
    is(split_dropped_c(tick))
}

/// Whether players/input/pilot_early stages at the step's start (pilot_early).
pub fn pilot_early() -> bool {
    is(pilot_early_c())
}

/// Whether one of the client-local scopes is open: the UI's move, a presentation dispatch, the presentation scope, a
/// render slot (C reads them in that order).
pub fn ui_scope_open() -> bool {
    is(ui_scope_open_c())
}

/// Whether the reload hold is armed (players/ui_reload_hold's uirh_armed).
pub fn reload_hold_armed() -> bool {
    is(reload_hold_armed_c())
}

/// Whether call hook `hook` has a call spec (uirep_spec_of(hook) != NULL).
pub fn spec_known(hook: u32) -> bool {
    is(spec_known_c(hook))
}

/// The bytes a queue event of `data` takes, 0 when not valid (uirep_queue_length).
pub fn queue_length(data: &[u8]) -> u32 {
    queue_length_c(data.as_ptr(), data.len() as c_uint)
}

/// The queue editor's spec of hook `hook`: its argument letters and what it answers (uirep_queue_spec_of).
pub fn queue_spec(hook: u32) -> Option<(&'static [u8], u32)> {
    if !is(queue_spec_known_c(hook)) {
        return None;
    }
    Some((queue_spec_text_c(hook).bytes().unwrap_or_default(), queue_spec_returns_c(hook)))
}

/// X4's own function of hook `hook` with these arguments (uirep_forward, calls.h).
pub fn forward(hook: u32, args: &[u64; ARGS]) -> u64 {
    forward_c(hook, args.as_ptr())
}

/// The queue's length X4 has for a controllable (X4's GetNumOrders).
pub fn x4_num_orders(ctl: u64) -> u32 {
    let num_orders: NumOrdersFn = data::ui_export::proposed::function::FFI_GET_NUM_ORDERS.as_c_fn();
    num_orders(ctl)
}

/// The tests' ship of slot k's post.
pub fn call_post_ship_test(test: PostShipFn, k: u32) -> Address {
    Address::new(test(k) as usize)
}

/// A text argument of a hooked call (a C string pointer in the argument word), read at most `max` bytes far.
pub fn arg_text(value: u64, max: usize) -> Option<&'static [u8]> {
    cstr_bounded(value as usize as *const c_char, max)
}

/// A text argument of a queue event kept 0-terminated in argument place `i` while X4 runs the call; its
/// address as the argument word.
pub fn keep_string(i: usize, text: &[u8]) -> u64 {
    let mut strings = STATE.orders.strings.get();
    strings[i][..text.len()].copy_from_slice(text);
    strings[i][text.len()] = 0;
    STATE.orders.strings.set(strings);
    let first = STATE.orders.strings.as_ptr().cast::<u8>();
    first.wrapping_add(i * (STRING_MAX + 1)) as usize as u64
}

/// The arguments of a hooked call at C's pointer, run by the queue editor's capture and written back (a
/// predicted call sets its check-only flag in the caller's array, as C does).
fn queue_call_c(hook: c_uint, a: *mut u64) -> u64 {
    args_through(a, |args| queue_capture::call(hook, args))
}

/// One queue event run, its line in C's (what, capacity) buffer; 1 ran, 0 skipped, -1 stop.
fn queue_run_c(slot: c_uint, data: *const u8, n: c_uint, what: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(what, capacity);
    match queue_run::run(slot, slice(data, n as usize), &mut row) {
        queue_run::Ran::Called => 1,
        queue_run::Ran::Skipped => 0,
        queue_run::Ran::Stop => -1,
    }
}

/// The bytes a generic call event of hook `hook` takes in `data` (uirep_call_length of its spec; 0 without one).
pub fn call_length(hook: u32, data: &[u8]) -> u32 {
    call_spec(hook).map_or(0, |(spec, _)| calls_capture::call_length(spec, data))
}

/// presentation/ui/menus/ui_compslot's rule for its op (uics_event_ok).
pub fn compslot_event_ok(slot: u32, code: u32, data: &[u8], why: Why) -> bool {
    is(compslot_ok_c(slot, code, data.as_ptr(), data.len() as c_uint, why.as_c()))
}

/// presentation/ui/menus/ui_trade's rule for its two ops (uitrade_event_ok).
pub fn trade_event_ok(slot: u32, code: u32, data: &[u8], why: Why) -> bool {
    is(trade_ok_c(slot, code, data.as_ptr(), data.len() as c_uint, why.as_c()))
}

/// presentation/ui/menus/ui_build's rule for its parts (uibuild_event_ok).
pub fn build_event_ok(slot: u32, code: u32, data: &[u8], why: Why) -> bool {
    is(build_ok_c(slot, code, data.as_ptr(), data.len() as c_uint, why.as_c()))
}

/// presentation/ui/menus/ui_bulk's rule for its parts (uibulk_event_ok).
pub fn bulk_event_ok(slot: u32, data: &[u8], why: Why) -> bool {
    is(bulk_ok_c(slot, data.as_ptr(), data.len() as c_uint, why.as_c()))
}

/// presentation/ui/menus/ui_bulk's hold for an accepted event (uibulk_hold_push): 1 held, 0 not held, -1 refused.
pub fn bulk_hold_push(code: u32, data: &[u8]) -> c_int {
    bulk_hold_push_c(code, data.as_ptr(), data.len() as c_uint)
}

/// players/factions/ui_faction's rule for its parts (uifac_event_ok).
pub fn faction_event_ok(slot: u32, code: u32, data: &[u8], why: Why) -> bool {
    is(faction_ok_c(slot, code, data.as_ptr(), data.len() as c_uint, why.as_c()))
}

/// players/missions/ui_missions' rule for the mission and conversation ops (uimis_event_ok).
pub fn missions_event_ok(slot: u32, code: u32, data: &[u8], why: Why) -> bool {
    is(missions_ok_c(slot, code, data.as_ptr(), data.len() as c_uint, why.as_c()))
}

/// The component slots' status part at a row's end (uics_status).
pub fn compslot_status(part: &mut [u8]) -> c_int {
    compslot_status_c(part.as_mut_ptr().cast(), part.len())
}

/// The reload hold's status part at a row's end (uirh_status).
pub fn reload_hold_status(part: &mut [u8]) -> c_int {
    reload_hold_status_c(part.as_mut_ptr().cast(), part.len())
}

/// A reference's 12 bytes at a C pointer.
fn reference_mut<'a>(at: *mut u8) -> &'a mut [u8; REF] {
    <&mut [u8; REF]>::try_from(slice_mut(at, REF)).expect("reference")
}

/// A reference's 12 bytes at a C pointer, read only.
fn reference<'a>(at: *const u8) -> &'a [u8; REF] {
    <&[u8; REF]>::try_from(slice(at, REF)).expect("reference")
}

/// C's uirep_section_ok: 1 and `*capture16`, or 0 and `*why`.
fn section_ok_c(
    slot: c_uint,
    bytes: *const u8,
    n: c_uint,
    capture16: *mut u16,
    why: *mut *const c_char,
) -> c_int {
    match sections_verify::section_ok(slot, slice(bytes, n as usize), Why::from_c(why)) {
        Some(tick) => {
            Word::from_c(capture16).expect("capture16").set(tick);
            1
        }
        None => 0,
    }
}

/// C's uirep_get_ref: the runtime ID, and the check into `*check`.
fn get_ref_c(bytes: *const u8, check: *mut u32) -> u64 {
    let (runtime, portable_check) = refs_encode::get_ref(reference(bytes));
    Word::from_c(check).expect("check").set(portable_check);
    runtime
}

/// Whether SETA is armed (session/seta's seta_armed).
pub fn seta_armed() -> bool {
    is(seta_armed_c())
}

/// Whether the long-range scan is armed (presentation/ui/scan_long's scl_armed).
pub fn scan_long_armed() -> bool {
    is(scan_long_armed_c())
}

/// Whether the scan mode is armed (presentation/ui/scan_mode's scm_armed).
pub fn scan_mode_armed() -> bool {
    is(scan_mode_armed_c())
}

/// Whether slot k's pilot is dead (pilot_slots[k - 1].dead).
pub fn slot_dead(k: u32) -> bool {
    is(slot_dead_c(k))
}

/// Whether X4's travel drive getter is known (uirep_fn.drive).
pub fn x4_drive_known() -> bool {
    is(x4_drive_known_c())
}

/// X4's own "can travel" of a ship (its vtable slot 1008).
pub fn x4_can_travel(ship: Address) -> bool {
    is(x4_can_travel_c(ship))
}

/// X4's "can scan" test of the long-range scan for a player (scan_long's scl_may_start).
pub fn scan_long_may_start(player_k: Address) -> bool {
    is(scan_long_may_start_c(player_k))
}

/// Whether a player may start SETA (seta's seta_may_start).
pub fn seta_may_start(player_k: Address) -> bool {
    is(seta_may_start_c(player_k))
}

/// This client's own SETA start that is not sent (seta's seta_start_kept: sector loading on).
pub fn seta_start_kept() -> bool {
    is(seta_start_kept_c())
}

/// X4's soft target set of a component's UI association with the element's offset and flag.
pub fn x4_target_set(association: Address, offset: &[u8; OFFSET], flag: u8) {
    x4_target_set_c(association, offset.as_ptr(), flag);
}

/// The activity event to slot k's listeners as slot k's (players/slots/pilot_death's pvehk_forward).
pub fn forward_event(k: u32, event: &mut [u8; ACTIVITY_EVENT_SIZE], now: f64) {
    forward_event_c(k, event.as_mut_ptr(), now);
}

/// The tests' menu hold of slot k (its answer as it gave it).
pub fn call_menu_hold_test(test: MenuHoldFn, k: u32) -> c_int {
    test(k)
}

/// The tests' receiver of the activity event.
pub fn call_activity_tell_test(test: ActivityTellFn, k: u32, event: &[u8; ACTIVITY_EVENT_SIZE]) {
    test(k, event.as_ptr());
}

/// The tests' route: the frames above the soft target's function, their count as it answered.
pub fn call_route_test(test: RouteFn, site: u32, frames: &mut [u32; ROUTE_DEPTH]) -> usize {
    test(site, frames.as_mut_ptr(), ROUTE_DEPTH as c_uint) as usize
}

/// The diagnostics rows as text into C's buffer (uirep_act_text).
fn act_text_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    activities_capture::act_text(&mut row, capacity)
}

/// The tests' entry of the route walk: C's CONTEXT by pointer, the frames into C's array (uirep_route_unwind).
/// The walk goes on a copy of the CONTEXT: C unwound the caller's in place (no caller reads it after).
fn route_unwind_c(context: *mut CpuContext, base: *const u8, frames: *mut u32, capacity: c_uint) -> c_uint {
    if capacity == 0 {
        return 0; // C reads the CONTEXT only inside its loop
    }
    assert!(!frames.is_null(), "uirep_route_unwind frames");
    let walk = FrameWalk::from_c(address_of(context)).expect("uirep_route_unwind context");
    routes_walk::unwind(walk, address_of(base), slice_mut(frames, capacity as usize)) as c_uint
}

/// Site `i`'s stride into C's buffer of a stride's bytes (uirep_write_site, the tests); its length.
fn write_site_c(i: c_uint, p: *mut u8) -> c_uint {
    let (bytes, n) = hooks_install::site_bytes(i);
    slice_mut(p, bytes.len()).copy_from_slice(&bytes);
    n
}

/// The address C handed over.
fn address_of<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// The soft target set block's Rust function, as its stride calls it (uirep_target_set_stub).
type TargetSetFn = extern "C" fn(*mut u8, *mut u8);
/// The soft target clear block's Rust function (uirep_target_clear_stub).
type TargetClearFn = extern "C" fn(*mut u8);

/// The set block's function, for its stride's call.
pub fn target_set_code() -> Address {
    Code::of::<TargetSetFn>(c_functions::uirep_target_set_stub).address()
}

/// The clear block's function, for its stride's call.
pub fn target_clear_code() -> Address {
    Code::of::<TargetClearFn>(c_functions::uirep_target_clear_stub).address()
}

/// Hook `i`'s first bytes as its stride copies them (uirep_hooks[i].bytes; its prefix says how many count).
pub fn hook_bytes(i: u32) -> [u8; 9] {
    let mut bytes = [0u8; 9];
    hook_bytes_c(i, bytes.as_mut_ptr());
    bytes
}

/// The same bytes as hook `i`'s stride runs them, and how many they are (uirep_hook_copy: a load from beside the
/// instruction loads the place itself).
pub fn hook_copy(i: u32) -> ([u8; HOOK_COPY], usize) {
    let mut bytes = [0u8; HOOK_COPY];
    let length = hook_copy_c(i, bytes.as_mut_ptr());
    (bytes, length as usize)
}

/// The number X4 gave the order in place `place` (from 1) of `ctl`'s queue; 0 without one.
pub fn order_number(ctl: u64, place: u32) -> u64 {
    order_number_c(ctl, place)
}

/// Where the order of that number stands now, first looked for at `place`; None when it is over.
pub fn order_place(ctl: u64, place: u32, number: u64) -> Option<u32> {
    Some(order_place_c(ctl, place, number)).filter(|&place| place != 0)
}

/// Whether hook `hook` is a coordination point's and slot `slot` has no company among players who have their own
/// (uirep_points_closed).
pub fn points_closed(hook: u32, slot: u32) -> bool {
    is(points_closed_c(hook, slot))
}

/// Coordination point `point`, as the menus count them, of slot `slot`'s company, as X4 holds it (uirep_point_number).
pub fn point_number(slot: u32, point: u32) -> u32 {
    point_number_c(slot, point)
}

/// Soft target site `i`'s five bytes (uirep_sites[i].bytes).
pub fn site_bytes(i: u32) -> [u8; 5] {
    let mut bytes = [0u8; 5];
    site_bytes_c(i, bytes.as_mut_ptr());
    bytes
}

/// Whether hook `i`'s function hashes as pinned (uirep_hooks[i].pin, .sha).
pub fn hook_pin_holds(i: u32) -> bool {
    is(hook_pin_holds_c(i))
}

/// Whether pin `i` of the pin table holds.
pub fn pin_holds(i: u32) -> bool {
    is(pin_holds_c(i))
}

/// Whether ui_compslot wants its two perform hooks (uics_hooks_wanted).
pub fn compslot_hooks_wanted() -> bool {
    is(compslot_hooks_wanted_c())
}

/// Whether X4's UI move is known (uirep_fn.ui_move: a test's, or the stride).
pub fn fn_ui_move_known() -> bool {
    is(fn_ui_move_known_c())
}

/// Whether X4's StartActivity is known (uirep_fn.start).
pub fn fn_start_known() -> bool {
    is(fn_start_known_c())
}

/// Whether X4's StopActivity is known (uirep_fn.stop).
pub fn fn_stop_known() -> bool {
    is(fn_stop_known_c())
}

/// Whether hook `i`'s way to X4's function is known (uirep_fn.forward[i]).
pub fn fn_forward_known(i: u32) -> bool {
    is(fn_forward_known_c(i))
}

/// The failed pin's text (uirep_arm's static pin_why).
pub fn pin_why_text() -> CText {
    CText::from_c(field_pointer::<[u8; 32], _>(&STATE.install.pin_why).cast::<c_char>())
}

/// Whether the replay failed (uirep_failed).
pub fn failed() -> bool {
    is(failed_c())
}

/// uirep_failed set or cleared.
pub fn set_failed(failed: bool) {
    set_failed_c(flag(failed));
}

/// uirep_armed set or cleared.
pub fn set_armed(armed: bool) {
    set_armed_c(flag(armed));
}

/// Whether the runtime IDs are set (rid_mode == RID_SET).
pub fn runtime_ids_set() -> bool {
    is(runtime_ids_set_c())
}

/// Whether pilot fire is armed (pfire_armed).
pub fn fire_armed() -> bool {
    is(fire_armed_c())
}

/// Whether the missions and conversation families are ready (uimis_ready).
pub fn missions_ready() -> bool {
    is(missions_ready_c())
}

/// Whether the faction family is ready (uifac_ready).
pub fn faction_ready() -> bool {
    is(faction_ready_c())
}

/// The trade family's part of the pass (uitrade_pass).
pub fn trade_pass(tick: u64) -> bool {
    is(trade_pass_c(tick))
}

/// The faction family's part of the pass (uifac_pass).
pub fn faction_pass(tick: u64) -> bool {
    is(faction_pass_c(tick))
}

/// The guard's wait before the first step is over, its own entries X4's again (uiguard_end_wait).
pub fn guard_end_wait() -> bool {
    is(guard_end_wait_c())
}

/// The UI guard's part of the pass (uiguard_pass).
pub fn guard_pass(tick: u64) -> bool {
    is(guard_pass_c(tick))
}

/// Whether the native pilot is armed in stock mode (pnat_armed, pnat_mode).
pub fn native_stock() -> bool {
    is(native_stock_c())
}

/// Whether the slots of players 2..N are armed (pslot_armed).
pub fn slots_armed() -> bool {
    is(slots_armed_c())
}

/// Whether the present module is armed (pres_armed).
pub fn present_armed() -> bool {
    is(present_armed_c())
}

x4::c_api! {
    module "presentation/ui/replay/ui_replay" prefix x4uirep;
    state {
        uirep_stage_name: CText = STATE.stage_name;
        uirep_why: CText = STATE.why;
        uirep_installed: c_int = STATE.installed;
        uirep_restored: c_int = STATE.restored;
        uirep_pins_checked: c_int = STATE.pins_checked;
        uirep_replaying: Volatile<c_long> = STATE.replaying;
        uirep_stopped: c_int = STATE.stopped;
        uirep_queue: [Event; 8192] = STATE.queue;
        uirep_queue_head: c_uint = STATE.queue_head;
        uirep_queue_count: c_uint = STATE.queue_count;
        uirep_ring: [[Staged; 64]; 8] = STATE.ring;
        uirep_refusals: [Refusal; 32] = STATE.refusals;
        uirep_refusal_head: c_uint = STATE.refusal_head;
        uirep_refusal_tail: c_uint = STATE.refusal_tail;
        uirep_frame_tick: u64 = STATE.frame_tick;
        uirep_frame_hash: u64 = STATE.frame_hash;
        uirep_results_hash: u64 = STATE.results_hash;
        uirep_results_tick: u64 = STATE.results_tick;
        uirep_frame_events: c_uint = STATE.frame_events;
        uirep_captured: Volatile<i64> = STATE.captured;
        uirep_refused: Volatile<i64> = STATE.refused;
        uirep_taken: Volatile<i64> = STATE.taken;
        uirep_staged_count: Volatile<i64> = STATE.staged_count;
        uirep_applied_native: Volatile<i64> = STATE.applied_native;
        uirep_applied_lua: Volatile<i64> = STATE.applied_lua;
        uirep_stale: Volatile<i64> = STATE.stale;
        uirep_passed: Volatile<i64> = STATE.passed;
        uirep_scope_start: Volatile<i64> = STATE.scope_start;
        uirep_scope_stop: Volatile<i64> = STATE.scope_stop;
        uirep_scope_refused: Volatile<i64> = STATE.scope_refused;
        uirep_scope_nested: Volatile<i64> = STATE.scope_nested;
        uirep_unavailable: Volatile<i64> = STATE.unavailable;
        uirep_guard_refused: Volatile<i64> = STATE.guard_refused;
        uirep_target_passed: Volatile<i64> = STATE.target_passed;
        uirep_lua_errors: Volatile<i64> = STATE.lua_errors;
        uirep_waits: Volatile<i64> = STATE.waits;
        uirep_calls_applied: Volatile<i64> = STATE.calls_applied;
        uirep_travel_left: Volatile<i64> = STATE.travel_left;
        uirep_ap_placed: Volatile<i64> = STATE.ap_placed;
        uirep_ap_rotated: Volatile<i64> = STATE.ap_rotated;
        uirep_ap_unnamed: Volatile<i64> = STATE.ap_unnamed;
        uirep_ap_last: [c_char; 168] = STATE.ap_last;
        uirep_q_aliases: [QueueAlias; 32] = STATE.orders.aliases;
        uirep_q_alias_count: c_uint = STATE.orders.alias_count;
        uirep_q_pending_ctl: [u64; 32] = STATE.orders.pending_ctl;
        uirep_q_pending_seq: [u32; 32] = STATE.orders.pending_seq;
        uirep_q_captured_creates: u32 = STATE.orders.captured_creates;
        uirep_q_applied: [u32; 8] = STATE.orders.applied;
        uirep_q_captured: Volatile<i64> = STATE.orders.captured;
        uirep_q_calls: Volatile<i64> = STATE.orders.calls;
        uirep_q_mapped: Volatile<i64> = STATE.orders.mapped;
        uirep_q_moved: Volatile<i64> = STATE.orders.moved;
        uirep_q_creates: Volatile<i64> = STATE.orders.creates;
        uirep_q_skipped: Volatile<i64> = STATE.orders.skipped;
        uirep_num_orders_override: Option<extern "C" fn(u64) -> u32> = STATE.orders.num_orders_test;
        uirep_post_ship_test: Option<extern "C" fn(c_uint) -> *mut u8> = STATE.orders.post_ship_test;
        uirep_act_rows: [ActRow; 4] = STATE.travel.act_rows;
        uirep_act_head: c_uint = STATE.travel.act_head;
        uirep_menu_hold_test: Option<extern "C" fn(c_uint) -> c_int> = STATE.travel.menu_hold_test;
        uirep_setter_depth: c_int = STATE.travel.setter_depth;
        uirep_activity_told: Volatile<i64> = STATE.travel.activity_told;
        uirep_activity_tell_test: Option<extern "C" fn(c_uint, *const u8)> = STATE.travel.activity_tell_test;
        uirep_travel_defer: c_int = STATE.travel.defer;
        uirep_travel_deferred: Volatile<i64> = STATE.travel.deferred;
        uirep_target_ui: Volatile<i64> = STATE.target.ui;
        uirep_target_ui_refused: Volatile<i64> = STATE.target.ui_refused;
        uirep_target_md: Volatile<i64> = STATE.target.md;
        uirep_route_faults: Volatile<i64> = STATE.target.route_faults;
        uirep_route_last: [u32; 6] = STATE.target.route_last;
        uirep_route_last_count: c_uint = STATE.target.route_last_count;
        uirep_route_reached: Volatile<c_int> = STATE.target.route_reached;
        uirep_route_override: Option<extern "C" fn(c_uint, *mut u32, c_uint) -> c_uint> = STATE.target.route_override;
        uirep_cine_have: [c_int; 2] = STATE.calls.cine_have;
        uirep_cine_repeats: Volatile<i64> = STATE.calls.cine_repeats;
        uirep_other_ship_refused: Volatile<i64> = STATE.calls.other_ship_refused;
        uirep_other_ship_skipped: Volatile<i64> = STATE.calls.other_ship_skipped;
        uirep_target_swept: Volatile<i64> = STATE.receipt.target_swept;
        uirep_page: *mut u8 = STATE.install.page;
        uirep_patched: [[u8; 5]; 75] = STATE.install.patched;
        uirep_site_patched: [[u8; 5]; 3] = STATE.install.site_patched;
        uirep_arm_why: CText = STATE.install.arm_why;
    }
    functions {
        fn uirep_alloc_page() -> *mut u8 = hooks_install::page_alloc().map_or(core::ptr::null_mut(), |page| page.as_c());
        fn uirep_hook_used(i: c_uint) -> c_int = flag(hooks_install::hook_used(i));
        fn uirep_stride(i: c_uint) -> *mut u8 = hooks_install::stride(i).as_c();
        fn uirep_site_stride(i: c_uint) -> *mut u8 = hooks_install::site_stride(i).as_c();
        fn uirep_write_site(i: c_uint, p: *mut u8) -> c_uint = write_site_c(i, p);
        fn uirep_install() -> c_int = flag(hooks_install::install());
        fn uirep_uninstall() = hooks_install::uninstall();
        fn uirep_intact() -> c_int = flag(hooks_install::intact());
        fn uirep_pins() -> c_int = flag(pins_verify::pins());
        fn uirep_fail(why: *const c_char) -> c_int = flag(replays_arm::fail(CText::from_c(why)));
        fn uirep_refuse(why: *const c_char) -> c_int = flag(replays_arm::refuse(CText::from_c(why)));
        fn uirep_slot_player(slot: c_uint) -> *const u8 = replays_arm::player_of(slot).as_c().cast_const();
        fn uirep_arm_using(families: c_uint) -> c_int = flag(replays_arm::arm_using(families));
        fn uirep_arm(families: c_uint) -> c_int = flag(replays_arm::arm(families));
        fn uirep_guard_pass(tick: u64) -> c_int = flag(passes_run::guard_pass(tick));
        fn uirep_async_fail(why: *const c_char) = passes_run::async_fail(CText::from_c(why));
        fn uirep_pass(tick: u64) -> c_int = flag(passes_run::pass(tick));
        fn uirep_restore() = passes_run::restore();
        fn uirep_local_phase() -> c_int = flag(events_push::local_phase());
        fn uirep_capture_now() -> c_int = flag(events_push::capture_now());
        fn uirep_note_refusal_detail(what: *const c_char, why: *const c_char, detail: *const c_char) =
            refusals_note::note_detail(CText::from_c(what), CText::from_c(why), cstr(detail));
        fn uirep_note_refusal(what: *const c_char, why: *const c_char) =
            refusals_note::note(CText::from_c(what), CText::from_c(why));
        fn uirep_guard_refuse(slot: c_uint) = refusals_note::guard_refuse(slot);
        fn uirep_op_name(op: c_uint) -> *const c_char = refusals_note::op_name(op).as_ptr();
        fn uirep_push(op: c_uint, data: *const u8, length: c_uint) -> c_int =
            flag(events_push::push(op, slice(data, length.min(EVENT_FIT as c_uint + 1) as usize)));
        fn uirep_mute(slot: c_int, first: c_uint) -> c_uint = events_push::mute(slot, first);
        fn uirep_mute_slot(slot: c_int) -> c_int = events_push::mute_slot(slot);
        fn uirep_answerer() -> c_uint = events_push::answerer();
        fn uirep_take_made() -> c_uint = events_push::take_made();
        fn uirep_mute_creates() -> c_uint = events_push::mute_creates();
        fn uirep_check_of(runtime: u64) -> u32 = refs_encode::check_of(runtime);
        fn uirep_put_ref(out: *mut u8, runtime: u64) = refs_encode::put_ref(reference_mut(out), runtime);
        fn uirep_get_ref(bytes: *const u8, check: *mut u32) -> u64 = get_ref_c(bytes, check);
        fn uipev_event_ok(slot: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            flag(sections_verify::event_ok(slot, op::PLAN_EVENT, slice(data, n as usize), Why::from_c(why)));
        fn uirep_event_ok(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            flag(sections_verify::event_ok(slot, op, slice(data, n as usize), Why::from_c(why)));
        fn uirep_section_ok(slot: c_uint, b: *const u8, n: c_uint, capture16: *mut u16, why: *mut *const c_char) -> c_int =
            section_ok_c(slot, b, n, capture16, why);
        fn uirep_take(tick: u64, budget: c_uint, out: *mut u8) -> c_uint =
            sections_take::take(tick, slice_mut(out, budget.min(SECTION_MAX as c_uint) as usize));
        fn uirep_take_fill(tick: u64, budget: c_uint, out: *mut u8) -> c_uint =
            sections_take::take_fill(tick, slice_mut(out, budget.min(SECTION_MAX as c_uint) as usize));
        fn uirep_take_room(tick: u64, budget: c_uint) -> c_uint =
            sections_take::take_room(tick, budget.min(SECTION_MAX as c_uint) as usize);
        fn uirep_stage(slot: c_uint, bytes: *const u8, length: c_uint, now: u64, why: *mut *const c_char) -> c_int =
            flag(sections_stage::stage(slot, slice(bytes, length as usize), now, Why::from_c(why)));
        fn uirep_refusals_text(out: *mut c_char, capacity: usize) -> c_int =
            status_write::refusals_text(slice_mut(out.cast::<u8>(), capacity));
        fn uirep_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, |row: &mut Row<'_>| status_write::status(row));
        fn uirep_queue_reset() = queue_run::reset();
        fn uirep_q_own_applied() -> u32 = queue_capture::own_applied();
        fn uirep_q_map(slot: c_uint, ctl: u64, index: u32, seen: u32) -> u32 =
            queue_run::map_index(slot, ctl, index, seen);
        fn uirep_other_slot_ship(runtime: u64, slot: c_uint) -> c_int =
            flag(ships_check::other_slot_ship(runtime, slot));
        fn uirep_slot_ship_for(runtime: u64, slot: c_uint) -> c_int = flag(ships_check::slot_ship_for(runtime, slot));
        fn uirep_friends_ship(runtime: u64, slot: c_uint) -> c_int = flag(ships_check::friends_ship(runtime, slot));
        fn uirep_sits_in(k: c_uint, object: *const u8) -> c_int = flag(ships_check::sits_in(k, Address::new(object as usize)));
        fn uirep_ship_held_other(runtime: u64, slot: c_uint) -> c_int =
            flag(ships_check::held_by_other(runtime, slot));
        fn uirep_queue_call(hook: c_uint, a: *mut u64) -> u64 = queue_call_c(hook, a);
        fn uirep_queue_run(slot: c_uint, data: *const u8, n: c_uint, what: *mut c_char, capacity: usize) -> c_int =
            queue_run_c(slot, data, n, what, capacity);
        fn uirep_activity_valid(slot: c_uint, activity: c_int, stop: c_int) -> c_int =
            flag(activities_capture::activity_valid(slot, activity, stop != 0));
        fn uirep_act_note(kind: c_char, op: c_uint, activity: c_int) = activities_capture::act_note(kind, op, activity);
        fn uirep_act_text(out: *mut c_char, capacity: usize) -> c_int = act_text_c(out, capacity);
        fn uirep_route_unwind(c: *mut CpuContext, base: *const u8, frames: *mut u32, capacity: c_uint) -> c_uint =
            route_unwind_c(c, base, frames, capacity);
        fn uirep_menu_hold_travel(k: c_uint) -> c_int = activities_adapt::menu_hold_travel(k);
        fn uirep_set_activity(s: *mut PslotSlot, activity: c_int) =
            activities_adapt::set_activity(slot_index(s), activity);
        fn uirep_adapter_start(s: *mut PslotSlot, activity: c_int) =
            activities_adapt::adapter_start(slot_index(s), activity);
        fn uirep_adapter_stop(s: *mut PslotSlot, activity: c_int) =
            activities_adapt::adapter_stop(slot_index(s), activity);
        fn uirep_activity_start(a: *mut c_void, activity: c_int, flag: u8) =
            activities_capture::activity_start(address_of(a), activity, flag);
        fn uirep_activity_stop(a: *mut c_void, activity: c_int, flag: u8) =
            activities_capture::activity_stop(address_of(a), activity, flag);
        fn uirep_component_id(component: *const u8) -> u64 = targets_stub::component_id(address_of(component));
        fn uirep_set_hint(id: u64) = targets_stub::set_hint(id);
        fn uirep_get_hint() -> u64 = targets_stub::get_hint();
        fn uirep_target_set_stub(component: *mut u8, element: *mut u8) =
            targets_stub::target_set_stub(address_of(component), address_of(element));
        fn uirep_target_clear_stub(component: *mut u8) = targets_stub::target_clear_stub(address_of(component));
        fn uirep_orders_clear(id: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64) -> u64 =
            calls_capture::orders_clear(&[id, a, b, c, d, e, f, g]);
        fn uirep_orders_clear2(id: u64, a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64) -> u64 =
            calls_capture::orders_clear2(&[id, a, b, c, d, e, f, g]);
        fn uirep_call(hook: c_uint, a: *mut u64) -> u64 = args_through(a, |args| calls_capture::call(hook, args));
        fn uirep_forward(hook: c_uint, a: *const u64) -> u64 = forward(hook, &args_of(a));
        fn uirep_cine_repeat(hook: c_uint, a: *const u64) -> c_int = flag(calls_capture::cine_repeat(hook, &args_of(a)));
        fn uirep_describe(component: *const u8, id: u64, out: *mut c_char, capacity: usize) =
            components_describe::describe(address_of(component), id, slice_mut(out.cast::<u8>(), capacity));
        fn uirep_ui_move(object: *mut c_void) = calls_capture::ui_move(address_of(object));
        fn uirep_component(runtime: u64) -> *mut u8 = natives_apply::component(runtime).as_c();
        fn uirep_resolve(data: *const u8, runtime: *mut u64, component: *mut *mut u8) -> c_int =
            resolve_c(data, runtime, component);
        fn uirep_run_section(slot: c_uint, e: *const Staged, why: *mut *const c_char) -> c_int =
            flag(natives_apply::run_section(slot, refer(e).expect("staged"), Why::from_c(why)));
        fn uirep_frame(tick: u64, why: *mut *const c_char) -> c_int = flag(frames_run::frame(tick, Why::from_c(why)));
        fn uirep_lua_events(tick: u64, out: *mut c_char, capacity: usize) -> c_int =
            frames_run::lua_events(tick, slice_mut(out.cast::<u8>(), capacity));
        fn uirep_result(tick: u64, ok: c_int) = frames_run::result(tick, ok != 0);
        fn uirep_target_sweep(player: *const u8) = receipts_write::target_sweep(address_of(player));
        fn uirep_target_trace_text(out: *mut c_char, capacity: usize) -> c_int =
            receipts_write::target_trace_text(slice_mut(out.cast::<u8>(), capacity));
        fn uirep_frame_text(out: *mut c_char, capacity: usize) -> c_int =
            receipts_write::frame_text(slice_mut(out.cast::<u8>(), capacity));
    }
    imports {
        fn command_note(slot: u32, id: u64) = "mpp_cmd_note(slot, id)";
        fn cine_view_dropped() -> i64 = "InterlockedCompareExchange64(&uirep_cine_view_dropped, 0, 0)";
        fn cine_view_replayed() -> i64 = "InterlockedCompareExchange64(&uirep_cine_view_replayed, 0, 0)";
        fn hook_rva(i: c_uint) -> c_uint = "uirep_hooks[i].rva";
        fn hook_prefix(i: c_uint) -> c_uint = "uirep_hooks[i].prefix";
        fn hook_bytes_c(i: c_uint, out: *mut u8) = "memcpy(out, UIREP_HOOK_BYTES(i), uirep_hooks[i].prefix)";
        fn hook_copy_c(i: c_uint, out: *mut u8) -> c_uint = "uirep_hook_copy(i, out)";
        fn order_number_c(ctl: u64, place: c_uint) -> u64 = "uirep_order_number(ctl, place)";
        fn order_place_c(ctl: u64, place: c_uint, number: u64) -> c_uint = "uirep_order_place(ctl, place, number)";
        fn points_closed_c(hook: c_uint, slot: c_uint) -> c_int = "uirep_points_closed(hook, slot)";
        fn point_number_c(slot: c_uint, point: c_uint) -> c_uint = "uirep_point_number(slot, point)";
        fn hook_wrapper(i: c_uint) -> Address = "(unsigned char *)uirep_hooks[i].wrapper";
        fn hook_pin_holds_c(i: c_uint) -> c_int =
            "hash_ok(X4P(uirep_hooks[i].rva), uirep_hooks[i].pin, uirep_hooks[i].sha)";
        fn site_rva(i: c_uint) -> c_uint = "uirep_sites[i].rva";
        fn site_bytes_c(i: c_uint, out: *mut u8) = "memcpy(out, uirep_sites[i].bytes, 5)";
        fn pin_count() -> c_uint = "(unsigned)UIREP_PIN_COUNT";
        fn pin_holds_c(i: c_uint) -> c_int =
            "hash_ok(X4P(uirep_pin_table[i].rva), uirep_pin_table[i].size, uirep_pin_table[i].sha)";
        fn pin_rva(i: c_uint) -> c_uint = "uirep_pin_table[i].rva";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn md_set_vtable() -> c_uint = "UIREP_MD_SET_VTABLE";
        fn md_set_fn() -> c_uint = "UIREP_MD_SET_FN";
        fn md_clear_vtable() -> c_uint = "UIREP_MD_CLEAR_VTABLE";
        fn md_clear_fn() -> c_uint = "UIREP_MD_CLEAR_FN";
        fn md_run_entry(vtable: c_uint) -> Address = "(unsigned char *)((void **)(X4P(vtable)))[3]";
        fn clear_error_rva() -> c_uint = "UIREP_CLEAR_ERROR";
        fn label_numbered_rva() -> c_uint = "UIREP_LABEL_NUMBERED";
        fn page_near_rva() -> c_uint = "UIREP_PAGE_NEAR";
        fn reach_low_rva() -> c_uint = "UIREP_REACH_LOW";
        fn reach_high_rva() -> c_uint = "UIREP_REACH_HIGH";
        fn compslot_hooks_wanted_c() -> c_int = "uics_hooks_wanted()";
        fn fn_ui_move_known_c() -> c_int = "uirep_fn.ui_move != NULL";
        fn set_fn_ui_move(code: Address) = "(void)(uirep_fn.ui_move = (void (*)(void *))code)";
        fn fn_start_known_c() -> c_int = "uirep_fn.start != NULL";
        fn set_fn_start(code: Address) = "(void)(uirep_fn.start = (uirep_activity_fn)code)";
        fn fn_stop_known_c() -> c_int = "uirep_fn.stop != NULL";
        fn set_fn_stop(code: Address) = "(void)(uirep_fn.stop = (uirep_activity_fn)code)";
        fn fn_forward_known_c(i: c_uint) -> c_int = "uirep_fn.forward[i] != NULL";
        fn set_fn_forward(i: c_uint, code: Address) = "(void)(uirep_fn.forward[i] = (uirep_forward_fn)code)";
        fn use_image() = "uirep_use_image()";
        fn native_async_fail(why: CText) = "pnat_async_fail(why)";
        fn trade_pass_c(tick: u64) -> c_int = "uitrade_pass(tick)";
        fn trade_why() -> CText = "uitrade_why_text";
        fn faction_pass_c(tick: u64) -> c_int = "uifac_pass(tick)";
        fn faction_why() -> CText = "uifac_why";
        fn guard_end_wait_c() -> c_int = "uiguard_end_wait()";
        fn guard_pass_c(tick: u64) -> c_int = "uiguard_pass(tick)";
        fn guard_why() -> CText = "uiguard_why_text";
        fn missions_ready_c() -> c_int = "uimis_ready()";
        fn missions_why() -> CText = "uimis_why";
        fn faction_ready_c() -> c_int = "uifac_ready()";
        fn failed_c() -> c_int = "uirep_failed";
        fn set_failed_c(failed: c_int) = "(void)(uirep_failed = failed)";
        fn set_armed_c(armed: c_int) = "(void)(uirep_armed = armed)";
        fn set_families(families: c_uint) = "(void)(uirep_families = families)";
        fn runtime_ids_set_c() -> c_int = "rid_mode == RID_SET";
        fn fire_armed_c() -> c_int = "pfire_armed";
        fn native_stock_c() -> c_int = "pnat_armed && pnat_mode == PNAT_MODE_STOCK";
        fn slots_armed_c() -> c_int = "pslot_armed";
        fn present_armed_c() -> c_int = "pres_armed";
        fn research_restore() = "rsch_restore()";
        fn mission_owners_restore() = "mpp_restore_hook()";
        fn conversation_restore() = "cvo_restore()";
        fn plot_intact() -> c_int = "uibuild_plot_intact()";
        fn plot_restore() = "uibuild_plot_restore()";
        fn guard_restore() = "uiguard_restore()";
        fn trade_restore() = "uitrade_restore()";
        fn settings_restore() = "pss_restore()";
        fn stats_issued() -> u64 = "(uint64_t)stats.issued";
        fn own_slot_present_c(tick: u64) -> c_int = "pilot_slot_present(stats.slot, tick)";
        fn slot_present_c(slot: c_uint, tick: u64) -> c_int = "pilot_slot_present(slot, tick)";
        fn split_dropped_c(tick: u64) -> c_int = "pilot_split_dropped(tick)";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn ui_scope_open_c() -> c_int =
            "(uirep_ui_depth > 0 || uirep_dispatch_depth > 0 || pres_open || render_rng_in_slot)";
        fn hit_apply_depth() -> c_long = "InterlockedCompareExchange(&hitn_apply_depth, 0, 0)";
        fn hit_apply_stock_bump() = "(void)++hitn_apply_stock";
        fn hook_name(slot: c_uint) -> CText = "uirep_hooks[slot].name";
        fn hook_family(hook: c_uint) -> c_uint = "uirep_hooks[hook].family";
        fn spec_known_c(hook: c_uint) -> c_int = "uirep_spec_of(hook) != NULL";
        fn spec_text_c(hook: c_uint) -> CText = "uirep_spec_of(hook)->spec";
        fn spec_returns_c(hook: c_uint) -> c_uint = "(unsigned)uirep_spec_of(hook)->returns";
        fn queue_length_c(data: *const u8, n: c_uint) -> c_uint = "uirep_queue_length(data, n)";
        fn build_before_push(op: c_uint) = "uibuild_before_push(op)";
        fn build_part_head() -> c_uint = "uibuild_part_head()";
        fn bulk_hold_push_c(op: c_uint, data: *const u8, length: c_uint) -> c_int =
            "uibulk_hold_push(op, data, length)";
        fn bulk_take_check(tick: u64) = "uibulk_take_check(tick)";
        fn armed_c() -> c_int = "uirep_armed";
        fn families() -> c_uint = "uirep_families";
        fn capturing_c() -> c_int = "pstk_capturing";
        fn capture_start() -> u64 = "pstk_capture_start";
        fn pilot_stop() -> u64 = "pilot_stop";
        fn pilot_delay() -> c_uint = "pilot_delay";
        fn pilot_early_c() -> c_int = "pilot_early";
        fn slot_mask() -> c_uint = "pstk_slot_mask";
        fn mpp_armed_c() -> c_int = "mpp_armed";
        fn portable_of(runtime: u64) -> u64 = "uirep_fn.portable ? uirep_fn.portable(runtime) : 0";
        fn compslot_ok_c(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            "uics_event_ok(slot, op, data, n, why)";
        fn trade_ok_c(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            "uitrade_event_ok(slot, op, data, n, why)";
        fn build_ok_c(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            "uibuild_event_ok(slot, op, data, n, why)";
        fn bulk_ok_c(slot: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            "uibulk_event_ok(slot, data, n, why)";
        fn faction_ok_c(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            "uifac_event_ok(slot, op, data, n, why)";
        fn missions_ok_c(slot: c_uint, op: c_uint, data: *const u8, n: c_uint, why: *mut *const c_char) -> c_int =
            "uimis_event_ok(slot, op, data, n, why)";
        fn reload_hold_armed_c() -> c_int = "uirh_armed";
        fn compslot_status_c(out: *mut c_char, capacity: usize) -> c_int = "uics_status(out, capacity)";
        fn reload_hold_status_c(out: *mut c_char, capacity: usize) -> c_int = "uirh_status(out, capacity)";
        fn queue_spec_known_c(hook: c_uint) -> c_int = "uirep_queue_spec_of(hook) != NULL";
        fn queue_spec_text_c(hook: c_uint) -> CText = "uirep_queue_spec_of(hook)->spec";
        fn queue_spec_returns_c(hook: c_uint) -> c_uint = "(unsigned)uirep_queue_spec_of(hook)->returns";
        fn forward_c(hook: c_uint, args: *const u64) -> u64 =
            "uirep_fn.forward[hook](args[0], args[1], args[2], args[3], args[4], args[5], args[6], args[7])";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn slot_object(i: c_uint) -> Address = "(unsigned char *)pilot_slots[i].object";
        fn ship_given(slot: c_uint, ship: Address) -> c_int = "uitrade_ship_given(slot, ship)";
        fn friends_ship(slot: c_uint, ship: Address) -> c_int = "uitrade_friends_ship(slot, ship)";
        fn p1_known_c() -> c_int = "(pslot_p1 && pnat_base) ? 1 : 0";
        fn p1_seated_c() -> c_int = "pfslot_canon_seated()";
        fn p1_place_ship() -> Address = "(unsigned char *)pfslot_ship_of(pfslot_p1_place())";
        fn slot_seated_c(k: c_uint) -> c_int = "pslots[k].seated != 0";
        fn slot_walking_c(k: c_uint) -> c_int = "pslots[k].walking != 0";
        fn slot_aboard(k: c_uint) -> Address = "(unsigned char *)pslots[k].aboard";
        fn slot_ship(k: c_uint) -> Address = "(unsigned char *)pslots[k].ship";
        fn own_slot() -> c_uint = "stats.slot";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn pnat_base() -> Address = "(unsigned char *)pnat_base";
        fn seta_armed_c() -> c_int = "seta_armed";
        fn scan_long_armed_c() -> c_int = "scl_armed";
        fn scan_mode_armed_c() -> c_int = "scm_armed";
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_runtime(k: c_uint) -> u64 = "pslots[k].runtime";
        fn slot_dead_c(k: c_uint) -> c_int = "pilot_slots[k - 1].dead != 0";
        fn slot_index(s: *mut PslotSlot) -> c_uint = "(unsigned)(s - pslots)";
        fn x4_drive_known_c() -> c_int = "uirep_fn.drive != NULL";
        fn x4_drive_of(ship: Address) -> Address =
            "({ void *drive = NULL; uirep_fn.drive(ship, &drive); (unsigned char *)drive; })";
        fn x4_can_travel_c(ship: Address) -> c_int = "uirep_fn.can_travel(ship) != 0";
        fn x4_set_activity(player: Address, activity: c_int) = "uirep_fn.set_activity(player, activity)";
        fn x4_activity_start(owner: Address, activity: c_int, flag: u8) = "uirep_fn.start(owner, activity, flag)";
        fn x4_activity_stop(owner: Address, activity: c_int, flag: u8) = "uirep_fn.stop(owner, activity, flag)";
        fn x4_target_set_c(association: Address, offset: *const u8, flag: u8) =
            "uirep_fn.target_set(association, offset, flag)";
        fn x4_target_clear(association: Address) = "uirep_fn.target_clear(association)";
        fn scan_long_may_start_c(player: Address) -> c_int = "scl_may_start(player)";
        fn seta_may_start_c(player: Address) -> c_int = "seta_may_start(player)";
        fn seta_start_kept_c() -> c_int = "seta_start_kept()";
        fn scan_mode_unavailable_bump() = "(void)++scm_unavailable";
        fn scan_mode_starts_bump() = "(void)++scm_starts";
        fn scan_mode_stops_bump() = "(void)++scm_stops";
        fn set_scan_mode_ship(k: c_uint, runtime: u64) = "(void)(scm_ship[k] = runtime)";
        fn set_travel_held(k: c_uint) = "(void)(uirep_travel_held = &pslots[k])";
        fn forward_event_c(k: c_uint, event: *mut u8, now: f64) = "pvehk_forward(k, event, now)";
        fn replay_page() -> Address = "uirep_page";
        fn site_resume(site: c_uint) -> c_uint = "uirep_sites[site].resume";
        fn p1_player() -> Address = "pnat_player()";
        fn x4_find_known_c() -> c_int = "uirep_fn.find != NULL";
        fn x4_find(map: Address, runtime: u64, mode: c_uint) -> Address =
            "(unsigned char *)uirep_fn.find(map, runtime, mode)";
        fn x4_class_of_known_c() -> c_int = "uirep_fn.class_of != NULL";
        fn x4_class_of(id: u64) -> Address = "(unsigned char *)(uintptr_t)uirep_fn.class_of(id)";
        fn x4_context_known_c() -> c_int = "uirep_fn.context != NULL";
        fn x4_context_c(id: u64, class: CText) -> u64 = "uirep_fn.context(id, class, 0)";
        fn x4_position_known_c() -> c_int = "uirep_fn.position != NULL";
        fn x4_position_c(id: u64, space: u64, out: *mut f32) =
            "({ uirep_posrot at = uirep_fn.position(id, space); memcpy(out, &at, sizeof(at)); })";
        fn x4_target_clear_known_c() -> c_int = "uirep_fn.target_clear != NULL";
        fn x4_enter_c(k: c_uint) -> c_int = "uirep_fn.enter(k)";
        fn x4_leave_c(k: c_uint) -> c_int = "uirep_fn.leave(k)";
        fn x4_ui_move(object: Address) = "uirep_fn.ui_move(object)";
        fn death_armed_c() -> c_int = "pdeath_armed";
        fn death_mask() -> c_uint = "pdeath_dead";
        fn home_key_c(slot: c_uint, input: c_uint) -> c_int = "pvehk_home_key(slot, input)";
        fn vehicle_allow(tick: u64) = "pveh_allow(tick)";
        fn plan_run_c(slot: c_uint, data: *const u8, why: *mut *const c_char) -> c_int = "uipev_run(slot, data, why)";
        fn plan_status_c(out: *mut c_char, capacity: usize) -> c_int = "uipev_status(out, capacity)";
        fn compslot_run_c(slot: c_uint, data: *const u8, why: *mut *const c_char) -> c_int = "uics_run(slot, data, why)";
        fn construct_ui(enter: c_int) = "uicons_cid_ui(enter)";
        fn codes_ui(enter: c_int) = "uicode_ui(enter)";
        fn needs_ui(enter: c_int) = "ul_need_ui(enter)";
        fn codes_installed() = "uicode_installed()";
        fn frame_top() = "scf_frame_top()";
        fn ui_depth_enter() -> c_long = "InterlockedIncrement(&uirep_ui_depth)";
        fn ui_depth_leave() -> c_long = "InterlockedDecrement(&uirep_ui_depth)";
        fn pres_ui_lend() -> c_int = "pres_ui_lend()";
        fn pres_ui_lent(sent: c_int) = "pres_ui_lent(sent)";
        fn pres_ui_mine() = "pres_ui_mine()";
        fn pres_ui_back() = "pres_ui_back()";
        fn pres_ui_share() -> c_int = "pres_ui_share()";
        fn pres_ui_unshare(shared: c_int) = "pres_ui_unshare(shared)";
        fn slot_resolved_c(i: c_uint) -> c_int = "pilot_slots[i].resolved != 0";
        fn store_read_c(k: c_uint, rva: c_uint, out: *mut u8, size: c_uint) -> c_int =
            "uirep_store_read(&pslots[k], rva, out, size)";
    }
    constants {
        UIREP_VERSION = VERSION;
        UIREP_HEAD = HEAD;
        UIREP_SECTION_MAX = SECTION_MAX;
        UIREP_EVENT_MAX = EVENT_MAX;
        UIREP_EVENT_FIT = EVENT_FIT;
        UIREP_EVENTS_MAX = EVENTS_MAX;
        UIREP_QUEUE = QUEUE;
        UIREP_RING = RING;
        UIREP_REF = REF;
        UIREP_OFFSET = OFFSET;
        UIREP_REFUSALS = REFUSALS;
        UIREP_DETAIL = DETAIL;
        UIREP_HOOKS = HOOKS;
        UIREP_HOOK_COPY = HOOK_COPY;
        UIREP_LUA_GLOBALS = LUA_GLOBALS;
        UIREP_ROUTE_SHOWN = ROUTE_SHOWN;
        UIREP_ACT_ROWS = ACT_ROWS;
        UIREP_ACT_FRAMES = ACT_FRAMES;
        UIREP_ACTIVITY_TRAVEL = ACTIVITY_TRAVEL;
        UIREP_ACTIVITY_SETA = ACTIVITY_SETA;
        UIREP_ACTIVITY_MAX = ACTIVITY_MAX;
        UIREP_ROUTE_DEPTH = ROUTE_DEPTH;
        UIREP_ROUTE_OWN = ROUTE_OWN;
        UIREP_PAGE = PAGE;
        UIREP_STRIDE = STRIDE;
        UIREP_STUB = STUB;
        UIREP_SITES = SITES;
        UIREP_H_UI = hook::UI;
        UIREP_H_START = hook::START;
        UIREP_H_STOP = hook::STOP;
        UIREP_H_CS_SINGLE = hook::CS_SINGLE;
        UIREP_H_CS_MULTI = hook::CS_MULTI;
        #[c_define_early] UIREP_FAMILY_MISSILES = family::MISSILES;
        #[c_define_early] UIREP_FAMILIES = family::ALL;
        UIREP_S_TARGET_SET = site::TARGET_SET;
        UIREP_S_TARGET_CLEAR = site::TARGET_CLEAR;
        UIREP_S_POINT_LABEL = site::POINT_LABEL;
        PILOT_SLOTS = PILOT_SLOTS;
        UIREP_ARGS = ARGS;
        UIREP_STRING_MAX = STRING_MAX;
        UIREP_Q_ALIASES = Q_ALIASES;
        UIREP_Q_PENDING = Q_PENDING;
        UIREP_H_CLEAR = hook::CLEAR;
        UIREP_H_CLEAR2 = hook::CLEAR2;
        UIREP_H_CREATE3 = hook::CREATE3;
        UIREP_H_AP_START = hook::AP_START;
        UIREP_H_AP_STOP = hook::AP_STOP;
        UIREP_H_QUICKDOCK = hook::QUICKDOCK;
        UIREP_H_DOCKAT = hook::DOCKAT;
        UIREP_H_DOCKREASON = hook::DOCKREASON;
        UIREP_H_UNDOCK = hook::UNDOCK;
        UIREP_H_CINE_ACTIVATE = hook::CINE_ACTIVATE;
        UIREP_H_CINE_LIVESTREAM = hook::CINE_LIVESTREAM;
        UIREP_H_CINE_TARGET = hook::CINE_TARGET;
        UIREP_H_CINE_LOCATION = hook::CINE_LOCATION;
        UIREP_H_CINE_DEACTIVATE = hook::CINE_DEACTIVATE;
        UIREP_OP_LUA_FIRST = op::LUA_FIRST;
        UIREP_DOMAIN = DOMAIN;
        UIREP_RET_ONE = answer::ONE;
        UIREP_RET_PREDICT = answer::PREDICT;
        UIREP_RET_ORDER = answer::ORDER;
        UIREP_RET_VOID = answer::VOID;
        UIREP_OP_ACTIVITY_START = op::ACTIVITY_START;
        UIREP_OP_ACTIVITY_STOP = op::ACTIVITY_STOP;
        UIREP_OP_TARGET_SET = op::TARGET_SET;
        UIREP_OP_TARGET_CLEAR = op::TARGET_CLEAR;
        UIREP_OP_CALL = op::CALL;
        UIREP_OP_ORDERS_CLEAR = op::ORDERS_CLEAR;
        UIREP_OP_ORDERS_CLEAR2 = op::ORDERS_CLEAR2;
        UIREP_OP_LUA_CALL = op::LUA_CALL;
        UIREP_OP_QUEUE = op::QUEUE;
        UIREP_OP_QUEUE_PARAM = op::QUEUE_PARAM;
        UIREP_OP_QUEUE_LIST = op::QUEUE_LIST;
        UIREP_OP_LUA_GLOBAL = op::LUA_GLOBAL;
        UIREP_OP_MISSION = op::MISSION;
        UIREP_OP_CONVERSATION = op::CONVERSATION;
        UIPEV_OP = op::PLAN_EVENT;
        UICS_OP = op::COMPSLOT;
        UITRADE_OP_LUA = op::TRADE_LUA;
        UITRADE_OP_FFI = op::TRADE_FFI;
        UIINV_OP_CLICK = op::INVENTORY_CLICK;
        UIINV_KINDS = INVENTORY_KINDS;
        UIBUILD_OP_PART = op::BUILD_PART;
        UIFAC_OP_PART = op::FACTION_PART;
        UIBULK_OP_PART = op::BULK_PART;
        // The families: C users before this module's shell read them from x4/rust_early.h.
        #[c_define_early] UIREP_FAMILY_TRAVEL = family::TRAVEL;
        #[c_define_early] UIREP_FAMILY_TARGET = family::TARGET;
        #[c_define_early] UIREP_FAMILY_ORDERS = family::ORDERS;
        #[c_define_early] UIREP_FAMILY_AUTOPILOT = family::AUTOPILOT;
        #[c_define_early] UIREP_FAMILY_DOCK = family::DOCK;
        #[c_define_early] UIREP_FAMILY_WEAPONS = family::WEAPONS;
        #[c_define_early] UIREP_FAMILY_FLIGHT = family::FLIGHT;
        #[c_define_early] UIREP_FAMILY_QUEUE = family::QUEUE;
        #[c_define_early] UIREP_FAMILY_EVENTS = family::EVENTS;
        #[c_define_early] UIREP_FAMILY_TRADE = family::TRADE;
        #[c_define_early] UIREP_FAMILY_MISSIONS = family::MISSIONS;
        #[c_define_early] UIREP_FAMILY_BUILD = family::BUILD;
        #[c_define_early] UIREP_FAMILY_ASSETS = family::ASSETS;
        #[c_define_early] UIREP_FAMILY_CONVERSATION = family::CONVERSATION;
        #[c_define_early] UIREP_FAMILY_FACTION = family::FACTION;
        #[c_define_early] UIREP_FAMILY_INVENTORY = family::INVENTORY;
    }
    layouts {
        type uirep_event = Event { op: op, length: length, data: data };
        type uirep_staged = Staged { tick: tick, present: present, length: length, bytes: bytes };
        type uirep_refusal = Refusal { tick: tick, what: what, why: why, detail: detail };
        type uirep_q_alias = QueueAlias { slot: slot, ctl: ctl, predicted: predicted, real: real, seq: seq, name: name };
        type uirep_act_row = ActRow { tick: tick, what: what, scope: scope, count: count, kind: kind, frames: frames };
    }
    opaque {
        type pslot_slot = PslotSlot;
        type CONTEXT = CpuContext;
    }
}
