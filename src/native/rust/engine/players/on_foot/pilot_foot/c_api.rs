//! What the C unit sees of the foot module while C code still reads it (tools/dev/rust_shell.py), the module's
//! calls into X4 through its state's function pointers (C tests set fakes), and its neighbours' C.
use x4::c::*;
use x4::data::{self, first_person_controller, input_device};
use x4::facts::Function;
use x4::sync::X4Lock;
use x4::{Address, CText, Row};

use super::check_resolve::Check;
use super::state::STATE;
use super::types::{
    CONTEXT_WALK, FootState, GRACE_TICKS, HASH_DOMAIN, LAST_SLOT, LEAVE_TICKS, LOOK_ORIGINAL_900,
    LOOK_PATCHED_900, POST_DEPTH, ReplayId, kind,
};
use super::{
    bank_compute, check_resolve, clock_apply, context_apply, entries_install, foot_arm, ids_resolve,
    keys_apply, look_resolve, look_swap, lua_export, pass_apply, pins_verify, posts_resolve, reconcile_apply,
    requests_read, rows_write, sensitivities_read, spaces_resolve, starts_latch, status_write,
};

/// X4's three first-person handlers as the state holds them (C's `const void *[3]`).
pub type HandlerPointers = [*const void; 3];
/// X4's time lock as the state holds it.
pub type LockPointer = *mut CRITICAL_SECTION;
/// A test's stand-in for X4's player.
pub type PostPlayerFn = extern "C" fn() -> *const u8;
/// A test's stand-in for the docking controller read.
pub type ShipDocksFn = extern "C" fn(*const u8) -> c_int;
/// X4's context withdraw: (input + callbacks, context, requester).
pub type WithdrawFn = extern "C" fn(*mut void, c_int, c_int);
/// X4's UI message manager player setter: (manager, player).
pub type SetPlayerFn = extern "C" fn(*mut void, *mut void);
/// X4's undock context routine: (player, withdraw).
pub type UndockSetFn = extern "C" fn(*mut void, u8);
/// A device's "is active" (its vtable slot is_active): (device) -> byte.
type DeviceActiveFn = extern "C" fn(*mut void) -> u8;
/// X4's first-person state handler as the replay calls it: (id, active).
type StateHandlerFn = extern "C" fn(c_int, u8);

/// No handlers yet.
pub const NO_HANDLERS: HandlerPointers = [core::ptr::null(); 3];
/// No time lock yet.
pub const NO_LOCK: LockPointer = core::ptr::null_mut();

/// The state handler's place in the handler table.
pub const STATE_HANDLER: usize = 0;
/// The range handler's place (mouse look's walking handler).
pub const RANGE_HANDLER: usize = 1;
/// The action handler's place (FP_RUN).
pub const ACTION_HANDLER: usize = 2;
/// Every place of the handler table.
pub const HANDLERS: [usize; 3] = [STATE_HANDLER, RANGE_HANDLER, ACTION_HANDLER];

/// world_identity's class of no key (compared as WORLD_KEY_NONE).
pub const WORLD_NONE: c_uint = 2;

/// The bank's size under C's name for the constants' compare (PFOOT_BANK_SIZE).
const BANK_SIZE: u32 = data::walking_bank::proposed::SIZE;

/// Handler `i` of the table (0 state, 1 range, 2 action).
pub fn handler(i: usize) -> Address {
    Address::new(STATE.handler_pointers.get()[i] as usize)
}

/// The three handlers from the image (pfoot_use_image).
pub fn set_handlers_from_image() {
    let state = &first_person_controller::proposed::function::INPUT_STATE;
    let range = first_person_controller::proposed::pin::INPUT_RANGE.rva;
    let action = first_person_controller::proposed::pin::INPUT_ACTION.rva;
    STATE.handler_pointers.set([
        x4::image::p(state.rva).cast_const().cast(),
        x4::image::p(range).cast_const().cast(),
        x4::image::p(action).cast_const().cast(),
    ]);
}

/// X4's FIRST_PERSON callback as the state holds it, called (C calls it unchecked).
pub fn context_original(context: c_int, active: u8) {
    let original = STATE.context_original.get().expect("pfoot_context_original");
    original(context, active);
}

