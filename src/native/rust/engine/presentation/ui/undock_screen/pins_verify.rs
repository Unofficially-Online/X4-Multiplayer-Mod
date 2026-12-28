//! The image as this module believes it, with the image at `base` (the running image, or a C test's stand-in):
//! the raise, the three chunks, their calls of the raise and the event names; the game plan's handlers (their
//! vtable's entries are asked at the swap).
use x4::{Address, image};

use super::c_api;
use super::types::{CALL_OPCODE, HEAD};

/// The rel32 of the call ending at `end` (C's memcpy of the four bytes before it).
fn call_rel(base: Address, end: u32) -> i32 {
    image::address_in(base, end - 4).load_plain::<i32>()
}

/// The byte before a call's five (the call opcode e8 when it is one).
fn call_opcode(base: Address, end: u32) -> u8 {
    image::address_in(base, end - 5).load_plain::<u8>()
}

/// The bytes at `rva` are `text` (C's memcmp of the name with its NUL).
fn holds_text(base: Address, rva: u32, text: &[u8]) -> bool {
    let mut here = [0u8; 16];
    c_api::read_bytes(image::address_in(base, rva), &mut here[..text.len()]);
    here[..text.len()] == *text
}

/// The call ending at `end` reaches the raise in the running build (C's X4REL).
fn reaches_raise(end: u32, rel: i32) -> bool {
    image::rel(end, rel) == c_api::raise_rva()
}

/// True when every pin holds (udscr_pins).
pub fn pins(base: Address) -> bool {
    let undock = call_rel(base, c_api::undock_return());
    let undocked = call_rel(base, c_api::undocked_return());
    let getup = call_rel(base, c_api::getup_return());
    if c_api::getup_pin_holds(base) == 0
        || call_opcode(base, c_api::getup_return()) != CALL_OPCODE
        || c_api::getup_rel_target(getup) != c_api::raise_rva()
        || !holds_text(base, c_api::getup_name(), b"playerGetUp\0")
        || c_api::plan_pins_hold(base) == 0
    {
        return false;
    }
    let head = || {
        let mut head = [0u8; HEAD];
        c_api::read_bytes(image::address_in(base, c_api::raise_rva()), &mut head);
        head
    };
    c_api::raise_pin_holds(base) != 0
        && head() == c_api::head()
        && c_api::undock_pins_hold(base) != 0
        && call_opcode(base, c_api::undock_return()) == CALL_OPCODE
        && reaches_raise(c_api::undock_return(), undock)
        && call_opcode(base, c_api::undocked_return()) == CALL_OPCODE
        && reaches_raise(c_api::undocked_return(), undocked)
        && holds_text(base, c_api::undock_name(), b"playerUndock\0")
        && holds_text(base, c_api::undocked_name(), b"playerUndocked\0")
}
