//! What the C unit sees of MD presentation while C code still reads it (tools/dev/rust_shell.py): the state under
//! its C names, the 17 wrappers X4's vtables point at (aimed by the kept slot swap), the kept C parts (the
//! wrappers' table and the swap; the menu state's site, pin and write), and the neighbours: mission_owners (the
//! cue's owner), conversation_owner, pilot_death's conversation helpers, pilot_stock_view (the scope).
use core::ffi::{CStr, c_char, c_int, c_uint, c_void};
use core::sync::atomic::Ordering;

use x4::c::{Volatile, flag, row};
use x4::data::{game_client, script_node, ui};
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::{ACTIONS, FADE, HELP_LAST, OPEN_MENU, PLAYER_SLOTS, RAISE, SHOW_NOTIFICATION};
use super::{
    help_set, hook_install, hook_restore, lua_export, owner_filter, raise_marks, signals, status_write,
};

/// An MD action's execute (node, execution, frame) (C: mdp_fn).
pub type ActionFn = extern "C" fn(*mut c_void, *mut c_void, *mut c_void);

/// One wrapped action's call: the rules, then X4's own execute (C: mdp_run).
fn run(i: usize, node: *mut c_void, execution: *mut c_void, frame: *mut c_void) {
    if i == RAISE {
        let original = STATE.original.at(i).expect("mdp_original");
        STATE.runs.fetch_add(1, Ordering::SeqCst);
        raise_marks::around(|| original(node, execution, frame));
        return;
    }
    if owner_filter::keep(i, Address::new(node as usize), frame as usize) {
        let original = STATE.original.at(i).expect("mdp_original");
        original(node, execution, frame);
    }
}

/// The text X4's raise takes: where it starts and its length.
#[repr(C)]
struct NameView {
    /// The first byte.
    text: *const c_char,
    /// The bytes without the end.
    length: usize,
}

