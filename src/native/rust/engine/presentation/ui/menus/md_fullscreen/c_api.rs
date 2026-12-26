//! What the C unit sees of MD full screen while C code still reads it (tools/dev/rust_shell.py): the state under
//! its C names (tests, kept C), the calls md_media and pilot_stock make, the hooks X4 calls through the near-page
//! stubs (kept C, c_kept.h, builds and installs those), X4's functions through C's table mfs_fn (tests fill fakes),
//! and the neighbours: pilot_present (the RNG word, the presentation scope), pilot_stock and pilot_native (the
//! scene keys), md_media (armed), the pins (C's hash_ok over the C macros).
use core::ffi::{c_char, c_int, c_uint, c_void};
use core::ptr;

use x4::c::{Volatile, flag, row};
use x4::data::{
    camera, cutscene, cutscene_manager, cutscene_shot, environment_camera, game_client, input_action,
    overlay_camera, shot_camera, shot_tree_node, ui,
};
use x4::{Address, CText, image};

use super::state::STATE;
use super::types::{CAMERAS, HIDE_PRIORITY, KEY_ID, LIST_STEPS, SCENES, Scene, TREE_STEPS};
use super::{
    keys_apply, keys_filter, lua_export, owners_latch, pins_verify, presentation_filter, scenes_count,
    scenes_find, session_arm, session_restore, status_write,
};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS; the Rust name differs, FAQ S30).
pub const PLAYER_SLOTS: u32 = 8;
/// pilot_stock's PSTK_ACTION: an input action event.
pub const STOCK_ACTION: u32 = 0;

/// C's mfs_fns: X4's functions this module calls (filled at arming from the image; C tests fill fakes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// The presentation of one cutscene of the list (rcx: the cutscene).
    pub enter: Option<extern "C" fn(*mut c_void)>,
    /// An activity tree's entry for a key (tree, &key): {int priority, byte on}.
    pub insert: Option<extern "C" fn(*mut c_void, *mut *mut c_void) -> *mut c_void>,
    /// A camera's activity from its tree's entry of the highest priority.
    pub recompute: Option<extern "C" fn(*mut c_void)>,
    /// The camera of the first cutscene with a letterbox or cinematic mode (the manager).
    pub select: Option<extern "C" fn(*mut c_void) -> *mut c_void>,
    /// The cutscene's keys' handler (id).
    pub key: Option<extern "C" fn(c_int)>,
    /// GameClient::OnInputAction (0x122c070): handles 0x163 and 0x169 (cinematic camera signals).
    pub client_key: Option<extern "C" fn(c_int)>,
    /// UI::LuaEventSink_Raise (sink, &name).
    pub raise: Option<extern "C" fn(*mut c_void, *mut c_void)>,
}

impl Functions {
    /// No functions (before arming).
    pub const NONE: Self = Self {
        enter: None,
        insert: None,
        recompute: None,
        select: None,
        key: None,
        client_key: None,
        raise: None,
    };

    /// The running image's functions (C: mfs_arm's X4P casts).
    pub fn from_image() -> Self {
        Self {
            enter: Some(ui::proposed::function::CINEMATIC_REGISTER_INPUTS.as_c_fn()),
            insert: Some(camera::proposed::function::ACTIVITY_TREE_INSERT.as_c_fn()),
            recompute: image::address(camera::proposed::rva::RECOMPUTE_ACTIVITY).as_c_fn(),
            select: image::address(cutscene_manager::proposed::rva::SOUND_CAMERA).as_c_fn(),
            key: Some(cutscene_manager::proposed::function::KEY_HANDLER.as_c_fn()),
            client_key: Some(game_client::function::ON_INPUT_ACTION.as_c_fn()),
            raise: Some(ui::proposed::function::LUA_EVENT_SINK_RAISE.as_c_fn()),
        }
    }
}

