//! What the C unit sees of the HUD events while C code still reads it (tools/dev/rust_shell.py), the calls into
//! X4 with their C shapes, and the neighbours: pilot_present, pilot_native, pilot_stock, ui_missions (all C).
use core::ffi::{CStr, c_char, c_int, c_uint};

use x4::c::{Opaque, flag, refer, row};
use x4::data::{
    event_source, game_client, memory, mission_manager, mission_objective_hint_update_event, ui_controller,
};
use x4::{Address, CText, Component, image};

use super::state::STATE;
use super::types::{FLIGHT_STARTED, FLIGHT_STOPPED, HINT_BYTES, HINT_MISSION, KINDS, RADAR, SHIP, WEAPONS};
use super::{event_apply, lua_export, mission_apply, pins_verify, status_write};

/// Slots 1..N (pilot_inputs' PILOT_SLOTS).
pub const SLOTS: u32 = 8;
/// Entries of the C table hudev_pins_list (kept C data until pin facts exist for its two inner sites).
pub const PINS: u32 = 4;
/// Entries of the C table hudev_mission_pins_list.
pub const MISSION_PINS: u32 = 3;

/// X4's name view {text, length} the raise takes (C: hudev_view).
#[repr(C)]
pub struct NameView {
    /// The name's first character.
    pub text: *const c_char,
    /// Its length without the NUL.
    pub length: usize,
}

/// X4's raise (UI controller slot 64): the controller, the name, named (C: hudev_raise_fn).
type RaiseLuaEvent = extern "C" fn(Option<Component>, *const NameView, u8) -> u8;
/// X4's radar event (UI controller slot 77): the controller, on (C: hudev_radar_fn).
type TellRadar = extern "C" fn(Option<Component>, u8);
/// X4's mission info update post: the manager, 0, 0.
type PostInfoUpdate = extern "C" fn(Option<Component>, u8, u8);
/// X4's SMem::Allocate(size, -, -, -, alignment).
type Allocate = extern "C" fn(usize, usize, usize, usize, c_uint) -> Opaque;
/// X4's EventSource::PostEvent(source, event, time, immediate).
type PostEvent = extern "C" fn(Option<Component>, Option<Component>, f64, u8);

/// The functions a test hands over in place of X4's (C: hudev_mission_fns; read through hudev_mission_test).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MissionFunctions {
    /// The mission info update post.
    pub info: Option<PostInfoUpdate>,
    /// The allocator.
    pub allocate: Option<Allocate>,
    /// PostEvent.
    pub post: Option<PostEvent>,
    /// The game time now.
    pub now: Option<extern "C" fn(*mut f64) -> c_int>,
    /// The mission manager.
    pub manager: Option<extern "C" fn() -> Opaque>,
    /// The presentation scope's enter.
    pub enter: Option<extern "C" fn() -> c_int>,
    /// Its leave.
    pub leave: Option<extern "C" fn()>,
}

/// A C test's table of functions (C: `const hudev_mission_fns *`), held as a value by the state.
pub type MissionTable = *const MissionFunctions;

/// No test table (C's NULL).
pub const NO_TABLE: MissionTable = core::ptr::null();

/// The calls of one hud_mission: a test's table, or X4's functions and the neighbours' (C: `f`).
#[derive(Clone, Copy)]
pub struct Mission(Option<MissionFunctions>);

impl Mission {
    /// The test's table when one is set, else X4's (C: `hudev_mission_test ? hudev_mission_test : &x4`).
    pub fn current() -> Mission {
        Mission(refer(STATE.mission_test.get()).copied())
    }

    /// The mission manager (C: f->manager()).
    pub fn manager(self) -> Option<Component> {
        match self.0 {
            Some(test) => {
                Address::new(test.manager.expect("hudev_mission_test manager")().value()).component()
            }
            None => mission_manager_c().component(),
        }
    }

    /// The game time now into `now`; whether there is one (C: f->now(&now)).
    pub fn now(self, now: &mut f64) -> bool {
        match self.0 {
            Some(test) => test.now.expect("hudev_mission_test now")(now) != 0,
            None => time_now(now) != 0,
        }
    }

