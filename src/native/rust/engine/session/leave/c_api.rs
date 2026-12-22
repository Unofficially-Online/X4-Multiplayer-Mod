//! What the C unit sees of leave (gate.c's frame hook and finish(), the frame wait, the step watch's thread, the
//! mass traffic teardown, the tests), and what the module asks of C: the session's state, the relay's socket and
//! wire, the crash note's file and flag, the mass traffic's teardown flag.
#![allow(clippy::not_unsafe_ptr_arg_deref)]
use x4::CText;
use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::{game_client, game_module, quit_module_action, universe};

use super::state::STATE;
use super::types::{COPIES, STOP_REASON};
use super::{end_latch, module_read, quit_verify, relay_write};

/// C's LEAVE_STOP_REASON by its C name.
const LEAVE_STOP_REASON: u32 = STOP_REASON;
/// C's LEAVE_COPIES by its C name.
const LEAVE_COPIES: u32 = COPIES;
/// X4's game client pointer as C names it (LEAVE_CLIENT).
const LEAVE_CLIENT: u32 = game_client::global::INSTANCE.rva;
/// The game client's running module as C names it (LEAVE_MODULE).
const LEAVE_MODULE: usize = game_client::MODULE;
/// The module's state as C names it (LEAVE_STATE).
const LEAVE_STATE: usize = game_module::proposed::STATE;
/// QuitModuleAction's Exit to main menu as C names it (LEAVE_QUIT_MODULE).
const LEAVE_QUIT_MODULE: u32 = quit_module_action::proposed::rva::EXECUTE;
/// g_Universe as C names it (LEAVE_UNIVERSE).
const LEAVE_UNIVERSE: u32 = universe::global::INSTANCE.rva;

x4::c_api! {
    module "session/leave" prefix x4leave;
    state {
        leave_pin: c_int = STATE.pin;
        leave_went: Volatile<c_long> = STATE.went;
        leave_told: Volatile<c_long> = STATE.told;
        leave_universe: Opaque = STATE.universe;
        leave_busy_sent: Volatile<i64> = STATE.busy_sent;
    }
    functions {
        fn leave_pinned() -> c_int = flag(quit_verify::pinned());
        fn leave_state() -> c_uint = module_read::state();
        fn leave_watch() = end_latch::watch();
        fn leave_due() -> c_int = flag(end_latch::due());
        fn leave_tell(reason: c_uint) = relay_write::tell(reason);
        fn leave_busy_tell(tick: u64, ms: u64) -> c_int = flag(relay_write::tell_busy(tick, ms));
    }
    imports {
        fn session_playing_c() -> c_int = "(stats.active && stats.issued && image && !(boot_mode && boot_phase < 3))";
        fn world_going_c() -> c_int = "mt_world_going()";
        fn issued_tick() -> u64 = "stats.issued";
        fn own_slot() -> u32 = "stats.slot";
        fn session_token() -> CText = "secret";
        fn mark_left_c() = "(void)InterlockedExchange(&crash_note_left, 1)";
        fn note_write_c(text: *const c_char, n: c_int) = "crash_note_write(text, n)";
        fn relay_ready_c() -> c_int = "(!portable_wire_enabled && wire_version >= 3 && connection != INVALID_SOCKET)";
        fn wire_sealed_c() -> c_int = "gate_wire_sealed()";
        fn main_thread_c() -> c_int = "(GetCurrentThreadId() == main_thread)";
        fn wire_send_c(data: *const c_char, n: usize) -> c_int = "gate_wire_send(data, n)";
        fn relay_socket() -> usize = "(size_t)connection";
    }
    constants {
        LEAVE_STOP_REASON = LEAVE_STOP_REASON;
        LEAVE_COPIES = LEAVE_COPIES;
        LEAVE_CLIENT = LEAVE_CLIENT;
        LEAVE_MODULE = LEAVE_MODULE;
        LEAVE_STATE = LEAVE_STATE;
        LEAVE_QUIT_MODULE = LEAVE_QUIT_MODULE;
        LEAVE_UNIVERSE = LEAVE_UNIVERSE;
    }
}

/// The session plays: active, a tick issued, X4's image known, past a boot's phase 2 (leave_playing).
pub fn session_playing() -> bool {
    session_playing_c() != 0
}

/// X4's teardown flag is up (mass traffic's mt_world_going).
pub fn world_going() -> bool {
    world_going_c() != 0
}

/// The crash note's flag that the gate left (InterlockedExchange(&crash_note_left, 1)).
pub fn mark_left() {
    mark_left_c();
}

/// One line into the crash note's file (crash_note_write).
pub fn note_write(line: &[u8]) {
    note_write_c(line.as_ptr().cast(), line.len() as c_int);
}

/// The relay's transport is ours: not the portable wire, wire version 3 or later, a socket open.
pub fn relay_ready() -> bool {
    relay_ready_c() != 0
}

/// The wire seals its datagrams (gate_wire_sealed).
pub fn wire_sealed() -> bool {
    wire_sealed_c() != 0
}

/// This is the main thread (GetCurrentThreadId() == main_thread).
pub fn is_main_thread() -> bool {
    main_thread_c() != 0
}

/// gate_wire_send of a datagram (sealed when the wire seals).
pub fn wire_send(data: &[u8]) {
    wire_send_c(data.as_ptr().cast(), data.len());
}

/// send(connection, text, n, 0): the datagram plain, not through the wire crypto; the bytes sent or negative.
pub fn relay_plain_send(data: &[u8], n: i32) -> i32 {
    x4::net::send_bytes(relay_socket(), data, n)
}
