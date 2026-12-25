//! The gate's small answers for other modules: the legacy pair wire, the heavy checks' turns, the pathing
//! pass's thread classes, the boot's bound and the hot joiner's catch-up, replayed IDs and package lines.
//! Each reads C's state in place (core/gate/state.h, the join's join_rx): nothing here is kept in Rust.
use core::ffi::CStr;

use x4::{CText, os};

use super::c_api;
use super::types::{
    BOOT_LIMIT_MS, PATH_THREAD_MAIN, PATH_THREAD_MOVEWORKER, PATH_THREAD_OTHER, PATH_THREAD_PASS,
};
use crate::perf::fight_move::batch::participating;

/// The pathing pass's thread classes by name, in C's order (path_thread_name).
const PATH_THREAD_NAMES: [&CStr; 5] = [c"none", c"moveworker", c"main", c"pass", c"other"];

/// C's wire_pair: protocol 2 with two clients (the legacy pair the pair-only features need).
pub fn wire_pair() -> bool {
    c_api::wire_version() == 2 && c_api::wire_clients() == 2
}

/// C's check_turn: heavy check `k` runs at this gate tick (every tick when the turns are 1 or fewer).
pub fn check_turn(k: u32) -> bool {
    let turns = c_api::gate_check_turns.get();
    turns <= 1 || c_api::gate_check_calls.get().wrapping_add(u64::from(k)) % u64::from(turns) == 0
}

/// C's path_thread_class: the MoveWorker, the main thread, an open pass's batch job or another thread.
pub fn path_thread_class() -> u32 {
    let thread = os::thread_id();
    if thread == c_api::ui_thread.get() {
        return PATH_THREAD_MOVEWORKER;
    }
    if thread == c_api::main_thread.get() {
        return PATH_THREAD_MAIN;
    }
    // The pass may run beside the ships' threads (X4MP_PIPE_PATH with X4MP_FIGHT_MOVE): those are never the pass.
    if c_api::pass_open() && !participating() { PATH_THREAD_PASS } else { PATH_THREAD_OTHER }
}

/// C's path_thread_name: a thread class's name ("?" past the last).
pub fn path_thread_name(class: u32) -> CText {
    CText::of(PATH_THREAD_NAMES.get(class as usize).copied().unwrap_or(c"?"))
}

/// C's boot_limit_ms: the bound from the start to the end of the save load (the portable wire's own when on).
pub fn boot_limit_ms() -> u64 {
    if c_api::portable_wire_enabled() { u64::from(c_api::portable_wire_startup_ms()) } else { BOOT_LIMIT_MS }
}

/// C's join_catching_up: a joiner before its handover (none set yet, or this tick before it).
pub fn join_catching_up() -> bool {
    let handover = c_api::join_handover();
    c_api::join_based() && (handover == u64::MAX || c_api::issued() < handover)
}

/// C's pjoin_replay_got: the `i`th ID the last join_ids_replay handed out (0 past its table).
pub fn replay_id_get(i: u32) -> u64 {
    if i < c_api::join_replay_max() { c_api::join_replay_got(i) } else { 0 }
}

/// C's join_package_line: the value of the line "name=value" of the joiner's package's LUA section, with its
/// 0, into `out`; false when there is no package, no such line, or it does not fit.
pub fn package_line_get(name: &[u8], out: &mut [u8]) -> bool {
    if !c_api::join_based() || name.is_empty() || out.is_empty() {
        return false;
    }
    let Some(lua) = c_api::join_lua() else {
        return false;
    };
    for line in lua.split(|&byte| byte == b'\n') {
        if line.len() > name.len() && line.starts_with(name) && line[name.len()] == b'=' {
            let value = &line[name.len() + 1..];
            if value.len() + 1 > out.len() {
                return false;
            }
            out[..value.len()].copy_from_slice(value);
            out[value.len()] = 0;
            return true;
        }
    }
    false
}
