//! X4MP_TALK_MENUS (default `1`, `stations`): another player's talk makes no menu of this client a menu of that talk.
//!
//! X4 has one conversation for the world. Its Lua (helper.lua) asks `IsConversationActive` whenever a menu opens, and
//! marks the menu as one of that talk: its Comm then goes on with the talk in place of beginning one, its Back returns
//! into the talk, and it cannot be made small. With several players a map that one of them opened while another one was
//! talking kept the mark when that talk was long over: the map closed and nobody answered.
//!
//! Here a client whose player does not own the talk is told that none runs. Nothing else in X4 asks this export, and
//! what a menu may do to the talk is decided elsewhere (conversation_cancel). Each client's own: nothing of the world
//! hangs on it.
//!
//! 0: X4's own answer, only counted; 1: ours. A client that cannot put it in keeps X4's (`tm_armed=2`).
//! History: docs/native/history/conversation_cancel.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::hook::Code;
use x4::{Address, Cell, Row, gate, image, patch};

use super::conversation_cancel;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_TALK_MENUS";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch not set: nothing of this is put in.
const UNSET: u32 = 2;

/// `IsConversationActive`, an export X4's Lua calls: the manager's state is not 1.
const ASK: u32 = 0x001b_2480;
/// The pointer to the conversation manager.
const MANAGER: u32 = 0x038e_e230;
/// Its state: 1 no talk, 3 a voice, 5 a choice, 6 a menu of the talk.
const STATE: usize = 0x1a0;
/// The state without a talk.
const IDLE: u32 = 1;
/// The bytes ours takes: `mov rax, imm64; jmp rax`, of the export's eighteen.
const JUMP: usize = 12;
/// All of the export: `mov rax, [rip+d]; cmp dword [rax+0x1a0], 1; setne al; ret`.
const BYTES: [Option<u8>; 18] = [
    Some(0x48),
    Some(0x8b),
    Some(0x05),
    None,
    None,
    None,
    None,
    Some(0x83),
    Some(0xb8),
    Some(0xa0),
    Some(0x01),
    Some(0x00),
    Some(0x00),
    Some(0x01),
    Some(0x0f),
    Some(0x95),
    Some(0xc0),
    Some(0xc3),
];

/// The switch's value once read.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0 not tried, 1 ours stands, 2 it could not be put in.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// X4's bytes under ours.
static X4S: Cell<[u8; JUMP]> = Cell::new([0; JUMP]);
/// Menus that asked while a talk ran.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// Of them, those of a client whose player does not own the talk.
static OTHERS: AtomicU64 = AtomicU64::new(0);

/// The switch, read once a process.
fn requested() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = read(text.get(..length).unwrap_or(&[]));
    SWITCHED.store(value, Relaxed);
    value
}

/// Its two values; any other text is no switch.
fn read(text: &[u8]) -> u32 {
    match text {
        b"0" => 0,
        b"1" => 1,
        _ => UNSET,
    }
}

/// Every step: ours goes in with the first one.
pub(crate) fn step_begin() {
    if ARMED.load(Relaxed) == 0 && requested() != UNSET {
        ARMED.store(if arm() { 1 } else { 2 }, Relaxed);
    }
}

/// Ours in place of the export's first bytes, when they are those we know.
fn arm() -> bool {
    let now = image::bytes_in::<18>(Address::new(image::base() as usize), ASK);
    if !is_x4s(&now) {
        return false;
    }
    let mut x4s = [0; JUMP];
    x4s.copy_from_slice(&now[..JUMP]);
    X4S.set(x4s);
    patch::cas_bytes(ASK, &x4s, &ours())
}

/// The export as we know it, wherever the pointer lies.
fn is_x4s(now: &[u8; 18]) -> bool {
    now.iter().zip(&BYTES).all(|(byte, known)| known.is_none_or(|known| known == *byte))
}

/// The jump to `talk_runs`.
fn ours() -> [u8; JUMP] {
    conversation_cancel::jump_to(Code::of::<extern "C" fn() -> u8>(talk_runs).address())
}

/// X4's bytes back at the session's end. False: they were not ours any more.
pub(crate) fn restore() -> bool {
    let is_back = ARMED.swap(0, Relaxed) != 1 || patch::cas_bytes(ASK, &ours(), &X4S.get());
    for count in [&ASKED, &OTHERS] {
        count.store(0, Relaxed);
    }
    is_back
}

/// The export's answer in our place. UI thread, as X4's Lua.
extern "C" fn talk_runs() -> u8 {
    let manager = image::address(MANAGER).load_plain::<Address>();
    let runs = manager.offset(STATE).load_plain::<u32>() != IDLE;
    let others = runs && gate::active() && conversation_cancel::is_anothers();
    if runs {
        ASKED.fetch_add(1, Relaxed);
    }
    if others {
        OTHERS.fetch_add(1, Relaxed);
    }
    u8::from(answer(requested(), runs, others))
}

/// What a menu is told.
fn answer(switch: u32, runs: bool, others: bool) -> bool {
    runs && !(switch == 1 && others)
}

/// `tm_armed`, `tm_on`, `tm_asks` = asked while a talk ran / of them another player's.
pub(crate) fn fields(row: &mut Row<'_>) {
    if requested() == UNSET {
        return;
    }
    row.uint("tm_armed", ARMED.load(Relaxed)).uint("tm_on", requested());
    row.u64("tm_asks", ASKED.load(Relaxed)).append_text("/").append_u64(OTHERS.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its two values, and nothing for any other text.
    #[test]
    fn the_switch_has_two_values() {
        assert_eq!([&b"0"[..], b"1", b"", b"2", b"11"].map(read), [0, 1, UNSET, UNSET, UNSET]);
    }

    /// Only the owner's menus belong to the talk; without the switch everybody's do.
    #[test]
    fn a_menu_belongs_to_its_own_players_talk() {
        assert!(answer(1, true, false) && !answer(1, true, true));
        assert!(answer(0, true, false) && answer(0, true, true));
        assert!(!answer(1, false, false) && !answer(0, false, false));
    }

    /// The pointer's place is each build's own; every other byte is not.
    #[test]
    fn the_export_is_known_wherever_the_pointer_lies() {
        let mut now = BYTES.map(|byte| byte.unwrap_or(0x5a));
        assert!(is_x4s(&now));
        now[13] = 2;
        assert!(!is_x4s(&now));
    }
}
