//! What the C unit sees of MD media while C code still reads it (tools/dev/rust_shell.py): the state under its C
//! names (tests, kept C), the calls md_fullscreen, ui_missions and kept C's Lua hooks make, the hooks X4 calls
//! (the action's vtable slot, two near-page stubs: kept C installs them), X4's functions through C's table mdv_fn
//! (tests fill fakes), and the neighbours: md_fullscreen (the mark), mission_owners and conversation_owner (the
//! owner), cutscene_ready (armed), pilot_native (the game time), the pins (C's hash_ok over the C macros).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, put, row};
use x4::data::render_target;
use x4::data::{
    cutscene_descriptor, cutscene_manager, notification, notification_manager, play_cutscene_action,
};
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::{
    KEY_BYTES, LIST_STEPS, PICTURES, Picture, SAME_KEY_MAX, START_KIND_NOTIFICATION, UI_ENTRIES,
};
use super::{
    answer_apply, frame_apply, lua_export, notes_latch, pictures_find, pins_verify, questions_find,
    session_arm, session_restore, status_write, ui_filter,
};

/// The manager's start: (manager, descriptor, kind, notification ID, parameters, parameters, -, mode, render
/// target, 1, -, -, -) -> the cutscene (C: mdv_start_fn; 13 arguments: C fills it, CORE-REQUESTS).
pub type StartFn = extern "C" fn(
    *mut c_void,
    *mut c_void,
    c_int,
    c_int,
    *mut c_void,
    *mut c_void,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> *mut c_void;

/// C's mdv_fns: X4's functions this module calls (filled at arming; C tests fill fakes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// PlayCutsceneAction's execute (node, execution, frame).
    pub action: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void)>,
    /// The Notification's constructor (self) -> self.
    pub make: Option<extern "C" fn(*mut c_void) -> *mut c_void>,
    /// The cutscene manager's start.
    pub start: Option<StartFn>,
    /// The manager's stop by cutscene ID (reason 1).
    pub stop: Option<extern "C" fn(*mut c_void, c_int)>,
    /// A notification by its ID, NULL none.
    pub find: Option<extern "C" fn(c_int) -> *mut c_void>,
    /// (notification manager, &ID): the notification goes, its event is posted.
    pub remove: Option<extern "C" fn(*mut c_void, *mut c_int)>,
    /// A render target's ID from its name (&out, &name, 0).
    pub target: Option<extern "C" fn(*mut u64, *const c_void, c_int) -> *mut c_void>,
    /// The game time (pilot_native's pnat_time_tls): 1 when it was read.
    pub now: Option<extern "C" fn(*mut f64) -> c_int>,
    /// An interaction descriptor by its ID.
    pub interaction: Option<extern "C" fn(c_int) -> *mut c_void>,
    /// (notification manager, std::string *error, interaction ID): the player's answer.
    pub raise: Option<extern "C" fn(*mut c_void, *mut c_void, c_int) -> *mut c_void>,
    /// The notification's add (note, person, third, fourth, fifth).
    pub add: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, usize, usize)>,
}

impl Functions {
    /// No functions (before arming).
    pub const NONE: Self = Self {
        action: None,
        make: None,
        start: None,
        stop: None,
        find: None,
        remove: None,
        target: None,
        now: None,
        interaction: None,
        raise: None,
        add: None,
    };

    /// The running image's functions (C: mdv_arm's X4P casts); `start` is filled by C (13 arguments).
    pub fn from_image() -> Self {
        Self {
            action: Some(play_cutscene_action::function::EXECUTE.as_c_fn()),
            make: Some(notification::proposed::function::CONSTRUCT.as_c_fn()),
            start: None,
            stop: Some(cutscene_manager::proposed::function::STOP_BY_ID.as_c_fn()),
            find: image::address(notification_manager::proposed::rva::FIND).as_c_fn(),
            remove: Some(notification_manager::proposed::function::REMOVE.as_c_fn()),
            target: Some(render_target::proposed::function::ID_FROM_NAME.as_c_fn()),
            now: time_entry().as_c_fn(),
            interaction: image::address(notification_manager::proposed::rva::INTERACTION_FIND).as_c_fn(),
            raise: Some(notification_manager::proposed::function::RAISE_INTERACTION.as_c_fn()),
            add: Some(notification_manager::proposed::function::ADD.as_c_fn()),
        }
    }
}