/// X4's presentation of `cutscene` (mfs_fn.enter).
pub fn enter(scene_cutscene: Address) {
    let enter = STATE.functions.get().enter.expect("mfs_fn.enter");
    enter(scene_cutscene.as_c().cast());
}

/// The hide entry of our key in the activity tree at `tree` (mfs_fn.insert with &mfs_key), NULL none.
pub fn insert(tree: Address) -> Address {
    let insert = STATE.functions.get().insert.expect("mfs_fn.insert");
    let mut key: *mut c_void = STATE.key.as_ptr().cast();
    Address::new(insert(tree.as_c().cast(), &raw mut key) as usize)
}

/// X4's recompute of `camera`'s activity (mfs_fn.recompute).
pub fn recompute(wanted: Address) {
    let recompute = STATE.functions.get().recompute.expect("mfs_fn.recompute");
    recompute(wanted.as_c().cast());
}

/// X4's camera choice of `manager` (mfs_fn.select), NULL none.
pub fn select(manager: Address) -> Address {
    let select = STATE.functions.get().select.expect("mfs_fn.select");
    Address::new(select(manager.as_c().cast()) as usize)
}

/// X4's cutscene key handler with `id` (mfs_fn.key).
pub fn key(id: c_int) {
    let key = STATE.functions.get().key.expect("mfs_fn.key");
    key(id);
}

/// The table has a key handler (C's `if (!mfs_fn.key)`).
pub fn has_key_handler() -> bool {
    STATE.functions.get().key.is_some()
}

/// The key handler's entry as a multimap node's handler holds it (C's `(void *)mfs_fn.key`; NULL none).
pub fn key_entry() -> Address {
    Address::new(STATE.functions.get().key.map_or(0, |key| key as usize))
}

/// GameClient::OnInputAction with `id` (mfs_fn.client_key).
pub fn client_key(id: c_int) {
    let client_key = STATE.functions.get().client_key.expect("mfs_fn.client_key");
    client_key(id);
}

/// The table has GameClient::OnInputAction (C's `if (!mfs_fn.client_key)`).
pub fn has_client_key_handler() -> bool {
    STATE.functions.get().client_key.is_some()
}

/// GameClient::OnInputAction's entry as a multimap node's handler holds it (C's `(void *)mfs_fn.client_key`; NULL none).
pub fn client_key_entry() -> Address {
    Address::new(STATE.functions.get().client_key.map_or(0, |key| key as usize))
}