    /// The presentation scope of this client's slot opened (C: f->enter()).
    pub fn enter(self) -> bool {
        match self.0 {
            Some(test) => test.enter.expect("hudev_mission_test enter")() != 0,
            None => present_enter() != 0,
        }
    }

    /// The presentation scope closed (C: f->leave()).
    pub fn leave(self) {
        match self.0 {
            Some(test) => test.leave.expect("hudev_mission_test leave")(),
            None => present_leave(),
        }
    }

    /// X4's mission info update on the manager (C: f->info(m, 0, 0)).
    pub fn info(self, manager: Component) {
        let info = match self.0 {
            Some(test) => test.info.expect("hudev_mission_test info"),
            None => mission_manager::proposed::function::POST_INFO_UPDATE.as_c_fn::<PostInfoUpdate>(),
        };
        info(Some(manager), 0, 0);
    }

    /// X4's allocation of `bytes` at `alignment` (C: f->allocate(size, 0, 0, 0, alignment)).
    pub fn allocate(self, bytes: usize, alignment: u32) -> Option<Component> {
        let allocate = match self.0 {
            Some(test) => test.allocate.expect("hudev_mission_test allocate"),
            None => memory::function::ALLOCATE.as_c_fn::<Allocate>(),
        };
        Address::new(allocate(bytes, 0, 0, 0, alignment).value()).component()
    }

    /// PostEvent of `event` on the manager at `now`, immediate (C: f->post(m, event, now, 1)).
    pub fn post(self, manager: Component, event: Address, now: f64) {
        let post = match self.0 {
            Some(test) => test.post.expect("hudev_mission_test post"),
            None => event_source::function::POST_EVENT.as_c_fn::<PostEvent>(),
        };
        post(Some(manager), event.component(), now, 1);
    }
}

/// The test's controller when a test set one (its NULL as address 0), else None (C: hudev_controller_test()).
pub fn controller_of_test() -> Option<Address> {
    STATE.controller_test.get().map(|test| Address::new(test().value()))
}

