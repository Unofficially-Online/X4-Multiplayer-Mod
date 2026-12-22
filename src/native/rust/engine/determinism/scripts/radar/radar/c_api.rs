//! What the C unit sees of the radar hook while C code still reads it (tools/dev/rust_shell.py): the rows
//! and counters (gate.c's stop 60, poll fields and observer row; the tests), the handler X4 calls (a
//! return-address entry under its C name), the execute the tests call, the swap, install and restore, the Lua
//! methods. The registry origin, the AI actor and script lookups and the fixture tables are imports.
use x4::Address;
use x4::c::{Opaque, Volatile, c_char, c_int, c_uint, flag};
use crate::win_ffi::c_ulong;

use super::events_log::{execute, handler};
use super::handler_install::{install, restore, swap};
use super::lua_export;
use super::state::STATE;
use super::types::*;

/// C's RADAR_EVENT_LIMIT by its C name (an array length).
const RADAR_EVENT_LIMIT: usize = LIMIT;

/// The listening script's name into `text` (ai.h's ai_script): 0 when unreadable.
pub fn ai_script(context: Opaque, text: &mut [c_char; SCRIPT_TEXT]) -> u64 {
    ai_script_c(context, text)
}

x4::c_api! {
    module "determinism/scripts/radar/radar" prefix x4radar;
    state {
        radar_events: [RadarEvent; RADAR_EVENT_LIMIT] = STATE.events;
        radar_event_count: c_uint = STATE.event_count;
        radar_calls: u64 = STATE.calls;
        radar_failures: Volatile<i64> = STATE.failures;
        radar_dropped: u64 = STATE.dropped;
        radar_unreadable: u64 = STATE.unreadable;
        radar_installed: c_int = STATE.installed;
        radar_restored: c_int = STATE.restored;
    }
    functions {
        fn radar_execute(original: Option<extern "C" fn(Opaque, Opaque, c_uint)>, context: Opaque,
                         source: Opaque, flags: c_uint, caller: usize) =
            execute(original.expect("radar_execute original"), context, source, flags, caller);
        #[return_address] fn radar_handler(context: Opaque, source: Opaque, flags: c_uint, ret: Address) =
            handler(context, source, flags, ret);
        fn radar_swap(expected: Opaque, value: Opaque) -> c_int =
            flag(swap(Address::new(expected.value()), Address::new(value.value())));
        fn radar_install() -> c_int = flag(install());
        fn radar_restore() = restore();
    }
    lua {
        lua_radar = lua_export::radar;
        lua_radar_clear = lua_export::radar_clear;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_mode() -> c_int = "boot_mode";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn gate_play_mode() -> c_int = "gate_play_mode";
        fn ai_installed() -> c_int = "ai_installed";
        fn ai_actor(context: Opaque) -> c_uint = "ai_actor(context)";
        fn ai_script_c(context: Opaque, text: &mut [c_char; 96]) -> u64 = "ai_script(context, *text)";
        fn actor_component(slot: c_uint) -> Address = "(unsigned char *)actor_components[slot]";
        fn actor_id(slot: c_uint) -> u64 = "actor_ids[slot]";
        fn hook_address() -> Address = "(unsigned char *)(void *)radar_handler";
    }
    constants {
        RADAR_ENTRY = x4::data::ai_script_context::proposed::site::VTABLE_ON_GRAVIDAR_HAS_SCANNED_ENTRY.rva;
        RADAR_HANDLER = x4::data::script_event_handler::function::ON_GRAVIDAR_HAS_SCANNED.rva;
        RADAR_EVENT_LIMIT = LIMIT;
    }
    layouts {
        type radar_event = RadarEvent { tick: tick, ordinal: ordinal, actor: actor, source: source,
                                        flags: flags, script: script };
    }
}
