//! What the C unit sees of the conversation owner while C code still reads it (tools/dev/rust_shell.py): the
//! state under its C names, the four dispatch wrappers X4's event vtables point at, the functions its neighbours
//! and tests call; and what it asks of C: the session's figures, missions per player's scope and generation, the
//! kept C parts (the events' slots and pins, the owner's screen with the menu hook, the hot join's text) and the
//! cancel (conversation_cancel).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::*;
use x4::{Address, CText};

use super::state::STATE;
use super::types::{ANSWER_GRACE, ENDED, EVENTS, FINISHED, GRACE, IDLE, MD_PENDING};
use super::{
    events_dispatch, lua_export, owner_arm, owner_take, slots_install, starts_queue, status_write,
    waiting_talks, x4_needs,
};

/// The player slots (pilot_slots' PILOT_SLOTS).
pub fn player_slots() -> u32 {
    pilot_slots()
}

/// The pointer `at` (the image, or a test's copy) as an address.
fn at_address(at: *const u8) -> Address {
    Address::new(at as usize)
}

/// Event `i`'s dispatch slot's word at `at` (C's `*cvo_slot(at, i)`).
pub fn slot_word(at: Address, i: usize) -> Address {
    slot_word_c(at, i as c_uint)
}

/// Event `i`'s slot at `at` from `expected` to `value` (kept C: cvo_swap); true when it held `expected`.
pub fn slot_swap(at: Address, i: usize, expected: Address, value: Address) -> bool {
    slot_swap_c(at, i as c_uint, expected, value) != 0
}

/// Event `i`'s wrapper as X4 calls it (the kept C table cvo_wrappers).
pub fn wrapper(i: usize) -> Address {
    wrapper_c(i as c_uint)
}

/// A vtable entry from `expected` to `value` (kept C: cvo_slot_swap); true when it held `expected`.
pub fn entry_swap(entry: Address, expected: Address, value: Address) -> bool {
    entry_swap_c(entry, expected, value) != 0
}

/// Who waits in the manager's line into `line`, a `cvo_line`; false for a line we do not believe (cvo_line_read).
pub fn line_read(line: *mut c_void, manager: Address) -> bool {
    line_read_c(manager, line) != 0
}

/// The hot join's text into `out`; its length, 0 when it does not fit (kept C: cvo_join_state).
pub fn join_state(out: &mut [u8]) -> c_int {
    join_state_c(out.as_mut_ptr(), out.len())
}

/// The hot join's text restored (kept C: cvo_join_restore).
pub fn join_restore(text: &[u8]) -> bool {
    join_restore_c(text.as_ptr(), text.len()) != 0
}