/// X4's FIRST_PERSON callback's address (null unset).
pub fn context_original_address() -> Address {
    STATE.context_original.get().map_or(Address::new(0), |original| Address::new(original as usize))
}

/// A replayed walking state call through the handler the replay passes.
pub fn call_state_handler(handler: Address, id: c_int, active: u8) {
    let call = handler.as_c_fn::<StateHandlerFn>().expect("walking state handler");
    call(id, active);
}

/// X4's time lock; None in fixtures without one.
pub fn time_lock() -> Option<X4Lock> {
    let lock = STATE.time_lock.get();
    (!lock.is_null()).then(|| X4Lock::at(Address::new(lock as usize)))
}

/// The time lock from the image.
pub fn set_time_lock(lock: Address) {
    STATE.time_lock.set(lock.as_c().cast());
}

/// X4's player, or the test's stand-in (pfoot_post_player).
pub fn post_player() -> Address {
    match STATE.post_player_test.get() {
        Some(test) => Address::new(test() as usize),
        None => native_player(),
    }
}

/// The test's answer in place of the docking controller read; None without a test.
pub fn ship_docks_test(ship: Address) -> Option<bool> {
    STATE.ship_docks_test.get().map(|test| test(ship.as_c().cast_const()) != 0)
}

/// X4's message manager setter on (manager, player).
pub fn call_set_player(set_player: SetPlayerFn, manager: Address, player: Address) {
    set_player(manager.as_c().cast(), player.as_c().cast());
}

/// X4's context withdraw on (target, context, requester).
pub fn call_withdraw(withdraw: WithdrawFn, target: Address, context: c_int, requester: c_int) {
    withdraw(target.as_c().cast(), context, requester);
}

/// X4's undock context routine on (player, withdraw).
pub fn call_undock_set(undock_set: UndockSetFn, player: Address, withdraw: u8) {
    undock_set(player.as_c().cast(), withdraw);
}

/// X4's first-person context refresh with `walks` as C's char.
pub fn call_refresh(refresh: super::types::RefreshFn, walks: c_char) {
    refresh(walks);
}

/// pilot_native's refresh of the flight contexts with `own` (called unchecked, as C).
pub fn native_refresh(own: bool) {
    refresh_contexts(c_char::from(own));
}

/// The device's "is active" through its vtable entry (a plain load of the entry, then the call), true nonzero.
pub fn device_is_active(vtable: Address, device: Address) -> bool {
    let entry = vtable.offset(input_device::proposed::slot::IS_ACTIVE.offset()).load_plain::<usize>();
    let call = Address::new(entry).as_c_fn::<DeviceActiveFn>().expect("input device is_active");
    call(device.as_c().cast()) != 0
}

/// C's hash_ok(X4P(rva), size, sha) on a pinned function.
pub fn pin_holds(function: &Function) -> bool {
    x4::mem::hash_ok_at(x4::image::p(function.rva), function.size, function.sha())
}

/// pfoot_sensitivity's C shape: 1 and `*value`, or 0 with `*value` untouched.
fn sensitivity_c(input: *mut u8, range: c_int, value: *mut f32) -> c_int {
    match sensitivities_read::sensitivity(Address::new(input as usize), range) {
        Some(found) => {
            x4::ffi::put(value, found);
            1
        }
        None => 0,
    }
}

/// pfoot_check's C shape: pilot_native's controller through its pointer, the answer as C's int.
fn check_c(
    tick: u64,
    controller: *mut u8,
    io: *mut *mut u8,
    ship_now: *mut u8,
    flight: c_uint,
    replayed: c_uint,
) -> c_int {
    let held = Word::<Address>::from_c(io.cast()).expect("pnat_controller_io");
    let answer = check_resolve::check(
        tick,
        Address::new(controller as usize),
        held,
        Address::new(ship_now as usize),
        flight,
        replayed,
    );
    match answer {
        Check::Seated => 0,
        Check::Walking => 1,
        Check::Failed => -1,
        Check::Adopt => 2,
    }
}

/// pfoot_input's C shape: X4's input object or NULL.
fn input_c() -> Address {
    super::input_object().unwrap_or(Address::new(0))
}

