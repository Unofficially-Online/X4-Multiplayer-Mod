//! What the C unit sees of the boot hold (core/gate.c's arm, admission, check and stop, X4's call through the
//! thunk slot, the tests), and what the module asks of C: the UI thread's acceptance and the status row's end.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use core::ffi::c_void;

use x4::CText;
use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{ai_director, universe};

use super::state::STATE;
use super::types::HOLD_SLOT_OFFSET;
use super::{
    boot_admit, call_install, call_restore, hold_apply, lua_export, pins_verify, status_write, wakes_count,
};

/// X4's call of Move as C names it (BOOT_HOLD_SITE).
const BOOT_HOLD_SITE: u32 = universe::proposed::site::FRAME_UPDATE_AI_MOVE_CALL_SITE.rva;
/// The aligned word holding the call's rel32 as C names it (BOOT_HOLD_WORD).
const BOOT_HOLD_WORD: u32 = universe::proposed::site::FRAME_UPDATE_AI_MOVE_CALL_WORD.rva;
/// AIDirector::Move as C names it (BOOT_HOLD_MOVE).
const BOOT_HOLD_MOVE: u32 = ai_director::function::MOVE.rva;
/// g_AIDirector as C names it (BOOT_HOLD_DIRECTOR).
const BOOT_HOLD_DIRECTOR: u32 = ai_director::global::INSTANCE.rva;
/// The gate's thunk page offset of the hold's slot as C names it (BOOT_HOLD_THUNK; x4/thunk_emit.h's recipe).
const BOOT_HOLD_THUNK: u32 = HOLD_SLOT_OFFSET;

x4::c_api! {
    module "session/boot_hold" prefix x4bh;
    state {
        boot_hold_active: Volatile<c_long> = STATE.active;
        boot_hold_armed: c_int = STATE.armed;
        boot_hold_installed: c_int = STATE.installed;
        boot_hold_restored: c_int = STATE.restored;
        boot_hold_admitted: c_int = STATE.admitted;
        boot_hold_original_word: u64 = STATE.original_word;
        boot_hold_patched_word: u64 = STATE.patched_word;
        boot_hold_held: u64 = STATE.held;
        boot_hold_moves: u64 = STATE.moves;
        boot_hold_released: u64 = STATE.released;
        boot_hold_pending: u64 = STATE.pending;
        boot_hold_admit_pending: u64 = STATE.admit_pending;
        boot_hold_release_pending: u64 = STATE.release_pending;
        boot_hold_failures: Volatile<i64> = STATE.failures;
        boot_hold_stage: CText = STATE.stage;
    }
    functions {
        fn boot_hold_wakes(director: *const c_void) -> u64 = wakes_count::wakes(Opaque::of_value(director as usize));
        fn boot_hold_execute(original: Option<extern "C" fn(Opaque)>, director: Opaque) =
            hold_apply::execute(original.expect("original"), director);
        #[hook] fn boot_hold_move(director: Opaque) = hold_apply::move_through(director);
        fn boot_hold_admit() -> c_int = flag(boot_admit::admit());
        fn boot_hold_pinned() -> c_int = flag(pins_verify::pinned());
        fn boot_hold_owned() -> c_int = flag(pins_verify::owned());
        fn boot_hold_swap(expected: u64, value: u64) -> c_int = flag(call_install::swap(expected, value));
        fn boot_hold_arm() -> c_int = flag(call_install::arm());
        fn boot_hold_restore() = call_restore::restore();
        fn boot_hold_status(out: *mut c_char, cap: usize) -> c_int = {
            let mut row = x4::Row::begin_c(out, cap);
            status_write::status(&mut row, cap)
        };
    }
    lua {
        lua_boot_hold = lua_export::boot_hold;
        lua_boot_hold_status = lua_export::boot_hold_status;
    }
    imports {
        fn accept_ui() -> c_int = "accept_ui()";
        fn status_done_c(name: CText, out: *mut c_char, capacity: usize, answer: c_int) -> c_int =
            "srow_done(name, out, capacity, answer)";
    }
    constants {
        BOOT_HOLD_SITE = BOOT_HOLD_SITE;
        BOOT_HOLD_WORD = BOOT_HOLD_WORD;
        BOOT_HOLD_MOVE = BOOT_HOLD_MOVE;
        BOOT_HOLD_DIRECTOR = BOOT_HOLD_DIRECTOR;
        BOOT_HOLD_THUNK = BOOT_HOLD_THUNK;
    }
}

/// C's srow_done over a Rust buffer: the length to push, 0 for none.
pub fn status_done(name: CText, out: &mut [u8], answer: c_int) -> c_int {
    status_done_c(name, out.as_mut_ptr().cast::<c_char>(), out.len(), answer)
}
