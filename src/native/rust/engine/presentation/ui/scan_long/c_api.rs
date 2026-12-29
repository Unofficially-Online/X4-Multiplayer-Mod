//! What the C unit sees of scan long while C code still reads it (tools/dev/rust_shell.py): the state under
//! its C names, the functions pilot_native, pilot_slots, pilot_fire, pilot_bomb, pilot_present, render_rng,
//! ui_replay, the gate and the tests call, X4's can test and send through C's table scl_fn; and the C it
//! reads: pilot_stock's armed flag and fire records, the UI replay's slot players and families,
//! pilot_native's base, mode and frame time, the gate's counters, step time, input delay and threads, the
//! render's display offset, fx_clock's note.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, put, row, row_length};
use x4::data::{constants, game_parameters, player};
use x4::require::pin_ok;
use x4::{Address, CText, Row, image};

use super::state::STATE;
use super::types::{CHARGE_SOUND_OFFSET, DEFAULT_SCANNER_OFFSET, FULL_SECONDS, PLAYER_SLOTS, Slot};
use super::{
    charge_compute, charges_apply, lua_export, mode_read, module_arm, pins_verify, screens_restore,
    screens_set, status_write,
};

/// X4's can-scan-now test (player, argument) (C: scl_fns.can).
pub type CanFn = extern "C" fn(*mut c_void, *mut c_void) -> u8;
/// X4's send of the long-range scan (player) (C: scl_fns.send).
pub type SendFn = extern "C" fn(*mut c_void);
/// One step of X4's way from a ship to its scanner's sound (object) -> object.
pub type StepFn = extern "C" fn(*mut c_void) -> *mut c_void;
/// X4's start of the charge's sound (player, sound) (C: scl_fns.sound_start).
pub type SoundFn = extern "C" fn(*mut c_void, *mut c_void);
/// A test's display offset in steps (C: scl_offset_test).
pub type OffsetFn = extern "C" fn() -> f64;

/// The slots' count as C's state arrays name it (pilot_slots' PILOT_SLOTS).
const PILOT_SLOTS: usize = PLAYER_SLOTS as usize;

/// C's scl_fns: X4's can test and send (arming fills them; C tests fill stand-ins).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// Can this player scan now (player, argument).
    pub can: Option<CanFn>,
    /// The scan's send (player); clears the charging byte.
    pub send: Option<SendFn>,
    /// The long-range scanner a ship carries (0: none).
    pub scanner: Option<StepFn>,
    /// An equipment's macro (0: none).
    pub equipment_macro: Option<StepFn>,
    /// A scanner macro's defaults.
    pub defaults: Option<StepFn>,
    /// The charge's sound begins (player, sound); its voice goes into the player.
    pub sound_start: Option<SoundFn>,
    /// The charge's sound ends (player).
    pub sound_stop: Option<SendFn>,
}

impl Functions {
    /// No functions (before arming).
    pub const NONE: Self = Self {
        can: None,
        send: None,
        scanner: None,
        equipment_macro: None,
        defaults: None,
        sound_start: None,
        sound_stop: None,
    };

    /// The running image's functions (C: scl_arm's X4P casts).
    pub fn from_image() -> Self {
        let mut functions = Self {
            can: Some(player::proposed::function::CAN_LONG_RANGE_SCAN.as_c_fn()),
            send: Some(player::proposed::function::SEND_LONG_RANGE_SCAN.as_c_fn()),
            ..Self::NONE
        };
        if sound_pins() {
            functions.scanner = Some(player::pin::LRS_SHIP_SCANNER.as_c_fn());
            functions.equipment_macro = Some(player::pin::LRS_EQUIPMENT_MACRO.as_c_fn());
            functions.defaults = Some(player::function::LRS_SCANNER_DEFAULTS.as_c_fn());
            functions.sound_start = Some(player::function::LRS_CHARGE_SOUND.as_c_fn());
            functions.sound_stop = Some(player::function::LRS_CHARGE_SOUND_STOP.as_c_fn());
        }
        functions
    }
}

/// X4's five functions of the charge's sound are the ones read; else a scan stays silent, as before.
pub fn sound_pins() -> bool {
    pin_ok(&player::pin::LRS_SHIP_SCANNER)
        && pin_ok(&player::pin::LRS_EQUIPMENT_MACRO)
        && pin_ok(&player::function::LRS_SCANNER_DEFAULTS)
        && pin_ok(&player::function::LRS_CHARGE_SOUND)
        && pin_ok(&player::function::LRS_CHARGE_SOUND_STOP)
}

/// The sound's functions are set.
pub fn sound_set() -> bool {
    STATE.functions.get().sound_start.is_some()
}

/// The long-range scanner `ship` carries (null: none).
pub fn ship_scanner(ship: Address) -> Address {
    step(STATE.functions.get().scanner, ship)
}

