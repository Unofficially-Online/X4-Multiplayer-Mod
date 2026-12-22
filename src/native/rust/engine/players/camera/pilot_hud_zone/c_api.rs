//! What the C unit sees of the HUD zone while C code still reads it (tools/dev/rust_shell.py), and the module's C
//! neighbours: the event handlers kept in C (c_kept.h) with their state (c_shared.h), pilot_present's scope and RNG
//! hold, the slots' player 1, the pins' failure RVA.
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{
    adjacent_zone_scanner as scanner, changed_highway_section_event, class_id, component, event_listener,
    ui_message_manager as manager, x4_tree_node as node, zone,
};
use x4::{Address, Row};

use super::state::STATE;
use super::types::{DEFER_SECTION, DEFER_ZONE, DEPTH, NODES, PINS, SCANNERS, SECTION_PASSES, VTABLES};
use super::{lua_export, manager_read, pins_verify, reset, scanners_apply, status_write};

/// phz_status: the fragment continues the present row and answers status_end.
fn status(out: *mut c_char, capacity: usize) -> c_int {
    let mut row = Row::continue_c(out, capacity);
    status_write::status(&mut row);
    row.end()
}

/// Runs `body` (X4's rescan) with the simulation's RNG word held by pilot_present and put back after it
/// (pres_rng_hold / pres_rng_back around the call, as C).
pub fn with_rng_held<R>(body: impl FnOnce() -> R) -> R {
    let mut word = 0u64;
    let rng = rng_hold(&mut word);
    let result = body();
    rng_back(rng, word);
    result
}

