//! What the C unit sees of HUD weapons while C code still reads it (tools/dev/rust_shell.py): the state under its C
//! names (kept C's page, sites and install write it; the tests set the seams and counters), the two tests X4 calls
//! through the trampolines, the tick check, the stop's kept C restore, and the neighbours: pilot_stock (the
//! capturing slot), the pins' table and the sites' call bytes (types.h, c_kept_call.h).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, row};
use x4::call::IsClassByte;
use x4::data::{component, defensible, player_shoot_controller, ship, universe, weapon};
use x4::{Address, CText};

use super::state::STATE;
use super::types::{PIN_COUNT, PLAYER_SLOTS, SHIP_DEPTH, SITES};
use super::{answer_resolve, hook_arm, lua_export, sites_verify, status_write};

/// One of X4's two tests (weapon) -> active (C: hudw_test_fn).
pub type TestFn = extern "C" fn(*mut c_void) -> u8;
/// X4's lazy refill (gun, now) -> may fire (C: hudw_refill_fn).
pub type RefillFn = extern "C" fn(*mut c_void, f64) -> u8;
/// A test's occupied ship (C: hudw_ship_test).
pub type ShipTest = extern "C" fn() -> *mut u8;

/// C's hudw_functions: X4's primary and secondary tests and its refill (the pins fill them; C tests fill fakes).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// The primary active test.
    pub primary: Option<TestFn>,
    /// The secondary active test.
    pub secondary: Option<TestFn>,
    /// The lazy refill.
    pub refill: Option<RefillFn>,
}

impl Functions {
    /// No tests (before the pins).
    pub const NONE: Self = Self { primary: None, secondary: None, refill: None };
}

/// X4's primary test of the weapon (hudw_fn.primary, called unchecked as C).
pub fn primary_test(weapon_object: Address) -> u8 {
    let test = STATE.functions.get().primary.expect("hudw_fn.primary");
    test(weapon_object.as_c().cast())
}

/// X4's secondary test of the weapon (hudw_fn.secondary).
pub fn secondary_test(weapon_object: Address) -> u8 {
    let test = STATE.functions.get().secondary.expect("hudw_fn.secondary");
    test(weapon_object.as_c().cast())
}

/// X4's lazy refill of the gun (hudw_fn.refill).
pub fn x4_refill(weapon_object: Address, now: f64) -> u8 {
    let refill = STATE.functions.get().refill.expect("hudw_fn.refill");
    refill(weapon_object.as_c().cast(), now)
}

/// X4's IsClass byte answer for `object` (the entry the walk read, both reads guarded).
pub fn is_class(is_class: IsClassByte, object: Address, class: u32) -> bool {
    is_class(object.as_c().cast(), class as c_int) != 0
}

/// The occupied ship a test names.
pub fn ship_of_test(test: ShipTest) -> Address {
    Address::new(test() as usize)
}

/// C's `accept_ui()`.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// The slot whose input is being captured now (pilot_stock's pstk_capture_slot).
pub fn capture_slot() -> u32 {
    capture_slot_c()
}

/// Kept C's install: the page, the trampolines, the nine sites by CAS (hudw_install).
pub fn install() -> bool {
    install_c() != 0
}

/// Pin `pin` of hudw_pins_list holds.
pub fn pin_ok(pin: u32) -> bool {
    pin_ok_c(pin) != 0
}

/// The stop's row names pin `pin` (C: pin_failed_rva).
pub fn note_pin_failed(pin: u32) {
    note_pin_failed_c(pin);
}

/// The stop's row names site `site` (C: pin_failed_rva).
pub fn note_site_failed(site: u32) {
    note_site_failed_c(site);
}

/// Site `site`'s 9.00 RVA (hudw_sites).
pub fn site_rva(site: u32) -> u32 {
    site_rva_c(site)
}

/// Site `site`'s call of X4's own function, as X4 holds it (kept C's hudw_call).
pub fn site_call_to_x4(site: u32) -> [u8; 5] {
    let mut bytes = [0u8; 5];
    site_call_to_x4_c(site, bytes.as_mut_ptr());
    bytes
}