/// C's `image != NULL`.
pub fn image_mapped() -> bool {
    !image::base().is_null()
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// X4's raise of the Lua event `name` on `controller`, named (the call C makes under its guard).
pub fn raise_lua_event(controller: Component, name: &CStr) -> u8 {
    let view = NameView { text: name.as_ptr(), length: name.to_bytes().len() };
    let raise = ui_controller::proposed::function::RAISE_LUA_EVENT.as_c_fn::<RaiseLuaEvent>();
    raise(Some(controller), &raw const view, 1)
}

/// X4 tells every HUD script the radar is `on` or off (the call C makes under its guard).
pub fn tell_radar(controller: Component, on: bool) {
    let tell = ui_controller::proposed::function::TELL_RADAR.as_c_fn::<TellRadar>();
    tell(Some(controller), u8::from(on));
}

/// The eight bytes at `at` by the gate's sample read, 0 when it fails (C: sample_read(at, &id, 8)).
pub fn sample_read_u64(at: Address) -> u64 {
    let mut value = 0u64;
    sample_read_c(at, &raw mut value);
    value
}

/// The RNG word held around the posts: its place and the word (C: pres_rng_hold(&word)).
pub fn rng_hold() -> (Address, u64) {
    let mut word = 0u64;
    let rng = rng_hold_c(&raw mut word);
    (rng, word)
}

/// The game time now (C: pnat_time_tls(&now)).
fn time_now(now: &mut f64) -> c_int {
    time_now_c(now)
}

x4::c_api! {
    module "presentation/ui/hud_events" prefix x4hudev;
    state {
        hudev_checked: c_int = STATE.checked;
        hudev_ok: c_int = STATE.ok;
        hudev_why: CText = STATE.why;
        hudev_raised: [u64; 7] = STATE.raised;
        hudev_refused: u64 = STATE.refused;
        hudev_own_slot_test: Option<extern "C" fn() -> c_int> = STATE.own_slot_test;
        hudev_controller_test: Option<extern "C" fn() -> Opaque> = STATE.controller_test;
        hudev_mission_test: *const MissionFunctions = STATE.mission_test;
        hudev_mission_checked: c_int = STATE.mission_checked;
        hudev_mission_ok: c_int = STATE.mission_ok;
        hudev_missions: u64 = STATE.missions;
        hudev_mission_shown: u64 = STATE.mission_shown;
    }
    functions {
        fn hudev_pins() -> c_int = flag(pins_verify::pins());
        fn hudev_mission_pins() -> c_int = flag(pins_verify::mission_pins());
        fn hudev_raise(kind: c_int) -> c_int = flag(event_apply::raise(kind));
        fn hudev_mission() -> c_int = flag(mission_apply::mission());
        fn hudev_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_hud_event = lua_export::hud_event;
        lua_hud_mission = lua_export::hud_mission;
        lua_hud_event_status = lua_export::hud_event_status;
    }
    imports {
        fn own_slot() -> u32 = "stats.slot";
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn pin_listed_ok(i: u32) -> c_int = "hash_ok(X4P(hudev_pins_list[i].rva), hudev_pins_list[i].size, hudev_pins_list[i].sha)";
        fn mission_pin_listed_ok(i: u32) -> c_int = "hash_ok(X4P(hudev_mission_pins_list[i].rva), hudev_mission_pins_list[i].size, hudev_mission_pins_list[i].sha)";
        fn mission_manager_c() -> Address = "uimis_manager(UIMIS_MISSION_MANAGER)";
        fn time_now_c(now: *mut f64) -> c_int = "pnat_time_tls(now)";
        fn present_enter() -> c_int = "pres_enter()";
        fn present_leave() = "pres_leave()";
        fn scope_slot() -> u32 = "pstk_scope_slot";
        fn present_open() -> c_int = "pres_open";
        fn rng_hold_c(word: *mut u64) -> Address = "(unsigned char *)pres_rng_hold(word)";
        fn rng_back(rng: Address, word: u64) = "pres_rng_back((uint64_t *)rng, word)";
        fn sample_read_c(at: Address, out: *mut u64) -> c_int = "sample_read((const void *)at, out, 8)";
    }
    constants {
        PILOT_SLOTS = SLOTS;
        HUDEV_PIN_COUNT = PINS;
        HUDEV_MISSION_PIN_COUNT = MISSION_PINS;
        HUDEV_KINDS = KINDS;
        HUDEV_WEAPONS = WEAPONS;
        HUDEV_SHIP = SHIP;
        HUDEV_FLIGHT_STARTED = FLIGHT_STARTED;
        HUDEV_FLIGHT_STOPPED = FLIGHT_STOPPED;
        HUDEV_RADAR = RADAR;
        HUDEV_UI = game_client::global::INSTANCE.rva;
        HUDEV_UI_CELL = x4::data::game_client::UI_CONTROLLER_CELL;
        HUDEV_HINT_SIZE = HINT_BYTES;
        HUDEV_HINT_MISSION = HINT_MISSION;
        HUDEV_RAISE = ui_controller::proposed::function::RAISE_LUA_EVENT.rva;
        HUDEV_RAISE_SLOT = ui_controller::proposed::slot::RAISE_LUA_EVENT.offset();
        HUDEV_RADAR_TELL = ui_controller::proposed::function::TELL_RADAR.rva;
        HUDEV_RADAR_SLOT = ui_controller::proposed::slot::TELL_RADAR.offset();
        HUDEV_VTABLE = ui_controller::global::VTABLE.rva;
        HUDEV_INFO = mission_manager::proposed::function::POST_INFO_UPDATE.rva;
        HUDEV_ALLOCATE = memory::function::ALLOCATE.rva;
        HUDEV_POST = event_source::function::POST_EVENT.rva;
        HUDEV_HINT = mission_objective_hint_update_event::global::VTABLE.rva;
        HUDEV_HINT_TYPE = mission_objective_hint_update_event::proposed::rva::GET_TYPE;
        MPP_MGR_ACTIVE = mission_manager::ACTIVE_ID;
    }
    layouts {
        type hudev_mission_fns = MissionFunctions { info: info, allocate: allocate, post: post, now: now, manager: manager, enter: enter, leave: leave };
    }
}
