//! The gate's start: the arguments checked, X4 verified, the relay's socket opened and connected, the thunk
//! page made, the session's fields set and the frame call patched (start_gate); the serial pathing pass's
//! release routed through the thunk (enable_path_experiment); gate.start. The session's state, the socket and
//! Winsock, the 16-byte swap and finish stay C's (core/gate/state.h; test_portable_transport puts its own
//! socket calls around the unit), reached through imports.
use core::sync::atomic::Ordering;

use crate::win_ffi::c_ulong;
use x4::lua::Lua;
use x4::{Address, CText, float, image, os};

use super::c_api;
use super::pins_check::hash_ok;
use super::sites_swap::{install_dt, restore_dt, swap_path, swap_word};
use super::state;
use super::stops_finish;
use super::thunks_make::make_thunk;
use super::types::{
    CALL_RVA, DT_BRANCH_NOP, DT_BRANCH_RVA, DT_WORD_RVA, INVALID_SOCKET, MODULE_FROM_ADDRESS, MODULE_PIN,
    PATH_WORD_RVA, TABLE_RVA, WORD_RVA,
};
use super::verify_check::verify;
use crate::session::quit_shapes;

/// The old hook DLL: a process that loaded it is never started (C's L"x4lan_hooks_64.dll").
const HOOKS_DLL: &core::ffi::CStr = c"x4lan_hooks_64.dll";
/// The pathing release's pins: its call site, the release and its caller (RVA, length, SHA-256).
const PATH_PINS: [(u32, u32, &core::ffi::CStr); 3] = [
    (0xef4609, 24, c"9521924be3f2996ee22a20824955a1792ccacf464894df9c1f7ce1cf90c56103"),
    (0xeac170, 123, c"8487d9a8922f92b790f68759933ac3011a10746f828a634ffc5fcb68ab24bd36"),
    (0xeabf00, 610, c"ab33c0bdd8e30609ba6f21c60741387dcec42558efd38d3e7749185ef2d937ce"),
];
/// The thunk page's slot of the pathing release's indirect-call pointer.
const PATH_SLOT: u32 = 32;
/// The 9.00 RVA after the release's indirect call (its rel32 counts from here).
const PATH_CALL_END_RVA: u32 = 0xef461a;
/// The rel32 field inside the release's 16-byte word.
const PATH_REL_AT: usize = 6;
/// The rel32 field inside the frame call's 8-byte word.
const CALL_REL_AT: usize = 3;
/// The frame call's length (its rel32 counts from its end).
const CALL_LENGTH: usize = 5;
/// The word in X4's global table that is set while a game loads.
pub const TABLE_LOADING: usize = 0x130;
/// The relay's receive timeout (ms).
const RECEIVE_TIMEOUT_MS: c_ulong = 25;
/// Winsock's AF_INET.
const AF_INET: u16 = 2;
/// The token's and the initial digest's hex lengths.
const TOKEN_HEX: u32 = 32;
/// The initial digest's hex length.
const DIGEST_HEX: u32 = 64;
/// The protocol whose lookahead / connection group admits them (C's wire_version 3).
const WIRE_V3: u32 = 3;