/// The functions of the image, with the start C fills (mdv_arm).
pub fn functions_fill() {
    STATE.functions.set(Functions::from_image());
    start_fill_c();
}

/// X4's PlayCutsceneAction execute (mdv_fn.action).
pub fn action(node: Address, exec: Address, frame: Address) {
    let action = STATE.functions.get().action.expect("mdv_fn.action");
    action(node.as_c().cast(), exec.as_c().cast(), frame.as_c().cast());
}

/// X4's Notification constructor on `object` (mdv_fn.make).
pub fn make(object: Address) -> Address {
    let make = STATE.functions.get().make.expect("mdv_fn.make");
    Address::new(make(object.as_c().cast()) as usize)
}

/// The manager's start of `desc`'s cutscene for notification `id` into render target `target`, with the
/// manager's `mode` (mdv_fn.start, C's arguments).
pub fn start(manager: Address, desc: Address, id: c_int, target: u64, mode: i32) -> Address {
    let start = STATE.functions.get().start.expect("mdv_fn.start");
    let first = desc.offset(cutscene_descriptor::proposed::PARAMETERS_FIRST);
    let second = desc.offset(cutscene_descriptor::proposed::PARAMETERS_SECOND);
    let cutscene = start(
        manager.as_c().cast(),
        desc.as_c().cast(),
        START_KIND_NOTIFICATION,
        id,
        first.as_c().cast(),
        second.as_c().cast(),
        0,
        mode as u32 as usize, // C's (uintptr_t)(unsigned)mode
        target as usize,
        1,
        0,
        0,
        0,
    );
    Address::new(cutscene as usize)
}

/// The manager's stop of cutscene `cid` (mdv_fn.stop).
pub fn stop(manager: Address, cid: c_int) {
    let stop = STATE.functions.get().stop.expect("mdv_fn.stop");
    stop(manager.as_c().cast(), cid);
}

/// The notification with this ID, NULL none (mdv_fn.find).
pub fn find(id: c_int) -> Address {
    let find = STATE.functions.get().find.expect("mdv_fn.find");
    Address::new(find(id) as usize)
}

/// The notification `id` goes from manager `notes` (mdv_fn.remove with &id).
pub fn remove(notes: Address, id: c_int) {
    let remove = STATE.functions.get().remove.expect("mdv_fn.remove");
    let mut id = id;
    remove(notes.as_c().cast(), &raw mut id);
}

/// Both names use the aligned two-word record read by X4 in one vector load.
#[repr(C, align(16))]
struct TargetName {
    /// Pointer to the target name.
    text: *const c_char,
    /// Number of bytes excluding the terminator.
    length: usize,
}

/// The render target ID for the monitor or the hidden picture.
pub fn target(hidden: bool) -> u64 {
    let target_fn = STATE.functions.get().target.expect("mdv_fn.target");
    let name = if hidden {
        TargetName { text: hidden_name_c(), length: hidden_name_length_c() }
    } else {
        TargetName { text: target_name_c(), length: target_name_length_c() }
    };
    let mut target = 0u64;
    let _ = target_fn(&raw mut target, (&raw const name).cast(), 0);
    target
}

/// The game time when the table has the clock and it was read (C's `mdv_fn.now && mdv_fn.now(&now)`).
pub fn now() -> Option<f64> {
    let now_fn = STATE.functions.get().now?;
    let mut now = 0.0;
    (now_fn(&raw mut now) != 0).then_some(now)
}

/// The table has X4's interaction lookup (C's `mdv_fn.interaction`).
pub fn has_interaction_find() -> bool {
    STATE.functions.get().interaction.is_some()
}

/// X4's interaction descriptor with this ID (mdv_fn.interaction).
pub fn interaction(id: c_int) -> Address {
    let interaction = STATE.functions.get().interaction.expect("mdv_fn.interaction");
    Address::new(interaction(id) as usize)
}

/// The table has X4's raise (C's `mdv_fn.raise`).
pub fn has_raise() -> bool {
    STATE.functions.get().raise.is_some()
}