/// The Lua event `name` into X4's queue, the way raise_lua_event's own goes (UI::LuaEventSink_Raise on the game
/// client's sink); nothing when the client has none. The call can fault: the caller catches it.
pub fn raise(name: &'static CStr) {
    let client = image::address(game_client::global::INSTANCE.rva).read::<usize>().unwrap_or(0);
    if client == 0 {
        return;
    }
    let sink = Address::new(client).offset(game_client::UI_CONTROLLER_CELL).read::<usize>().unwrap_or(0);
    if sink == 0 {
        return;
    }
    let view = NameView { text: name.as_ptr(), length: name.to_bytes().len() };
    let raise = ui::proposed::function::LUA_EVENT_SINK_RAISE
        .as_c_fn::<extern "C" fn(Address, *const NameView) -> usize>();
    raise(Address::new(sink), &raw const view);
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// This client's own slot (stats.slot).
pub fn own_slot() -> u32 {
    own_slot_c()
}

/// The slot owning the MD cue whose frame runs now, 0 none (mission_owners' mpp_show_slot()).
pub fn show_slot() -> u32 {
    show_slot_c()
}

/// Fleet-ship presentation slot, 0 none (mission_owners' mpp_present_slot()).
pub fn present_slot() -> u32 {
    present_slot_c()
}

/// Current script frame kind (SCRIPT_RNG_MD = 2, SCRIPT_RNG_AI = 1, 0 none).
pub fn frame_kind() -> u32 {
    frame_kind_c()
}

/// Current script frame path (`<script>.<root>.<...>.<cue>`), empty when unavailable: an action's own frame inside its
/// cue's has none in a game.
pub fn frame_name() -> CText {
    crate::determinism::scripts::md::script_rng::name_running();
    frame_name_c()
}

/// The path of the cue or script whose work runs now, in an action's own frame too; empty outside one.
pub fn cue_name() -> CText {
    cue_name_c()
}

/// Company faction pointer of slot `k`, null when unavailable (mission_owners' mpp_faction_of).
pub fn slot_faction(k: u32) -> Address {
    slot_faction_c(k)
}

/// Owner of the conversation event being delivered on the frame thread.
pub fn event_slot() -> u32 {
    event_slot_c()
}

/// The running conversation's owner slot, 0 none (cvo_owner_now()).
pub fn conversation_owner() -> u32 {
    conversation_owner_c()
}

/// The slot whose call scope is open on this thread, 0 none (pstk_scope_slot).
pub fn scope_slot() -> u32 {
    scope_slot_c()
}

/// The conversation manager of a running conversation, or none (pilot_death's conv_running(image)).
pub fn conversation_running() -> Address {
    conversation_running_c()
}

/// The running conversation cancelled, as open_menu would (pilot_death's conv_cancel(image, manager)).
pub fn conversation_cancel(manager: Address) {
    conversation_cancel_c(manager);
}

/// The gate's start found X4's image.
pub fn image_found() -> bool {
    image_found_c() != 0
}

/// Action `i`'s vtable slot holds build 9.00's stock execute (guarded read).
pub fn action_stock(i: usize) -> bool {
    action_stock_c(i as c_uint) != 0
}

/// Action `i`'s name in the table (the arming's why).
pub fn action_name(i: usize) -> CText {
    action_name_c(i as c_uint)
}

/// Action `i`'s stock execute in the running image.
pub fn action_execute(i: usize) -> Option<ActionFn> {
    action_execute_c(i as c_uint).as_c_fn::<ActionFn>()
}

/// Action `i`'s slot from X4's execute to our wrapper (kept C: mdp_slot_swap).
pub fn slot_install(i: usize) -> bool {
    slot_install_c(i as c_uint) != 0
}

/// Action `i`'s slot from our wrapper back to X4's execute (kept C: mdp_slot_swap).
pub fn slot_uninstall(i: usize) -> bool {
    slot_uninstall_c(i as c_uint) != 0
}

/// open_menu's conversation branch and the cancel are the pinned ones.
pub fn menu_pins_hold() -> bool {
    menu_pins_hold_c() != 0
}

/// The menu state's site is the pinned one (kept C: mdm_pin, which tests replace).
pub fn menu_state_pinned() -> bool {
    menu_state_pinned_c() != 0
}

/// The menu state's site from X4's call to "no full-screen menu" (kept C: mdm_write).
pub fn menu_state_write() -> bool {
    menu_state_write_c() != 0
}

/// The menu state's site back to X4's call (kept C: mdm_write).
pub fn menu_state_unwrite() -> bool {
    menu_state_unwrite_c() != 0
}

/// The menu state site's byte `i`, 0 before the gate's start finds the image.
pub fn site_byte(i: u32) -> u32 {
    site_byte_c(i)
}

x4::c_api! {
    module "presentation/ui/menus/md_presentation" prefix x4mdp;
    state {
        mdp_original: [Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>; 17] = STATE.original;
        mdp_installed: [c_int; 17] = STATE.installed;
        mdp_armed: c_int = STATE.armed;
        mdp_why: CText = STATE.why;
        mdp_menu_on: c_int = STATE.menu_on;
        mdp_help_on: c_int = STATE.help_on;
        mdp_runs: Volatile<i64> = STATE.runs;
        mdp_skips: [Volatile<i64>; 17] = STATE.skips;
        mdp_menu_kept: Volatile<i64> = STATE.menu_kept;
        mdp_menu_cancelled: Volatile<i64> = STATE.menu_cancelled;
        mdp_menu_talk_held: Volatile<i64> = STATE.menu_talk_held;
        mdp_help_held: Volatile<i64> = STATE.help_held;
        mdp_notify_held: Volatile<i64> = STATE.notify_held;
        mdp_signal_count: c_uint = STATE.signals.count;
        mdp_marked: Volatile<i64> = STATE.marked;
        mdp_mark_test: Option<extern "C" fn(CText)> = STATE.mark_test;
        mdm_armed: c_int = STATE.menu_state_armed;
        mdm_why: CText = STATE.menu_state_why;
    }
    functions {
        fn mdp_foreign() -> c_int = flag(owner_filter::foreign());
        fn mdp_signal_note(id: u64, slot: c_uint, tick: u64) = STATE.signals.note(id, slot, tick);
        fn mdp_signal_shift(id: u64, tick: u64) -> c_uint = STATE.signals.take(id, tick);
        fn mdp_arm() -> c_int = flag(hook_install::arm());
        fn mdp_help(on: c_int) -> c_int = flag(help_set::help(on));
        fn mdp_marks(on: c_int) -> c_int = flag(raise_marks::set(on != 0));
        fn mdp_restore() = hook_restore::restore();
        fn mdp_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
        fn mdm_arm() -> c_int = flag(hook_install::menu_state_arm());
        fn mdm_restore() = hook_restore::menu_state_restore();
        fn mdm_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::menu_state_status);
        #[hook] fn mdp_wrap_0(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(0, node, execution, frame);
        #[hook] fn mdp_wrap_1(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(1, node, execution, frame);
        #[hook] fn mdp_wrap_2(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(2, node, execution, frame);
        #[hook] fn mdp_wrap_3(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(3, node, execution, frame);
        #[hook] fn mdp_wrap_4(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(4, node, execution, frame);
        #[hook] fn mdp_wrap_5(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(5, node, execution, frame);
        #[hook] fn mdp_wrap_6(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(6, node, execution, frame);
        #[hook] fn mdp_wrap_7(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(7, node, execution, frame);
        #[hook] fn mdp_wrap_8(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(8, node, execution, frame);
        #[hook] fn mdp_wrap_9(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(9, node, execution, frame);
        #[hook] fn mdp_wrap_10(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(10, node, execution, frame);
        #[hook] fn mdp_wrap_11(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(11, node, execution, frame);
        #[hook] fn mdp_wrap_12(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(12, node, execution, frame);
        #[hook] fn mdp_wrap_13(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(13, node, execution, frame);
        #[hook] fn mdp_wrap_14(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(14, node, execution, frame);
        #[hook] fn mdp_wrap_15(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(15, node, execution, frame);
        #[hook] fn mdp_wrap_16(node: *mut c_void, execution: *mut c_void, frame: *mut c_void) = run(16, node, execution, frame);
    }
    lua {
        lua_md_presentation = lua_export::md_presentation;
        lua_md_presentation_help = lua_export::md_presentation_help;
        lua_md_presentation_status = lua_export::md_presentation_status;
        lua_md_raise_marks = lua_export::md_raise_marks;
        lua_md_menu_state = lua_export::md_menu_state;
        lua_md_menu_state_status = lua_export::md_menu_state_status;
    }
    imports {
        fn signal_install() = "mdp_signal_install()";
        fn signal_uninstall() = "mdp_signal_uninstall()";
        fn signal_installed() -> c_int = "mdp_signal_installed";
        fn signal_noted() -> i64 = "(long long)mdp_signal_noted";
        fn signal_shown() -> i64 = "(long long)mdp_signal_shown";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn own_slot_c() -> c_uint = "stats.slot";
        fn show_slot_c() -> c_uint = "mpp_show_slot()";
        fn present_slot_c() -> c_uint = "mpp_present_slot()";
        fn frame_kind_c() -> c_uint = "script_rng_current ? script_rng_current->id.kind : 0u";
        fn frame_name_c() -> CText = "script_rng_current ? script_rng_current->id.name : \"\"";
        fn cue_name_c() -> CText = "script_rng_frame_name(script_rng_current)";
        fn slot_faction_c(k: c_uint) -> Address = "(unsigned char *)uitrade_slot_faction(k)";
        fn conversation_owner_c() -> c_uint = "cvo_owner_now()";
        fn event_slot_c() -> c_uint = "cvo_event_slot_now()";
        fn scope_slot_c() -> c_uint = "pstk_scope_slot";
        fn conversation_running_c() -> Address = "(unsigned char *)conv_running(image)";
        fn conversation_cancel_c(manager: Address) = "conv_cancel(image, manager)";
        fn image_found_c() -> c_int = "image != NULL";
        fn action_stock_c(i: c_uint) -> c_int = "({ void *now = NULL; read_local(X4P(mdp_actions[i].vtable) + MDP_SLOT, &now, 8) && now == (void *)(X4P(mdp_actions[i].execute)); })";
        fn action_name_c(i: c_uint) -> CText = "mdp_actions[i].name";
        fn action_execute_c(i: c_uint) -> Address = "X4P(mdp_actions[i].execute)";
        fn slot_install_c(i: c_uint) -> c_int = "mdp_slot_swap(i, (void *)mdp_original[i], (void *)mdp_wrappers[i])";
        fn slot_uninstall_c(i: c_uint) -> c_int = "mdp_slot_swap(i, (void *)mdp_wrappers[i], (void *)mdp_original[i])";
        fn menu_pins_hold_c() -> c_int = "hash_ok(X4P(MDP_MENU_PIN), MDP_MENU_PIN_SIZE, MDP_MENU_PIN_SHA) && hash_ok(X4P(CONV_CANCEL), CONV_CANCEL_SIZE, CONV_CANCEL_SHA)";
        fn menu_state_pinned_c() -> c_int = "mdm_pin()";
        fn menu_state_write_c() -> c_int = "mdm_write(mdm_stock, mdm_patched)";
        fn menu_state_unwrite_c() -> c_int = "mdm_write(mdm_patched, mdm_stock)";
        fn site_byte_c(i: c_uint) -> c_uint = "image ? X4P(MDM_SITE + i)[0] : 0u";
    }
    constants {
        MDP_SIGNALS = signals::LIMIT;
        MDP_SIGNAL_TICKS = signals::TICKS;
        MDP_ACTIONS = ACTIONS;
        MDP_SHOW_NOTIFICATION = SHOW_NOTIFICATION;
        MDP_OPEN_MENU = OPEN_MENU;
        MDP_HELP_LAST = HELP_LAST;
        MDP_FADE = FADE;
        MDP_RAISE = RAISE;
        MDP_CONV_MENU = script_node::proposed::TYPE_CONVERSATION_MENU;
        PILOT_SLOTS = PLAYER_SLOTS;
    }
    c_includes {
        "x4/md_presentation/signal.h";
        "presentation/ui/menus/md_presentation/c_kept_slot.h";
        "presentation/ui/menus/md_presentation/c_kept_menu.h";
    }
}
