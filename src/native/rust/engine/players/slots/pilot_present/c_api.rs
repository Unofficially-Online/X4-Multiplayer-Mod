//! What the C unit sees of pilot present (tools/dev/rust_shell.py): the umbrella's variables under their C names
//! (the parts still in C read and write them there, as do the tests and the modules inside the scope), the
//! thread's RNG word hold and put back; the neighbours' C it reads; X4's functions as C's typed pointers.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::*;
use x4::guard::{ExceptionInfo, Verdict};
use x4::{Address, CText, Row, data};

use super::state::STATE;
use super::{anchor_apply, anchor_restore, fault_filter, fault_restore, rng_latch, rng_restore};
use super::{plan_find, plan_restore, plan_set, status_write};

/// The bytes of the image's SIM and DEVICE regions a scope keeps (virtual_players' VPL_BLOCK_MAX).
pub const VPL_BLOCK_MAX: usize = 0x600;

/// The 9.00 image's span from its base (virtual_players' VPL_IMAGE_SPAN).
pub const VPL_IMAGE_SPAN: usize = 0x6fa_9000;

/// The image the gate verified (C's `image`).
pub fn image_base() -> Address {
    Address::new(x4::image::base() as usize)
}

/// The fault text as C's `pres_fault_text` (the array as a `const char *`).
pub fn fault_text() -> CText {
    CText::from_c(STATE.fault_text.as_ptr().cast())
}

/// One of X4's functions of one object called with it.
pub fn call_object(function: ObjectFn, object: Address) {
    function(object.as_c().cast::<c_void>());
}

/// X4's sound update XSfx::Base::Move (self), or a test's.
pub type SoundMoveFn = extern "C" fn(*mut c_void);
/// X4's listener U::Player (player, 0), or a test's.
pub type ListenerFn = extern "C" fn(*mut c_void, u8);
/// player_settings' per-slot hook (1 at the end of the enter, 0 at the start of the leave).
pub type SettingsHook = extern "C" fn(c_int);
/// One of X4's two game plan handlers (the UI manager's presenter).
pub type PlanFn = extern "C" fn(*mut c_void);
/// An X4 function of one object (the UI move, the refill, the anchors, the picks).
pub type ObjectFn = extern "C" fn(*mut c_void);
/// An X4 function answering an ID (GetPlayerOccupiedShipID, ...ControlledShipID, ...ZoneID).
pub type IdFn = extern "C" fn() -> u64;
/// X4's view-cache ancestor lookup (component, out, class, 0).
pub type AncestorFn = extern "C" fn(*mut c_void, *mut *mut c_void, c_int, c_char) -> *mut *mut c_void;

/// Windows' EXCEPTION_POINTERS as the C guards hand it to pres_fault_filter (read through ExceptionInfo).
#[repr(C)]
pub struct ExceptionPointers {
    /// The EXCEPTION_RECORD.
    pub record: *mut c_void,
    /// The CONTEXT.
    pub context: *mut c_void,
}

/// X4's functions the scope and the entries call (C's pres_fns; tests fill it).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// UI::CUIController's move.
    pub ui_move: Option<ObjectFn>,
    /// The camera's view-bank refill.
    pub refill: Option<ObjectFn>,
    /// The universe's UI anchor connect.
    pub anchors: Option<ObjectFn>,
    /// GetPlayerOccupiedShipID.
    pub occupied: Option<IdFn>,
    /// GetPlayerControlledShipID.
    pub controlled: Option<IdFn>,
    /// GetPlayerZoneID.
    pub zone: Option<IdFn>,
    /// The view-cache ancestor lookup.
    pub ancestor: Option<AncestorFn>,
    /// The frame pick.
    pub pick: Option<ObjectFn>,
    /// The click's pick.
    pub click: Option<ObjectFn>,
}

impl Functions {
    /// No function set (C's zeroed static).
    pub const NONE: Functions = Functions {
        ui_move: None,
        refill: None,
        anchors: None,
        occupied: None,
        controlled: None,
        zone: None,
        ancestor: None,
        pick: None,
        click: None,
    };
}

/// pilot_hud_zone's part of the present row at the row's end (phz_status).
pub fn hud_zone_status(rest: &mut [u8]) -> c_int {
    hud_zone_status_c(rest.as_mut_ptr().cast(), rest.len())
}

/// Append the room scanner counts between the zone and transit fragments.
pub fn hud_rooms_status(rest: &mut [u8]) -> c_int {
    hud_rooms_status_c(rest.as_mut_ptr().cast(), rest.len())
}

