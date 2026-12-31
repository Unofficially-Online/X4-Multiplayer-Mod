//! A guarded call's arguments: as the shared routine saved its registers and stack (the claimers read them too),
//! and the Lua arguments the rows name (screen/control of AddUITriggeredEvent, the signal of SignalObject).
use x4::Address;
use x4::c::Opaque;

use super::c_api;
use super::state::STATE;
use super::types::{ARG_TEXT, ARGS_TEXT, ARGS_UI_EVENT, UI_ONLY};

/// The frame word of each register argument: frame = r10, r9, r8, rdx, rcx, return address, home space, then the
/// stack arguments.
const REGISTER_WORDS: [usize; 4] = [4, 3, 2, 1];

/// Argument `i` of the hooked call as the shared routine saved it (uiguard_arg).
pub fn read_arg(frame: Address, i: u32) -> u64 {
    let word = if i < 4 { REGISTER_WORDS[i as usize] } else { 6 + i as usize };
    frame.offset(8 * word).load_plain::<u64>()
}

/// The hooked call's return address, as the shared routine found it (frame[5]).
pub fn read_caller(frame: Address) -> u64 {
    frame.offset(8 * 5).load_plain::<u64>()
}

/// A Lua argument as the rows show it, ARG_TEXT at most: letters, digits and _ . - as they are, anything else
/// '?'; NUL-terminated in `out`; its length (uiguard_arg_text).
fn read_arg_text(text: Option<&[u8]>, out: &mut [u8; ARG_TEXT + 1]) -> usize {
    let mut n = 0;
    for &c in text.unwrap_or(&[]).iter().take(ARG_TEXT) {
        out[n] = if c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'-' { c } else { b'?' };
        n += 1;
    }
    out[n] = 0;
    n
}

/// The call's arguments into `out` ("screen/control" or "signal", '-' when none); true when it is a UI-only
/// AddUITriggeredEvent (uiguard_args_of).
pub fn read_args(kind: u8, lua: Opaque, out: &mut [u8; ARGS_TEXT]) -> bool {
    out[0] = b'-';
    out[1] = 0;
    let Some(lua_string) = STATE.lua_string.get() else {
        return false;
    };
    if kind == 0 || lua.is_null() {
        return false;
    }
    // C's order: the screen first, then the control or signal.
    let screen = if kind == ARGS_UI_EVENT { c_api::lua_text(lua_string, lua, 1) } else { None };
    let second = c_api::lua_text(lua_string, lua, 2);
    let mut screen_text = [0u8; ARG_TEXT + 1];
    let mut second_text = [0u8; ARG_TEXT + 1];
    let screen_length = read_arg_text(screen, &mut screen_text);
    let second_length = read_arg_text(second, &mut second_text);
    // snprintf "%s/%s" or "%s" into ARGS_TEXT: two texts of ARG_TEXT at most always fit.
    let mut n = 0;
    if kind == ARGS_UI_EVENT {
        out[..screen_length].copy_from_slice(&screen_text[..screen_length]);
        out[screen_length] = b'/';
        n = screen_length + 1;
    }
    out[n..n + second_length].copy_from_slice(&second_text[..second_length]);
    out[n + second_length] = 0;
    let (Some(screen), Some(control)) = (screen, second) else {
        return false;
    };
    if kind != ARGS_UI_EVENT {
        return false;
    }
    UI_ONLY.iter().any(|&(only_screen, only_control)| screen == only_screen && control == only_control)
}
