//! What the C unit sees of turret assist while C code still reads it (tools/dev/rust_shell.py); the neighbours'
//! C it reads (pilot_slots, view_points' CAS of X4's code, the gate); X4's two functions as C's typed pointers
//! (tests replace them) and the rule's entry X4 reaches through the trampoline.
use core::ffi::c_void;

use x4::c::*;
use x4::patch::CodePage;
use x4::{Address, CText, data};

use super::state::STATE;
use super::target_answer;
use super::types::{DEPTH, PAGE_BYTES, SLOTS, STOP_REASON};
use super::{lua_export, site_install, status_write};

/// X4's player soft-target getter: (unused, out) -> out (C's tast_out_fn).
pub type OutFn = extern "C" fn(*mut c_void, *mut *mut c_void) -> *mut *mut c_void;
/// X4's registry find: (map, runtime ID, mode) -> the object (C's tast_find_fn).
pub type FindFn = extern "C" fn(*mut c_void, u64, c_uint) -> *mut c_void;

/// X4's two functions the rule calls (C: tast_functions); the pins fill them, tests replace them.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Functions {
    /// X4's player soft-target getter.
    pub target: Option<OutFn>,
    /// X4's registry find.
    pub find: Option<FindFn>,
}

impl Functions {
    /// None yet (a static's initial value).
    pub const NONE: Self = Self { target: None, find: None };
}

/// Fill X4's two functions from their entries (tast_pins' casts).
pub fn set_functions(target: Address, find: Address) {
    STATE.functions.set(Functions { target: target.as_c_fn::<OutFn>(), find: find.as_c_fn::<FindFn>() });
}

/// X4's find through tast_fn.find (C calls it unchecked).
pub fn registry_find(map: Address, id: u64, mode: u32) -> Opaque {
    let find = STATE.functions.get().find.expect("tast_fn.find");
    Opaque::of_value(find(map.as_c().cast::<c_void>(), id, mode) as usize)
}

/// The rule (tast_rule): X4's answer first, then slot k's target for slot k's turret; X4's answer back.
pub extern "C" fn rule_hook(unused: *mut c_void, out: *mut *mut c_void, turret: *mut u8) -> *mut *mut c_void {
    let answer = STATE.functions.get().target.expect("tast_fn.target")(unused, out);
    target_answer::answer(Word::from_c(out.cast::<usize>()), Address::new(turret as usize));
    answer
}

/// The rule's code for the trampoline's absolute jump: the C name's address, as C's `(void *)tast_rule` (the
/// tests compare the jump with it; FAQ S31), which calls this module's export.
pub fn rule_code() -> Address {
    rule_entry()
}

/// The trampoline's page (tast_page); None before one was found.
pub fn page() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::from_c(STATE.page.get().as_c())
}

/// Keep the page found (tast_page = p).
pub fn set_page(page: CodePage<PAGE_BYTES>) {
    STATE.page.set(Address::new(page.as_c() as usize));
}

/// view_cas_bytes: X4's bytes at the 9.00 RVA from `expected` to `value` in one CAS of their block.
pub fn swap_site(rva: u32, expected: &[u8], value: &[u8]) -> bool {
    view_cas(rva, expected.as_ptr(), value.as_ptr(), expected.len() as c_uint) != 0
}

x4::c_api! {
    module "players/slots/turret_assist" prefix x4tast;
    state {
        tast_installed: c_int = STATE.installed;
        tast_why: CText = STATE.why;
        tast_check_why: CText = STATE.check_why;
        tast_page: Address = STATE.page;
        tast_calls: Volatile<i64> = STATE.calls;
        tast_answered: [Volatile<i64>; 9] = STATE.answered;
        tast_changed: Volatile<i64> = STATE.changed;
        tast_none: Volatile<i64> = STATE.none;
        tast_fn: Functions = STATE.functions;
        tast_find_test: Option<extern "C" fn(u64) -> Opaque> = STATE.find_test;
    }
    functions {
        fn tast_rule(unused: *mut c_void, out: *mut *mut c_void, turret: *mut u8) -> *mut *mut c_void =
            rule_hook(unused, out, turret);
        fn tast_original(out: *mut u8) = slice_mut(out, 5).copy_from_slice(&site_install::original_bytes());
        fn tast_install() -> c_int = flag(site_install::install());
        fn tast_uninstall() = site_install::uninstall();
        fn tast_check() -> c_int = flag(site_install::check());
        fn tast_status(out: *mut c_char, capacity: usize) -> c_int =
            status_write::status(slice_mut(out.cast::<u8>(), capacity));
    }
    lua {
        lua_turret_assist = lua_export::turret_assist;
        lua_turret_assist_status = lua_export::turret_assist_status;
    }
    imports {
        fn rule_entry() -> Address = "(unsigned char *)(void *)tast_rule";
        fn accept_ui() -> c_int = "accept_ui()";
        fn issued() -> u64 = "stats.issued";
        fn set_pin_failed(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn slot_player(k: c_uint) -> Address = "(unsigned char *)pslots[k].player";
        fn slot_seated(k: c_uint) -> c_int = "pslots[k].seated != 0";
        fn slot_ship(k: c_uint) -> Address = "(unsigned char *)pslots[k].ship";
        fn ship_given(k: c_uint, ship: Address) -> c_int = "uitrade_ship_given(k, ship)";
        fn view_cas(rva: c_uint, expected: *const u8, value: *const u8, n: c_uint) -> c_int =
            "view_cas_bytes(rva, expected, value, n)";
    }
    constants {
        PILOT_SLOTS = SLOTS;
        TAST_STOP_REASON = STOP_REASON;
        TAST_DEPTH = DEPTH;
        TAST_PAGE = PAGE_BYTES;
        TAST_SITE = data::turret_manager::proposed::site::UPDATE_PLAYER_TARGET_CALL.rva;
        TAST_PLAYER_TARGET = data::player::proposed::function::SOFT_TARGET.rva;
        TAST_FIND = data::universe_id_map::function::FIND.rva;
        TAST_MAP = data::universe_id::global::MAP.rva;
        TAST_SOFT_TARGET = data::player::proposed::SOFT_TARGET;
        TAST_PARENT = data::component::PARENT.offset;
    }
    layouts {
        type tast_functions = Functions { target: target, find: find };
    }
}