x4::c_api! {
    module "presentation/ui/replay/conversation_owner" prefix x4cvo;
    state {
        cvo_armed: c_int = STATE.armed;
        cvo_installed: c_int = STATE.installed;
        cvo_owner: c_uint = STATE.owner;
        cvo_event_slot: c_uint = STATE.event_slot;
        cvo_owner_tick: u64 = STATE.owner_tick;
        cvo_owner_grace: c_uint = STATE.owner_grace;
        cvo_click_slot: c_uint = STATE.click;
        cvo_click_tick: u64 = STATE.click_tick;
        cvo_alone_slot: c_uint = STATE.next_alone;
        cvo_talk_alone: c_int = STATE.alone;
        cvo_again: Volatile<i64> = STATE.again;
        cvo_md_taken: Volatile<i64> = STATE.md_taken;
        cvo_md_queued: Volatile<i64> = STATE.md_queued;
        cvo_md_pending: c_uint = STATE.pending;
        cvo_md_pending_tick: u64 = STATE.pending_tick;
        cvo_waits_on: c_int = STATE.waits_on;
        cvo_waits_count: c_uint = STATE.waits_count;
        cvo_waits_queued: Volatile<i64> = STATE.waits_queued;
        cvo_waits_begun: Volatile<i64> = STATE.waits_begun;
        cvo_waits_late: Volatile<i64> = STATE.waits_late;
        cvo_waits_mended: Volatile<i64> = STATE.waits_mended;
        cvo_waits_first: Volatile<i64> = STATE.waits_first;
        cvo_waits_lost: Volatile<i64> = STATE.waits_lost;
        cvo_waits_held: Volatile<i64> = STATE.waits_held;
        cvo_waits_handed: Volatile<i64> = STATE.waits_handed;
        cvo_waits_followed: Volatile<i64> = STATE.waits_followed;
        cvo_start_installed: c_int = STATE.start_installed;
        cvo_start_original: Option<extern "C" fn(Opaque, Opaque, Opaque) -> u64> = STATE.start_original;
        cvo_manager: Option<extern "C" fn() -> Address> = STATE.manager;
        cvo_owner_left_idle: c_int = STATE.owner_left_idle;
        cvo_ends_on: c_int = STATE.ends_on;
        cvo_ended: c_uint = STATE.ended;
        cvo_ended_tick: u64 = STATE.ended_tick;
        cvo_ended_dispatches: Volatile<i64> = STATE.ended_dispatches;
        cvo_original: [Option<extern "C" fn(Opaque, Opaque, Opaque, f64) -> u64>; 4] = STATE.original;
        cvo_state: Option<extern "C" fn(&mut c_int, &mut c_int) -> c_int> = STATE.state_reader;
        cvo_taken: Volatile<i64> = STATE.taken;
        cvo_busy: Volatile<i64> = STATE.busy;
        cvo_released: Volatile<i64> = STATE.released;
        cvo_expired: Volatile<i64> = STATE.expired;
        cvo_dispatches: Volatile<i64> = STATE.dispatches;
        cvo_scoped: Volatile<i64> = STATE.scoped;
        cvo_inside: Volatile<i64> = STATE.inside;
        cvo_unscoped: Volatile<i64> = STATE.unscoped;
        cvo_leave_failed: Volatile<i64> = STATE.leave_failed;
        cvo_refused: Volatile<i64> = STATE.refused;
        cvo_why: CText = STATE.why;
        cvo_dialog_original: Option<extern "C" fn(Opaque, Opaque, f64)> = STATE.dialog_original;
        cvo_menu_original: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque) -> u64> = STATE.menu_original;
        cvo_dialog_installed: c_int = STATE.dialog_installed;
        cvo_menu_installed: c_int = STATE.menu_installed;
        cvo_menu_vtable_rva: usize = STATE.menu_vtable_rva;
        cvo_dialogs_shown: Volatile<i64> = STATE.dialogs_shown;
        cvo_dialogs_hidden: Volatile<i64> = STATE.dialogs_hidden;
        cvo_menus_shown: Volatile<i64> = STATE.menus_shown;
        cvo_menus_hidden: Volatile<i64> = STATE.menus_hidden;
    }
    functions {
        fn cvo_frame(tick: u64) -> c_uint = owner_take::frame(tick);
        fn cvo_take_for(slot: c_uint, tick: u64, grace: c_uint) -> c_int = flag(owner_take::take_for(slot, tick, grace));
        fn cvo_take(slot: c_uint, tick: u64) -> c_int = flag(owner_take::take_for(slot, tick, GRACE));
        fn cvo_free() -> c_int = flag(owner_take::free());
        fn cvo_clicked_since(tick: u64) -> c_uint = owner_take::clicked_since(tick);
        fn cvo_click(slot: c_uint, tick: u64) -> c_int = flag(owner_take::click(slot, tick));
        fn cvo_next_alone(slot: c_uint) = owner_take::next_alone(slot);
        fn cvo_alone(slot: c_uint) -> c_int = flag(owner_take::alone(slot));
        fn cvo_clicks_reset() = owner_take::clicks_reset();
        fn cvo_owner_now() -> c_uint = owner_take::owner_now();
        fn cvo_own_choices(slot: c_uint) -> c_int = flag(owner_take::own_choices(slot));
        fn cvo_own_speaking(slot: c_uint) -> c_int = flag(owner_take::own_speaking(slot));
        fn cvo_other_speaking(slot: c_uint) -> c_int = flag(owner_take::other_speaking(slot));
        fn cvo_blocks_stand(slot: c_uint) -> c_int = flag(owner_take::blocks_stand(slot));
        fn cvo_event_slot_now() -> c_uint = events_dispatch::event_slot();
        fn cvo_mode_slot() -> c_uint = owner_take::mode_slot();
        fn cvo_waits_other() -> c_uint = waiting_talks::other();
        fn cvo_end_scope(k: c_uint, scope: c_uint, ui: c_int) -> c_int =
            owner_take::end_scope(k, scope, ui != 0, player_slots());
        fn cvo_look_guard() = owner_take::look_guard();
        fn cvo_turn_owner(k: c_uint, entered: c_int, scope: c_uint) -> c_uint =
            owner_take::turn_owner(k, entered != 0, scope);
        fn cvo_may(slot: c_uint) -> c_int = flag(owner_take::may(slot));
        fn cvo_foreign() -> c_int = flag(owner_take::foreign());
        fn cvo_start_told() = starts_queue::told();
        fn cvo_start_queued(slot: c_uint) = starts_queue::queued(slot);
        #[hook] fn cvo_start_execute(action: *mut c_void, state: *mut c_void, frame: *mut c_void) -> u64 = starts_queue::execute(Opaque::of_value(action as usize), Opaque::of_value(state as usize), Opaque::of_value(frame as usize));
        fn cvo_start_install_at(at: *mut u8) -> c_int = flag(starts_queue::install(at_address(at)));
        fn cvo_start_intact_at(at: *const u8) -> c_int = flag(starts_queue::intact(at_address(at)));
        fn cvo_start_restore_at(at: *mut u8) = starts_queue::restore(at_address(at));
        fn cvo_intact_at(at: *const u8) -> c_int = flag(slots_install::intact_at(at_address(at)));
        fn cvo_restore_at(at: *mut u8) = slots_install::restore_at(at_address(at));
        fn cvo_install_at(at: *mut u8) -> c_int = flag(slots_install::install_at(at_address(at)));
        fn cvo_restore() = owner_arm::restore();
        fn cvo_arm() -> c_int = flag(owner_arm::arm());
        fn cvo_check() -> c_int = flag(owner_arm::check());
        fn cvo_ends_arm() -> c_int = flag(owner_arm::ends_arm());
        fn cvo_status(out: *mut c_char, cap: usize) -> c_int = row(out, cap, status_write::status);
        #[hook] fn cvo_dispatch_0(e: *mut c_void, l: *mut c_void, s: *mut c_void, t: f64) -> u64 = events_dispatch::dispatch(0, Opaque::of_value(e as usize), Opaque::of_value(l as usize), Opaque::of_value(s as usize), t);
        #[hook] fn cvo_dispatch_1(e: *mut c_void, l: *mut c_void, s: *mut c_void, t: f64) -> u64 = events_dispatch::dispatch(1, Opaque::of_value(e as usize), Opaque::of_value(l as usize), Opaque::of_value(s as usize), t);
        #[hook] fn cvo_dispatch_2(e: *mut c_void, l: *mut c_void, s: *mut c_void, t: f64) -> u64 = events_dispatch::dispatch(2, Opaque::of_value(e as usize), Opaque::of_value(l as usize), Opaque::of_value(s as usize), t);
        #[hook] fn cvo_dispatch_3(e: *mut c_void, l: *mut c_void, s: *mut c_void, t: f64) -> u64 = events_dispatch::dispatch(3, Opaque::of_value(e as usize), Opaque::of_value(l as usize), Opaque::of_value(s as usize), t);
    }
    lua {
        lua_conversation_owner = lua_export::conversation_owner;
        lua_conversation_ends = lua_export::conversation_ends;
        lua_conversation_owner_frame = lua_export::conversation_owner_frame;
        lua_conversation_owner_take = lua_export::conversation_owner_take;
        lua_conversation_owner_may = lua_export::conversation_owner_may;
        lua_conversation_skipline = lua_export::conversation_skipline;
        lua_conversation_owner_status = lua_export::conversation_owner_status;
        lua_conversation_owner_state = lua_export::conversation_owner_state;
        lua_conversation_owner_restore = lua_export::conversation_owner_restore;
    }
    imports {
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn pilot_slots() -> c_uint = "PILOT_SLOTS";
        fn show_slot() -> c_uint = "mpp_show_slot()";
        fn issued() -> u64 = "stats.issued";
        fn own_slot() -> c_uint = "stats.slot";
        fn ui_thread() -> c_uint = "ui_thread";
        fn image_base() -> Address = "image";
        fn missions_armed_c() -> c_int = "mpp_armed";
        fn missions_generating_c() -> c_int = "mpp_generating != 0";
        fn missions_generate_c(k: c_uint) -> c_int = "mpp_generate(k)";
        fn missions_enter_c(k: c_uint) -> c_int = "mpp_call_enter(k)";
        fn missions_leave_c(k: c_uint) -> c_int = "mpp_call_leave(k)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn conversation_family_c() -> c_int = "(uirep_families & UIREP_FAMILY_CONVERSATION) != 0";
        fn manager_state_reader() -> Option<extern "C" fn(&mut c_int, &mut c_int) -> c_int> = "uimis_conv_state";
        fn talk_local() -> c_int = "cvo_talk_local()";
        fn conv_state(state: &mut c_int, current: &mut c_int) -> c_int = "uimis_conv_state(state, current)";
        fn stand_install_c() -> c_int = "cvo_stand_install_at(image)";
        fn stand_restore() = "cvo_stand_restore_at(image)";
        fn stand_intact_c() -> c_int = "cvo_stand_intact_at(image)";
        fn pins_hold_c() -> c_int = "cvo_pins(image, (uintptr_t)image)";
        fn screen_pins_hold_c() -> c_int = "cvo_screen_pins(image, (uintptr_t)image)";
        fn slot_word_c(at: Address, i: c_uint) -> Address = "(unsigned char *)*cvo_slot(at, i)";
        fn slot_swap_c(at: Address, i: c_uint, expected: Address, value: Address) -> c_int = "cvo_swap(at, i, expected, value)";
        fn wrapper_c(i: c_uint) -> Address = "(unsigned char *)(void *)cvo_wrappers[i]";
        fn manager_native() -> Address = "(unsigned char *)(void *)cvo_manager_native";
        fn queue_end(manager: Address) -> usize = "cvo_queue_end(manager)";
        fn line_read_c(manager: Address, line: *mut c_void) -> c_int = "cvo_line_read(manager, (cvo_line *)line)";
        fn start_entry(at: Address) -> Address = "(unsigned char *)cvo_start_slot(at)";
        fn start_word(at: Address) -> Address = "(unsigned char *)*cvo_start_slot(at)";
        fn start_told_c() = "cvo_start_told()";
        fn start_queued_c(slot: c_uint) = "cvo_start_queued(slot)";
        fn start_hook() -> Address = "(unsigned char *)(void *)cvo_start_execute";
        fn start_pins(at: Address) -> c_int = "cvo_start_pins(at, (uintptr_t)at)";
        fn dialog_entry() -> Address = "X4P(CVO_DIALOG_VTABLE) + 8u * CVO_DIALOG_SLOT";
        fn entry_word(entry: Address) -> Address = "(unsigned char *)*(void **)entry";
        fn entry_swap_c(entry: Address, expected: Address, value: Address) -> c_int = "cvo_slot_swap((void **)entry, expected, value)";
        fn dialog_hook() -> Address = "(unsigned char *)(void *)cvo_dialog_start";
        fn menu_hook() -> Address = "(unsigned char *)(void *)cvo_menu_open";
        fn menu_slot_find() -> Address = "(unsigned char *)cvo_menu_slot_find()";
        fn join_state_c(out: *mut u8, cap: usize) -> c_int = "cvo_join_state((char *)out, cap)";
        fn join_restore_c(text: *const u8, length: usize) -> c_int = "cvo_join_restore((const char *)text, length)";
        fn cancel_install_c() -> c_int = "cvc_install()";
        fn cancel_restore() = "cvc_restore()";
        fn mode_restore() = "cvo_mode_restore()";
        fn mode_reset() = "cvo_mode_reset()";
        fn mode_install() -> c_int = "cvo_mode_install()";
        fn mode_intact() -> c_int = "cvo_mode_intact()";
        fn end_reset() = "cvo_end_reset()";
        fn end_install() -> c_int = "cvo_end_install()";
        fn end_restore() = "cvo_end_restore()";
        fn end_intact() -> c_int = "cvo_end_intact()";
        fn end_installed() -> c_int = "cvo_end_installed[0] && cvo_end_installed[1]";
        fn end_calls() -> i64 = "cvo_end_calls";
        fn end_scoped() -> i64 = "cvo_end_scoped";
        fn end_inside() -> i64 = "cvo_end_inside";
        fn end_unscoped() -> i64 = "cvo_end_unscoped";
        fn target_live(k: c_uint) -> c_int = "cvo_target_live(k)";
        fn record_stale(k: c_uint) = "cvo_record_stale(k)";
        fn look_stale() -> i64 = "cvo_look_stale";
        fn look_slot() -> c_uint = "cvo_look_slot";
        fn mode_installed() -> c_int = "cvo_mode_installed[0] && cvo_mode_installed[1]";
        fn mode_last() -> c_int = "cvo_mode_last";
        fn mode_unheld() -> c_int = "cvo_mode_unheld()";
        fn mode_owner() -> c_uint = "cvo_mode_owner";
        fn mode_calls() -> i64 = "cvo_mode_calls";
        fn mode_scoped() -> i64 = "cvo_mode_scoped";
        fn mode_inside() -> i64 = "cvo_mode_inside";
        fn mode_unscoped() -> i64 = "cvo_mode_unscoped";
        fn turn_installed() -> c_int = "cvo_turn_installed";
        fn turn_ours() -> i64 = "cvo_turn_ours";
        fn turn_x4() -> i64 = "cvo_turn_x4";
        fn turn_failed() -> i64 = "cvo_turn_failed";
        fn turn_last(index: c_uint) -> f32 = "cvo_turn_last[index]";
        fn kind_camera() -> i64 = "cvo_kind_camera";
        fn cancel_intact_c() -> c_int = "cvc_intact()";
        fn cancel_installed() -> c_int = "cvc_installed";
        fn cancel_kept() -> i64 = "cvc_kept";
        fn cancel_refused() -> i64 = "cvc_refused";
        fn cancel_passed() -> i64 = "cvc_passed";
        fn cancel_sent() -> i64 = "cvc_sent";
        fn skip_line() -> c_int = "cvc_skipline_apply()";
        fn cancel_detail(out: *mut c_char, cap: usize) -> c_int = "cvc_status_more(out, cap)";
        fn cancel_why() -> CText = "cvc_why";
    }
    constants {
        CVO_EVENTS = EVENTS;
        CVO_GRACE = GRACE;
        CVO_MD_PENDING = MD_PENDING;
        CVO_START_VTABLE = x4_needs::START_VTABLE;
        CVO_START_SLOT = x4_needs::START_SLOT;
        CVO_START_FN = x4_needs::START_FN;
        CVO_START_QUEUE = x4_needs::START_QUEUE;
        CVO_ANSWER_GRACE = ANSWER_GRACE;
        CVO_IDLE = IDLE;
        CVO_FINISHED = FINISHED;
        CVO_ENDED = ENDED;
    }
    c_includes {
        // Kept C parts (CORE-REQUESTS.md, ui-a block conversation_owner): the wrappers' table, the events' slots
        // and pins, the owner's screen with the menu hook (its return address, four arguments), the hot join's text.
        "presentation/ui/replay/conversation_owner/c_kept_wrappers.h";
        "presentation/ui/replay/conversation_owner/c_kept_slots.h";
        "presentation/ui/replay/conversation_owner/c_kept_screen.h";
        "presentation/ui/replay/conversation_owner/c_kept_stand.h";
        "presentation/ui/replay/conversation_owner/c_kept_mode.h";
        "presentation/ui/replay/conversation_owner/c_kept_join.h";
    }
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// Missions per player is armed (mpp_armed).
pub fn missions_armed() -> bool {
    missions_armed_c() != 0
}

