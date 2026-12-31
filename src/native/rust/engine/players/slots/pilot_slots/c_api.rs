//! What the C unit sees of pilot slots while most of it is C (tools/dev/rust_shell.py): the join ranges' head
//! and mark (pilot_slots' construct and seat, pilot_foot_body's connect), the status row (pilot_stock's row,
//! the tests), the Lua methods, the pins and X4's functions (pilot_native's arming) and the pilot post's
//! entry at a scope's entry and leave (the scope, the release, the tests), the seated slots' updates and the
//! dying ship's answer (the hooks' two sites, the pass, on-foot modules, the tests), the HUD's flight control
//! events (the hooks, pilot_stock's SPACE edge, the tests), a slot's controller's end at a docking (the
//! hook's stub, the tests), the seats' end, the pass, the replay, arming, the caller table and slot k's
//! objects (pilot_native, pilot_stock, on-foot and death modules, the tick gate, the tests), X4's calls
//! through C_k's vtable copy, a call in slot k's scope (mission owners, the tests), the first refusal's text
//! (pilot inputs' Lua, the tests), the authority test (pilot native), the near page, the call sites and the
//! take-1 seat pass (pilot join, room attention, the tests); the C it reads:
//! the slots' whole state (C in both builds: pilot_slots/types.h, c_shared.h, the kept parts' own), a slot's
//! record by pointer, the branch table and naked copies of vtable_copy.h, pilot native's vfunc tables, the
//! virtual players' factory and RNG word, the kept parts' post names, the caller ring and table, pilot
//! stock's frames and replays, the scans, the passes of room attention, mission waypoints, offers and engine
//! events, the runtime IDs' mode and map, pilot inputs' resolves, room attention's part, the stats.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::*;
use x4::data::{
    anark_flight_control_started_event_interface, anark_flight_control_stopped_event_interface, component,
    container, control_post, defensible, event_listener, flight_control_started_event,
    flight_control_stopped_event, input, input_manager, player, player_controller, ship, universe,
};
use x4::{Address, CText};

use super::join_ranges::mark;
use super::status_write::status;
use super::types::{
    CALLER_RING, CALLER_TABLE, HUD_LISTENERS, HUD_RECENT, PLAYER_SLOTS, POST_NAME_MAX, RETIRED,
    STEP_CONSTRUCT, STEP_SEAT, STEPS, TOOK_MAX, VT_SLOTS,
};
use super::{
    cockpit_active, construct, controller_end, hooks, hud_events, lifecycle, lua_export, pilot_post, scope,
    scope_store, seat, seat_settle, update, wrapped_calls, x4_needs,
};

/// Room attention's part (prat_status(out, capacity, n): the part after n bytes, the new length, 0 when it
/// does not fit, n while it is off) at the row's end, as the row's write_part wants it: what it wrote, -1
/// when it did not fit. prat_status gets the byte before `rest` as its n = 1 (the row has text there: C's n >
/// 0).
pub fn room_attention_part(rest: &mut [u8]) -> c_int {
    if rest.is_empty() {
        return -1;
    }
    let base = rest.as_mut_ptr().wrapping_sub(1);
    let n = prat_status_c(base.cast(), rest.len() + 1, 1);
    let n = ppat_status_c(base.cast(), rest.len() + 1, n);
    let n = pmine_status_c(base.cast(), rest.len() + 1, n);
    if n == 0 { -1 } else { n - 1 }
}

/// The pilot post's counters (C's pslot_post_*, Interlocked as C's; the status row reads them).
#[derive(Clone, Copy)]
pub enum Counter {
    /// The empty entry took P_k.
    Swaps,
    /// The entry held P_k already.
    Same,
    /// Somebody X4 put there holds it.
    Taken,
    /// The ship, its table or the entry could not be read.
    Unreadable,
    /// At the leave or drop the entry was no longer ship k's or no longer P_k.
    Lost,
    /// The held setting kept the entry at a leave.
    Held,
    /// A held entry went back with the seat.
    Dropped,
}

/// One more of `counter`.
pub fn post_count(counter: Counter) {
    match counter {
        Counter::Swaps => post_swaps_add(),
        Counter::Same => post_same_add(),
        Counter::Taken => post_taken_add(),
        Counter::Unreadable => post_unreadable_add(),
        Counter::Lost => post_lost_add(),
        Counter::Held => post_held_add(),
        Counter::Dropped => post_dropped_add(),
    }
}

/// One byte of slot k's stored bank into `out` (C's pslot_bank_u8: 1, or 0 with `out` untouched).
fn bank_u8_c(slot: c_uint, rva: c_uint, out: *mut u8) -> c_int {
    match scope_store::bank_u8(slot, rva) {
        Some(byte) => {
            Address::new(out.addr()).store_plain(byte);
            1
        }
        None => 0,
    }
}

/// C's pslot_call_begin: `outer` written as C writes it (0, or the slot whose scope was left).
fn call_begin_c(k: c_uint, s: *mut PslotSlot, why: CText, outer: *mut c_uint) -> c_int {
    let mut left = 0;
    let begun = wrapped_calls::call_begin(k, s.cast_const(), why, &mut left);
    Address::new(outer.addr()).store_plain(left);
    flag(begun)
}

/// C's pslot_authority: 1 with the answer in `answer`, 0 (`answer` untouched) where X4's own test answers.
fn authority_c(controller: *mut c_void, answer: *mut u8) -> c_int {
    match wrapped_calls::authority(controller) {
        Some(yes) => {
            Address::new(answer.addr()).store_plain(u8::from(yes));
            1
        }
        None => 0,
    }
}

/// The entry's word as C's `unsigned char *volatile *` (NULL none).
fn cell_c(cell: Option<Address>) -> *mut Volatile<*mut u8> {
    cell.unwrap_or(Address::NULL).as_c().cast()
}