/// X4's raise of interaction `id` in manager `notes`, with an empty 32-byte answer record as C's stack one.
pub fn raise(notes: Address, id: c_int) {
    let raise = STATE.functions.get().raise.expect("mdv_fn.raise");
    let mut text = [0u8; 32]; // X4 builds its std::string answer here: empty when raised
    let _ = raise(notes.as_c().cast(), text.as_mut_ptr().cast(), id);
}

/// X4's notification add (mdv_fn.add).
pub fn add(note: Address, person: Address, third: Address, fourth: usize, fifth: usize) {
    let add = STATE.functions.get().add.expect("mdv_fn.add");
    add(note.as_c().cast(), person.as_c().cast(), third.as_c().cast(), fourth, fifth);
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// This client's slot (C's stats.slot).
pub fn own_slot() -> u32 {
    own_slot_c()
}

/// The gate's image (C's `image`).
pub fn image() -> Address {
    image_c()
}

/// cutscene_ready is armed: another player's picture may go to the hidden target (C's cr_armed).
pub fn cutscene_ready_armed() -> bool {
    cutscene_ready_armed_c() != 0
}

/// md_fullscreen's mark before X4's action (C: mfs_before()).
pub fn fullscreen_before() -> c_int {
    fullscreen_before_c()
}

/// md_fullscreen's owner of what the action made (C: mfs_after).
pub fn fullscreen_after(marked: c_int, owner: u32) {
    fullscreen_after_c(marked, owner);
}

/// md_fullscreen's step (C: mfs_frame()).
pub fn fullscreen_frame() -> c_int {
    fullscreen_frame_c()
}

/// The slot whose mission cue runs now (mission_owners' mpp_show_slot()).
pub fn show_slot() -> u32 {
    show_slot_c()
}

/// The conversation's owner slot, 0 nobody (conversation_owner's cvo_owner_now()).
pub fn conversation_owner() -> u32 {
    conversation_owner_c()
}

/// The conversation's Move is the pinned one (C's hash_ok of MDV_CONV_MOVE).
pub fn conversation_move_pinned() -> bool {
    conversation_move_pinned_c() != 0
}

/// Kept C's install, once (C: mdv_install).
pub fn install() {
    install_c();
}

/// Kept C's restore; true when nothing of ours is left (C: mdv_uninstall).
pub fn uninstall() -> bool {
    uninstall_c() != 0
}

/// srow_done of the MD_MEDIA_STATUS row in `out` with the status answer: the length to push.
pub fn status_done(out: &mut [u8], answer: c_int) -> c_int {
    srow_done_c(c"md_media_status".as_ptr(), out.as_mut_ptr().cast(), out.len(), answer)
}

/// The UI entry `entry`'s pin: its hash and its first six bytes (C's loop in mdv_pins).
pub fn ui_pin(entry: usize) -> bool {
    ui_pin_c(entry as c_uint) != 0
}

/// The pins before the UI's, in C's order (mdv_pins): nine functions, then the action's vtable slot.
pub const PINS: [fn() -> bool; 10] = [
    || pin_action_c() != 0,
    || pin_start_c() != 0,
    || pin_stop_c() != 0,
    || pin_note_end_c() != 0,
    || pin_find_c() != 0,
    || pin_remove_c() != 0,
    || pin_target_c() != 0,
    || pin_interaction_c() != 0,
    || pin_raise_c() != 0,
    || pin_slot_c() != 0,
];

/// An address C handed over.
fn address_of<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// Return the question ID and, when requested, write its owner to the caller.
fn question_of_c(here: c_int, owner: *mut c_uint) -> c_int {
    let (id, slot) = questions_find::question_of(here != 0);
    put(owner, slot);
    id
}

x4::c_api! {
    module "presentation/ui/menus/md_media" prefix x4mdv;
    state {
        mdv_fn: Functions = STATE.functions;
        mdv_base: Address = STATE.base;
        mdv: [Picture; 16] = STATE.pictures;
        mdv_seq: c_uint = STATE.seq;
        mdv_armed: c_int = STATE.armed;
        mdv_slot_installed: c_int = STATE.slot_installed;
        mdv_site_installed: c_int = STATE.site_installed;
        mdv_install_tried: c_int = STATE.install_tried;
        mdv_pins_checked: c_int = STATE.pins_checked;
        mdv_ui_installed: [c_int; 4] = STATE.ui_installed;
        mdv_ui_patched: [[u8; 6]; 4] = STATE.ui_patched;
        mdv_site_patched: [u8; 5] = STATE.site_patched;
        mdv_conv_patched: [u8; 5] = STATE.conv_patched;
        mdv_conv_pinned: c_int = STATE.conv_pinned;
        mdv_conv_installed: c_int = STATE.conv_installed;
        mdv_why: CText = STATE.why;
        mdv_pin: Option<extern "C" fn() -> c_int> = STATE.pin;
        mdv_actions: Volatile<i64> = STATE.actions;
        mdv_started: Volatile<i64> = STATE.started;
        mdv_replaced: Volatile<i64> = STATE.replaced;
        mdv_same_key: Volatile<i64> = STATE.same_key;
        mdv_same_key_menu: Volatile<i64> = STATE.same_key_menu;
        mdv_failed: Volatile<i64> = STATE.failed;
        mdv_interactive: Volatile<i64> = STATE.interactive;
        mdv_full: Volatile<i64> = STATE.full;
        mdv_timeouts: Volatile<i64> = STATE.timeouts;
        mdv_gone: Volatile<i64> = STATE.gone;
        mdv_ui_starts: Volatile<i64> = STATE.ui_starts;
        mdv_ui_none: Volatile<i64> = STATE.ui_none;
        mdv_ui_stops: Volatile<i64> = STATE.ui_stops;
        mdv_ui_releases: Volatile<i64> = STATE.ui_releases;
        mdv_ui_hidden: Volatile<i64> = STATE.ui_hidden;
        mdv_ui_shown: Volatile<i64> = STATE.ui_shown;
        mdv_hidden_starts: Volatile<i64> = STATE.hidden_starts;
        mdv_refills: Volatile<i64> = STATE.refills;
        mdv_line_on: c_int = STATE.line_on;
        mdv_line_swaps: Volatile<i64> = STATE.line_swaps;
        mdv_line_kept: Volatile<i64> = STATE.line_kept;
        mdv_present_scope: Volatile<i64> = STATE.present_scope;
        mdv_present_world: Volatile<i64> = STATE.present_world;
        mdv_present_cmd: Volatile<i64> = STATE.present_cmd;
        mdv_present_ai: Volatile<i64> = STATE.present_ai;
        mdv_answers: Volatile<i64> = STATE.answers;
        mdv_answers_gone: Volatile<i64> = STATE.answers_gone;
        mdv_answers_scoped: Volatile<i64> = STATE.answers_scoped;
        mdv_answers_refused: Volatile<i64> = STATE.answers_refused;
        mdv_answers_foreign: Volatile<i64> = STATE.answers_foreign;
        mdv_conv_adds: Volatile<i64> = STATE.conv_adds;
    }
    functions {
        fn mdv_live() -> c_int = flag(pictures_find::live());
        fn mdv_line_picture(manager: Address, owner: c_uint, now: Address) -> Address =
            pictures_find::line_picture(manager, owner, now);
        fn mdv_line_set(on: c_int) -> c_int = pictures_find::line_set(on);
        fn mdv_shares(a: c_uint, b: c_uint) -> c_int = flag(pictures_find::shares(a, b));
        fn mdv_shown_here(owner: c_uint) -> c_int = flag(pictures_find::shown_here(owner));
        #[hook] fn mdv_action(node: *mut c_void, exec: *mut c_void, frame: *mut c_void) =
            notes_latch::action(address_of(node), address_of(exec), address_of(frame));
        #[hook] fn mdv_conv_add(note: *mut c_void, person: *mut c_void, third: *mut c_void, fourth: usize, fifth: usize) =
            notes_latch::conv_add(address_of(note), address_of(person), address_of(third), fourth, fifth);
        #[hook] fn mdv_make(object: *mut c_void) -> *mut c_void = notes_latch::make(address_of(object)).as_c().cast();
        fn mdv_ui_cutscene(desc: *const u8) -> c_int = ui_filter::ui_cutscene(address_of(desc));
        fn mdv_ui_keep(cutscene: c_int) -> c_int = flag(ui_filter::ui_keep(cutscene));
        fn mdv_ui_note(id: c_int, release: c_int) -> c_int = ui_filter::ui_note(id, release != 0);
        fn mdv_interaction_seq(id: c_int) -> c_uint = questions_find::interaction_seq(id);
        fn mdv_question_of(here: c_int, owner: *mut c_uint) -> c_int = question_of_c(here, owner);
        fn mdv_question() -> c_int = questions_find::question();
        fn mdv_answer_as(seq: c_uint, slot: c_uint) -> c_int = answer_apply::answer(seq, slot);
        fn mdv_question_actor(seq: c_uint) -> u64 = questions_find::actor(seq);
        fn mdv_offer_interaction(id: c_int) -> u64 = questions_find::offer_interaction(id);
        fn mdv_pins() -> c_int = flag(pins_verify::pins());
        fn mdv_arm() -> c_int = flag(session_arm::arm());
        fn mdv_frame() -> c_int = frame_apply::frame();
        fn mdv_restore() = session_restore::restore();
        fn mdv_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_md_media = lua_export::md_media;
        lua_speech_line_picture = lua_export::speech_line_picture;
        lua_md_media_frame = lua_export::md_media_frame;
        lua_md_media_answer = lua_export::md_media_answer;
        lua_md_media_actor = lua_export::md_media_actor;
        lua_md_media_question = lua_export::md_media_question;
        lua_md_media_status = lua_export::md_media_status;
    }
    imports {
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn own_slot_c() -> c_uint = "stats.slot";
        fn image_c() -> Address = "image";
        fn cutscene_ready_armed_c() -> c_int = "cr_armed";
        fn fullscreen_before_c() -> c_int = "mfs_before()";
        fn fullscreen_after_c(marked: c_int, owner: c_uint) = "mfs_after(marked, owner)";
        fn fullscreen_frame_c() -> c_int = "mfs_frame()";
        fn show_slot_c() -> c_uint = "mpp_show_slot()";
        fn present_slot() -> c_uint = "mpp_present_slot()";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn enter_answer(slot: c_uint) -> c_int = "mdv_scope_enter(slot)";
        fn leave_answer(slot: c_uint) = "mdv_scope_leave(slot)";
        fn player_slots() -> c_uint = "PILOT_SLOTS";
        fn portable_of(runtime: u64) -> u64 = "uirep_fn.portable ? uirep_fn.portable(runtime) : 0";
        fn world_frame() -> c_int = "script_rng_current && script_rng_current->id.kind == SCRIPT_RNG_MD";
        fn ai_frame() -> c_int = "script_rng_current && script_rng_current->id.kind == SCRIPT_RNG_AI";
        fn ai_context() -> Address = "script_rng_current && script_rng_current->id.kind == SCRIPT_RNG_AI ? (unsigned char *)(uintptr_t)script_rng_current->id.local : NULL";
        fn script_name() -> CText = "script_rng_frame_name(script_rng_current)";
        fn step() -> u64 = "stats.issued";
        fn conversation_owner_c() -> c_uint = "cvo_owner_now()";
        fn time_entry() -> Address = "(unsigned char *)(void *)pnat_time_tls";
        fn start_fill_c() = "(void)(mdv_fn.start = (mdv_start_fn)(X4P(MDV_START)))";
        fn hidden_name_c() -> *const c_char = "mdv_hidden_name";
        fn hidden_name_length_c() -> usize = "sizeof(mdv_hidden_name) - 1";
        fn target_name_c() -> *const c_char = "mdv_target_name";
        fn target_name_length_c() -> usize = "sizeof(mdv_target_name) - 1";
        fn install_c() = "mdv_install()";
        fn uninstall_c() -> c_int = "mdv_uninstall()";
        fn srow_done_c(name: *const c_char, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn conversation_move_pinned_c() -> c_int = "hash_ok(X4P(MDV_CONV_MOVE), MDV_CONV_MOVE_SIZE, MDV_CONV_MOVE_SHA)";
        fn ui_pin_c(entry: c_uint) -> c_int =
            "hash_ok(X4P(mdv_ui[entry].rva), mdv_ui[entry].size, mdv_ui[entry].sha) && !memcmp(X4P(mdv_ui[entry].rva), mdv_ui[entry].head, 6)";
        fn pin_action_c() -> c_int = "hash_ok(X4P(MDV_ACTION), MDV_ACTION_SIZE, MDV_ACTION_SHA)";
        fn pin_start_c() -> c_int = "hash_ok(X4P(MDV_START), MDV_START_SIZE, MDV_START_SHA)";
        fn pin_stop_c() -> c_int = "hash_ok(X4P(MDV_STOP), MDV_STOP_SIZE, MDV_STOP_SHA)";
        fn pin_note_end_c() -> c_int = "hash_ok(X4P(MDV_NOTE_END), MDV_NOTE_END_SIZE, MDV_NOTE_END_SHA)";
        fn pin_find_c() -> c_int = "hash_ok(X4P(MDV_FIND), MDV_FIND_SIZE, MDV_FIND_SHA)";
        fn pin_remove_c() -> c_int = "hash_ok(X4P(MDV_REMOVE), MDV_REMOVE_SIZE, MDV_REMOVE_SHA)";
        fn pin_target_c() -> c_int = "hash_ok(X4P(MDV_TARGET), MDV_TARGET_SIZE, MDV_TARGET_SHA)";
        fn pin_interaction_c() -> c_int = "hash_ok(X4P(MDV_INTERACTION), MDV_INTERACTION_SIZE, MDV_INTERACTION_SHA)";
        fn pin_raise_c() -> c_int = "hash_ok(X4P(MDV_RAISE), MDV_RAISE_SIZE, MDV_RAISE_SHA)";
        fn pin_slot_c() -> c_int =
            "({ void *slot = NULL; read_local(X4P(MDV_ACTION_VTABLE) + MDV_SLOT, &slot, 8) && slot == (void *)(X4P(MDV_ACTION)); })";
    }
    constants {
        MDV_MAX = PICTURES;
        MDV_LIST_MAX = LIST_STEPS;
        MDV_KEY_MAX = KEY_BYTES;
        MDV_SAME_KEY_MAX = SAME_KEY_MAX;
        MDV_UI = UI_ENTRIES;
        MDV_MANAGER = cutscene_manager::global::INSTANCE.rva;
        MDV_NOTES = notification_manager::global::INSTANCE.rva;
        MDV_ACTION = play_cutscene_action::function::EXECUTE.rva;
        MDV_ACTION_VTABLE = play_cutscene_action::global::VTABLE.rva;
        MDV_MAKE = notification::proposed::function::CONSTRUCT.rva;
        MDV_START = cutscene_manager::proposed::function::START.rva;
        MDV_STOP = cutscene_manager::proposed::function::STOP_BY_ID.rva;
        MDV_FIND = notification_manager::proposed::rva::FIND;
        MDV_REMOVE = notification_manager::proposed::function::REMOVE.rva;
        MDV_TARGET = render_target::proposed::function::ID_FROM_NAME.rva;
        MDV_INTERACTION = notification_manager::proposed::rva::INTERACTION_FIND;
        MDV_RAISE = notification_manager::proposed::function::RAISE_INTERACTION.rva;
        MDV_ADD = notification_manager::proposed::function::ADD.rva;
    }
    layouts {
        type mdv_t = Picture { note: note, desc: desc, end: end, id: id, cutscene: cutscene, owner: owner, show: show, seq: seq, used: used, answered: answered, scope: scope };
        type mdv_fns = Functions { action: action, make: make, start: start, stop: stop, find: find, remove: remove, target: target, now: now, interaction: interaction, raise: raise, add: add };
    }
    c_includes {
        "presentation/ui/menus/md_media/c_kept_ui.h";
        "presentation/ui/menus/md_media/c_kept_slot.h";
        "presentation/ui/menus/md_media/c_kept.h";
        "x4/ui/speech_line.h";
    }
}

/// The target lookup requires both the C layout and 16-byte alignment.
#[cfg(test)]
mod target_tests {
    use super::TargetName;

    /// Both fields must fit in the aligned load.
    #[test]
    fn target_name_layout() {
        assert_eq!(core::mem::size_of::<TargetName>(), 16);
        assert_eq!(core::mem::align_of::<TargetName>(), 16);
        assert_eq!(core::mem::offset_of!(TargetName, length), 8);
    }
}