/// pfoot_ship_docks's C shape: a test's answer as it gives it, else the controller read's 1 or 0.
fn ship_docks_c(ship: *const u8) -> c_int {
    match STATE.ship_docks_test.get() {
        Some(test) => test(ship),
        None => flag(posts_resolve::ship_docks(Address::new(ship as usize))),
    }
}

/// pfoot_diag's C shape over the caller's buffer.
fn diag_c(out: *mut c_char, capacity: usize) -> c_int {
    rows_write::diag(x4::ffi::slice_mut(out.cast::<u8>(), capacity))
}

/// pfoot_status's C shape: a part continuing the stock row, its status_end.
fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::continue_c(out, capacity);
    status_write::status(&mut row)
}

/// pfoot_frame_text's C shape: one snprintf of the receipt part.
fn frame_text_c(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::begin_c(out, capacity);
    status_write::frame_text(&mut row, capacity)
}

x4::c_api! {
    module "players/on_foot/pilot_foot" prefix x4pfoot;
    state {
        pfoot_armed: c_int = STATE.armed;
        pfoot_failed: c_int = STATE.failed;
        pfoot_installed: c_int = STATE.installed;
        pfoot_restored: c_int = STATE.restored;
        pfoot_pins_checked: c_int = STATE.pins_checked;
        pfoot_on: c_int = STATE.on;
        pfoot_local_fp: c_int = STATE.local_fp;
        pfoot_state: c_uint = STATE.state;
        pfoot_leave_tick: u64 = STATE.leave_tick;
        pfoot_transition_tick: u64 = STATE.transition_tick;
        pfoot_stage: CText = STATE.stage;
        pfoot_why: CText = STATE.why;
        pfoot_context_original: Option<extern "C" fn(c_int, u8)> = STATE.context_original;
        pfoot_handler_ptrs: [*const void; 3] = STATE.handler_pointers;
        pfoot_edges_local: Volatile<i64> = STATE.edges_local;
        pfoot_edges_recorded: Volatile<i64> = STATE.edges_recorded;
        pfoot_edges_replayed: Volatile<i64> = STATE.edges_replayed;
        pfoot_split_local: Volatile<i64> = STATE.split_local;
        pfoot_split_recorded: Volatile<i64> = STATE.split_recorded;
        pfoot_split_replayed: Volatile<i64> = STATE.split_replayed;
        pfoot_getups_claimed: Volatile<i64> = STATE.getups_claimed;
        pfoot_getups_replayed: Volatile<i64> = STATE.getups_replayed;
        pfoot_walk_passes: Volatile<i64> = STATE.walk_passes;
        pfoot_adopted: Volatile<i64> = STATE.adopted;
        pfoot_kept_seated: Volatile<i64> = STATE.kept_seated;
        pfoot_look_site: Address = STATE.look_site;
        pfoot_look_patched: c_int = STATE.look_patched;
        pfoot_look_held: Volatile<i64> = STATE.look_held;
        pfoot_look_scripted: c_int = STATE.look_scripted;
        pfoot_refused_pick: Volatile<i64> = STATE.refused_pick;
        pfoot_aim_off_seat: Volatile<i64> = STATE.aim_off_seat;
        pfoot_frame_hash: u64 = STATE.frame_hash;
        pfoot_frame_flag: u8 = STATE.frame_flag;
        pfoot_time_lock: *mut CRITICAL_SECTION = STATE.time_lock;
        pfoot_clock_calls: Volatile<i64> = STATE.clock_calls;
        pfoot_posts: Volatile<i64> = STATE.posts;
        pfoot_post_leaves: Volatile<i64> = STATE.post_leaves;
        pfoot_chair_leaves: Volatile<i64> = STATE.chair_leaves;
        pfoot_post_player_test: Option<extern "C" fn() -> *const u8> = STATE.post_player_test;
        pfoot_posts_other: Volatile<i64> = STATE.posts_other;
        pfoot_docks: Volatile<i64> = STATE.docks;
        pfoot_ship_docks_test: Option<extern "C" fn(*const u8) -> c_int> = STATE.ship_docks_test;
        pfoot_docked_starts: Volatile<i64> = STATE.docked_starts;
        pfoot_walking_starts: Volatile<i64> = STATE.walking_starts;
        pfoot_put_outs: Volatile<i64> = STATE.put_outs;
        pfoot_moved_outs: Volatile<i64> = STATE.moved_outs;
        pfoot_script_seat: c_int = STATE.script_seat;
        pfoot_fp_refresh: Option<extern "C" fn(c_char)> = STATE.fp_refresh;
        pfoot_k1_held: c_int = STATE.k1_held;
        pfoot_lua_menus: c_int = STATE.lua_menus;
        pfoot_lua_menus_tick: u64 = STATE.lua_menus_tick;
        pfoot_stale_run: c_uint = STATE.stale_run;
        pfoot_stale_on: c_int = STATE.stale_on;
        pfoot_stale_left: c_uint = STATE.stale_left;
        pfoot_seat_kind: c_int = STATE.seat_kind;
        pfoot_seat_in: c_int = STATE.seat_in;
        pfoot_unstuck_due: c_int = STATE.unstuck_due;
        pfoot_load_enabled: c_int = STATE.load_enabled;
        pfoot_stale_episodes: Volatile<i64> = STATE.stale_episodes;
        pfoot_stale_passes: Volatile<i64> = STATE.stale_passes;
        pfoot_stale_kept: Volatile<i64> = STATE.stale_kept;
        pfoot_seat_bare: Volatile<i64> = STATE.seat_bare;
        pfoot_unstuck_calls: Volatile<i64> = STATE.unstuck_calls;
        pfoot_k1_ignored: Volatile<i64> = STATE.k1_ignored;
        pfoot_k1_fixed: Volatile<i64> = STATE.k1_fixed;
        pfoot_k1_enabled: Volatile<i64> = STATE.k1_enabled;
        pfoot_k1_turned: Volatile<i64> = STATE.k1_turned;
        pfoot_k1_unlocked: Volatile<i64> = STATE.k1_unlocked;
        pfoot_k1_unseated: Volatile<i64> = STATE.k1_unseated;
        pfoot_fp_ui: [Option<extern "C" fn()>; 2] = STATE.fp_ui;
        pfoot_getup_request: Option<extern "C" fn()> = STATE.getup_request;
        pfoot_context_withdraw: Option<extern "C" fn(*mut void, c_int, c_int)> = STATE.context_withdraw;
        pfoot_k1_getup_asked: Volatile<i64> = STATE.k1_getup_asked;
        pfoot_k1_getup_withdrawn: Volatile<i64> = STATE.k1_getup_withdrawn;
        pfoot_k1_getup_unreadable: Volatile<i64> = STATE.k1_getup_unreadable;
        pfoot_ui_set_player: Option<extern "C" fn(*mut void, *mut void)> = STATE.ui_set_player;
        pfoot_k1_manager_fixed: Volatile<i64> = STATE.k1_manager_fixed;
        pfoot_k1_manager_faults: Volatile<i64> = STATE.k1_manager_faults;
        pfoot_undock_set: Option<extern "C" fn(*mut void, u8)> = STATE.undock_set;
        pfoot_k1_undock_changed: Volatile<i64> = STATE.k1_undock_changed;
        pfoot_k1_undock_faults: Volatile<i64> = STATE.k1_undock_faults;
        pfoot_k1_undock_stale: Volatile<i64> = STATE.k1_undock_stale;
        pfoot_k1_ui_fixed: Volatile<i64> = STATE.k1_ui_fixed;
        pfoot_k1_ui_faults: Volatile<i64> = STATE.k1_ui_faults;
        pfoot_entries: c_uint = STATE.entries;
        pfoot_entries_late: Volatile<i64> = STATE.entries_late;
    }
    functions {
        fn pfoot_id(kind: c_uint, id: c_int) -> c_uint = ids_resolve::id(kind, id).value();
        fn pfoot_split_now() -> c_int = flag(ids_resolve::split_now());
        fn pfoot_handler_ok(kind: c_uint, id: c_int, handler: *const void) -> c_int = flag(ids_resolve::handler_ok(kind, id, Address::new(handler as usize)));
        fn pfoot_replay_skips(kind: c_uint, id: c_int, handler: *const void) -> c_int = flag(ids_resolve::replay_skips(kind, id, Address::new(handler as usize)));
        fn pfoot_replay_clock(kind: c_uint, handler: *const void) -> c_int = flag(clock_apply::replay_clock(kind, Address::new(handler as usize)));
        fn pfoot_replay_state(handler: *mut void, id: c_int, active: u8) = clock_apply::replay_state(Address::new(handler as usize), id, active);
        fn pfoot_walking() -> c_int = flag(posts_resolve::walking());
        fn pfoot_seated_off_controls() -> c_int = flag(posts_resolve::seated_off_controls());
        fn pfoot_in_chair() -> c_int = flag(posts_resolve::in_chair());
        fn pfoot_sits() -> c_int = flag(posts_resolve::sits());
        fn pfoot_stands() -> c_int = flag(posts_resolve::stands());
        fn pfoot_post_start(tick: u64, controller: *const u8, ship: *const u8) -> c_int = flag(starts_latch::post_start(tick, Address::new(controller as usize), Address::new(ship as usize)));
        fn pfoot_ship_docks(ship: *const u8) -> c_int = ship_docks_c(ship);
        fn pfoot_ship_undocks(ship: *const u8) -> c_int = flag(posts_resolve::ship_undocks(Address::new(ship as usize)));
        fn pfoot_docked_start(tick: u64, controller: *const u8, ship: *const u8) -> c_int = flag(starts_latch::docked_start(tick, Address::new(controller as usize), Address::new(ship as usize)));
        fn pfoot_walking_start(tick: u64, controller: *const u8, ship: *const u8) -> c_int = flag(starts_latch::walking_start(tick, Address::new(controller as usize), Address::new(ship as usize)));
        fn pfoot_bank_hash() -> u64 = bank_compute::bank_hash();
        fn pfoot_frame() = bank_compute::frame();
        fn pfoot_frame_text(out: *mut c_char, capacity: usize) -> c_int = frame_text_c(out, capacity);
        fn pfoot_input() -> Address = input_c();
        #[hook] fn pfoot_context(context: c_int, active: u8) = context_apply::context(context, active);
        fn pfoot_context_replay(active: u8, tick: u64) = context_apply::context_replay(active, tick);
        fn pfoot_note_replay(kind: c_uint, id: c_uint, tick: u64) = context_apply::note_replay(kind, id, tick);
        fn pfoot_own_seated() -> c_int = flag(spaces_resolve::own_seated());
        fn pfoot_refresh_answer(canonical: c_char) -> c_char = spaces_resolve::refresh_answer(canonical);
        fn pfoot_canon_lock() -> c_int = flag(spaces_resolve::canon_lock());
        fn pfoot_space_foreign(active: u8) -> c_int = flag(spaces_resolve::space_foreign(active != 0));
        fn pfoot_context_held(context: c_uint, requester: c_uint) -> c_int = requests_read::context_held(context, requester);
        fn pfoot_k1_manager() = keys_apply::manager();
        fn pfoot_k1_getup() = keys_apply::getup();
        fn pfoot_k1_undock() = keys_apply::undock();
        fn pfoot_k1_ui() = keys_apply::ui();
        fn pfoot_k1_reconcile() = reconcile_apply::reconcile();
        fn pfoot_uninstall() = entries_install::uninstall();
        fn pfoot_look_device() -> c_int = flag(look_resolve::look_device());
        fn pfoot_look_record() -> c_int = flag(look_resolve::look_record());
        fn pfoot_look_word(word: u64) -> u64 = look_swap::look_word(word);
        fn pfoot_look_install() -> c_int = flag(look_swap::install());
        fn pfoot_look_uninstall() -> c_int = flag(look_swap::uninstall());
        fn pfoot_look_intact() -> c_int = flag(look_swap::intact());
        fn pfoot_check(tick: u64, controller: *mut u8, pnat_controller_io: *mut *mut u8, pnat_ship_now: *mut u8, flight: c_uint, replayed_flight: c_uint) -> c_int = check_c(tick, controller, pnat_controller_io, pnat_ship_now, flight, replayed_flight);
        fn pfoot_void_leave(tick: u64) = check_resolve::void_leave(tick);
        fn pfoot_flight_grace(tick: u64) -> c_int = flag(check_resolve::flight_grace(tick));
        fn pfoot_pins() -> c_int = flag(pins_verify::pins());
        fn pfoot_own_walking() -> c_int = spaces_resolve::own_walking();
        fn pfoot_walk_controls() -> c_int = flag(spaces_resolve::walk_controls());
        fn pfoot_reset_state() -> c_int = { foot_arm::reset_state(); 1 };
        fn pfoot_arm_using() -> c_int = flag(foot_arm::arm_using());
        fn pfoot_pass() -> c_int = flag(pass_apply::pass());
        fn pfoot_sensitivity(input: *mut u8, range: c_int, value: *mut f32) -> c_int = sensitivity_c(input, range, value);
        fn pfoot_diag(out: *mut c_char, cap: usize) -> c_int = diag_c(out, cap);
        fn pfoot_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
    }
    lua {
        lua_pilot_foot = lua_export::pilot_foot;
    }
    imports {
        fn image_base() -> Address = "pnat_base";
        fn is_steam() -> c_int = "x4_builds[x4_build].steam != 0";
        fn time_now(out: &mut f64) -> c_int = "pnat_fn.time && pnat_fn.time(out)";
        fn async_fail(why: CText) = "pnat_async_fail(why)";
        fn arm_refuse(why: CText) -> c_int = "pstk_arm_refuse(why)";
        fn arm_why() -> CText = "pstk_arm_why";
        fn arm_why_pins(rva: c_uint) = "(void)snprintf(pstk_arm_why, sizeof(pstk_arm_why), \"pins_foot:%x\", rva)";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn pin_failed_rva() -> c_uint = "pin_failed_rva";
        fn uics_hooks_wanted() -> c_int = "uics_hooks_wanted()";
        fn is_live() -> c_int = "pnat_is_live()";
        fn capturing() -> c_int = "pstk_capturing";
        fn capture_slot() -> c_uint = "pstk_capture_slot";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn local_active() -> c_int = "pstk_local_active";
        fn focused() -> c_int = "pstk_focused()";
        fn record_event(kind: c_uint, id: c_uint, value: u32) -> c_int = "pstk_record_event(kind, id, value)";
        fn native_controller() -> Address = "pnat_controller";
        fn native_player() -> Address = "(unsigned char *)pnat_player()";
        fn native_stock() -> c_int = "pnat_armed && pnat_mode == PNAT_MODE_STOCK";
        fn canonical_has_controller() -> c_int = "pnat_fn.controller && pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY)) != NULL";
        fn canonical_holds_ours() -> c_int = "pnat_fn.controller && pnat_fn.controller(X4B(pnat_base, PNAT_CONTROLLER_KEY)) == (void *)pnat_controller";
        fn refresh_contexts(own: c_char) = "pnat_fn.refresh(own)";
        fn vector_find(input: Address, value: Address) -> c_uint = "pnat_vector_find(input, value, NULL)";
        fn swap8(slot: Address, expected: Address, value: Address) -> c_int = "pnat_swap8(slot, expected, value, 0)";
        fn slot_count() -> c_uint = "pilot_slot_count";
        fn pilot_resolved(j: c_uint) -> c_uint = "pilot_slots[j - 1].resolved";
        fn pilot_object(j: c_uint) -> Address = "pilot_slots[j - 1].object";
        fn pilot_dead(j: c_uint) -> c_uint = "pilot_slots[j - 1].dead";
        fn shipless_first() -> c_int = "pilot_slots[0].saved == 0x7f4c415445000001ull && !pilot_slots[0].object";
        fn slot_controller(k: c_uint) -> Address = "(unsigned char *)vpl_slot_controller(k)";
        fn slot_seated(k: c_uint) -> c_int = "vpl_slot_seated(k)";
        fn slot_player(k: c_uint) -> Address = "(unsigned char *)vpl_slot_player(k)";
        fn slots_armed() -> c_int = "pfslot_armed";
        fn own_walking() -> c_int = "pfslot_own_walking()";
        fn canon_seated() -> c_int = "pfslot_canon_seated()";
        fn own_choices(slot: c_uint) -> c_int = "cvo_own_choices(slot)";
        fn own_speaking(slot: c_uint) -> c_int = "cvo_own_speaking(slot)";
        fn other_speaking(slot: c_uint) -> c_int = "cvo_other_speaking(slot)";
        fn plan_canon() = "pres_plan_canon()";
        fn adopt_ok(tick: u64, ship: Address) -> c_int = "pveh_adopt_ok(tick, ship)";
        fn thrown(ship: Address) -> c_int = "pveh_thrown(ship)";
        fn ship_around(player: Address) -> Address = "pveh_ship_around(player)";
        fn ship_inside(ship: Address) -> c_int = "pveh_ship_inside(ship)";
        fn adopt_docked(ship: Address) -> c_int = "pveh_adopt_docked(ship)";
        fn claim() -> c_int = "pfoot_claim()";
        fn guard_armed() -> c_int = "uiguard_armed_now()";
        fn claim_ready() -> c_int = "pfoot_claim_ready()";
        fn stale_reset() = "(void)(pfoot_stale_row_count = 0)";
        fn stale_note(opening: c_int, was: c_uint, left: c_uint, seat: c_int, talk: c_int, requested: c_uint, due: c_int) =
            "pfoot_stale_note(opening, was, left, seat, talk, requested, due)";
        fn issued() -> u64 = "stats.issued";
        fn ui_thread() -> c_uint = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn world_key(id: u64, class: &mut c_uint) -> u64 = "world_identity_key(id, class)";
        fn context_hook() -> Address = "(unsigned char *)(void *)pfoot_context";
    }
    constants {
        PILOT_SLOTS = LAST_SLOT;
        PSTK_ACTION = kind::ACTION;
        PSTK_STATE = kind::STATE;
        PSTK_RANGE = kind::RANGE;
        PSTK_SPACE = kind::SPACE;
        WORLD_KEY_NONE = WORLD_NONE;
        PFOOT_SEATED = FootState::SEATED.0;
        PFOOT_LEAVING = FootState::LEAVING.0;
        PFOOT_WALKING = FootState::WALKING.0;
        PFOOT_DOCKED = FootState::DOCKED.0;
        PFOOT_POST = FootState::POST.0;
        PFOOT_NONE = ReplayId::NONE.0;
        PFOOT_WALK_ID = ReplayId::WALK.0;
        PFOOT_SPLIT_ID = ReplayId::SPLIT.0;
        PFOOT_REFUSE_ID = ReplayId::REFUSE.0;
        PFOOT_GRACE = GRACE_TICKS;
        PFOOT_LEAVE_TICKS = LEAVE_TICKS;
        PFOOT_POST_DEPTH = POST_DEPTH;
        PFOOT_CONTEXT_WALK = CONTEXT_WALK;
        PFOOT_DOMAIN = HASH_DOMAIN;
        PFOOT_CONTEXT = data::input::proposed::CONTEXT_FIRST_PERSON;
        PFOOT_CONTEXT_RVA = first_person_controller::proposed::function::INPUT_CONTEXT_CHANGED.rva;
        PFOOT_STATE_HANDLER = first_person_controller::proposed::function::INPUT_STATE.rva;
        PFOOT_RANGE_HANDLER = first_person_controller::proposed::pin::INPUT_RANGE.rva;
        PFOOT_ACTION_HANDLER = first_person_controller::proposed::pin::INPUT_ACTION.rva;
        PFOOT_GET_UP = data::input::proposed::ACTION_GET_UP;
        PFOOT_PICK_CLICK = data::input::proposed::STATE_FP_INTERACTION_MENU_MOUSECLICK;
        PFOOT_BANK = data::walking_bank::global::INSTANCE.rva;
        PFOOT_BANK_SIZE = BANK_SIZE;
        PFOOT_COUNTER = data::walking_bank::global::SEAT_COUNT.rva;
        PFOOT_FP_REQUESTED = data::walking_bank::global::CONTEXTS_REQUESTED.rva;
        PFOOT_INPUT_FLAG = data::input::proposed::FIRST_PERSON_CONTEXT;
        PFOOT_PLAYER_FLAG = data::player::proposed::FIRST_PERSON_CONTROLS;
        PFOOT_FP_REFRESH_RVA = first_person_controller::proposed::function::REFRESH_INPUT_CONTEXTS.rva;
        PFOOT_CONTROLS_ENABLED = data::player_controller::global::INPUT_CONTROLS_STARTED.rva;
        PFOOT_POSITION = data::player::CONTROL_POSITION;
        PFOOT_PILOT_POSITION = data::player::global::CONTROL_POSITION_PILOT.rva;
        PFOOT_POSITION_NONE = data::player::global::CONTROL_POSITION_NONE.rva;
        PFOOT_DOCK_VTABLE = data::dock_movement_controller::global::VTABLE.rva;
        PFOOT_UNDOCK_VTABLE = data::undock_movement_controller::global::VTABLE.rva;
        PFOOT_TIME_LOCK = data::timer_base::global::LOCK.rva;
        PFOOT_REAL_TIME = data::timer::global::REAL_TIME.rva;
        PFOOT_EJECT_LOCK = data::player::EJECT_LOCK;
        PFOOT_FP_UI_ON = data::player::proposed::function::FIRST_PERSON_UI_ON.rva;
        PFOOT_FP_UI_ON_SIZE = data::player::proposed::function::FIRST_PERSON_UI_ON.size;
        PFOOT_FP_UI_OFF = data::player::proposed::function::FIRST_PERSON_UI_OFF.rva;
        PFOOT_FP_UI_OFF_SIZE = data::player::proposed::function::FIRST_PERSON_UI_OFF.size;
        PFOOT_UI_ROOT = data::game_client::global::INSTANCE.rva;
        PFOOT_UI_HOLDER = data::game_client::UI_CONTROLLER_CELL;
        PFOOT_UI_FP_FLAG = data::ui_controller::proposed::FIRST_PERSON;
        PFOOT_GETUP_CONTEXT = data::input::proposed::CONTEXT_GET_UP;
        PFOOT_GETUP_REQUEST = data::player::proposed::function::REQUEST_GET_UP_CONTEXT.rva;
        PFOOT_GETUP_REQUEST_SIZE = data::player::proposed::function::REQUEST_GET_UP_CONTEXT.size;
        PFOOT_CONTEXT_WITHDRAW = data::input::proposed::function::WITHDRAW_CONTEXT.rva;
        PFOOT_CONTEXT_WITHDRAW_SIZE = data::input::proposed::function::WITHDRAW_CONTEXT.size;
        PFOOT_CONTEXT_SET = data::input::proposed::CONTEXT_REQUESTS;
        PFOOT_CONTEXT_VALUE = data::input_context_node::proposed::REQUEST_VALUE;
        PFOOT_UI_MANAGER = data::ui_controller::proposed::MESSAGE_MANAGER;
        PFOOT_UI_MANAGER_PLAYER = data::message_manager::proposed::PLAYER;
        PFOOT_UI_SET_PLAYER = data::message_manager::proposed::function::UI_MESSAGE_MANAGER_SET_PLAYER.rva;
        PFOOT_UI_SET_PLAYER_SIZE = data::message_manager::proposed::function::UI_MESSAGE_MANAGER_SET_PLAYER.size;
        PFOOT_UNDOCK_FLAG = data::player::global::UNDOCK_CONTEXT_REQUESTED.rva;
        PFOOT_UNDOCK_CONTEXT = data::input::proposed::CONTEXT_UNDOCK_ACTION;
        PFOOT_UNDOCK_SET = data::player::proposed::function::UPDATE_UNDOCK_CONTEXT.rva;
        PFOOT_UNDOCK_SET_SIZE = data::player::proposed::function::UPDATE_UNDOCK_CONTEXT.size;
        PFOOT_FPC_VTABLE = first_person_controller::global::VTABLE.rva;
        PFOOT_LOOK_SITE = first_person_controller::site::LOOK_DEVICE_TESTS.rva;
        PFOOT_LOOK_ORIGINAL_900 = LOOK_ORIGINAL_900;
        PFOOT_LOOK_PATCHED_900 = LOOK_PATCHED_900;
    }
    c_includes {
        "players/on_foot/pilot_foot/forward.h";
    }
}