x4::c_api! {
    module "players/slots/pilot_slots" prefix x4pslot;
    functions {
        fn pjoin_mark(k: c_uint, step: c_uint, after: c_int) = mark(k, step, is(after));
        fn pslot_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status);
        fn pslot_pins() -> c_int = flag(x4_needs::pins());
        fn pslot_use_image() = x4_needs::use_image();
        fn pslot_post_cell_of(s: *const PslotSlot) -> *mut Volatile<*mut u8> = cell_c(pilot_post::cell_of(s));
        fn pslot_post_drop(k: c_uint, s: *mut PslotSlot) = pilot_post::drop_held(k, s.cast_const());
        fn pslot_seat_vector(s: *mut PslotSlot) = pilot_post::seat_vector(s.cast_const());
        fn pslot_post_enter(k: c_uint, s: *mut PslotSlot) = pilot_post::enter(k, s.cast_const());
        fn pslot_post_leave(k: c_uint, s: *mut PslotSlot) = pilot_post::leave(k, s.cast_const());
        fn pslot_controller_has(ship: Address, cls: c_int, which: *const c_void) -> c_int =
            construct::controller_has(ship, cls, which);
        fn pslot_is(component: *mut c_void, cls: c_int) -> c_int = flag(construct::is(component, cls));
        fn pslot_construct(k: c_uint) -> c_int = flag(construct::construct(k));
        fn pslot_construct_all(take: u64) -> c_int = flag(construct::construct_all(take));
        fn pslot_seat_player(s: *mut PslotSlot) = construct::seat_player(s.cast_const());
        fn pslot_listed(component: *const u8) -> c_int =
            flag(construct::listed(Address::new(component.addr())));
        fn pslot_unseat_player(s: *mut PslotSlot) = construct::unseat_player(s.cast_const());
        fn pslot_ship_dying(s: *const PslotSlot) -> c_int = flag(update::ship_dying(s));
        fn pslot_update_slots(now: f64) = update::update_slots(now);
        fn pslot_update(controller: *mut c_void, now: f64) =
            update::update(Address::new(controller.addr()), now);
        fn pslot_lookup(key: *mut c_void) -> *mut c_void = update::lookup(key);
        fn phud_started(event: *mut c_void, listener: *mut c_void, source: *mut c_void, time: f64) =
            hud_events::started(event, listener, source, time);
        fn phud_stopped(event: *mut c_void, listener: *mut c_void, source: *mut c_void, time: f64) =
            hud_events::stopped(event, listener, source, time);
        fn phud_edge(slot: c_uint, active: u8, now: f64) = hud_events::edge(slot, active != 0, now);
        fn phud_install() -> c_int = flag(hud_events::install());
        fn phud_uninstall() -> c_int = flag(hud_events::uninstall());
        fn pslot_ctl_end(controller: *mut c_void) = controller_end::ctl_end(controller);
        #[hook] fn pslot_cockpit_active(ship: *mut c_void) -> u8 = cockpit_active::cockpit_active(ship);
        fn pslot_frame_thread() -> c_int = flag(scope_store::frame_thread());
        fn pslot_canonical_vtable(vtable: usize) -> usize = scope_store::canonical_vtable(vtable);
        fn pslot_vtable_is_copy(vtable: usize) -> c_int = flag(scope_store::vtable_is_copy(vtable));
        fn pslot_of(controller: *const c_void) -> c_uint = scope_store::of(controller);
        fn pslot_is_retired(controller: *const c_void) -> c_int = flag(scope_store::is_retired(controller));
        fn pslot_exchange(store: *mut u8, length: c_uint) -> c_int =
            scope_store::exchange(Address::new(store.addr()), length);
        fn pslot_bank_fnv(s: *const PslotSlot) -> u32 = scope_store::bank_fnv(s);
        fn pslot_bank_u8(slot: c_uint, rva: c_uint, out: *mut u8) -> c_int = bank_u8_c(slot, rva, out);
        fn pslot_own_player(slot: c_uint) -> *mut u8 = scope_store::own_player(slot).as_c();
        fn pslot_hash() -> u64 = scope_store::hash();
        fn pslot_store_init(store: *mut u8) -> c_uint = scope_store::store_init(Address::new(store.addr()));
        fn pslot_store_release_pointers(store: *mut u8, length: c_uint) =
            scope_store::release_pointers(Address::new(store.addr()), length);
        fn pslot_global_part(controller: *mut c_void) -> u8 = u8::from(scope_store::global_part(controller));
        fn pslot_global_parts(controller: *mut c_void) -> c_uint = scope_store::global_parts(controller);
        fn pslot_take_answers(s: *mut PslotSlot) = scope_store::take_answers(s.cast_const());
        fn pslot_set_routes(s: *mut PslotSlot, live: c_int) =
            scope_store::set_routes(s.cast_const(), live != 0);
        fn pslot_leave_named(why: CText) -> CText = scope::leave_named(why);
        fn pslot_async(why: CText) = scope::async_fail(why);
        fn pslot_fail(why: CText) -> c_int = scope::fail(why);
        fn pslot_enter(k: c_uint) -> c_int = flag(scope::enter(k));
        fn pslot_leave(k: c_uint) -> c_int = flag(scope::leave(k));
        fn pslot_can_enter(k: c_uint) -> c_int = flag(scope::can_enter(k));
        fn pslot_post_name(index: c_int, out: *mut c_char, capacity: usize) -> c_int =
            flag(seat::post_name(index, Address::new(out.addr()), capacity));
        fn pslot_post_index(name: CText) -> c_int = seat::post_index(name);
        fn pslot_seat_room(k: c_uint, room: *mut u8) -> c_int =
            flag(seat::seat_room(k, Address::new(room.addr())));
        fn pslot_seat_ship(k: c_uint, ship: *mut u8) -> c_int =
            flag(seat::seat_ship(k, Address::new(ship.addr())));
        fn pslot_seat(k: c_uint) -> c_int = flag(seat::seat(k));
        fn pslot_nav_settle_at(controller: Address, now: f64, bank: u32,
                               refresh: Option<extern "C" fn(Opaque)>) -> c_int =
            seat_settle::settle_at(controller, now, bank, refresh);
        fn pslot_seat_start(k: c_uint) -> c_int = flag(seat_settle::start(k));
        fn pslot_seat_live(k: c_uint) -> c_int = flag(seat::seat_live(k));
        fn pslot_enroll_late(tick: u64, take: u64) -> c_int = flag(seat::enroll_late(tick, take));
        fn pslot_release(k: c_uint) -> c_int = flag(lifecycle::release(k));
        fn pslot_retire(k: c_uint) = lifecycle::retire(k);
        fn pslot_let_go(k: c_uint) -> c_int = flag(lifecycle::let_go(k));
        fn pslot_drop_players() -> c_int = lifecycle::drop_players();
        fn pslot_release_all() -> c_int = flag(lifecycle::release_all());
        fn pslot_callers_drain() = lifecycle::callers_drain();
        fn pslot_callers_text(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, lifecycle::callers_text);
        fn pslot_check(tick: u64) -> c_int = flag(lifecycle::check(tick));
        fn pslot_pass(tick: u64) -> c_int = flag(lifecycle::pass(tick));
        fn pslot_replay(tick: u64) -> c_int = flag(lifecycle::replay(tick));
        fn pslot_arm_using(mask: c_uint) -> c_int = lifecycle::arm_using(mask);
        fn pslot_restore() = lifecycle::restore();
        fn pslot_stop_deferred() -> c_int = flag(lifecycle::stop_deferred());
        fn vpl_slot_player(k: c_uint) -> *mut c_void = lifecycle::slot_player(k).as_c().cast();
        fn vpl_slot_ship(k: c_uint) -> *mut c_void = lifecycle::slot_ship(k).as_c().cast();
        fn vpl_slot_controller(k: c_uint) -> *mut c_void = lifecycle::slot_controller(k).as_c().cast();
        fn vpl_slot_seated(k: c_uint) -> c_int = flag(lifecycle::slot_seated(k));
        fn pslot_scope_begin(k: c_uint, s: *mut PslotSlot, why: CText) -> c_int =
            flag(wrapped_calls::scope_begin(k, s.cast_const(), why));
        fn pslot_call_begin(k: c_uint, s: *mut PslotSlot, why: CText, outer: *mut c_uint) -> c_int =
            call_begin_c(k, s, why, outer);
        fn pslot_call_end(k: c_uint, outer: c_uint, why: CText) = wrapped_calls::call_end(k, outer, why);
        fn pslot_present_text(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, wrapped_calls::present_text);
        fn pslot_refusal_text(out: *mut c_char, capacity: usize) -> c_int =
            row_length(out, capacity, |row| wrapped_calls::refusal_text(row, capacity));
        #[return_address] fn pslot_vf49(controller: *mut c_void, argument: u8, ret: Address) -> u8 =
            wrapped_calls::assist(controller, argument, ret);
        #[return_address] fn pslot_vf50(controller: *mut c_void, ret: Address) -> u8 =
            wrapped_calls::agent_mode(controller, ret);
        #[return_address] fn pslot_vf14(controller: *mut c_void, ret: Address) -> f32 =
            wrapped_calls::throttle(controller, ret);
        #[return_address] fn pslot_vf23(controller: *mut c_void, ret: Address) -> u8 =
            wrapped_calls::no_highway(controller, ret);
        #[hook] fn pslot_vf33(controller: *mut c_void, now: f64) = wrapped_calls::upkeep(controller, now);
        #[hook] fn pslot_vf34(controller: *mut c_void, a: *mut c_void, b: *mut c_void) =
            wrapped_calls::environment(controller, a, b);
        #[hook] fn pslot_vf35(controller: *mut c_void, a: *mut c_void, b: *mut c_void, c: *mut c_void) =
            wrapped_calls::owner(controller, a, b, c);
        #[hook] fn pslot_vf36(controller: *mut c_void, a: *mut c_void, b: *mut c_void, c: c_char) =
            wrapped_calls::change(controller, a, b, c);
        #[hook] fn pslot_vf51(controller: *mut c_void, state: c_int) =
            wrapped_calls::dock_state(controller, state);
        #[hook] fn pslot_vf52(controller: *mut c_void) -> c_int = wrapped_calls::dock_mode(controller);
        #[hook] fn pslot_vf53(controller: *mut c_void, out: *mut c_void) -> *mut c_void =
            wrapped_calls::dock_reference(controller, out);
        #[hook] fn pslot_vf22(controller: *mut c_void, contact: *mut c_void, out: *mut c_void) =
            wrapped_calls::contact(controller, contact, out);
        fn pslot_authority(controller: *mut c_void, answer: *mut u8) -> c_int =
            authority_c(controller, answer);
        fn pslot_ctl_end_install() = hooks::ctl_end_install();
        fn pslot_ctl_end_restore() -> c_int = flag(hooks::ctl_end_restore());
        fn pslot_cockpit_install() = hooks::cockpit_install();
        fn pslot_cockpit_restore() -> c_int = flag(hooks::cockpit_restore());
        fn pslot_alloc_page() -> *mut u8 = hooks::alloc_page().as_c();
        fn pslot_hook_install() -> c_int = flag(hooks::hook_install());
        fn pslot_hook_uninstall() -> c_int = flag(hooks::hook_uninstall());
        fn pslot_hook_intact() -> c_int = flag(hooks::hook_intact());
        fn pslot_seat_all(take: u64) -> c_int = flag(hooks::seat_all(take));
    }
    lua {
        lua_pilot_slots_registry = lua_export::pilot_slots_registry;
        lua_pilot_first_stores = lua_export::pilot_first_stores;
        lua_pilot_seat_vector = lua_export::pilot_seat_vector;
        lua_pilot_slots_post = lua_export::pilot_slots_post;
        lua_pilot_seat_settle = lua_export::pilot_seat_settle;
        lua_pilot_seat_live_pose = lua_export::pilot_seat_live_pose;
        lua_pilot_slot_post = lua_export::pilot_slot_post;
        lua_pilot_slot_start_post = lua_export::pilot_slot_start_post;
        lua_pilot_slot_throttle = lua_export::pilot_slot_throttle;
        lua_pilot_slot_start_throttle = lua_export::pilot_slot_start_throttle;
        lua_pilot_slot_aboard = lua_export::pilot_slot_aboard;
        lua_pilot_stock_callers = lua_export::pilot_stock_callers;
    }
    imports {
        // The runtime IDs the steps took.
        fn set_mode_map() -> Address = "rid_mode == RID_SET ? rid_map() : NULL";
        fn id_slot_link(map: Address, slot: u32) -> Address = "(unsigned char *)rid_slot(map, slot)";
        fn id_slot_generation(map: Address, slot: u32) -> u32 = "rid_slot_generation(map, slot)";
        fn took_set(k: c_uint, step: c_uint, at: c_uint, id: u64) = "(void)(pjoin_took[k][step][at] = id)";
        // The pins: the answer kept, the failing RVA, the branches and naked copies of vtable_copy.h.
        fn pins_checked() -> c_int = "pslot_pins_checked";
        fn pins_checked_set(answer: c_int) = "(void)(pslot_pins_checked = answer)";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn pin_count() -> c_uint = "(unsigned)PSLOT_PIN_COUNT";
        fn pin_rva(i: c_uint) -> c_uint = "pslot_pin_table[i].rva";
        fn pin_size(i: c_uint) -> c_uint = "pslot_pin_table[i].size";
        fn pin_sha(i: c_uint) -> *const c_char = "pslot_pin_table[i].sha";
        fn call_bytes() -> Address = "(unsigned char *)pslot_call_bytes";
        fn branch_a(i: c_uint) -> c_uint = "pslot_branches[i].a";
        fn branch_a_length(i: c_uint) -> c_uint = "pslot_branches[i].a_len";
        fn branch_a_bytes(i: c_uint) -> Address = "(unsigned char *)pslot_branches[i].pa";
        fn branch_b(i: c_uint) -> c_uint = "pslot_branches[i].b";
        fn branch_b_length(i: c_uint) -> c_uint = "pslot_branches[i].b_len";
        fn branch_b_bytes(i: c_uint) -> Address = "(unsigned char *)pslot_branches[i].pb";
        fn branch_resume(i: c_uint) -> c_uint = "pslot_branches[i].resume";
        fn branch_code(i: c_uint) -> Address =
            "(unsigned char *)(i == 0 ? pslot_player6 : i == 1 ? pslot_player7 : pslot_player10)";
        // X4's functions the slots call (pslot_fn), pilot native's vfunc tables, the virtual players' own.
        fn vf_original(i: c_uint) -> c_uint = "pnat_vf_originals[i]";
        fn vf_base(i: c_uint) -> c_uint = "pnat_vf_bases[i]";
        fn fn_update_set(at: Address) = "(void)(pslot_fn.update = (void (*)(void *, double))at)";
        fn fn_upkeep_set(at: Address) = "(void)(pslot_fn.upkeep = (void (*)(void *, double))at)";
        fn fn_environment_set(at: Address) =
            "(void)(pslot_fn.environment = (void (*)(void *, void *, void *))at)";
        fn fn_owner_set(at: Address) =
            "(void)(pslot_fn.owner = (void (*)(void *, void *, void *, void *))at)";
        fn fn_change_set(at: Address) =
            "(void)(pslot_fn.change = (void (*)(void *, void *, void *, char))at)";
        fn fn_take_set(at: Address) = "(void)(pslot_fn.take = (void (*)(void *))at)";
        fn fn_release_set(at: Address) = "(void)(pslot_fn.release = (void (*)(void *))at)";
        fn fn_original_set(i: c_uint, at: Address) = "(void)(pslot_fn.original[i] = at)";
        fn fn_agent_set(i: c_uint, at: Address) = "(void)(pslot_fn.agent[i] = at)";
        fn fn_player_set(i: c_uint, at: Address) = "(void)(pslot_fn.player[i] = at)";
        fn player_resume_set(i: c_uint, at: Address) = "(void)(pslot_player_resume[i] = at)";
        fn factory_set(at: Address) = "(void)(vps_create = (vps_create_fn)at)";
        fn rng_word_own() = "(void)(vps_rng_word = vps_tls_rng)";
        // The pilot post: slot k's entry and what it held, the counters.
        fn post_cell(k: c_uint) -> Address = "(unsigned char *)pslot_post_cell[k]";
        fn post_cell_set(k: c_uint, cell: Address) =
            "(void)(pslot_post_cell[k] = (unsigned char *volatile *)cell)";
        fn post_saved(k: c_uint) -> Address = "pslot_post_saved[k]";
        fn post_saved_set(k: c_uint, at: Address) = "(void)(pslot_post_saved[k] = at)";
        fn pq_state_set(k: c_uint, value: c_uint) = "(void)(pslot_pq_state[k] = value)";
        fn pq_miss_set(k: c_uint, value: c_uint) = "(void)(pslot_pq_miss[k] = value)";
        fn pq_count(k: c_uint) = "(void)InterlockedIncrement64(&pslot_pq_checks[k])";
        fn pq_checks(k: c_uint) -> i64 = "pslot_pq_checks[k]";
        fn pq_state(k: c_uint) -> c_uint = "pslot_pq_state[k]";
        fn pq_miss(k: c_uint) -> c_uint = "pslot_pq_miss[k]";
        fn post_swaps_add() = "(void)InterlockedIncrement64(&pslot_post_swaps)";
        fn post_same_add() = "(void)InterlockedIncrement64(&pslot_post_same)";
        fn post_taken_add() = "(void)InterlockedIncrement64(&pslot_post_taken)";
        fn post_unreadable_add() = "(void)InterlockedIncrement64(&pslot_post_unreadable)";
        fn post_lost_add() = "(void)InterlockedIncrement64(&pslot_post_lost)";
        fn post_held_add() = "(void)InterlockedIncrement64(&pslot_post_held)";
        fn post_dropped_add() = "(void)InterlockedIncrement64(&pslot_post_dropped)";
        // A slot's record by pointer (the scope's and the release's `s`).
        fn record_ship(s: *const PslotSlot) -> Address = "s->ship";
        fn record_runtime(s: *const PslotSlot) -> u64 = "s->runtime";
        fn record_post(s: *const PslotSlot) -> c_uint = "s->post";
        fn record_player(s: *const PslotSlot) -> Address = "s->player";
        fn record_seated(s: *const PslotSlot) -> c_int = "s->seated";
        fn record_walking(s: *const PslotSlot) -> c_int = "s->walking";
        fn record_controller(s: *const PslotSlot) -> Address = "s->controller";
        fn record_docked(s: *const PslotSlot) -> c_int = "s->docked";
        // The construction: X4's factory (virtual_players), the canonical player, the stage, a failure.
        fn factory_make(p1: *mut Address, made: *mut Address) -> c_int = "vps_make(pnat_base, p1, made)";
        fn factory_why() -> CText = "vps_why";
        // Player 1's references before and after the last factory call; the calls that saw them unlike.
        fn factory_refs_before() -> c_int = "vps_refs_before";
        fn factory_refs_after() -> c_int = "vps_refs_after";
        fn factory_refs_unlike() -> u64 = "vps_refs_unlike";
        fn native_base() -> Address = "pnat_base";
        fn canonical_player() -> Address = "pslot_p1";
        fn canonical_player_set(p1: Address) = "(void)(pslot_p1 = p1)";
        fn slot_player_set(k: c_uint, player: Address) = "(void)(pslots[k].player = player)";
        fn slot_enrolled(k: c_uint, take: u64) -> c_int = "pilot_slot_enrolled(k, take)";
        fn slot_dropped(k: c_uint, tick: u64) -> c_int = "pilot_slot_dropped(k, tick)";
        fn stage_set(stage: CText) = "(void)(pslot_stage = stage)";
        // The seat's pointers and its end: the record's vectors, room and walk room; the seat's hooks.
        fn record_saved_vector(s: *const PslotSlot) -> Address = "(unsigned char *)s->saved_vector";
        fn record_vector(s: *const PslotSlot, i: c_uint) -> Address = "(unsigned char *)&s->vector[i]";
        fn record_room(s: *const PslotSlot) -> Address = "s->room";
        fn record_walk_room(s: *const PslotSlot) -> Address = "s->walk_room";
        fn record_walk_room_set(s: *const PslotSlot, room: Address) =
            "(void)(((pslot_slot *)s)->walk_room = room)";
        fn unplace_set() -> c_int = "pslot_unplace != NULL";
        fn unplace(player: Address) = "pslot_unplace(player)";
        fn view_slot_player() -> Address = "pview_slot_player";
        fn view_slot_player_set(player: Address) = "(void)(pview_slot_player = player)";
        fn unseat_kept_add() = "(void)InterlockedIncrement64(&pslot_unseat_kept)";
        // The slots' life, the routes, the seats' options.
        fn stage() -> CText = "pslot_stage";
        fn why() -> CText = "pslot_why";
        fn mask() -> c_uint = "pslot_mask";
        fn armed() -> c_int = "pslot_armed";
        fn hook_installed() -> c_int = "pslot_hook_installed";
        fn updates() -> i64 = "pslot_updates";
        fn hook_calls() -> i64 = "pslot_hook_calls";
        fn route_hits(i: c_uint) -> i64 = "pslot_route_hits[i]";
        fn canonical_gone() -> i64 = "pslot_canonical_gone";
        fn seat_settle() -> c_int = "pslot_seat_settle";
        fn seat_settle_set(on: c_int) = "(void)(pslot_seat_settle = on)";
        fn nav_settle(k: c_uint) = "pslot_nav_settle(k)";
        fn settled() -> i64 = "pslot_settled";
        fn settle_restamped() -> i64 = "pslot_settle_restamped";
        fn settle_left() -> i64 = "pslot_settle_left";
        fn seat_live_pose() -> c_int = "pslot_seat_live_pose";
        fn seat_live_pose_set(on: c_int) = "(void)(pslot_seat_live_pose = on)";
        fn seat_live_seats() -> i64 = "pslot_seat_live_seats";
        fn seat_live_cleared() -> i64 = "pslot_seat_live_cleared";
        fn late_lost() -> i64 = "pslot_late_lost";
        fn first_stores() -> c_int = "pslot_first_stores";
        fn first_stores_set(on: c_int) = "(void)(pslot_first_stores = on)";
        fn first_absent() -> i64 = "pslot_first_absent";
        fn take_flags() -> i64 = "pslot_take_flags";
        fn vector_on() -> c_int = "pslot_vector_on";
        fn vector_on_set(on: c_int) = "(void)(pslot_vector_on = on)";
        fn vector_restored() -> i64 = "pslot_vector_restored";
        fn vector_restored_add() = "(void)InterlockedIncrement64(&pslot_vector_restored)";
        fn post_on() -> c_int = "pslot_post_on";
        fn post_on_set(on: c_int) = "(void)(pslot_post_on = on)";
        fn post_swaps() -> i64 = "pslot_post_swaps";
        fn post_same() -> i64 = "pslot_post_same";
        fn post_taken() -> i64 = "pslot_post_taken";
        fn post_unreadable() -> i64 = "pslot_post_unreadable";
        fn post_lost() -> i64 = "pslot_post_lost";
        fn pilot_bare() -> i64 = "pilot_bare";
        fn start_posts() -> i64 = "pslot_start_posts";
        fn start_throttles() -> i64 = "pslot_start_throttles";
        fn slots_made() -> i64 = "pilot_slots_made";
        // Pilot inputs' resolves.
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn resolve_why(i: c_uint) -> CText = "pilot_slots[i].why";
        fn resolve_bare(i: c_uint) -> c_uint = "pilot_slots[i].bare";
        fn resolve_bare_why(i: c_uint) -> CText = "pilot_slots[i].bare_why";
        // Slot k.
        fn slot_player(k: c_uint) -> Address = "pslots[k].player";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated";
        fn slot_authority(k: c_uint) -> c_uint = "pslots[k].authority";
        fn slot_roomless(k: c_uint) -> c_int = "pslots[k].roomless";
        fn slot_scopes(k: c_uint) -> i64 = "pslots[k].scopes";
        fn slot_updates(k: c_uint) -> i64 = "pslots[k].updates";
        fn slot_upkeep(k: c_uint) -> i64 = "pslots[k].upkeep";
        fn slot_environment(k: c_uint) -> i64 = "pslots[k].environment";
        fn slot_owner(k: c_uint) -> i64 = "pslots[k].owner";
        fn slot_replays(k: c_uint) -> i64 = "pslots[k].replays";
        fn slot_refused(k: c_uint) -> i64 = "pslots[k].refused";
        fn slot_auth_parts(k: c_uint) -> c_uint = "pslots[k].auth_parts";
        fn slot_first_length(k: c_uint) -> c_uint = "pslots[k].first_length";
        fn slot_first_byte(k: c_uint, i: c_uint) -> u8 = "pslots[k].first[i]";
        fn slot_throttle(k: c_uint) -> f32 = "pslots[k].throttle";
        fn slot_at_post(k: c_uint) -> c_int = "pslots[k].at_post";
        fn slot_aboard(k: c_uint) -> Address = "pslots[k].aboard";
        fn slot_walk_room(k: c_uint) -> Address = "pslots[k].walk_room";
        fn start_post_set(k: c_uint, name: *const u8, length: usize) =
            "(void)memcpy(pslot_start_post[k], name, length), (void)(pslot_start_post[k][length] = 0)";
        // The update and lookup sites, the HUD's events, the controller ends, docking and contact calls.
        fn hook_now() -> u64 = "pslot_hook_now";
        fn pass_now() -> u64 = "pslot_pass_now";
        fn pass_tick() -> u64 = "pslot_pass_tick";
        fn lookup_installed() -> c_int = "pslot_lookup_installed";
        fn lookup_empty() -> i64 = "pslot_lookup_empty";
        fn flag_installed() -> c_int = "pslot_flag_installed";
        fn hud_installed() -> c_int = "phud_installed";
        fn hud_seen() -> i64 = "phud_seen";
        fn hud_kept() -> i64 = "phud_kept";
        fn hud_delivered() -> i64 = "phud_delivered";
        fn hud_faults() -> i64 = "phud_faults";
        fn hud_state() -> c_int = "phud_state";
        fn hud_recent_count() -> c_uint = "phud_recent_n";
        fn hud_recent_which(at: c_uint) -> c_uint = "phud_recent[at].which";
        fn hud_recent_tick(at: c_uint) -> u64 = "phud_recent[at].tick";
        fn ctl_end_installed() -> c_int = "pslot_ctl_end_installed";
        fn ctl_ends_scoped() -> i64 = "pslot_ctl_ends_scoped";
        fn ctl_ends_plain() -> i64 = "pslot_ctl_ends_plain";
        fn ctl_ends_inside() -> i64 = "pslot_ctl_ends_inside";
        fn dockq_scoped() -> i64 = "pslot_dockq_scoped";
        fn dockq_plain() -> i64 = "pslot_dockq_plain";
        fn contact_scoped() -> i64 = "pslot_contact_scoped";
        fn contact_plain() -> i64 = "pslot_contact_plain";
        // The failed leaves.
        // The seated slots' updates: a slot's record, pilot_death's registry, the scope, X4's update and
        // lookup, the clocks and counters.
        fn slot_record(k: c_uint) -> *mut PslotSlot = "&pslots[k]";
        fn death_armed() -> c_int = "pdeath_armed";
        fn death_find_set() -> c_int = "pdeath_find != NULL";
        fn death_find(runtime: u64, mode: c_uint) -> Address =
            "(unsigned char *)pdeath_find(pdeath_map, runtime, mode)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn fn_update(controller: Address, now: f64) = "pslot_fn.update(controller, now)";
        fn native_controller(key: Address) -> Address = "(unsigned char *)pnat_fn.controller(key)";
        fn native_time(now: *mut f64) -> c_int = "pnat_fn.time(now)";
        fn slot_updates_add(k: c_uint) = "(void)InterlockedIncrement64(&pslots[k].updates)";
        fn update_orphans_add() = "(void)InterlockedIncrement64(&pslot_update_orphans)";
        fn parked_moves() = "pt_parked_moves()";
        fn hook_calls_add() = "(void)InterlockedIncrement64(&pslot_hook_calls)";
        fn updates_add() = "(void)InterlockedIncrement64(&pslot_updates)";
        fn lookup_empty_add() = "(void)InterlockedIncrement64(&pslot_lookup_empty)";
        fn hook_now_set(bits: u64) = "(void)(pslot_hook_now = bits)";
        fn update_tick_set(tick: u64) = "(void)(pslot_update_tick = tick)";
        // The HUD's flight control events: the capturing slot, the noted listeners, X4's dispatch functions
        // and their sites, our two wrappers as the C unit names them, the counters, the recent deliveries.
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn hud_listener(which: c_uint, i: c_uint) -> Address = "(unsigned char *)phud_listeners[which][i]";
        fn hud_listener_set(which: c_uint, i: c_uint, listener: Address) =
            "(void)(phud_listeners[which][i] = listener)";
        fn hud_listeners_clear() = "(void)memset(phud_listeners, 0, sizeof(phud_listeners))";
        fn hud_state_set(state: c_int) = "(void)(phud_state = state)";
        fn hud_installed_set(on: c_int) = "(void)(phud_installed = on)";
        fn hud_original(which: c_uint) -> Address = "(unsigned char *)phud_original[which]";
        fn hud_original_set(which: c_uint, at: Address) =
            "(void)(phud_original[which] = (phud_dispatch_fn)at)";
        fn hud_original_call(which: c_uint, event: *mut c_void, listener: *mut c_void, source: *mut c_void,
            time: f64) = "phud_original[which](event, listener, source, time)";
        fn hud_started_entry() -> Address = "(unsigned char *)phud_started";
        fn hud_stopped_entry() -> Address = "(unsigned char *)phud_stopped";
        fn hud_dispatch_slot() -> c_uint = "PHUD_DISPATCH_SLOT";
        fn hud_dispatch_size() -> c_uint = "PHUD_DISPATCH_SIZE";
        fn hud_dispatch_sha(which: c_uint) -> *const c_char = "which ? PHUD_STARTED_SHA : PHUD_STOPPED_SHA";
        fn swap8(entry: Address, expected: Address, value: Address) -> c_int =
            "pnat_swap8(entry, expected, value, 1)";
        fn hud_seen_add() = "(void)InterlockedIncrement64(&phud_seen)";
        fn hud_kept_add() = "(void)InterlockedIncrement64(&phud_kept)";
        fn hud_delivered_add() = "(void)InterlockedIncrement64(&phud_delivered)";
        fn hud_faults_add() = "(void)InterlockedIncrement64(&phud_faults)";
        fn hud_recent_which_set(at: c_uint, which: c_uint) =
            "(void)(phud_recent[at % PHUD_RECENT].which = which)";
        fn hud_recent_tick_set(at: c_uint, tick: u64) = "(void)(phud_recent[at % PHUD_RECENT].tick = tick)";
        fn hud_recent_next() = "(void)++phud_recent_n";
        fn hud_fallback_raise(which: c_uint) -> c_int = "phud_fallback_raise(which)";
        fn hud_fallback_clear() = "phud_fallback_clear()";
        // The controller end: a test's original, the trampoline on the near page, the ending controller and
        // its thread, our own release, the slot's docked mark, the counters.
        fn ctl_end_original() -> Address = "(unsigned char *)pslot_ctl_end_original";
        fn slot_page() -> Address = "pslot_page";
        fn ctl_end_trampoline() -> c_uint = "PSLOT_CTL_END_TRAMPOLINE";
        fn ctl_end_original_call(original: Address, controller: *mut c_void) =
            "((pslot_ctl_end_fn)(void *)original)(controller)";
        fn ending() -> Address = "(unsigned char *)pslot_ending";
        fn ending_set(controller: Address) = "(void)(pslot_ending = controller)";
        fn ending_thread() -> u32 = "pslot_ending_thread";
        fn ending_thread_set(thread: u32) = "(void)(pslot_ending_thread = thread)";
        fn current_thread() -> u32 = "GetCurrentThreadId()";
        fn own_release() -> c_int = "pslot_own_release";
        fn slot_controller_clear(k: c_uint) = "(void)(pslots[k].controller = NULL)";
        fn slot_docked_set(k: c_uint) = "(void)(pslots[k].docked = 1), (void)(pslots[k].dock_checked = 0)";
        fn ctl_ends_inside_add() = "(void)InterlockedIncrement64(&pslot_ctl_ends_inside)";
        fn ctl_ends_scoped_add() = "(void)InterlockedIncrement64(&pslot_ctl_ends_scoped)";
        fn ctl_ends_plain_add() = "(void)InterlockedIncrement64(&pslot_ctl_ends_plain)";
        fn leave_fails() -> i64 = "pslot_leave_fails";
        fn leave_last() -> CText = "pslot_leave_last";
        fn leave_slot() -> c_uint = "pslot_leave_slot";
        fn leave_parent_id() -> u64 = "pslot_leave_parent_id";
        fn leave_at_id() -> u64 = "pslot_leave_at_id";
        fn unseat_kept() -> i64 = "pslot_unseat_kept";
        fn leave_seatless() -> i64 = "pslot_leave_seatless";
        // The scope's store: the virtual players' regions of the scope classes, their hash, the block's
        // size; a slot's store, vtable copy, retired controllers, answers and routes; X4's functions by
        // route.
        fn region_count() -> c_uint = "(unsigned)VPL_REGION_COUNT";
        fn region_in_scope(i: c_uint) -> c_int =
            "vpl_regions[i].base == VPL_BASE_IMAGE && (PSLOT_CLASSES >> vpl_regions[i].cls & 1u)";
        fn region_offset(i: c_uint) -> c_uint = "vpl_regions[i].offset";
        fn region_size(i: c_uint) -> c_uint = "vpl_regions[i].size";
        fn region_sim(i: c_uint) -> c_int = "vpl_regions[i].cls == VPL_SIM";
        fn region_pointer(i: c_uint) -> c_int = "vpl_regions[i].pointer";
        fn block_max() -> c_uint = "(unsigned)VPL_BLOCK_MAX";
        fn fnv(data: *const u8, n: usize, h: u64) -> u64 = "vpl_fnv(data, n, h)";
        fn on_ui_thread() -> c_int = "GetCurrentThreadId() == ui_thread";
        fn vtable_base() -> Address = "pnat_base ? pnat_base : image";
        fn slot_vtable_copy(k: c_uint) -> Address = "(unsigned char *)&pslots[k].vt.slots[0]";
        fn slot_retired(k: c_uint, i: c_uint) -> Address = "(unsigned char *)pslots[k].retired[i]";
        fn record_length(s: *const PslotSlot) -> c_uint = "s->length";
        fn record_store(s: *const PslotSlot) -> Address = "(unsigned char *)s->store";
        fn record_authority(s: *const PslotSlot) -> u8 = "s->authority";
        fn record_assist_set(s: *const PslotSlot, i: c_uint, v: u8) =
            "(void)(((pslot_slot *)s)->assist[i] = v)";
        fn record_agent_mode_set(s: *const PslotSlot, v: u8) = "(void)(((pslot_slot *)s)->agent_mode = v)";
        fn record_no_highway_set(s: *const PslotSlot, v: u8) = "(void)(((pslot_slot *)s)->no_highway = v)";
        fn record_throttle_set(s: *const PslotSlot, v: f32) = "(void)(((pslot_slot *)s)->throttle = v)";
        fn record_route_exchange(s: *const PslotSlot, i: c_uint, at: Address) =
            "(void)InterlockedExchangePointer(&((pslot_slot *)s)->vt.route[i], at)";
        fn fn_original(i: c_uint) -> Address = "(unsigned char *)pslot_fn.original[i]";
        fn fn_agent(i: c_uint) -> Address = "(unsigned char *)pslot_fn.agent[i]";
        fn fn_player(i: c_uint) -> Address = "(unsigned char *)pslot_fn.player[i]";
        // Room attention's part, the getters, the UI thread, the stats.
        fn prat_status_c(out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "prat_status(out, capacity, n)";
        fn ppat_status_c(out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "ppat_status(out, capacity, n)";
        fn pmine_status_c(out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "pmine_status(out, capacity, n)";
        fn getter_out(i: c_uint) -> i64 = "pslot_getter_out[i]";
        fn getter_render(i: c_uint) -> i64 = "pslot_getter_render[i]";
        fn accept_ui() -> c_int = "accept_ui()";
        fn issued() -> u64 = "stats.issued";
        // The scope: the failed leave's state and the named whys' table, pilot teleport's note, the slots'
        // failure, pilot native's canonical controller and its failure, the scope's hash and the canonical
        // global part, the walking bank (pilot_foot_slots), the open scope, the other modules' entries, a
        // slot's record's counters, seat place and answers, the presentation, X4's re-entry.
        fn leave_last_set(why: CText) = "(void)(pslot_leave_last = why)";
        fn leave_fails_add() = "(void)InterlockedIncrement64(&pslot_leave_fails)";
        fn leave_seatless_add() = "(void)InterlockedIncrement64(&pslot_leave_seatless)";
        fn leave_slot_set(k: c_uint) = "(void)(pslot_leave_slot = k)";
        fn leave_ids_set(parent: u64, at: u64) =
            "(void)(pslot_leave_parent_id = parent), (void)(pslot_leave_at_id = at)";
        fn leave_name_why(i: c_uint) -> CText = "pslot_leave_names[i].why";
        fn leave_name_check(i: c_uint) -> CText = "pslot_leave_names[i].check";
        fn leave_name_text(i: c_uint) -> Address = "(unsigned char *)pslot_leave_names[i].text";
        fn leave_name_set(i: c_uint, why: CText, check: CText) =
            "(void)(pslot_leave_names[i].why = why), (void)(pslot_leave_names[i].check = check)";
        fn moved_note_set() -> c_int = "pslot_moved_note != NULL";
        fn moved_note(k: c_uint) = "pslot_moved_note(k)";
        fn why_set(why: CText) = "(void)(pslot_why = why)";
        fn failed_set() = "(void)(pslot_failed = 1)";
        fn native_async_fail(why: CText) = "pnat_async_fail(why)";
        fn native_canonical_controller() -> Address = "pnat_controller";
        fn native_controller_set() -> c_int = "pnat_fn.controller != NULL";
        fn controller_key() -> Address = "(unsigned char *)X4B(pnat_base, PNAT_CONTROLLER_KEY)";
        fn canonical_gone_add() = "(void)InterlockedIncrement64(&pslot_canonical_gone)";
        fn g1_set(global: u8) = "(void)(pslot_g1 = global)";
        fn scope_hash() -> u64 = "pslot_scope_hash";
        fn scope_hash_set(hash: u64) = "(void)(pslot_scope_hash = hash)";
        fn foot_armed() -> c_int = "pfslot_armed";
        fn bank_hash() -> u64 = "pslot_bank_hash";
        fn bank_hash_set(hash: u64) = "(void)(pslot_bank_hash = hash)";
        fn foot_bank_hash_live() -> u64 = "pfslot_bank_hash_live()";
        fn foot_bank_exchange(k: c_uint) = "pfslot_bank_exchange(k)";
        fn scope_slot_set(k: c_uint) = "(void)(pstk_scope_slot = k)";
        fn in_scope_set(open: c_int) = "(void)InterlockedExchange(&pslot_in_scope, open)";
        fn mission_active_enter(k: c_uint, presentation: c_int) = "mpp_active_enter(k, presentation)";
        fn mission_active_leave(k: c_uint, keep: c_int) = "mpp_active_leave(k, keep)";
        fn research_slot_enter(k: c_uint) = "rsch_slot_enter(k)";
        fn research_slot_leave(k: c_uint) = "rsch_slot_leave(k)";
        fn fly_enter(k: c_uint) = "pstk_fly_enter(k)";
        fn fly_leave() = "pstk_fly_leave()";
        fn record_refused_add(s: *const PslotSlot) =
            "(void)InterlockedIncrement64(&((pslot_slot *)s)->refused)";
        fn record_scopes_add(s: *const PslotSlot) =
            "(void)InterlockedIncrement64(&((pslot_slot *)s)->scopes)";
        fn record_at(s: *const PslotSlot) -> Address = "pslot_at(s)";
        fn record_authority_set(s: *const PslotSlot, global: u8) =
            "(void)(((pslot_slot *)s)->authority = global)";
        fn record_auth_parts_set(s: *const PslotSlot, parts: c_uint) =
            "(void)(((pslot_slot *)s)->auth_parts = parts)";
        fn presentation_open() -> c_int = "pres_open != 0";
        fn reentry_clear() -> c_int = "vpl_reentry_clear(pnat_base)";
        // The seat: the untaken seat, X4's take and release as the slots call them, the adopt option, a
        // slot's record's seat fields, C_k's vtable copy (X4's column word, the getters, the naked thunks and
        // routes of vtable_copy.h), this client's slot, the chair's and helm's seat hooks, the saved starts,
        // pilot inputs' resolves, the docked seat's question, the enrolment, the counters.
        fn seat_untaken() -> c_int = "pslot_seat_untaken";
        fn seat_untaken_set(on: c_int) = "(void)(pslot_seat_untaken = on)";
        fn fn_take() -> Address = "(unsigned char *)pslot_fn.take";
        fn fn_release() -> Address = "(unsigned char *)pslot_fn.release";
        fn fn_take_call(ship: Address) = "pslot_fn.take(ship)";
        fn adopt() -> c_int = "pslot_adopt";
        fn adopted_mark(bit: c_uint) = "(void)(pjoin_adopted |= bit)";
        fn record_roomless_set(s: *const PslotSlot, on: c_int) = "(void)(((pslot_slot *)s)->roomless = on)";
        fn record_post_set(s: *const PslotSlot, post: c_uint) = "(void)(((pslot_slot *)s)->post = post)";
        fn record_ship_set(s: *const PslotSlot, ship: Address) = "(void)(((pslot_slot *)s)->ship = ship)";
        fn record_room_set(s: *const PslotSlot, room: Address) = "(void)(((pslot_slot *)s)->room = room)";
        fn record_runtime_set(s: *const PslotSlot, runtime: u64) =
            "(void)(((pslot_slot *)s)->runtime = runtime)";
        fn record_controller_set(s: *const PslotSlot, controller: Address) =
            "(void)(((pslot_slot *)s)->controller = controller)";
        fn record_first(s: *const PslotSlot) -> Address = "(unsigned char *)s->first";
        fn record_first_length(s: *const PslotSlot) -> c_uint = "s->first_length";
        fn record_first_length_set(s: *const PslotSlot, n: c_uint) =
            "(void)(((pslot_slot *)s)->first_length = n)";
        fn record_length_set(s: *const PslotSlot, n: c_uint) = "(void)(((pslot_slot *)s)->length = n)";
        fn record_seated_set(s: *const PslotSlot, seated: c_int, released: c_int) =
            "(void)(((pslot_slot *)s)->seated = seated), (void)(((pslot_slot *)s)->released = released)";
        fn record_docked_set(s: *const PslotSlot, docked: c_int, checked: c_int) =
            "(void)(((pslot_slot *)s)->docked = docked), (void)(((pslot_slot *)s)->dock_checked = checked)";
        fn record_at_post_set(s: *const PslotSlot, post: c_int) = "(void)(((pslot_slot *)s)->at_post = post)";
        fn record_aboard_clear(s: *const PslotSlot) = "(void)(((pslot_slot *)s)->aboard = NULL)";
        fn vt_column_set(s: *const PslotSlot, at: Address) = "(void)(((pslot_slot *)s)->vt.col = at)";
        fn vt_spare_clear(s: *const PslotSlot) = "(void)(((pslot_slot *)s)->vt.spare = NULL)";
        fn vt_slot_set(s: *const PslotSlot, i: c_uint, at: Address) =
            "(void)(((pslot_slot *)s)->vt.slots[i] = at)";
        fn stock_column() -> Address = "(unsigned char *)((void **)X4B(pnat_base, PSLOT_VTABLE))[-1]";
        fn getter_original(i: c_uint) -> Address = "(unsigned char *)pslot_getter_orig[i]";
        fn getter_original_set(i: c_uint, at: Address) = "(void)(pslot_getter_orig[i] = at)";
        fn thunk(i: c_uint) -> Address = "(unsigned char *)pslot_thunks[i]";
        fn route6() -> Address = "(unsigned char *)pslot_route6";
        fn route7() -> Address = "(unsigned char *)pslot_route7";
        fn route10() -> Address = "(unsigned char *)pslot_route10";
        fn vf14() -> Address = "(unsigned char *)pslot_vf14";
        fn vf22() -> Address = "(unsigned char *)pslot_vf22";
        fn vf23() -> Address = "(unsigned char *)pslot_vf23";
        fn vf33() -> Address = "(unsigned char *)pslot_vf33";
        fn vf34() -> Address = "(unsigned char *)pslot_vf34";
        fn vf35() -> Address = "(unsigned char *)pslot_vf35";
        fn vf36() -> Address = "(unsigned char *)pslot_vf36";
        fn vf49() -> Address = "(unsigned char *)pslot_vf49";
        fn vf50() -> Address = "(unsigned char *)pslot_vf50";
        fn vf51() -> Address = "(unsigned char *)pslot_vf51";
        fn vf52() -> Address = "(unsigned char *)pslot_vf52";
        fn vf53() -> Address = "(unsigned char *)pslot_vf53";
        fn vtable_swap(controller: Address, copy: Address, stock: Address) -> c_int =
            "InterlockedCompareExchangePointer((void *volatile *)controller, copy, stock) == (void *)stock";
        fn own_slot() -> c_uint = "(unsigned)stats.slot";
        fn chair_seat(k: c_uint) = "pfslot_chair_seat(k)";
        fn helm_seat(k: c_uint) = "phelm_seat(k)";
        fn highway_take_begin(k: c_uint, ship: Address) -> c_int = "hwp_take_begin(k, ship)";
        fn highway_take_end() = "hwp_take_end()";
        fn helm_flush(k: c_uint) -> c_int = "phelm_flush(k)";
        fn helm_board_set(on: c_int) = "(void)(phelm_board = on)";
        fn start_post_saved(k: c_uint) -> c_int = "pslot_start_post[k][0] != 0";
        fn start_post_text(k: c_uint) -> CText = "pslot_start_post[k]";
        fn start_post_clear(k: c_uint) = "(void)(pslot_start_post[k][0] = 0)";
        fn start_on_foot(k: c_uint) -> c_int = "pstart[k].kind == PSTART_FOOT";
        fn resolve_resolved(i: c_uint) -> c_int = "pilot_slots[i].resolved != 0";
        fn resolve_object(i: c_uint) -> Address = "pilot_slots[i].object";
        fn resolve_player(i: c_uint) -> c_int = "pilot_slots[i].player != 0";
        fn seat_docked(ship: Address) -> c_int = "pfslot_seat_docked(ship)";
        fn slot_absent(k: c_uint) -> c_int = "pilot_slot_absent(k)";
        fn enroll_tick(i: c_uint) -> u64 = "pilot_enroll[i]";
        fn take_flags_add() = "(void)InterlockedIncrement64(&pslot_take_flags)";
        fn untaken_seats_add() = "(void)InterlockedIncrement64(&pslot_untaken_seats)";
        fn docked_seats_add() = "(void)InterlockedIncrement64(&pslot_docked_seats)";
        fn start_posts_add() = "(void)InterlockedIncrement64(&pslot_start_posts)";
        fn start_throttled(k: c_uint) -> c_int = "pslot_start_throttled[k]";
        fn start_throttle(k: c_uint) -> f32 = "pslot_start_throttle[k]";
        fn start_throttle_clear(k: c_uint) = "(void)(pslot_start_throttled[k] = 0)";
        fn start_throttle_set(k: c_uint, open: f32) =
            "(void)(pslot_start_throttle[k] = open, pslot_start_throttled[k] = 1)";
        fn start_throttles_add() = "(void)InterlockedIncrement64(&pslot_start_throttles)";
        fn start_travels(k: c_uint) -> c_int = "pstart[k].kind == PSTART_TRAVEL";
        fn start_travel_set(k: c_uint) =
            "(void)(pdeath_armed && !pstart[k].kind ? pstart[k].kind = PSTART_TRAVEL : 0)";
        fn start_travel_clear(k: c_uint) = "(void)memset(&pstart[k], 0, sizeof(pstart[k]))";
        fn seat_live_cleared_add() = "(void)InterlockedIncrement64(&pslot_seat_live_cleared)";
        fn seat_live_seats_add() = "(void)InterlockedIncrement64(&pslot_seat_live_seats)";
        // The seats' end, the caller ring and table, the checks, the pass and the replay, arming (lifecycle).
        fn record_walking_clear(s: *const PslotSlot) = "(void)(((pslot_slot *)s)->walking = 0)";
        fn record_docked_clear(s: *const PslotSlot) = "(void)(((pslot_slot *)s)->docked = 0)";
        fn record_dock_checked(s: *const PslotSlot) -> c_int = "s->dock_checked";
        fn record_dock_checked_set(s: *const PslotSlot) = "(void)(((pslot_slot *)s)->dock_checked = 1)";
        fn record_retired_next(s: *const PslotSlot) -> c_uint = "s->retired_next";
        fn record_retired_next_set(s: *const PslotSlot, n: c_uint) =
            "(void)(((pslot_slot *)s)->retired_next = n)";
        fn record_retired_set(s: *const PslotSlot, i: c_uint, at: Address) =
            "(void)(((pslot_slot *)s)->retired[i] = at)";
        fn record_replays_add(s: *const PslotSlot) =
            "(void)InterlockedIncrement64(&((pslot_slot *)s)->replays)";
        fn fn_release_call(ship: Address) = "pslot_fn.release(ship)";
        fn fn_update_address() -> Address = "(unsigned char *)pslot_fn.update";
        fn own_release_add(by: c_int) = "(void)(pslot_own_release += by)";
        fn image_span() -> c_uint = "(unsigned)VPL_IMAGE_SPAN";
        fn caller_head() -> c_uint = "(unsigned)InterlockedCompareExchange(&pslot_caller_head, 0, 0)";
        fn caller_tail() -> c_uint = "pslot_caller_tail";
        fn caller_tail_set(tail: c_uint) = "(void)(pslot_caller_tail = tail)";
        fn caller_dropped() -> u64 = "pslot_caller_dropped";
        fn caller_dropped_set(n: u64) = "(void)(pslot_caller_dropped = n)";
        fn caller_ring_slot(at: c_uint) -> c_uint = "(unsigned)pslot_caller_ring[at].slot";
        fn caller_ring_address(at: c_uint) -> u64 = "pslot_caller_ring[at].address";
        fn callers() -> c_uint = "pslot_callers";
        fn callers_set(n: c_uint) = "(void)(pslot_callers = n)";
        fn caller_slot(i: c_uint) -> c_uint = "pslot_caller_table[i].slot";
        fn caller_rva(i: c_uint) -> c_uint = "pslot_caller_table[i].rva";
        fn caller_count(i: c_uint) -> u64 = "pslot_caller_table[i].count";
        fn caller_set(i: c_uint, slot: c_uint, rva: c_uint) =
            "(void)(pslot_caller_table[i].slot = slot), (void)(pslot_caller_table[i].rva = rva)";
        fn caller_count_clear(i: c_uint) = "(void)(pslot_caller_table[i].count = 0)";
        fn caller_count_add(i: c_uint) = "(void)++pslot_caller_table[i].count";
        fn update_tick() -> u64 = "pslot_update_tick";
        fn pass_now_set(bits: u64) = "(void)(pslot_pass_now = bits)";
        fn pass_tick_set(tick: u64) = "(void)(pslot_pass_tick = tick)";
        fn resolve_dead(i: c_uint) -> c_uint = "pilot_slots[i].dead";
        fn resolve_found(i: c_uint) -> Address = "pilot_slots[i].found";
        fn foot_walking() -> c_int = "pfoot_walking()";
        fn foot_ship_docks(ship: Address) -> c_int = "pfoot_ship_docks(ship)";
        fn pilot_start() -> u64 = "pilot_start";
        fn pilot_stop() -> u64 = "pilot_stop";
        fn pilot_delay() -> c_uint = "pilot_delay";
        fn suppress_lead() -> u64 = "(uint64_t)PILOT_SUPPRESS_LEAD";
        fn failed() -> c_int = "pslot_failed";
        fn room_attention_pass() = "prat_pass()";
        fn room_attention_reset() = "prat_reset()";
        fn player_attention_pass() = "ppat_pass()";
        fn player_attention_reset() = "ppat_reset()";
        fn waypoint_pass(tick: u64) = "amw_pass(tick)";
        fn offer_pass(tick: u64) = "ofd_pass(tick)";
        fn engine_event_pass(tick: u64, take: u64) = "eev_pass(tick, take)";
        fn slot_frame_tick(i: c_uint) -> u64 = "pstk_slot_frames[i].tick";
        fn slot_silent(k: c_uint, tick: u64, delay: c_uint) -> c_int = "pilot_slot_silent(k, tick, delay)";
        fn slot_replay(k: c_uint, now: f64) -> c_int = "pstk_slot_replay(k, now)";
        fn scan_long_armed() -> c_int = "scl_armed";
        fn scan_long_frame_slot(k: c_uint, now: f64) = "(void)scl_frame_slot(k, now)";
        fn scan_mode_armed() -> c_int = "scm_armed";
        fn scan_mode_frame_slot(k: c_uint, now: f64) = "(void)scm_frame_slot(k, now)";
        fn target_sweep(player: Address) = "uirep_target_sweep(player)";
        fn arm_refuse(why: CText) -> c_int = "pstk_arm_refuse(why)";
        fn factory_ready() -> c_int = "vps_create && vps_rng_word";
        fn slots_clear() = "(void)memset(pslots, 0, sizeof(pslots))";
        fn getters_clear() = "(void)memset(pslot_getter_orig, 0, sizeof(pslot_getter_orig))";
        fn mask_set(mask: c_uint) = "(void)(pslot_mask = mask)";
        fn failed_clear() = "(void)(pslot_failed = 0)";
        fn armed_set() = "(void)(pslot_armed = 1)";
        fn hook_installed_clear() = "(void)(pslot_hook_installed = 0)";
        fn refusal_clear() = "(void)memset(&pslot_refusal, 0, sizeof(pslot_refusal))";
        fn refusal_counters_clear() = "(void)(pslot_refusals = pslot_switches = pslot_switch_back_fails = 0)";
        fn stop_waits() -> c_uint = "pslot_stop_waits";
        fn stop_waits_set(n: c_uint) = "(void)(pslot_stop_waits = n)";
        fn canonical_gone_clear() = "(void)(pslot_canonical_gone = 0)";
        fn leave_fails_clear() = "(void)(pslot_leave_fails = 0)";
        fn leave_seatless_clear() = "(void)(pslot_leave_seatless = 0)";
        fn unseat_kept_clear() = "(void)(pslot_unseat_kept = 0)";
        // The wrapped calls (wrapped_calls_state.h): the first refusal, the counters, the switch's hooks.
        fn present_skip_add() -> i64 = "InterlockedIncrement64(&pslot_present_skips)";
        fn present_skips() -> i64 = "pslot_present_skips";
        fn present_first(tick: u64, k: c_uint, why: CText) =
            "(void)(pslot_present_first.tick = tick, pslot_present_first.slot = k, pslot_present_first.why = why, pslot_present_first.frames = 0)";
        fn present_tick() -> u64 = "pslot_present_first.tick";
        fn present_slot() -> c_uint = "pslot_present_first.slot";
        fn present_why() -> CText = "pslot_present_first.why";
        fn present_frames() -> c_uint = "pslot_present_first.frames";
        fn present_caller(i: c_uint) -> u32 = "pslot_present_first.rva[i]";
        fn present_caller_add(rva: u32) = "(void)(pslot_present_first.rva[pslot_present_first.frames++] = rva)";
        fn refusals() -> i64 = "pslot_refusals";
        fn refusals_add() = "(void)InterlockedIncrement64(&pslot_refusals)";
        fn switches() -> i64 = "pslot_switches";
        fn switches_add() = "(void)InterlockedIncrement64(&pslot_switches)";
        fn switch_back_fails() -> i64 = "pslot_switch_back_fails";
        fn switch_back_fails_add() = "(void)InterlockedIncrement64(&pslot_switch_back_fails)";
        fn switch_on() -> c_int = "pslot_switch_on";
        fn switch_enter(k: c_uint) -> c_int = "pslot_switch_enter(k)";
        fn switch_leave(k: c_uint) -> c_int = "pslot_switch_leave(k)";
        fn capture_test_set() -> c_int = "pslot_capture_test != NULL";
        fn capture_test(frames: *mut *mut c_void) -> u16 = "pslot_capture_test(1, 16, frames, NULL)";
        fn refusal_noted() -> c_int = "pslot_refusal.why != NULL";
        fn refusal_tick() -> u64 = "pslot_refusal.tick";
        fn refusal_tick_set(tick: u64) = "(void)(pslot_refusal.tick = tick)";
        fn refusal_slot() -> c_uint = "pslot_refusal.slot";
        fn refusal_slot_set(k: c_uint) = "(void)(pslot_refusal.slot = k)";
        fn refusal_scope() -> c_uint = "pslot_refusal.scope";
        fn refusal_scope_set(k: c_uint) = "(void)(pslot_refusal.scope = k)";
        fn refusal_frame() -> c_uint = "pslot_refusal.frame";
        fn refusal_frame_set(frame: c_uint) = "(void)(pslot_refusal.frame = frame)";
        fn refusal_thread() -> u32 = "(uint32_t)pslot_refusal.thread";
        fn refusal_thread_set(thread: u32) = "(void)(pslot_refusal.thread = thread)";
        fn refusal_frames() -> c_uint = "pslot_refusal.frames";
        fn refusal_frames_set(n: c_uint) = "(void)(pslot_refusal.frames = n)";
        fn refusal_caller(i: c_uint) -> u32 = "pslot_refusal.rva[i]";
        fn refusal_caller_set(i: c_uint, rva: u32) = "(void)(pslot_refusal.rva[i] = rva)";
        fn refusal_why() -> CText = "pslot_refusal.why";
        fn refusal_why_set(why: CText) = "(void)(pslot_refusal.why = why)";
        fn highway_first() -> u64 = "pilot_highway_first";
        fn highway_slot() -> c_uint = "pilot_highway_slot";
        fn highway_ticks() -> i64 = "pilot_highway_ticks";
        // The getters' callers and X4's answers, X4's entries for C_k, the docking's and contact's counters.
        fn getter_in_add(i: c_uint) = "(void)InterlockedIncrement64(&pslot_getter_in[i])";
        fn getter_render_add(i: c_uint) = "(void)InterlockedIncrement64(&pslot_getter_render[i])";
        fn getter_out_add(i: c_uint) = "(void)InterlockedIncrement64(&pslot_getter_out[i])";
        fn render_in_slot() -> c_int = "render_rng_in_slot";
        fn caller_head_take() -> c_uint = "(unsigned)InterlockedIncrement(&pslot_caller_head) - 1u";
        fn caller_ring_set(at: c_uint, address: u64, slot: c_uint) =
            "(void)(pslot_caller_ring[at].address = address), (void)(pslot_caller_ring[at].slot = slot)";
        fn slot_assist(k: c_uint, i: c_uint) -> u8 = "pslots[k].assist[i]";
        fn slot_agent_mode(k: c_uint) -> u8 = "pslots[k].agent_mode";
        fn slot_no_highway(k: c_uint) -> u8 = "pslots[k].no_highway";
        fn getter_assist(controller: *mut c_void, argument: u8) -> u8 =
            "((unsigned char (*)(void *, unsigned char))pslot_getter_orig[49])(controller, argument)";
        fn getter_agent_mode(controller: *mut c_void) -> u8 =
            "((unsigned char (*)(void *))pslot_getter_orig[50])(controller)";
        fn getter_throttle(controller: *mut c_void) -> f32 =
            "((float (*)(void *))pslot_getter_orig[14])(controller)";
        fn getter_no_highway(controller: *mut c_void) -> u8 =
            "((unsigned char (*)(void *))pslot_getter_orig[23])(controller)";
        fn getter_dock_state(controller: *mut c_void, state: c_int) =
            "((void (*)(void *, int))pslot_getter_orig[51])(controller, state)";
        fn getter_dock_mode(controller: *mut c_void) -> c_int =
            "((int (*)(void *))pslot_getter_orig[52])(controller)";
        fn getter_dock_reference(controller: *mut c_void, out: *mut c_void) -> *mut c_void =
            "((void *(*)(void *, void *))pslot_getter_orig[53])(controller, out)";
        fn getter_contact(controller: *mut c_void, contact: *mut c_void, out: *mut c_void) =
            "((void (*)(void *, void *, void *))pslot_getter_orig[22])(controller, contact, out)";
        fn record_upkeep_add(s: *const PslotSlot) =
            "(void)InterlockedIncrement64(&((pslot_slot *)s)->upkeep)";
        fn record_environment_add(s: *const PslotSlot) =
            "(void)InterlockedIncrement64(&((pslot_slot *)s)->environment)";
        fn record_owner_add(s: *const PslotSlot) =
            "(void)InterlockedIncrement64(&((pslot_slot *)s)->owner)";
        fn fn_upkeep_call(controller: *mut c_void, now: f64) = "pslot_fn.upkeep(controller, now)";
        fn fn_environment_call(controller: *mut c_void, a: *mut c_void, b: *mut c_void) =
            "pslot_fn.environment(controller, a, b)";
        fn fn_owner_call(controller: *mut c_void, a: *mut c_void, b: *mut c_void, c: *mut c_void) =
            "pslot_fn.owner(controller, a, b, c)";
        fn fn_change_call(controller: *mut c_void, a: *mut c_void, b: *mut c_void, c: c_char) =
            "pslot_fn.change(controller, a, b, c)";
        fn dockq_scoped_add() = "(void)InterlockedIncrement64(&pslot_dockq_scoped)";
        fn dockq_plain_add() = "(void)InterlockedIncrement64(&pslot_dockq_plain)";
        fn contact_scoped_add() = "(void)InterlockedIncrement64(&pslot_contact_scoped)";
        fn contact_plain_add() = "(void)InterlockedIncrement64(&pslot_contact_plain)";
        fn g1() -> u8 = "pslot_g1";
        // The hooks (c_shared.h, update_state.h, hud_state.h): the near page, the sites' bytes and flags.
        fn page_set(page: Address) = "(void)(pslot_page = page)";
        fn page_protect(protect: c_uint) -> c_int =
            "VirtualProtect(pslot_page, PVIEW_PAGE, protect, &(DWORD){0})";
        fn abs_jump(at: Address, target: Address) = "(void)pview_abs_jump(at, target)";
        fn site_cas(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int =
            "pview_cas(rva, expected, value, n)";
        fn site_original() -> Address = "pslot_site_original";
        fn site_patched() -> Address = "pslot_site_patched";
        fn hook_installed_set(on: c_int) = "(void)(pslot_hook_installed = on)";
        fn update_entry() -> Address = "(unsigned char *)pslot_update";
        fn lookup_is_this_image() -> c_int =
            "pnat_fn.controller == (void *(*)(void *))X4B(pnat_base, PSLOT_LOOKUP_RVA)";
        fn lookup_site() -> c_uint = "PSLOT_LOOKUP_SITE";
        fn lookup_rva() -> c_uint = "PSLOT_LOOKUP_RVA";
        fn lookup_stub() -> c_uint = "PSLOT_LOOKUP_STUB";
        fn lookup_site_install(site: c_uint, rva: c_uint, stub: c_uint) -> c_int =
            "pres_site_install(site, rva, stub, (void *)pslot_lookup, pslot_lookup_patched)";
        fn lookup_site_uninstall(site: c_uint, rva: c_uint) -> c_int =
            "pres_site_uninstall(site, rva, pslot_lookup_patched)";
        fn lookup_patched() -> Address = "pslot_lookup_patched";
        fn lookup_installed_set(on: c_int) = "(void)(pslot_lookup_installed = on)";
        fn flag_site_patch() -> c_int =
            "pview_cas(PSLOT_FLAG_SITE, pslot_flag_original, pslot_flag_patched, 2)";
        fn flag_site_unpatch() -> c_int =
            "pview_cas(PSLOT_FLAG_SITE, pslot_flag_patched, pslot_flag_original, 2)";
        fn flag_site_holds_patch() -> c_int =
            "!memcmp(X4B(pnat_base, PSLOT_FLAG_SITE), pslot_flag_patched, 2)";
        fn flag_installed_set(on: c_int) = "(void)(pslot_flag_installed = on)";
        fn ctl_end_rva() -> c_uint = "PSLOT_CTL_END";
        fn ctl_end_stub() -> c_uint = "PSLOT_CTL_END_STUB";
        fn ctl_end_pinned() -> c_int =
            "hash_ok(X4B(pnat_base, PSLOT_CTL_END), PSLOT_CTL_END_SIZE, PSLOT_CTL_END_SHA)";
        fn ctl_end_head() -> Address = "(unsigned char *)pslot_ctl_end_head";
        fn ctl_end_patched() -> Address = "pslot_ctl_end_patched";
        fn ctl_end_installed_set(on: c_int) = "(void)(pslot_ctl_end_installed = on)";
        fn ctl_end_entry() -> Address = "(unsigned char *)pslot_ctl_end";
        // Xenon / holographic cockpit activation (hud_state.h).
        fn cockpit_rva() -> c_uint = "PSLOT_COCKPIT_RVA";
        fn cockpit_stub() -> c_uint = "PSLOT_COCKPIT_STUB";
        fn cockpit_trampoline() -> c_uint = "PSLOT_COCKPIT_TRAMPOLINE";
        fn cockpit_pinned() -> c_int =
            "hash_ok(X4B(pnat_base, PSLOT_COCKPIT_RVA), PSLOT_COCKPIT_SIZE, PSLOT_COCKPIT_SHA)";
        fn cockpit_head() -> Address = "(unsigned char *)pslot_cockpit_head";
        fn cockpit_patched() -> Address = "pslot_cockpit_patched";
        fn cockpit_installed() -> c_int = "pslot_cockpit_installed";
        fn cockpit_installed_set(on: c_int) = "(void)(pslot_cockpit_installed = on)";
        fn cockpit_page() -> Address = "pslot_cockpit_page";
        fn cockpit_page_set(page: Address) = "(void)(pslot_cockpit_page = page)";
        fn cockpit_page_protect(protect: c_uint) -> c_int =
            "VirtualProtect(pslot_cockpit_page, PVIEW_PAGE, protect, &(DWORD){0})";
        fn cockpit_entry() -> Address = "(unsigned char *)pslot_cockpit_active";
        fn cockpit_original() -> Address = "(unsigned char *)pslot_cockpit_original";
        fn cockpit_original_call(original: Address, ship: *mut c_void) -> u8 =
            "((pslot_cockpit_fn)(void *)original)(ship)";
        fn cockpit_asked_add() = "(void)InterlockedIncrement64(&pslot_cockpit_asked)";
        fn cockpit_seated_add() = "(void)InterlockedIncrement64(&pslot_cockpit_seated)";
        fn cockpit_walking_add() = "(void)InterlockedIncrement64(&pslot_cockpit_walking)";
        fn cockpit_fpc_test_set() -> c_int = "pslot_cockpit_fpc_test != NULL";
        fn cockpit_fpc_test_call(k: c_uint) -> Address = "pslot_cockpit_fpc_test(k)";
        fn cockpit_walking_fpc(k: c_uint) -> Address = "pfslot_walking_fpc(k)";
        fn cockpit_find_test_set() -> c_int = "pslot_cockpit_find_test != NULL";
        fn cockpit_find_test_call(id: u64) -> Address = "pslot_cockpit_find_test(id)";
        fn cockpit_map_find(find: Address, map: Address, id: u64) -> Address =
            "((unsigned char *(*)(void *, uint64_t, unsigned))(void *)find)(map, id, 4)";
        fn cockpit_ship_of_test_set() -> c_int = "pslot_cockpit_ship_of_test != NULL";
        fn cockpit_ship_of_test_call(component: Address) -> Address = "pslot_cockpit_ship_of_test(component)";
        fn cockpit_ship_of(component: Address) -> Address = "pfslot_ship_of(component)";
        fn room_attention_install() = "prat_install()";
        fn room_attention_restore() -> c_int = "prat_restore()";
        fn room_attention_intact() -> c_int = "prat_intact()";
        fn mine_pilot_install() = "pmine_install()";
        fn mine_pilot_restore() -> c_int = "pmine_uninstall()";
        fn first_absent_add() = "(void)++pslot_first_absent";
        fn respawn_armed() -> c_int = "pslot_respawn_armed";
        fn absent_lost_mark(k: c_uint) = "(void)(pslot_absent_lost_mask |= (1u << (k - 1)))";
        fn start_throttles_clear() = "(void)memset(pslot_start_throttled, 0, sizeof(pslot_start_throttled))";
        fn absent_lost_clear() = "(void)(pslot_absent_lost_mask = 0, pslot_late_lost = 0)";
        fn late_lost_add() = "(void)InterlockedIncrement64(&pslot_late_lost)";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        PJOIN_STEPS = STEPS;
        PJOIN_TOOK_MAX = TOOK_MAX;
        PJOIN_CONSTRUCT = STEP_CONSTRUCT;
        PJOIN_SEAT = STEP_SEAT;
        PSLOT_ROOM_CLASS = seat::ROOM_CLASS;
        PSLOT_CONTROLLER_CLASS = seat::CONTROLLER_CLASS;
        PSLOT_VEC_MAX = seat::VECTOR_MAX;
        PSLOT_ROOM = container::ROOM;
        PSLOT_POST = control_post::global::PILOT.rva;
        PSLOT_PILOT_POSITION = player::global::CONTROL_POSITION_PILOT.rva;
        PSLOT_POST_NAMES = control_post::global::POSITION_NAMES.rva;
        PSLOT_TAKE = ship::slot::TAKE_CONTROL.0;
        PSLOT_RELEASE = ship::slot::RELEASE_CONTROL.0;
        PSLOT_TAKE_INPUT = input::global::MANAGER.rva;
        PSLOT_TAKE_FLIGHT_FLAG = input_manager::proposed::OBJECT_FLIGHT_CONTROL;
        PSLOT_VIEW_SLOTS = component::VIEW_CACHE;
        PSLOT_VT_SLOTS = VT_SLOTS;
        PSLOT_RETIRED = RETIRED;
        PSLOT_CALLER_RING = CALLER_RING;
        PSLOT_CALLER_TABLE = CALLER_TABLE;
        PSLOT_STOP_WAIT = lifecycle::STOP_WAIT;
        PHUD_RECENT = HUD_RECENT;
        PHUD_LISTENERS = HUD_LISTENERS;
        PHUD_STARTED_EVENT = flight_control_started_event::global::VTABLE.rva;
        PHUD_STOPPED_EVENT = flight_control_stopped_event::global::VTABLE.rva;
        PHUD_STARTED_DISPATCH = flight_control_started_event::function::DISPATCH.rva;
        PHUD_STOPPED_DISPATCH = flight_control_stopped_event::function::DISPATCH.rva;
        PHUD_STARTED_UI = anark_flight_control_started_event_interface::global::LISTENER_VTABLE.rva;
        PHUD_STOPPED_UI = anark_flight_control_stopped_event_interface::global::LISTENER_VTABLE.rva;
        PHUD_STARTED_HANDLER = event_listener::slot::ON_FLIGHT_CONTROL_STARTED.0;
        PHUD_STOPPED_HANDLER = event_listener::slot::ON_FLIGHT_CONTROL_STOPPED.0;
        PSLOT_POST_NAME_MAX = POST_NAME_MAX;
        PSLOT_POSTS = ship::CONTROL_POSTS;
        PSLOT_CALL_SITE = universe::proposed::site::FRAME_UPDATE_PLAYER_CONTROLLER_UPDATE_CALL.rva;
        PSLOT_UPDATE_RVA = player_controller::proposed::function::UPDATE.rva;
        PSLOT_VTABLE = player_controller::global::VTABLE.rva;
        PSLOT_TAKE_RVA = defensible::proposed::function::TAKE_CONTROL.rva;
        PSLOT_RELEASE_RVA = ship::proposed::function::RELEASE_CONTROL.rva;
    }
    c_includes {
        "players/slots/pilot_slots/vtable_copy.h";
        "players/slots/pilot_slots/pins.h";
        "players/slots/pilot_slots/scope_state.h";
        "players/slots/pilot_slots/wrapped_calls_state.h";
        "players/slots/pilot_slots/update_state.h";
        "players/slots/pilot_slots/construct_state.h";
        "players/slots/pilot_slots/seat_state.h";
        "players/slots/pilot_slots/seat/c_kept_settle.h";
        "players/slots/pilot_slots/hud_state.h";
        "players/slots/pilot_slots/hooks_state.h";
        "players/slots/pilot_slots/lifecycle_state.h";
    }
    opaque {
        type pslot_slot = PslotSlot;
    }
}
