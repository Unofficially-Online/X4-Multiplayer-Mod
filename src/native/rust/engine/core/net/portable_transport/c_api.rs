//! Shared gate state and the original C calls the portable transport tests interpose.
use x4::CText;
use x4::c::{Opaque, c_char, c_int, c_uint, flag, slice};
use crate::win_ffi::{c_long, c_ulong};

use super::types::{
    Banks, CLOSED, FAILED, FRAME_BYTES, GO, Hold, IGNORE, INVALID, PACKET_BYTES, STOP, TICK_LIMIT,
};
use super::{config_apply, datagrams_send, permit_accept, receipt_wait, tick_wait};

/// The agent string borrowed for the duration of the configuration call.
pub struct Agent(*const c_char, usize);

impl Agent {
    /// Reject an invalid pointer or size before checking the digest characters.
    pub fn valid(&self) -> bool {
        !self.0.is_null() && self.1 == 64 && agent_hex(self.0) != 0
    }

    /// A repeated request compares exactly the 64 digest characters.
    pub fn matches(&self) -> bool {
        agent_equal(self.0) != 0
    }

    /// Leave the trailing zero of the static agent buffer in place.
    pub fn save(&self) {
        save_agent(self.0);
    }
}

/// The frame identity and loading byte passed to every hold check and the original tick.
#[derive(Clone, Copy)]
pub struct Frame(Opaque, u8);

impl Frame {
    /// Sample into caller-owned memory without borrowing the published frame during a game call.
    pub fn sample(self, tick: u32, out: &mut [u8], hold: &mut Hold) -> usize {
        two_pass(tick, out.as_mut_ptr(), out.len(), hold, self.0, self.1)
    }

    /// Check both current local guards against this tick's original sample.
    pub fn current(self, tick: u32) -> bool {
        hold_current(tick, self.0, self.1) != 0
    }
}

/// Publish the lowercase digest before destroying its hash handle.
fn digest(bytes: *const u8, size: u32, out: *mut c_char) -> bool {
    let data = (!bytes.is_null() || size == 0).then(|| slice(bytes, size as usize));
    datagrams_send::digest(data, |raw| hex32_c(raw, out))
}

/// Hash only the bytes published by the last capture.
pub fn hash_frame(tick: u32, out: &mut [u8; 65]) -> bool {
    digest(frame_bytes(tick), length(tick), out.as_mut_ptr().cast())
}

/// The raw real-clock bits are independent of the canonical frame.
pub fn state(out: &mut [u8], tick: u32, diagnostic: &[u8; 65]) -> usize {
    let bits = real().to_bits();
    state_c(out.as_mut_ptr().cast(), out.len(), bits, diagnostic.as_ptr().cast(), tick) as usize
}

/// Advertise the current build, agreed fixture contract and schema.
pub fn hello(out: &mut [u8]) -> usize {
    hello_c(out.as_mut_ptr().cast(), out.len()) as usize
}

/// The terminal message samples the counters after the original tick.
pub fn done(out: &mut [u8]) -> usize {
    done_c(out.as_mut_ptr().cast(), out.len(), completed() as u32, calls() as u32, returns() as u32) as usize
}

/// Send exactly the immutable packet prefix without the trailing zero.
pub fn send(packet: &[u8]) -> bool {
    let n = packet.len() as i32;
    datagrams_send::sent(send_c(packet.as_ptr().cast(), n), n)
}

/// The receive call stays in the C translation unit for the cancellation tests.
pub fn receive(out: &mut [u8; 256]) -> i32 {
    receive_c(out.as_mut_ptr().cast(), (out.len() - 1) as i32)
}

/// Classify the received datagram in the selected implementation of portable_wire.
pub fn reply(packet: &[u8; 256], count: usize, tick: u32, terminal: bool) -> i32 {
    reply_c(packet.as_ptr().cast(), count, tick, flag(terminal))
}