/// Missions per player is inside a generation now (mpp_generating).
pub fn missions_generating() -> bool {
    missions_generating_c() != 0
}

/// Missions per player's generation opened for slot k (0 closes it) (mpp_generate).
pub fn missions_generate(k: u32) -> bool {
    missions_generate_c(k) != 0
}

/// Slot k's call scope entered (mpp_call_enter).
pub fn missions_enter(k: u32) -> bool {
    missions_enter_c(k) != 0
}

/// Slot k's call scope left (mpp_call_leave).
pub fn missions_leave(k: u32) -> bool {
    missions_leave_c(k) != 0
}

/// The replay records the conversation family (uirep_families).
pub fn conversation_family() -> bool {
    conversation_family_c() != 0
}

/// The four event vtables as we believe them (kept C: cvo_pins on the image).
pub fn pins_hold() -> bool {
    pins_hold_c() != 0
}

/// The conversation branch's call site and the dialog slot as we believe them (kept C: cvo_screen_pins).
pub fn screen_pins_hold() -> bool {
    screen_pins_hold_c() != 0
}

/// The cancel armed (conversation_cancel's cvc_install; its answer is the cancel's own row).
pub fn cancel_install() {
    cancel_install_c();
}

/// The cancel's entry is still ours, or it is off (conversation_cancel's cvc_intact).
pub fn cancel_intact() -> bool {
    cancel_intact_c() != 0
}

/// Append the optional dialog counters only when the whole suffix fits.
pub fn cancel_part(out: &mut [u8]) -> i32 {
    let n = cancel_detail(out.as_mut_ptr().cast(), out.len());
    if n <= 0 {
        if let Some(first) = out.first_mut() {
            *first = 0;
        }
        return 0;
    }
    n
}