x4::c_api! {
    module "presentation/ui/hud_weapons" prefix x4hudw;
    state {
        hudw_armed: c_int = STATE.armed;
        hudw_installed: c_int = STATE.installed;
        hudw_why: CText = STATE.why;
        hudw_check_why: CText = STATE.check_why;
        hudw_page: Address = STATE.page;
        hudw_patched: [[u8; 5]; 9] = STATE.patched;
        hudw_fn: Functions = STATE.functions;
        hudw_ship_test: Option<extern "C" fn() -> *mut u8> = STATE.ship_test;
        hudw_thread_any: c_int = STATE.thread_any;
        hudw_asks: Volatile<i64> = STATE.asks;
        hudw_yes: Volatile<i64> = STATE.yes;
        hudw_own: Volatile<i64> = STATE.own;
        hudw_answered: [Volatile<i64>; 2] = STATE.answered;
        hudw_unlisted: Volatile<i64> = STATE.unlisted;
        hudw_no_ship: Volatile<i64> = STATE.no_ship;
        hudw_elsewhere: Volatile<i64> = STATE.elsewhere;
        hudw_slots: [Volatile<i64>; 9] = STATE.slots;
        hudw_refills: Volatile<i64> = STATE.refills;
    }
    functions {
        #[hook] fn hudw_primary(weapon: *mut c_void) -> u8 = answer_resolve::primary(Address::new(weapon as usize));
        #[hook] fn hudw_secondary(weapon: *mut c_void) -> u8 =
            answer_resolve::secondary(Address::new(weapon as usize));
        #[hook] fn hudw_refill(weapon: *mut c_void, now: f64) -> u8 =
            answer_resolve::refill(Address::new(weapon as usize), now);
        fn hudw_check() -> c_int = flag(sites_verify::verify());
        fn hudw_arm() -> c_int = flag(hook_arm::arm());
        fn hudw_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_hud_weapons = lua_export::hud_weapons;
        lua_hud_weapons_status = lua_export::hud_weapons_status;
    }
    imports {
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn capture_slot_c() -> c_uint = "pstk_capture_slot";
        fn install_c() -> c_int = "hudw_install()";
        fn pin_ok_c(pin: c_uint) -> c_int =
            "hash_ok(X4P(hudw_pins_list[pin].rva), hudw_pins_list[pin].size, hudw_pins_list[pin].sha)";
        fn note_pin_failed_c(pin: c_uint) = "(void)(pin_failed_rva = hudw_pins_list[pin].rva)";
        fn note_site_failed_c(site: c_uint) = "(void)(pin_failed_rva = hudw_sites[site].rva)";
        fn site_rva_c(site: c_uint) -> c_uint = "hudw_sites[site].rva";
        fn site_call_to_x4_c(site: c_uint, out: *mut u8) =
            "hudw_call(hudw_sites[site].rva, X4P(hudw_sites[site].target), out)";
    }
    constants {
        HUDW_SITES = SITES;
        HUDW_PIN_COUNT = PIN_COUNT;
        HUDW_DEPTH = SHIP_DEPTH;
        PILOT_SLOTS = PLAYER_SLOTS;
        HUDW_PRIMARY = weapon::proposed::function::IS_PRIMARY_ACTIVE.rva;
        HUDW_SECONDARY = weapon::proposed::function::IS_SECONDARY_ACTIVE.rva;
        HUDW_REFILL = weapon::proposed::function::REFILL_MAGAZINE.rva;
        HUDW_CONTROLLER = weapon::SHOOT_CONTROLLER;
        HUDW_PLAYER_VTABLE = player_shoot_controller::global::VTABLE.rva;
        HUDW_ID = component::RUNTIME_ID.offset;
        HUDW_GROUPS = ship::proposed::PRIMARY_WEAPON_GROUPS;
        HUDW_ACTIVE = defensible::ACTIVE_WEAPON_GROUPS;
        HUDW_GROUPS2 = ship::proposed::SECONDARY_WEAPON_GROUPS;
        HUDW_ACTIVE2 = ship::proposed::SECONDARY_ACTIVE_GROUP;
        HUDW_UNIVERSE = universe::global::INSTANCE.rva;
        HUDW_PLAYER = universe::PLAYER.offset;
        HUDW_PARENT = component::PARENT.offset;
        HUDW_SHIP_CLASS = component::proposed::CLASS_OCCUPIABLE_SHIP;
    }
    layouts {
        type hudw_functions = Functions { primary: primary, secondary: secondary, refill: refill };
    }
    c_includes {
        "presentation/ui/hud_weapons/c_kept_call.h";
        "presentation/ui/hud_weapons/c_kept.h";
    }
}
