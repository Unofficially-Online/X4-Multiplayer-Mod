//! K3's code patch: X4's look step tests four device values before it takes a mouse look value; on the walker's
//! client the 8-byte word at the look site (`mov rcx,[input]; cmp byte`) becomes `jmp +0x51` to the controller's
//! own test, swapped by one compare-and-swap. The mov's displacement and the jmp's rel8 are relocated for the running
//! build (GOG's asks one question less between the site and that test).
use x4::data::first_person_controller;
use x4::{Address, image, patch};

use super::state::STATE;
use super::types::{LOOK_ORIGINAL_900, LOOK_PATCHED_900};

/// The look site (9.00 RVA): the word's first byte.
const LOOK_SITE: u32 = first_person_controller::site::LOOK_DEVICE_TESTS.rva;
/// Where the mov's disp32 sits in the word.
const DISP_AT: usize = 3;
/// The end of the mov (its disp32 counts from there).
const MOV_END: u32 = 7;
/// The first byte of `jmp rel8`.
const JUMP: u8 = 0xeb;
/// The end of the jmp (its rel8 counts from there).
const JUMP_END: u32 = 2;

/// The word in the running build: the mov's displacement to the same input pointer, the jmp's rel8 to the same test
/// (pfoot_look_word).
pub fn look_word(word: u64) -> u64 {
    let mut bytes = word.to_le_bytes();
    if bytes[0] == JUMP {
        let end = LOOK_SITE + JUMP_END;
        bytes[1] = (image::rva(end + u32::from(bytes[1])) as i64 - image::rva(end) as i64) as u8;
    }
    let disp: [u8; 4] = core::array::from_fn(|i| bytes[DISP_AT + i]);
    let d900 = i32::from_le_bytes(disp);
    let end = LOOK_SITE + MOV_END;
    let target = end.wrapping_add(d900 as u32);
    let d = (image::rva(target) as i64 - image::rva(end) as i64) as i32;
    bytes[DISP_AT..DISP_AT + 4].copy_from_slice(&d.to_le_bytes());
    u64::from_le_bytes(bytes)
}

/// X4's word at the site in the running build (PFOOT_LOOK_ORIGINAL).
fn original() -> u64 {
    look_word(LOOK_ORIGINAL_900)
}

/// The patched word in the running build (PFOOT_LOOK_PATCHED).
fn patched() -> u64 {
    look_word(LOOK_PATCHED_900)
}

/// The site's 8-byte word by compare-and-swap: false when there is no site or the word was not `expected`
/// (pfoot_look_swap).
fn swap(expected: u64, value: u64) -> bool {
    let site = STATE.look_site.get();
    !site.is_null() && patch::swap_code::<u64>(site, expected, value)
}

/// The site of the running image (arming; a C test sets its own or none).
pub fn set_site_from_image() {
    STATE.look_site.set(image::address(LOOK_SITE));
}

/// The patch on: true when on or when there is no site (pfoot_look_install).
pub fn install() -> bool {
    if STATE.look_site.get().is_null() || STATE.look_patched.is_set() {
        return true;
    }
    if !swap(original(), patched()) {
        return false;
    }
    STATE.look_patched.set(true);
    true
}

/// The patch off: true when X4's word is back (pfoot_look_uninstall).
pub fn uninstall() -> bool {
    if STATE.look_patched.is_set() && swap(patched(), original()) {
        STATE.look_patched.set(false);
    }
    !STATE.look_patched.is_set()
}

/// The patch holds: no site, or ours on and our word read there (pfoot_look_intact).
pub fn intact() -> bool {
    let site: Address = STATE.look_site.get();
    site.is_null() || (STATE.look_patched.is_set() && site.read::<u64>() == Some(patched()))
}