/// The macro of `equipment` (null: none).
pub fn equipment_macro(equipment: Address) -> Address {
    step(STATE.functions.get().equipment_macro, equipment)
}

/// The defaults of a scanner's macro.
pub fn scanner_defaults(scanner_macro: Address) -> Address {
    step(STATE.functions.get().defaults, scanner_macro)
}

/// One of X4's three look-ups (set with sound_set).
fn step(function: Option<StepFn>, object: Address) -> Address {
    let function = function.expect("scl_fn's sound");
    Address::new(function(object.as_c().cast()) as usize)
}

/// X4's start of the charge's sound for `player_object`.
pub fn sound_start(player_object: Address, sound: Address) {
    let start = STATE.functions.get().sound_start.expect("scl_fn.sound_start");
    start(player_object.as_c().cast(), sound.as_c().cast());
}

/// X4's end of the charge's sound of `player_object`.
pub fn sound_stop(player_object: Address) {
    let stop = STATE.functions.get().sound_stop.expect("scl_fn.sound_stop");
    stop(player_object.as_c().cast());
}

/// X4's can test is set (C's `scl_fn.can` non-NULL).
pub fn can_set() -> bool {
    STATE.functions.get().can.is_some()
}

/// X4's can-scan-now test of `player_object` with `argument` (scl_fn.can).
pub fn can(player_object: Address, argument: Address) -> bool {
    let can = STATE.functions.get().can.expect("scl_fn.can");
    can(player_object.as_c().cast(), argument.as_c().cast()) != 0
}

/// X4's send of `player_object`'s scan (scl_fn.send, called unchecked as C).
pub fn send(player_object: Address) {
    let send = STATE.functions.get().send.expect("scl_fn.send");
    send(player_object.as_c().cast());
}

/// The test's display offset in steps (scl_offset_test()).
pub fn offset_test() -> f64 {
    let offset = STATE.offset_test.get().expect("scl_offset_test");
    offset()
}

/// The global the can test's argument is read from (X4B(pnat_base, SCL_CAN_ARG)).
pub fn can_argument_slot() -> Address {
    image::address_in(base(), player::global::LRS_CAN_ARGUMENT.rva)
}

/// pilot_stock's scl_armed.
pub fn armed() -> bool {
    armed_c() != 0
}

/// pilot_stock's scl_armed as C keeps it (an int: the rows print it).
pub fn armed_value() -> i32 {
    armed_c()
}

/// pilot_stock's scl_armed set (1 or 0).
pub fn armed_set(on: bool) {
    armed_set_c(flag(on));
}

/// Slot k's player as the UI replay names it (uirep_slot_player).
pub fn slot_player(k: u32) -> Address {
    slot_player_c(k)
}

/// Slot k's secondary trigger is down in this tick's record (pilot_stock's fire tick and fire2 flag).
pub fn secondary_held_now(k: u32) -> bool {
    secondary_held_now_c(k) != 0
}

/// The tick being issued (stats.issued).
pub fn issued() -> u64 {
    issued_c()
}

/// This client's own slot (stats.slot).
pub fn own_slot() -> u32 {
    own_slot_c()
}

/// A session runs (stats.active).
pub fn session_active() -> bool {
    session_active_c() != 0
}

/// This is the UI thread.
pub fn on_ui_thread() -> bool {
    on_ui_thread_c() != 0
}

/// The image or a test's stand-in region (pnat_base).
pub fn base() -> Address {
    base_c()
}

/// The step's game time (gate_step_dt: SETA scales it).
pub fn step_dt() -> f64 {
    step_dt_c()
}

/// The session's input delay in steps (pilot_delay).
pub fn delay_steps() -> f64 {
    delay_steps_c()
}

/// The render's display offset of this frame in steps (rdisp_display_offset).
pub fn display_offset() -> f64 {
    display_offset_c()
}

/// The frame thread is rendering a slot (render_rng's flag).
pub fn rendering_in_slot() -> bool {
    rendering_in_slot_c() != 0
}

/// The drawing thread's game time (pnat_fn.time); None when unset or it fails.
pub fn frame_time() -> Option<f64> {
    let mut now = 0.0f64;
    if frame_time_c(&mut now) != 0 { Some(now) } else { None }
}

/// The stock slots and the UI replay with its travel family are armed.
pub fn stock_and_travel() -> bool {
    stock_and_travel_c() != 0
}

/// X4's four pinned stretches of code hash as expected.
pub fn code_pinned() -> bool {
    code_pinned_c() != 0
}

/// The session's slot count (pilot_slot_count).
pub fn slot_count() -> u32 {
    slot_count_c()
}

/// The event X4 delivers now, null for none (event_order_now_event).
pub fn event_now() -> Address {
    event_now_c()
}

