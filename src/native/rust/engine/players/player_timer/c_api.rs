//! What the C unit sees of the player timer while C code still reads it (tools/dev/rust_shell.py): the state
//! the gate, the traces, the other modules' arming and the tests read and write under the C names, the
//! wrapper X4 calls through the entry, arming, check, restore and status. The pins stay C (c_kept_pins.h).
use x4::Address;
use x4::c::void as c_void;
use x4::c::{Opaque, Volatile, c_char, c_int, c_uint, flag, row};
use x4::data::player;

use super::state::{CALLS, STATE};
use super::types::{MoveFn, OBJECTS, STOP_REASON};
use super::{lua_export, move_run, status_write, timer_arm};

/// C's PT_OBJECTS by its C name (an array length).
const PT_OBJECTS: usize = OBJECTS;

/// The wrapper's address as the entry holds it (C's `(void *)pt_move`: the shell's name of the Rust entry).
pub fn move_entry() -> Address {
    move_entry_c()
}

/// U::Player's Move keyed by move_rng with the stand-in ID (C's mrng_player).
pub fn move_keyed(original: MoveFn, object: Opaque, stand_in: u64) {
    mrng_player_c(Some(original), object, stand_in);
}

/// X4's player faction: the company of its own player outside every scope.
pub fn player_faction() -> Address {
    x4::image::load_value::<Address>(&x4::data::faction::global::PLAYER_FACTION)
}

/// The portable ID of an object, 0 none (world_identity).
pub fn portable_id(runtime: u64) -> u64 {
    world_identity_key_c(runtime, &mut 0)
}

/// C's pt_run for the tests (a stand-in Move, a stand-in TLS block).
fn run_c(original: Option<MoveFn>, object: Opaque, tls_block: *const u8) {
    move_run::run(original.expect("pt_run: original"), object, Address::new(tls_block as usize));
}

x4::c_api! {
    module "players/player_timer" prefix x4pt;
    state {
        pt_installed: c_int = STATE.installed;
        pt_restored: c_int = STATE.restored;
        pt_failures: Volatile<i64> = STATE.failures;
        pt_admitted: u64 = STATE.counts.admitted;
        pt_rebased: u64 = STATE.counts.rebased;
        pt_first: u64 = STATE.counts.first;
        pt_fires: u64 = STATE.counts.fires;
        pt_last_fire: u64 = STATE.counts.last_fire;
        pt_unreadable: u64 = STATE.counts.unreadable;
        pt_full: u64 = STATE.counts.full;
        pt_before: u64 = STATE.deadlines.before;
        pt_after: u64 = STATE.deadlines.after;
        pt_autopilot: u64 = STATE.deadlines.autopilot;
        pt_next: u64 = STATE.deadlines.next;
        pt_objects: [*const c_void; PT_OBJECTS] = STATE.objects;
        pt_object_count: c_uint = STATE.object_count;
        pt_original_override: Option<extern "C" fn(Opaque)> = STATE.original_override;
        pt_stage: *const c_char = STATE.stage;
        pt_slot_enter: Option<extern "C" fn(Opaque) -> c_uint> = STATE.hooks.slot_enter;
        pt_slot_leave: Option<extern "C" fn(c_uint)> = STATE.hooks.slot_leave;
        pt_slot_parked: Option<extern "C" fn(Opaque, *mut Opaque, c_uint) -> c_uint> =
            STATE.hooks.slot_parked;
        pt_slot_drive: Option<extern "C" fn(Opaque, f64)> = STATE.hooks.slot_drive;
        pt_slot_agent: Option<extern "C" fn(c_uint, Opaque)> = STATE.hooks.slot_agent;
        pt_hazard_before: Option<extern "C" fn(Opaque, u64, c_uint)> = STATE.hooks.hazard_before;
        pt_hazard_after: Option<extern "C" fn(Opaque, u64, c_uint)> = STATE.hooks.hazard_after;
    }
    hubs {
        pt_calls: Volatile<i64> = CALLS;
    }
    functions {
        fn pt_move(object: Opaque) = move_run::entry(object);
        fn pt_run(original: Option<extern "C" fn(Opaque)>, object: Opaque, tls: *const u8) =
            run_c(original, object, tls);
        fn pt_parked_moves() = move_run::parked_moves();
        fn pt_arm() -> c_int = timer_arm::arm();
        fn pt_check() -> c_int = flag(timer_arm::check());
        fn pt_owned() -> c_int = flag(timer_arm::owned());
        fn pt_restore() = timer_arm::restore();
        fn pt_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_player_timer = lua_export::player_timer;
        lua_player_timer_status = lua_export::player_timer_status;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn ui_thread() -> u32 = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn pins() -> c_int = "pt_pins()";
        fn entry_to_hook() -> c_int = "script_rng_slot_swap(PT_ENTRY, X4P(PT_MOVE), (void *)pt_move)";
        fn entry_to_x4() -> c_int = "script_rng_slot_swap(PT_ENTRY, (void *)pt_move, X4P(PT_MOVE))";
        fn move_entry_c() -> Address = "(unsigned char *)(void *)pt_move";
        fn scope_enter(k: c_uint) -> c_int = "pslot_enter(k)";
        fn scope_leave(k: c_uint) = "(void)pslot_leave(k)";
        fn faction_enter(k: c_uint) -> c_int = "mpp_faction_enter(k)";
        fn faction_leave(k: c_uint) = "mpp_faction_leave(k)";
        fn slot_player(k: c_uint) -> Address = "(unsigned char *)pslots[k].player";
        fn slot_faction(k: c_uint) -> Address = "(unsigned char *)uitrade_slot_faction(k)";
        fn world_identity_key_c(runtime: u64, klass: &mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn mrng_player_c(original: Option<extern "C" fn(Opaque)>, object: Opaque, stand_in: u64) =
            "mrng_player(original, object, stand_in)";
    }
    constants {
        PT_OBJECTS = OBJECTS;
        PT_STOP_REASON = STOP_REASON;
        PT_ENTRY = player::proposed::site::VTABLE_MOVE_SLOT.rva;
        PT_MOVE = player::proposed::function::MOVE.rva;
        PT_DUE = player::FLEET_REBUILD_DUE;
        PT_AUTOPILOT_DUE = player::AUTOPILOT_FAILURE_DUE;
    }
    c_includes {
        "players/player_timer/c_kept_pins.h";
    }
}