/// C's enable_path_experiment: the pinned release's call through the thunk's slot +32 on the started gate's
/// UI thread; `options` 1 joins the pass at the gate, 2 seeds the MoveWorker's RNG (test only). Installed?
pub fn enable_path_experiment(options: u32) -> bool {
    if c_api::stats_active_c() == 0
        || os::thread_id() != c_api::ui_thread.get()
        || c_api::cas16_present_c() == 0
    {
        return false;
    }
    if !PATH_PINS.iter().all(|&(rva, length, sha)| hash_ok(image::address(rva), length, CText::of(sha))) {
        return false;
    }
    if !c_api::thunk_slot_ready(PATH_SLOT) {
        return false;
    }
    let slot = c_api::thunk_page().value().wrapping_add(PATH_SLOT as usize);
    let distance = slot.wrapping_sub(image::address(PATH_CALL_END_RVA).value()) as isize;
    let Ok(relative) = i32::try_from(distance) else {
        return false;
    };
    let word = image::address(PATH_WORD_RVA);
    let mut original = [0u8; 16];
    original[..8].copy_from_slice(&word.load_plain::<u64>().to_le_bytes());
    original[8..].copy_from_slice(&word.offset(8).load_plain::<u64>().to_le_bytes());
    let mut patched = original;
    patched[PATH_REL_AT..PATH_REL_AT + 4].copy_from_slice(&relative.to_le_bytes());
    c_api::path_words_set_c(original.as_ptr(), patched.as_ptr());
    if !swap_path(state::PATH_ORIGINAL.get(), state::PATH_PATCHED.get()) {
        return false;
    }
    c_api::path_options.set(options);
    c_api::path_installed.set(1);
    true
}

/// start_gate's 10: a second start, a slot past the clients, lookahead or connection group off protocol 3, a
/// bad peer setup, adaptive with peer links, a port, timeout, token or digest out of range.
fn arguments_refused(slot: u32, port: u32, token: CText, timeout: u32, initial_digest: CText) -> bool {
    c_api::used_c() != 0
        || slot < 1
        || slot > c_api::wire_clients()
        || (c_api::wire_lookahead_c() != 0 && c_api::wire_version() != WIRE_V3)
        || (c_api::wcg_armed_c() != 0 && c_api::wire_version() != WIRE_V3)
        || c_api::peer_config_ok_c() == 0
        || (c_api::wire_adaptive_c() != 0 && c_api::peer_on_c() != 0)
        || !(1024..=65535).contains(&port)
        || !(1000..=300_000).contains(&timeout)
        || c_api::valid_hex_c(token, TOKEN_HEX) == 0
        || c_api::valid_hex_c(initial_digest, DIGEST_HEX) == 0
}

/// The relay's address as Winsock's sockaddr_in (family, port and address in network order, 8 zero bytes):
/// the configured relay, else the loopback.
fn relay_address(port: u32) -> [u8; 16] {
    let mut remote = [0u8; 16];
    remote[0..2].copy_from_slice(&AF_INET.to_le_bytes());
    remote[2..4].copy_from_slice(&(port as u16).to_be_bytes());
    let configured = c_api::relay_address_c();
    let address = if configured != 0 { configured.to_ne_bytes() } else { [127, 0, 0, 1] };
    remote[4..8].copy_from_slice(&address);
    remote
}