x4::c_api! {
    module "core/net/portable_transport" prefix x4ptransport;
    functions {
        fn portable_transport_config(agent: *const c_char, length: usize, startup: c_uint) -> c_int =
            flag(config_apply::configure(Agent(agent, length), startup));
        fn portable_transport_digest(bytes: *const u8, length: c_uint, out: *mut c_char) -> c_int =
            flag(digest(bytes, length, out));
        fn portable_transport_fail(stage: CText) = permit_accept::fail(stage);
        fn portable_transport_send(packet: *const c_char, length: c_int) -> c_int =
            flag(datagrams_send::sent(send_c(packet, length), length));
        fn portable_transport_held(tick: c_uint, frame: Opaque, loading: u8) -> c_int =
            flag(permit_accept::held(tick, Frame(frame, loading)));
        fn portable_transport_accept(tick: c_uint, result: c_int, frame: Opaque, loading: u8) -> c_int =
            permit_accept::accept(tick, result, Frame(frame, loading));
        fn portable_transport_terminal(stop_kind: c_uint) = receipt_wait::terminal(stop_kind);
        fn portable_transport_tick(original: Option<extern "C" fn(Opaque, u8)>, frame: Opaque, loading: u8) =
            tick_wait::tick(Frame(frame, loading), || original_once(original, frame, loading));
    }
    imports {
        fn agent_hex(agent: *const c_char) -> c_int = "pw_hex(agent, 64)";
        fn agent_equal(agent: *const c_char) -> c_int = "!memcmp(portable_wire_agent, agent, 64)";
        fn save_agent(agent: *const c_char) = "memcpy(portable_wire_agent, agent, 64)";
        fn timeout() -> c_uint = "timeout_ms";
        fn active() -> c_int = "stats.active";
        fn active_atomic() -> c_long = "InterlockedCompareExchange((volatile LONG *)&stats.active, 0, 0)";
        fn boot_mode() -> c_int = "boot_mode";
        fn boot_phase() -> c_int = "boot_phase";
        fn issued() -> u64 = "stats.issued";
        fn slot() -> c_uint = "stats.slot";
        fn pair() -> c_int = "wire_pair()";
        fn ui_thread() -> c_ulong = "ui_thread";
        fn configured() -> c_uint = "portable_native_configured";
        fn failures() -> i64 = "portable_native_failures";
        fn boot_options() -> u64 = "boot_options";
        fn empty_commands() -> c_int = "!strcmp(proposal, \"00000000\")";
        fn stage(value: CText) = "(portable_wire_stage = value)";
        fn hex32_c(raw: &[u8; 32], out: *mut c_char) = "hex32(*raw, out)";
        fn lock() = "AcquireSRWLockExclusive(&portable_wire_lock)";
        fn unlock() = "ReleaseSRWLockExclusive(&portable_wire_lock)";
        fn count_failure() = "InterlockedIncrement64(&portable_native_failures)";
        fn finish(reason: c_uint) = "finish(reason)";
        fn send_c(packet: *const c_char, size: c_int) -> c_int = "send(connection, packet, size, 0)";
        fn receive_c(out: *mut c_char, size: c_int) -> c_int = "recv(connection, out, size, 0)";
        fn limit() -> c_uint = "portable_native_limit";
        fn frame_count() -> c_long = "portable_native_count";
        fn length(tick: c_uint) -> c_uint = "portable_native_lengths[tick]";
        fn frame_bytes(tick: c_uint) -> *const u8 = "portable_native_bytes[tick]";
        fn two_pass(tick: c_uint, out: *mut u8, size: usize, held: &mut Hold,
                    frame: Opaque, loading: u8) -> usize =
            "portable_native_two_pass(tick, out, size, held, frame, loading)";
        fn same_bytes(tick: c_uint, bytes: &[u8; 4096], size: usize) -> c_int =
            "!memcmp(*bytes, portable_native_bytes[tick], size)";
        fn same_hold(tick: c_uint, held: &Hold) -> c_int =
            "portable_native_hold_same(held, &portable_native_holds[tick])";
        fn hold_current(tick: c_uint, frame: Opaque, loading: u8) -> c_int =
            "portable_native_hold_current(&portable_native_holds[tick], frame, loading)";
        fn connected() -> c_int = "connection != INVALID_SOCKET";
        fn save_game() = "(previous_game = stats.game)";
        fn issue() = "++stats.issued";
        fn set_reason(value: c_uint) = "(stats.reason = value)";
        fn deactivate() = "InterlockedExchange((volatile LONG *)&stats.active, 0)";
        fn restored() -> c_int = "stats.restored";
        fn dt_restored() -> c_int = "dt_restored";
        fn dt_installed() -> c_int = "dt_installed";
        fn installed() -> c_int = "installed";
        fn identity_installed() -> c_int = "world_identity_installed";
        fn completed() -> u64 = "stats.completed";
        fn calls() -> i64 = "portable_native_calls";
        fn returns() -> i64 = "portable_native_returns";
        fn reason() -> c_uint = "stats.reason";
        fn done_c(out: *mut c_char, cap: usize, tick: c_uint, called: c_uint, returned: c_uint) -> c_int =
            "pw_done(out, cap, secret, stats.slot, tick, called, returned, portable_wire_terminal_restored)";
        fn reply_c(out: *const c_char, size: usize, tick: c_uint, draining_now: c_int) -> c_int =
            "pw_reply(out, size, secret, stats.slot, tick, portable_native_limit, draining_now)";
        fn close_connection() = "close_connection()";
        fn real() -> f64 = "stats.real";
        fn state_c(out: *mut c_char, cap: usize, bits: u64, diagnostic: *const c_char, i: c_uint) -> c_int =
            "pw_state(out, cap, secret, stats.slot, bits, diagnostic,
                      portable_native_bytes[i], portable_native_lengths[i])";
        fn hello_c(out: *mut c_char, cap: usize) -> c_int =
            "pw_hello(out, cap, secret, stats.slot, \"windows\", EXE_SHA,
                      portable_wire_agent, portable_native_contract_text, PORTABLE_SCHEMA_SHA)";
        fn publish_tick() = "(stats.report_tick = stats.completed)";
        fn publish_digest(text: &[u8; 65]) = "memcpy(digest, *text, 65)";
        fn count_wait() = "++stats.waits";
        fn closed_window() -> c_int = "closed_window()";
        fn original_once(original: Option<extern "C" fn(Opaque, u8)>, frame: Opaque, loading: u8) =
            "gate_original_once(original, frame, loading)";
    }
    c_vars {
        enabled: c_uint = "portable_wire_enabled";
        draining: c_uint = "portable_wire_draining";
        closed: c_uint = "portable_wire_closed";
        finishing: c_uint = "portable_wire_finish_started";
        startup_ms: c_uint = "portable_wire_startup_ms";
        epoch: u64 = "portable_wire_epoch";
        terminal_restored: c_uint = "portable_wire_terminal_restored";
    }
    constants {
        PORTABLE_FRAME_CAPACITY = FRAME_BYTES;
        PORTABLE_CAPTURE_LIMIT = TICK_LIMIT;
        PORTABLE_WIRE_PACKET_MAX = PACKET_BYTES;
        PW_INVALID = INVALID;
        PW_IGNORE = IGNORE;
        PW_GO = GO;
        PW_STOP = STOP;
        PW_FAILED = FAILED;
        PW_CLOSED = CLOSED;
    }
    layouts {
        type world_bank_phase = Banks { read: read, write: write };
        type portable_native_hold = Hold { game: game, real: real, unpaused: unpaused, speed: speed,
                                          frame: frame, table: table, loading: loading, banks: banks };
    }
}