/// X4's UI event raise (mfs_fn.raise).
pub fn raise(sink: Address, name: Address) {
    let raise = STATE.functions.get().raise.expect("mfs_fn.raise");
    raise(sink.as_c().cast(), name.as_c().cast());
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// This client's slot (C's stats.slot).
pub fn own_slot() -> u32 {
    own_slot_c()
}

/// The gate's image (C's `image`), NULL before the session.
pub fn image() -> Address {
    image_c()
}

/// md_media is armed (C's mdv_armed).
pub fn md_media_armed() -> bool {
    md_media_armed_c() != 0
}

/// The simulation's RNG word held: where it lives (NULL none) and the word (C: pres_rng_hold(&word)).
pub fn rng_hold() -> (Address, u64) {
    let mut word = 0u64;
    let rng = rng_hold_c(&raw mut word);
    (rng, word)
}

/// A key X4 has just handed over counts, by pilot_stock's rule (C: pstk_takes(PSTK_ACTION)).
pub fn focused() -> bool {
    focused_c() != 0
}

/// pilot_present's slot on this client: 0 none (C: pres_slot).
pub fn present_slot() -> u32 {
    present_slot_c()
}

/// pilot_present's slot is dead (C: pilot_slots[pres_slot - 1].dead).
pub fn present_slot_dead() -> bool {
    present_slot_dead_c() != 0
}

/// The presented player has a seat (C: pres_has_seat()).
pub fn has_seat() -> bool {
    has_seat_c() != 0
}

/// The first node of `id` in the multimap at `map`, and the end of its range into `upper` (C: pnat_first).
pub fn map_first(map: Address, id: c_int, upper: &mut Address) -> Address {
    map_first_c(map, id, ptr::from_mut(upper))
}

/// pilot_stock records this client's own input (C: pstk_capturing).
pub fn capturing() -> bool {
    capturing_c() != 0
}

/// One event into the stock record (C: pstk_record_event(kind, id, 0)); true recorded.
pub fn record_event(kind: u32, id: u32) -> bool {
    record_event_c(kind, id) != 0
}

/// Kept C's install of the five sites, once (C: mfs_install).
pub fn install() {
    install_c();
}

/// Kept C's restore of what still holds our bytes; true when nothing is left (C: mfs_uninstall).
pub fn uninstall() -> bool {
    uninstall_c() != 0
}

/// srow_done of the MD_FULLSCREEN row in `out` with the status answer `answer`: the length to push.
pub fn status_done(out: &mut [u8], answer: c_int) -> c_int {
    srow_done_c(c"md_fullscreen_status".as_ptr(), out.as_mut_ptr().cast(), out.len(), answer)
}

/// The pins, in C's order (mfs_pins): each C's hash_ok of a function this module patches or calls.
pub const PINS: [fn() -> bool; 14] = [
    || pin_enter_c() != 0,
    || pin_update_c() != 0,
    || pin_pass_c() != 0,
    || pin_listener_c() != 0,
    || pin_select_c() != 0,
    || pin_insert_c() != 0,
    || pin_recompute_c() != 0,
    || pin_cutscene_update_c() != 0,
    || pin_shot_update_c() != 0,
    || pin_animated_update_c() != 0,
    || pin_key_c() != 0,
    || pin_stop_first_c() != 0,
    || pin_stop_cinematic_c() != 0,
    || pin_deactivate_c() != 0,
];

/// An address C handed over.
fn address_of<T>(pointer: *const T) -> Address {
    Address::new(pointer as usize)
}

/// A table entry as C's pointer (mfs_find's answer), NULL none.
fn scene_pointer(scene: Option<&'static Scene>) -> *mut Scene {
    scene.map_or(ptr::null_mut(), |e| ptr::from_ref(e).cast_mut().cast())
}

x4::c_api! {
    module "presentation/ui/menus/md_fullscreen" prefix x4mfs;
    state {
        mfs_fn: Functions = STATE.functions;
        mfs_base: Address = STATE.base;
        mfs: [Scene; 16] = STATE.scenes;
        mfs_armed: c_int = STATE.armed;
        mfs_pins_checked: c_int = STATE.pins_checked;
        mfs_install_tried: c_int = STATE.install_tried;
        mfs_enter_installed: c_int = STATE.enter_installed;
        mfs_leave_installed: c_int = STATE.leave_installed;
        mfs_done_installed: c_int = STATE.done_installed;
        mfs_listener_installed: c_int = STATE.listener_installed;
        mfs_raise_installed: c_int = STATE.raise_installed;
        mfs_enter_patched: [u8; 5] = STATE.enter_patched;
        mfs_leave_patched: [u8; 5] = STATE.leave_patched;
        mfs_done_patched: [u8; 7] = STATE.done_patched;
        mfs_listener_patched: [u8; 5] = STATE.listener_patched;
        mfs_raise_patched: [u8; 5] = STATE.raise_patched;
        mfs_why: CText = STATE.why;
        mfs_key: [u64; 2] = STATE.key;
        mfs_end_held: c_int = STATE.end_held;
        mfs_key_foreign_now: c_int = STATE.key_foreign_now;
        mfs_pin: Option<extern "C" fn() -> c_int> = STATE.pin;
        mfs_seen: Volatile<i64> = STATE.seen;
        mfs_owned: Volatile<i64> = STATE.owned;
        mfs_hidden: Volatile<i64> = STATE.hidden;
        mfs_shown: Volatile<i64> = STATE.shown;
        mfs_cameras: Volatile<i64> = STATE.cameras;
        mfs_passes: Volatile<i64> = STATE.passes;
        mfs_skipped: Volatile<i64> = STATE.skipped;
        mfs_held: Volatile<i64> = STATE.held;
        mfs_listener_local: Volatile<i64> = STATE.listener_local;
        mfs_rng_moved: Volatile<i64> = STATE.rng_moved;
        mfs_gone: Volatile<i64> = STATE.gone;
        mfs_full: Volatile<i64> = STATE.full;
        mfs_camera_full: Volatile<i64> = STATE.camera_full;
        mfs_camera_again: Volatile<i64> = STATE.camera_again;
        mfs_key_recorded: Volatile<i64> = STATE.key_recorded;
        mfs_key_applied: Volatile<i64> = STATE.key_applied;
        mfs_key_foreign: Volatile<i64> = STATE.key_foreign;
        mfs_key_unpresented: Volatile<i64> = STATE.key_unpresented;
        mfs_key_unfocused: Volatile<i64> = STATE.key_unfocused;
        mfs_key_dropped: Volatile<i64> = STATE.key_dropped;
        mfs_key_masked: Volatile<i64> = STATE.key_masked;
        mfs_key_raises: Volatile<i64> = STATE.key_raises;
    }
    functions {
        fn mfs_find(cutscene: *const u8) -> *mut Scene = scene_pointer(scenes_find::find(address_of(cutscene)));
        fn mfs_live_owner() -> c_uint = scenes_find::live_owner();
        fn mfs_stream_owner() -> c_uint = scenes_find::stream_owner();
        fn mfs_before() -> c_int = flag(owners_latch::before());
        fn mfs_after(marked: c_int, owner: c_uint) = owners_latch::after(marked != 0, owner);
        #[hook] fn mfs_enter(cutscene: *mut c_void) = presentation_filter::enter(address_of(cutscene));
        #[hook] fn mfs_leave(cutscene: *mut c_void) -> usize = presentation_filter::leave(address_of(cutscene));
        #[hook] fn mfs_leave_done() = presentation_filter::leave_done();
        #[hook] fn mfs_listener(manager: *mut c_void) -> *mut c_void =
            presentation_filter::listener(address_of(manager)).as_c().cast();
        fn mfs_key_replayed(kind: c_uint, id: c_int) -> c_int = flag(keys_filter::replayed(kind, id));
        fn mfs_key_local(map: *mut u8, id: c_int, scripted: c_int) -> c_int = {
            keys_filter::local(address_of(map), id, scripted != 0);
            1
        };
        fn mfs_key_apply(id: c_int) = keys_apply::apply(id);
        #[hook] fn mfs_raise(sink: *mut c_void, name: *mut c_void) =
            keys_filter::raise(address_of(sink), address_of(name));
        fn mfs_pins() -> c_int = flag(pins_verify::pins());
        fn mfs_arm() -> c_int = flag(session_arm::arm());
        fn mfs_frame() -> c_int = scenes_count::frame();
        fn mfs_restore() = session_restore::restore();
        fn mfs_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_md_fullscreen = lua_export::md_fullscreen;
        lua_md_fullscreen_owner = lua_export::md_fullscreen_owner;
        lua_md_fullscreen_status = lua_export::md_fullscreen_status;
    }
    imports {
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn own_slot_c() -> c_uint = "stats.slot";
        fn image_c() -> Address = "image";
        fn md_media_armed_c() -> c_int = "mdv_armed";
        fn rng_hold_c(word: *mut u64) -> Address = "(unsigned char *)pres_rng_hold(word)";
        fn focused_c() -> c_int = "pstk_takes(PSTK_ACTION)";
        fn local_note(kind: c_uint, id: c_int, scripted: c_int) = "pstk_local_note(kind, id, scripted)";
        fn present_slot_c() -> c_uint = "pres_slot";
        fn present_slot_dead_c() -> c_int = "(int)pilot_slots[pres_slot - 1].dead";
        fn has_seat_c() -> c_int = "pres_has_seat()";
        fn local_enter() -> c_int = "pres_local_enter()";
        fn local_leave(entered: c_int) = "pres_local_leave(entered)";
        fn dispatch_depth_up() = "(void)InterlockedIncrement(&uirep_dispatch_depth)";
        fn dispatch_depth_down() = "(void)InterlockedDecrement(&uirep_dispatch_depth)";
        fn map_first_c(map: Address, id: c_int, upper: *mut Address) -> Address =
            "(unsigned char *)pnat_first((pnat_node *)map, id, (pnat_node **)upper)";
        fn map_next(node: Address) -> Address = "(unsigned char *)pnat_next((pnat_node *)node)";
        fn node_handler(node: Address) -> Address = "(unsigned char *)((pnat_node *)node)->handler";
        fn stock_call(handler: Address, kind: c_uint, id: c_int) = "pstk_call((void *)handler, kind, id, 0)";
        fn capturing_c() -> c_int = "pstk_capturing";
        fn record_event_c(kind: c_uint, id: c_uint) -> c_int = "pstk_record_event(kind, id, 0)";
        fn scope_slot() -> c_uint = "pstk_scope_slot";
        fn install_c() = "mfs_install()";
        fn uninstall_c() -> c_int = "mfs_uninstall()";
        fn srow_done_c(name: *const c_char, out: *mut c_char, capacity: usize, n: c_int) -> c_int =
            "srow_done(name, out, capacity, n)";
        fn pin_enter_c() -> c_int = "hash_ok(X4P(MFS_ENTER), MFS_ENTER_SIZE, MFS_ENTER_SHA)";
        fn pin_update_c() -> c_int = "hash_ok(X4P(MFS_UPDATE), MFS_UPDATE_SIZE, MFS_UPDATE_SHA)";
        fn pin_pass_c() -> c_int = "hash_ok(X4P(MFS_PASS), MFS_PASS_SIZE, MFS_PASS_SHA)";
        fn pin_listener_c() -> c_int = "hash_ok(X4P(MFS_LISTENER), MFS_LISTENER_SIZE, MFS_LISTENER_SHA)";
        fn pin_select_c() -> c_int = "hash_ok(X4P(MFS_SELECT), MFS_SELECT_SIZE, MFS_SELECT_SHA)";
        fn pin_insert_c() -> c_int = "hash_ok(X4P(MFS_INSERT), MFS_INSERT_SIZE, MFS_INSERT_SHA)";
        fn pin_recompute_c() -> c_int = "hash_ok(X4P(MFS_RECOMPUTE), MFS_RECOMPUTE_SIZE, MFS_RECOMPUTE_SHA)";
        fn pin_cutscene_update_c() -> c_int =
            "hash_ok(X4P(MFS_CUTSCENE_UPDATE), MFS_CUTSCENE_UPDATE_SIZE, MFS_CUTSCENE_UPDATE_SHA)";
        fn pin_shot_update_c() -> c_int = "hash_ok(X4P(MFS_SHOT_UPDATE), MFS_SHOT_UPDATE_SIZE, MFS_SHOT_UPDATE_SHA)";
        fn pin_animated_update_c() -> c_int =
            "hash_ok(X4P(MFS_ANIMATED_UPDATE), MFS_ANIMATED_UPDATE_SIZE, MFS_ANIMATED_UPDATE_SHA)";
        fn pin_key_c() -> c_int = "hash_ok(X4P(MFS_KEY), MFS_KEY_SIZE, MFS_KEY_SHA)";
        fn pin_stop_first_c() -> c_int = "hash_ok(X4P(MFS_STOP_FIRST), MFS_STOP_FIRST_SIZE, MFS_STOP_FIRST_SHA)";
        fn pin_stop_cinematic_c() -> c_int =
            "hash_ok(X4P(MFS_STOP_CINEMATIC), MFS_STOP_CINEMATIC_SIZE, MFS_STOP_CINEMATIC_SHA)";
        fn pin_deactivate_c() -> c_int = "hash_ok(X4P(MFS_DEACTIVATE), MFS_DEACTIVATE_SIZE, MFS_DEACTIVATE_SHA)";
    }
    constants {
        PILOT_SLOTS = PLAYER_SLOTS;
        PSTK_ACTION = STOCK_ACTION;
        MFS_MAX = SCENES;
        MFS_CAMERAS = CAMERAS;
        MFS_LIST_MAX = LIST_STEPS;
        MFS_TREE_MAX = TREE_STEPS;
        MFS_HIDE_PRIORITY = HIDE_PRIORITY;
        MFS_KEY_ID = KEY_ID;
        MFS_KEY_STOP = input_action::proposed::STOP_CUTSCENE;
        MFS_KEY_MAP = input_action::proposed::MAP;
        MFS_KEY_LOCK_TARGET = input_action::proposed::CINEMATIC_CAMERA_LOCK_TARGET;
        MFS_KEY_LETTERBOX = input_action::proposed::LETTERBOX;
        MFS_KEY_SWITCH_CHANNEL = input_action::proposed::CINEMATIC_CAMERA_SWITCH_CHANNEL;
        MFS_ID = cutscene::ID;
        MFS_FULL = cutscene::FULL_SCREEN;
        MFS_LETTERBOX = cutscene::LETTERBOX;
        MFS_CINEMATIC = cutscene::CINEMATIC;
        MFS_ENTERED = cutscene::PRESENTATION_ENTERED;
        MFS_ABORTABLE = cutscene::ABORTABLE;
        MFS_SHOTS = cutscene::SHOTS;
        MFS_NODE_LEFT = shot_tree_node::proposed::LEFT;
        MFS_NODE_RIGHT = shot_tree_node::proposed::RIGHT;
        MFS_NODE_SHOT = shot_tree_node::proposed::SHOT;
        MFS_SHOT_CAMERA = shot_camera::OVERLAY_CAMERA;
        MFS_SHOT_ENVIRONMENT = shot_camera::ENVIRONMENT_CAMERA;
        MFS_SHOT_PLAYBACK = shot_camera::PLAYBACK;
        MFS_PLAYBACK_CUTSCENE = cutscene_shot::proposed::CUTSCENE;
        MFS_ACTIVITY = camera::ACTIVITY_TREE;
        MFS_ACTIVE = camera::ACTIVE;
        MFS_LIST = cutscene_manager::CUTSCENES;
        MFS_FINISHED = cutscene_manager::proposed::FINISHED;
        MFS_MANAGER = cutscene_manager::global::INSTANCE.rva;
        MFS_OVERLAY_VTABLE = overlay_camera::global::VTABLE.rva;
        MFS_ENVIRONMENT_VTABLE = environment_camera::global::VTABLE.rva;
        MFS_ENTER = ui::proposed::function::CINEMATIC_REGISTER_INPUTS.rva;
        MFS_INSERT = camera::proposed::function::ACTIVITY_TREE_INSERT.rva;
        MFS_RECOMPUTE = camera::proposed::rva::RECOMPUTE_ACTIVITY;
        MFS_SELECT = cutscene_manager::proposed::rva::SOUND_CAMERA;
        MFS_KEY = cutscene_manager::proposed::function::KEY_HANDLER.rva;
        MFS_CLIENT_KEY = game_client::function::ON_INPUT_ACTION.rva;
        MFS_RAISE = ui::proposed::function::LUA_EVENT_SINK_RAISE.rva;
    }
    layouts {
        type mfs_t = Scene { cutscene: cutscene, id: id, owner: owner, cameras: cameras, used: used, counted: counted, camera: camera };
        type mfs_fns = Functions { enter: enter, insert: insert, recompute: recompute, select: select, key: key, client_key: client_key, raise: raise };
    }
    c_includes {
        "presentation/ui/menus/md_fullscreen/c_kept.h";
    }
}