/// The slot whose player is the universe's now, 0 for none.
pub fn scope_slot() -> u32 {
    scope_slot_c()
}

/// Slot `k`'s player is the universe's until `scope_leave`; false: refused, nothing to leave (pslot_enter).
pub fn scope_enter(k: u32) -> bool {
    scope_enter_c(k) != 0
}

/// The universe's player is player 1 again (pslot_leave).
pub fn scope_leave(k: u32) {
    scope_leave_c(k);
}

/// The traffic is held at this step for the save of a player who comes in (mt_quiet): until two steps behind it.
pub fn quiet_at_a_save(tick: u64) -> bool {
    quiet_at_a_save_c(tick) != 0
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// scl_power_at for C: `*lost` written as C writes it (always).
fn power_at_c(t: f64, duration: f32, window: f64, lost: *mut c_int) -> f32 {
    let (power, was_lost) = charge_compute::power_at(t, duration, window);
    put(lost, flag(was_lost));
    power
}

/// scl_look for C: the row's length as snprintf counts it.
fn look_c(out: *mut c_char, capacity: usize, k: c_uint, now: f64) -> c_int {
    row_length(out, capacity, |row: &mut Row<'_>| status_write::look(row, k, now))
}

x4::c_api! {
    module "presentation/ui/scan_long" prefix x4scl;
    state {
        scl_slots: [Slot; PILOT_SLOTS] = STATE.slots;
        scl_fn: Functions = STATE.functions;
        scl_pins_checked: c_int = STATE.pins_checked;
        scl_starts: u64 = STATE.starts;
        scl_sends: u64 = STATE.sends;
        scl_lost: u64 = STATE.lost;
        scl_cancelled: u64 = STATE.cancelled;
        scl_refused: u64 = STATE.refused;
        scl_no_resource: u64 = STATE.no_resource;
        scl_sound_starts: u64 = STATE.sound_starts;
        scl_sound_voices: u64 = STATE.sound_voices;
        scl_sound_stops: u64 = STATE.sound_stops;
        scl_sound_none: u64 = STATE.sound_none;
        scl_last_tick: u64 = STATE.last_tick;
        scl_last_power: f32 = STATE.last_power;
        scl_offset_test: Option<extern "C" fn() -> f64> = STATE.offset_test;
        scl_ring_frames: Volatile<i64> = STATE.ring.frames;
        scl_ring_moved: Volatile<i64> = STATE.ring.moved;
        scl_ring_still: Volatile<i64> = STATE.ring.still;
        scl_ring_back: Volatile<i64> = STATE.ring.back;
        scl_ring_step_moved: Volatile<i64> = STATE.ring.step_moved;
        scl_ring_step_still: Volatile<i64> = STATE.ring.step_still;
        scl_ring_step_back: Volatile<i64> = STATE.ring.step_back;
        scl_ring_last: f32 = STATE.ring.last;
        scl_ring_step_last: f32 = STATE.ring.step_last;
        scl_why: CText = STATE.why;
        scl_delay_test: f64 = STATE.delay_test;
        scl_present_saved_charging: u8 = STATE.saved.charging;
        scl_present_saved_power: f32 = STATE.saved.power;
        scl_present_saved_duration: f32 = STATE.saved.duration;
        scl_present_saved_start: f64 = STATE.saved.start;
        scl_present_open: c_int = STATE.saved.open;
        scl_presented: Volatile<i64> = STATE.saved.presented;
        scl_ring_saved: f32 = STATE.saved.ring_power;
    }
    functions {
        fn scl_pins() -> c_int = flag(pins_verify::pins());
        fn scl_may_start(player: Address) -> c_int = flag(mode_read::may_start(player));
        fn scl_mode_on(slot: c_uint) -> c_int = flag(mode_read::mode_on(slot));
        fn scl_duration(k: c_uint, tick: u64) -> f32 = charge_compute::duration(k, tick);
        fn scl_power_at(t: f64, duration: f32, window: f64, lost: *mut c_int) -> f32 =
            power_at_c(t, duration, window, lost);
        fn scl_frame_slot(k: c_uint, now: f64) -> c_int = charges_apply::frame_slot(k, now);
        fn scl_present_enter(p1: Address, k: c_uint, now: f64) = screens_set::present_enter(p1, k, now);
        fn scl_ring_enter() -> c_int = flag(screens_set::ring_enter());
        fn scl_ring_leave(entered: c_int) = screens_restore::ring_leave(entered != 0);
        fn scl_present_leave(p1: Address) = screens_restore::present_leave(p1);
        fn scl_look(out: *mut c_char, capacity: usize, k: c_uint, now: f64) -> c_int =
            look_c(out, capacity, k, now);
        fn scl_arm() -> c_int = flag(module_arm::arm());
        fn scl_stop() = module_arm::stop();
        fn scl_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_scan_long = lua_export::scan_long;
        lua_scan_long_look = lua_export::scan_long_look;
        lua_scan_long_status = lua_export::scan_long_status;
    }
    imports {
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn armed_c() -> c_int = "scl_armed";
        fn armed_set_c(on: c_int) = "(void)(scl_armed = on)";
        fn slot_player_c(k: c_uint) -> Address = "(unsigned char *)(uintptr_t)uirep_slot_player(k)";
        fn secondary_held_now_c(k: c_uint) -> c_int =
            "pstk_fire_tick[k - 1] == stats.issued && pstk_fire2_on[k - 1]";
        fn issued_c() -> u64 = "stats.issued";
        fn own_slot_c() -> c_uint = "stats.slot";
        fn session_active_c() -> c_int = "stats.active != 0";
        fn on_ui_thread_c() -> c_int = "GetCurrentThreadId() == ui_thread";
        fn base_c() -> Address = "pnat_base";
        fn step_dt_c() -> f64 = "gate_step_dt()";
        fn delay_steps_c() -> f64 = "(double)pilot_delay";
        fn display_offset_c() -> f64 = "rdisp_display_offset()";
        fn rendering_in_slot_c() -> c_int = "render_rng_in_slot != 0";
        fn frame_time_c(now: *mut f64) -> c_int = "pnat_fn.time && pnat_fn.time(now)";
        fn stock_and_travel_c() -> c_int = "pnat_armed && pnat_mode == PNAT_MODE_STOCK && uirep_armed && (uirep_families & UIREP_FAMILY_TRAVEL)";
        fn code_pinned_c() -> c_int = "hash_ok(X4P(SCL_CAN), SCL_CAN_PIN, SCL_CAN_SHA) && hash_ok(X4P(SCL_SEND), SCL_SEND_PIN, SCL_SEND_SHA) && hash_ok(X4P(SCL_CHARGE), SCL_CHARGE_PIN, SCL_CHARGE_SHA) && hash_ok(X4P(SCL_POWER_SITE), SCL_POWER_SITE_PIN, SCL_POWER_SITE_SHA)";
        fn slot_count_c() -> c_uint = "pilot_slot_count";
        fn event_now_c() -> Address = "event_order_now_event";
        fn quiet_at_a_save_c(tick: u64) -> c_int = "mt_quiet(tick)";
        fn scope_slot_c() -> c_uint = "pstk_scope_slot";
        fn scope_enter_c(k: c_uint) -> c_int = "pslot_enter(k)";
        fn scope_leave_c(k: c_uint) = "(void)pslot_leave(k)";
    }
    constants {
        SCL_ACTIVITY = player::ACTIVITY;
        SCL_SCAN = player::proposed::ACTIVITY_LONG_RANGE_SCAN;
        SCL_RESOURCE = player::LRS_RESOURCE;
        SCL_CHARGING = player::LRS_CHARGING;
        SCL_POWER = player::SCAN_PROGRESS;
        SCL_CAN = player::proposed::function::CAN_LONG_RANGE_SCAN.rva;
        SCL_CAN_ARG = player::global::LRS_CAN_ARGUMENT.rva;
        SCL_SEND = player::proposed::function::SEND_LONG_RANGE_SCAN.rva;
        SCL_VOICE = player::LRS_CHARGE_VOICE;
        SCL_DEFAULTS = player::global::LRS_DEFAULTS.rva;
        SCL_DEFAULT_SCANNER = DEFAULT_SCANNER_OFFSET;
        SCL_SOUND = CHARGE_SOUND_OFFSET;
        SCL_START = player::global::LRS_CHARGE_START.rva;
        SCL_DURATION = player::global::LRS_CHARGE_DURATION.rva;
        SCL_SETTINGS = game_parameters::global::INSTANCE.rva;
        SCL_DURATION_MIN = game_parameters::proposed::LRS_DURATION_MIN;
        SCL_DURATION_MAX = game_parameters::proposed::LRS_DURATION_MAX;
        SCL_CHARGE = player::proposed::function::START_LRS_CHARGE.rva;
        SCL_POWER_SITE = player::proposed::UPDATE_LRS_POWER_SITE;
        SCL_FULL_GLOBAL = constants::global::CONSTANT_LRS_FULL_SECONDS.rva;
        SCL_FULL = FULL_SECONDS;
        PILOT_SLOTS = PLAYER_SLOTS;
    }
    layouts {
        type scl_slot_t = Slot { charging: charging, held: held, start: start, duration: duration };
        type scl_fns = Functions { can: can, send: send, scanner: scanner, equipment_macro: equipment_macro,
            defaults: defaults, sound_start: sound_start, sound_stop: sound_stop };
    }
}
