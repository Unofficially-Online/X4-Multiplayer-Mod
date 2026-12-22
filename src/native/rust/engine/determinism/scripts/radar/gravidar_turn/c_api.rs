//! What the C unit sees of Gravidar turn while C code still reads it (tools/dev/rust_shell.py): the arming
//! the tests set, the write count, the per-pass call the round robin makes, the ownership and copy helpers
//! gate.c calls, the restore gravidar_players calls, the Lua method; the round robin's divisor and turn
//! pointer are reached through imports.
use core::ffi::c_void;

use x4::c::{c_int, c_uint, flag, slice_mut};
use crate::win_ffi::c_ulong;

use super::lua_export;
use super::shift_set::{frame, overlaps, owned, restore, unpatch_copy};
use super::state::STATE;

/// C's gturn_unpatch_copy: X4's shift into the caller's copy of `bytes` bytes read at `source`, where it
/// covers ours.
fn unpatch_c(source: *const c_void, copy: *mut c_void, bytes: usize) {
    if !overlaps(source as usize, bytes) {
        return;
    }
    unpatch_copy(source as usize, slice_mut(copy.cast::<u8>(), bytes));
}

x4::c_api! {
    module "determinism/scripts/radar/gravidar_turn" prefix x4gturn;
    state {
        gturn_divisor: c_uint = STATE.divisor;
        gturn_every: c_uint = STATE.every;
        gturn_writes: u64 = STATE.writes;
    }
    functions {
        fn gturn_frame() -> c_int = flag(frame());
        fn gturn_owned() -> c_int = flag(owned());
        fn gturn_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(overlaps(source as usize, bytes));
        fn gturn_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_c(source, copy, bytes);
        fn gturn_restore() = restore();
    }
    lua {
        lua_gravidar_turn = lua_export::gravidar_turn;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn schedule_divisor_set(divisor: u64) = "(void)(ai_sched_divisor = divisor)";
        fn schedule_turn_set() = "(void)(ai_sched_turn = gturn_frame)";
        fn schedule_turn_clear() = "(void)(ai_sched_turn = NULL)";
    }
    constants {
        GTURN_SHIFT = x4::data::gravidar::proposed::site::RUN_TURN_SHIFT_SITE.rva;
    }
}