/// pilot_transit's part of the present row at the row's end (ptran_row: the gate's effect, the field's).
pub fn transit_status(rest: &mut [u8]) -> c_int {
    transit_status_c(rest.as_mut_ptr().cast(), rest.len())
}

/// pilot_eye's part of the present row at the row's end (peye_status).
pub fn eye_status(rest: &mut [u8]) -> c_int {
    eye_status_c(rest.as_mut_ptr().cast(), rest.len())
}

/// pilot_walk_camera's part of the present row at the row's end (pwcam_status).
pub fn walk_camera_status(rest: &mut [u8]) -> c_int {
    walk_camera_status_c(rest.as_mut_ptr().cast(), rest.len())
}

/// The presentation scope is open on the calling thread's side (C's pres_open).
pub fn is_open() -> bool {
    scope_open() != 0
}

/// Opens the presentation scope (pres_enter, the scope part); false when it did not open.
pub fn scope_enter() -> bool {
    scope_enter_c() != 0
}

/// The calling thread's simulation RNG word (virtual_players' vps_rng_word); None when it is not set or answers
/// NULL.
pub fn thread_rng_word() -> Option<Word<u64>> {
    Word::from_c(rng_word())
}

x4::c_api! {
    module "players/slots/pilot_present" prefix x4pres;
    state {
        pres_sound: c_int = STATE.sound.on;
        pres_sound_installed: c_int = STATE.sound.installed;
        pres_sound_original: Option<extern "C" fn(*mut c_void)> = STATE.sound.original;
        pres_listener_fn: Option<extern "C" fn(*mut c_void, u8)> = STATE.sound.listener;
        pres_fn: Functions = STATE.functions;
        pres_armed: c_int = STATE.lifecycle.armed;
        pres_active: c_int = STATE.lifecycle.active;
        pres_paused: c_int = STATE.lifecycle.paused;
        pres_ui_installed: c_int = STATE.lifecycle.ui_installed;
        pres_refill_installed: c_int = STATE.lifecycle.refill_installed;
        pres_pick_installed: c_int = STATE.lifecycle.pick_installed;
        pres_pins_checked: c_int = STATE.lifecycle.pins_checked;
        pres_hud: c_int = STATE.lifecycle.hud;
        pres_anchor_moved: c_int = STATE.lifecycle.anchor_moved;
        pres_room_attention_saved: c_int = STATE.saves.room_attention;
        pres_room_view_attention_saved: c_int = STATE.saves.room_view_attention;
        pres_diff_ready: c_int = STATE.diff_ready;
        pres_main_at: Address = STATE.saves.main_at;
        pres_main_parent_saved: Address = STATE.saves.main_parent;
        pres_main_attention_saved: c_int = STATE.saves.main_attention;
        pres_diff_text: [c_char; 3584] = STATE.diff_text;
        pres_restored: c_int = STATE.lifecycle.restored;
        pres_slot: c_uint = STATE.lifecycle.slot;
        pres_stage: CText = STATE.lifecycle.stage;
        pres_why: CText = STATE.lifecycle.why;
        pres_refused_region: CText = STATE.lifecycle.refused_region;
        pres_fault_text: [c_char; 48] = STATE.fault_text;
        pres_fault_detail: [c_char; 640] = STATE.fault_detail;
        pres_saved: [u8; VPL_BLOCK_MAX] = STATE.saves.block;
        pres_player_saved: [u8; 64] = STATE.saves.player;
        pres_camera: Address = STATE.saves.camera;
        pres_parent_saved: Address = STATE.saves.parent;
        pres_view_parent_saved: Address = STATE.saves.view_parent;
        pres_view_at: Address = STATE.saves.view_at;
        pres_vector_saved: [Address; 3] = STATE.saves.vector;
        pres_position_saved: c_int = STATE.saves.position;
        pres_target_set: c_int = STATE.saves.target_set;
        pres_settings_hook: Option<extern "C" fn(c_int)> = STATE.lifecycle.settings_hook;
        pres_local_target: u64 = STATE.saves.local_target;
        pres_targets: Volatile<i64> = STATE.counts.targets;
        pres_walk_hud: c_int = STATE.lifecycle.walk_hud;
        pres_walk_scopes: Volatile<i64> = STATE.counts.walk_scopes;
        pres_covers: Volatile<i64> = STATE.counts.covers;
        pres_plan_fn: [Option<extern "C" fn(*mut c_void)>; 2] = STATE.plan.handlers;
        pres_plan_state: c_int = STATE.plan.state;
        pres_plan_first: c_int = STATE.plan.first;
        pres_plan_changes: Volatile<i64> = STATE.counts.plan_changes;
        pres_plan_faults: Volatile<i64> = STATE.counts.plan_faults;
        pres_plan_unreadable: Volatile<i64> = STATE.counts.plan_unreadable;
        pres_plan_kicks: Volatile<i64> = STATE.counts.plan_kicks;
        pres_plan_kicked: c_uint = STATE.plan.kicked;
        pres_plan_kick_due: u64 = STATE.plan.kick_due_tick;
        pres_site_patched: [u8; 5] = STATE.site_patched;
        pres_pick_patched: [u8; 5] = STATE.pick_patched;
        pres_started_tick: u64 = STATE.lifecycle.started_tick;
        pres_asked_ship: u64 = STATE.asked_ship;
        pres_asked_controlled: u64 = STATE.asked_controlled;
        pres_asked_zone: u64 = STATE.asked_zone;
        pres_scopes: Volatile<i64> = STATE.counts.scopes;
        pres_ui: Volatile<i64> = STATE.counts.ui;
        pres_render: Volatile<i64> = STATE.counts.render;
        pres_local: Volatile<i64> = STATE.counts.local;
        pres_refills: Volatile<i64> = STATE.counts.refills;
        pres_picks: Volatile<i64> = STATE.counts.picks;
        pres_clicks: Volatile<i64> = STATE.counts.clicks;
        pres_menu_clicks: Volatile<i64> = STATE.counts.menu_clicks;
        pres_refused: Volatile<i64> = STATE.counts.refused;
        pres_refused_player: Volatile<i64> = STATE.counts.refused_player;
        pres_faults: Volatile<i64> = STATE.counts.faults;
        pres_skipped: Volatile<i64> = STATE.counts.skipped;
        pres_anchor_moves: Volatile<i64> = STATE.counts.anchor_moves;
        pres_rng_moved: Volatile<i64> = STATE.counts.rng_moved;
    }
    functions {
        fn pres_rng_hold(word: *mut u64) -> *mut u64 =
            rng_latch::latch_into(Word::from_c(word).expect("word")).map_or(core::ptr::null_mut(), Word::as_ptr);
        fn pres_rng_back(rng: *mut u64, word: u64) = rng_restore::restore(Word::from_c(rng), word);
        fn pres_sound_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::sound);
        fn pres_source_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::source);
        fn pres_play_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::play);
        fn psctx_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::context);
        fn pres_status(out: *mut c_char, capacity: usize) -> c_int =
            status_write::present(&mut Row::begin_c(out, capacity));
        fn pres_fault_filter(info: *mut ExceptionPointers, entry: *const c_char) -> c_int =
            match fault_filter::filter(&ExceptionInfo::from_c(info).expect("info"), CText::from_c(entry)) {
                Verdict::Handle => 1,
                Verdict::Search => 0,
            };
        fn pres_fault_stop() = fault_restore::fault_stop();
        fn pres_anchor_check() -> c_int = flag(anchor_apply::anchor_check());
        fn pres_anchor_home() = anchor_restore::anchor_home();
        fn pres_plan_presenter(flag: *mut u8) -> *mut u8 = match plan_find::presenter() {
            Some((presenter, byte)) => {
                Word::from_c(flag).expect("flag").set(byte);
                presenter.as_c()
            }
            None => core::ptr::null_mut(),
        };
        fn pres_plan_set(firstperson: c_int, scoped: c_int) = plan_set::set(firstperson != 0, scoped != 0);
        fn pres_plan_home() = plan_restore::plan_home();
        fn pres_plan_canon() = plan_set::canon();
        fn pres_before_sound() = crate::perf::background::window::before_sound();
        fn pres_sound_keep(manager: *mut c_void) -> c_int =
            flag(crate::perf::pipe_sound::keep(Opaque::of_value(manager as usize)));
    }
    imports {
        fn rng_word() -> *mut u64 = "(vps_rng_word ? vps_rng_word() : NULL)";
        fn native_base() -> Address = "pnat_base";
        fn p1() -> Address = "pslot_p1";
        fn anchor_placed(universe: Address, k: c_uint) -> c_int = "pres_anchor_placed(universe, &pslots[k])";
        fn scope_open() -> c_int = "(int)pres_open";
        fn scope_enter_c() -> c_int = "pres_enter()";
        fn scope_leave() = "pres_leave()";
        fn stop_presenting(why: CText) = "pres_stop_presenting(why)";
        fn stop() = "pres_stop()";
        fn gate_slot() -> c_uint = "stats.slot";
        fn foot_armed() -> c_int = "pfoot_armed";
        fn stock_scope_slot() -> c_uint = "pstk_scope_slot";
        fn foot_walking() -> c_int = "pfoot_state == PFOOT_WALKING";
        fn foot_sitting() -> c_int = "(pfoot_state == PFOOT_SEATED || pfoot_state == PFOOT_DOCKED || pfoot_state == PFOOT_POST)";
        fn sound_scopes() -> i64 = "pres_sound_scopes";
        fn sound_plain() -> i64 = "pres_sound_plain";
        fn sound_listener() -> i64 = "pres_sound_listener";
        fn sound_faults() -> i64 = "pres_sound_faults";
        fn sound_listen() = "pres_sound_listen()";
        fn sound_unlisten() = "pres_sound_unlisten()";
        fn source_on() -> c_int = "pres_source";
        fn source_installed() -> c_int = "pres_source_installed";
        fn source_starts() -> i64 = "pres_source_starts";
        fn source_moved() -> i64 = "pres_source_moved";
        fn source_kept() -> i64 = "pres_source_kept";
        fn source_parked() -> i64 = "pres_source_parked";
        fn stop_installed() -> c_int = "pres_stop_installed";
        fn stop_calls() -> i64 = "pres_stop_calls";
        fn stop_moved() -> i64 = "pres_stop_moved";
        fn stop_parked() -> i64 = "pres_stop_parked";
        fn warn_refused() -> c_int = "pres_warn_refused";
        fn warn_installed() -> c_int = "pres_warn_installed";
        fn warn_dropped() -> u64 = "pres_warn_dropped()";
        fn play_on() -> c_int = "pres_play";
        fn play_installed() -> c_int = "pres_play_installed";
        fn play_starts() -> i64 = "pres_play_starts";
        fn play_deferred() -> i64 = "pres_play_deferred";
        fn context_on() -> c_int = "psctx";
        fn context_installed() -> c_int = "psctx_installed";
        fn context_starts() -> i64 = "psctx_starts";
        fn context_stops() -> i64 = "psctx_stops";
        fn context_faults() -> i64 = "psctx_faults";
        fn context_ship_id() -> u64 = "psctx_ship_id";
        fn foot_scopes() -> i64 = "pres_foot_scopes";
        fn foot_moved() -> i64 = "pres_foot_moved";
        fn hud_zone_status_c(out: *mut c_char, capacity: usize) -> c_int = "phz_status(out, capacity)";
        fn hud_rooms_status_c(out: *mut c_char, capacity: usize) -> c_int = "phr_status(out, capacity)";
        fn transit_status_c(out: *mut c_char, capacity: usize) -> c_int = "ptran_row(out, capacity)";
        fn eye_status_c(out: *mut c_char, capacity: usize) -> c_int = "peye_status(out, capacity)";
        fn walk_camera_status_c(out: *mut c_char, capacity: usize) -> c_int = "pwcam_status(out, capacity)";
    }
    constants {
        VPL_BLOCK_MAX = VPL_BLOCK_MAX;
        VPL_IMAGE_SPAN = VPL_IMAGE_SPAN;
        PRES_CHAIN_MAX = fault_filter::CHAIN_MAX;
        PRES_UI_ANCHOR = data::universe::proposed::UI_ANCHOR;
        PRES_CAMERA_SCENE = data::universe::proposed::CAMERA_ANCHOR;
        PRES_CAMERA = data::universe::proposed::PLAYER_CAMERA;
        PRES_MODE = data::camera::MODE;
        PRES_UI_MANAGER = data::ui_manager::global::INSTANCE.rva;
        PRES_PLAN_FLAG = data::ui_presenter::proposed::FIRST_PERSON;
        PEYE_POSITION = data::player::CONTROL_POSITION;
        PEYE_POSITION_NONE = data::player::global::CONTROL_POSITION_NONE.rva;
    }
    layouts {
        type EXCEPTION_POINTERS = ExceptionPointers { ExceptionRecord: record, ContextRecord: context };
        type pres_fns = Functions { ui_move: ui_move, refill: refill, anchors: anchors, occupied: occupied,
                                    controlled: controlled, zone: zone, ancestor: ancestor, pick: pick,
                                    click: click };
    }
}