x4::c_api! {
    module "players/camera/pilot_hud_zone" prefix x4phz;
    state {
        phz_on: c_int = STATE.on;
        phz_asked: c_int = STATE.asked;
        phz_scan: *const c_void = STATE.scan;
        phz_last_scanners: c_uint = STATE.last_scanners;
        phz_last_from: u64 = STATE.last_from;
        phz_last_to: u64 = STATE.last_to;
        phz_passes: Volatile<i64> = STATE.passes;
        phz_rescans: Volatile<i64> = STATE.rescans;
        phz_faults: Volatile<i64> = STATE.faults;
        phz_other: Volatile<i64> = STATE.other;
        phz_nozone: Volatile<i64> = STATE.nozone;
        phz_unreadable: Volatile<i64> = STATE.unreadable;
    }
    functions {
        fn phz_pins() -> c_int = flag(pins_verify::pins());
        fn phz_zone_of(p: Address) -> Address = manager_read::zone_of(p);
        fn phz_next(node: Address) -> Address = manager_read::next(node);
        fn phz_id(component: *const u8) -> u64 = manager_read::id(Address::new(component as usize));
        fn phz_is(component: Address, klass: c_int) -> c_int = flag(manager_read::is_class(component, klass));
        fn phz_manager_player() -> Address = manager_read::manager_player();
        fn phz_scope_pass() = scanners_apply::scope_pass();
        fn phz_reset() = reset();
        fn phz_status(out: *mut c_char, capacity: usize) -> c_int = status(out, capacity);
    }
    lua {
        lua_pilot_present_hud_zone = lua_export::pilot_present_hud_zone;
    }
    imports {
        fn manager_at() -> Address = "(unsigned char *)phz_manager_at";
        fn set_manager_at(at: Address) = "(void)(phz_manager_at = (unsigned char **)at)";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn events_installed() -> c_int = "phz_events_installed";
        fn events_intact() -> c_int = "phz_events_intact()";
        fn events_install() -> c_int = "phz_events_install()";
        fn events_uninstall() = "phz_events_uninstall()";
        fn set_event_vtable(i: c_uint, vtable: Address) = "(void)(phz_event_vtables[i] = (void **)vtable)";
        fn set_event_originals(entry: Address) = "(void)(phz_zone_original = phz_section_original = entry)";
        fn set_rng_word_source() = "(void)(phz_rng_word = vps_tls_rng)";
        fn deferred_take() -> c_long =
            "InterlockedAnd(&phz_deferred, ~(LONG)(PHZ_DEFER_ZONE | PHZ_DEFER_SECTION))";
        fn deferred_keep_section() = "(void)InterlockedOr(&phz_deferred, PHZ_DEFER_SECTION)";
        fn forced_pass() -> i64 = "phz_forced_pass";
        fn set_forced_pass(pass: i64) = "(void)(phz_forced_pass = pass)";
        fn count_forced() = "(void)InterlockedIncrement64(&phz_ev_forced)";
        fn event_counts_clear() =
            "(void)(phz_ev_zone = phz_ev_section = phz_ev_deferred = phz_ev_skipped = phz_ev_forced = phz_ev_rng = 0)";
        fn deferred_clear() = "(void)(phz_deferred = 0, phz_forced_pass = -(LONG64)PHZ_SECTION_PASSES)";
        fn ev_zone() -> i64 = "phz_ev_zone";
        fn ev_section() -> i64 = "phz_ev_section";
        fn ev_deferred() -> i64 = "phz_ev_deferred";
        fn ev_skipped() -> i64 = "phz_ev_skipped";
        fn ev_forced() -> i64 = "phz_ev_forced";
        fn ev_rng() -> i64 = "phz_ev_rng";
        fn pslot_p1() -> Address = "pslot_p1";
        fn pres_open() -> c_long = "InterlockedCompareExchange(&pres_open, 0, 0)";
        fn pres_armed() -> c_int = "pres_armed";
        fn stats_slot() -> c_uint = "stats.slot";
        fn rooms_reset() = "phr_reset()";
        fn rooms_pins() -> c_int = "phr_pins()";
        fn rooms_enable(on: c_int) = "(void)(phr_on = on)";
        fn accept_ui() -> c_int = "accept_ui()";
        fn rng_hold(word: &mut u64) -> *mut u64 = "pres_rng_hold(word)";
        fn rng_back(rng: *mut u64, word: u64) = "pres_rng_back(rng, word)";
    }
    constants {
        PHZ_MANAGER = manager::global::INSTANCE.rva;
        PHZ_MANAGER_PLAYER = manager::proposed::PLAYER;
        PHZ_MAP_HEADER = manager::proposed::SOURCES_HEADER;
        PHZ_MAP_FIRST = manager::proposed::SOURCES_FIRST;
        PHZ_NODE_PARENT = node::PARENT;
        PHZ_NODE_LEFT = node::LEFT;
        PHZ_NODE_RIGHT = node::RIGHT;
        PHZ_NODE_BEGIN = manager::proposed::NODE_SOURCES_BEGIN;
        PHZ_NODE_END = manager::proposed::NODE_SOURCES_END;
        PHZ_SCAN_SLOT = scanner::slot::SET_PLAYER.0;
        PHZ_SCAN = scanner::proposed::function::SET_PLAYER.rva;
        PHZ_STARTED = scanner::STARTED;
        PHZ_ZONE = scanner::ZONE;
        PHZ_IS_CLASS = component::slot::IS_CLASS.offset();
        PHZ_ZONE_CLASS = zone::CLASS_ID;
        PHZ_PARENT = component::PARENT.offset;
        PHZ_ID = component::RUNTIME_ID.offset;
        PHZ_DEPTH = DEPTH;
        PHZ_NODES = NODES;
        PHZ_SCANNERS = SCANNERS;
        PHZ_EVENT = scanner::proposed::pin::ON_CHANGED_ZONE.rva;
        PHZ_ZONE_SLOT = event_listener::slot::CHANGED_ZONE.0;
        PHZ_SECTION_SLOT = event_listener::slot::CHANGED_HIGHWAY_SECTION.0;
        PHZ_SECTION_DISPATCH = changed_highway_section_event::proposed::pin::DISPATCH.rva;
        PHZ_HIGHWAY_CLASS = class_id::proposed::HIGHWAY;
        PHZ_SECTION_PASSES = SECTION_PASSES;
        PHZ_DEFER_ZONE = DEFER_ZONE;
        PHZ_DEFER_SECTION = DEFER_SECTION;
        PHZ_PIN_COUNT = PINS;
        PHZ_VTABLES = VTABLES;
    }
    c_includes {
        "players/camera/pilot_hud_zone/c_kept.h";
    }
}