/// C's start_gate: 0 started (the frame call patched), else the stop: 10 arguments, 11 not X4, 12 dt, 13
/// table, 14 hook DLL, 15 pin, 27 boot dt, 16 Winsock, 17 socket, 77 timeout, 18 connect, 19 thunk, 20 word.
pub fn start_gate(
    slot: u32,
    port: u32,
    token: CText,
    timeout: u32,
    initial_digest: CText,
    boot: bool,
) -> u32 {
    if arguments_refused(slot, port, token, timeout, initial_digest) {
        return 10;
    }
    if !verify() {
        return 11;
    }
    if !boot
        && (image::address(DT_BRANCH_RVA).load_plain::<u16>() != DT_BRANCH_NOP
            || image::address(DT_WORD_RVA).load_plain::<f64>() != c_api::tick_dt())
    {
        return 12;
    }
    let table = image::address(TABLE_RVA).load_plain::<usize>();
    if table == 0 || (!boot && Address::new(table).offset(TABLE_LOADING).load_plain::<i32>() != 0) {
        return 13;
    }
    if os::module_loaded_c(HOOKS_DLL) {
        return 14;
    }
    if c_api::module_pin_c(MODULE_FROM_ADDRESS | MODULE_PIN) == 0 {
        return 15;
    }
    if boot && !install_dt() {
        return 27;
    }
    if c_api::sockets_start_c() != 0 {
        restore_dt();
        return 16;
    }
    if c_api::connection_open_c() == INVALID_SOCKET {
        c_api::sockets_cleanup_c();
        restore_dt();
        return 17;
    }
    c_api::disable_udp_connreset_c();
    if c_api::receive_timeout_c(RECEIVE_TIMEOUT_MS) != 0 {
        stops_finish::finish(77);
        return 77;
    }
    if c_api::relay_connect_c(relay_address(port).as_ptr()) != 0 {
        stops_finish::finish(18);
        return 18;
    }
    let thunk = make_thunk();
    c_api::thunk_set_c(thunk);
    if thunk.is_null() {
        stops_finish::finish(19);
        return 19;
    }
    let original = image::address(WORD_RVA).load_plain::<u64>();
    c_api::original_word.set(original);
    let call_end = image::address(CALL_RVA).value().wrapping_add(CALL_LENGTH);
    let relative = thunk.value().wrapping_sub(call_end) as i32;
    let mut bytes = original.to_le_bytes();
    bytes[CALL_REL_AT..CALL_REL_AT + 4].copy_from_slice(&relative.to_le_bytes());
    let patched = u64::from_le_bytes(bytes);
    c_api::patched_word_set_c(patched);
    c_api::stats_start_c(slot);
    c_api::secret_set_c(token);
    c_api::digest_set_c(initial_digest);
    c_api::lookahead_reset_c();
    c_api::adapt_reset_c();
    c_api::initial_digest_set_c(initial_digest);
    c_api::remote_port.set(port);
    c_api::ui_thread.set(os::thread_id());
    c_api::timeout_ms.set(timeout);
    c_api::stats_activate_c();
    c_api::used_set_c();
    c_api::boot_mode.set(i32::from(boot));
    c_api::boot_started_set_c();
    if !swap_word(original, patched) {
        stops_finish::finish(20);
        return 20;
    }
    if c_api::crash_note_armed_c() != 0 {
        c_api::pgone_install_c(); // X4 verified: the player-gone guard (with the note)
    }
    c_api::installed.set(1);
    c_api::join_fmt_stand_c(); // no text X4 makes of an infinite number ends it
    let multi = boot && c_api::wire_clients() > 1;
    if multi && (c_api::minimize_arm_c() == 0 || c_api::sl_setup_arm_c() == 0) {
        stops_finish::finish(20);
        return 20;
    }
    if multi && pin_module() {
        quit_shapes::stand();
    }
    0
}

/// gate.start(slot, port, token, timeout, digest, path options 0..3): the start without the boot; path
/// options other than 0 must be 1..3 whole and install the pathing pass, else the gate stops with 21.
pub fn start(lua: &mut Lua) -> i32 {
    let mut result = start_gate(
        float::to_u32_c(lua.number(1)),
        float::to_u32_c(lua.number(2)),
        lua.text_c(3),
        float::to_u32_c(lua.number(4)),
        lua.text_c(5),
        false,
    );
    let options = lua.number(6);
    if result == 0
        && options != 0.0
        && (!(1.0..=3.0).contains(&options)
            || float::floor(options) != options
            || !enable_path_experiment(float::to_u32_c(options)))
    {
        stops_finish::finish(21);
        result = 21;
    }
    lua.push_number(f64::from(result));
    1
}

/// C's gate_pin_module: this DLL pinned for the process, once (the step watch and the process-wide exception
/// handlers outlive the Lua state that loaded this copy); false when Windows refused.
pub fn pin_module() -> bool {
    if state::GATE_MODULE_PINNED.load(Ordering::SeqCst) != 0 {
        return true;
    }
    if c_api::module_pin_held_c(MODULE_FROM_ADDRESS | MODULE_PIN) == 0 {
        return false;
    }
    state::GATE_MODULE_PINNED.store(1, Ordering::SeqCst);
    true
}
