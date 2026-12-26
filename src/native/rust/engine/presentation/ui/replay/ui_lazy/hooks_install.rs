//! Our page's code and each target's jump to it (ul_arm's code part): the page writable, the trampolines
//! and entry stubs written (kept C ul_write_code), executable again, the cache flushed; then per target X4's
//! first five bytes swapped for a jump to its stub.
use x4::patch;

use super::c_api::{self, JMP_REL32, JUMP_BYTES};
use super::state::STATE;
use super::types::{PAGE_BYTES, TARGETS};

/// The trampolines and entry stubs on our page; false when a protection change fails (C's "page").
pub fn write_code() -> bool {
    let page = STATE.page.get();
    if patch::protect_code(page, PAGE_BYTES, patch::PAGE_READWRITE).is_none() {
        return false;
    }
    for i in 0..TARGETS as u32 {
        c_api::write_target_code(i);
    }
    if patch::protect_code(page, PAGE_BYTES, patch::PAGE_EXECUTE_READ).is_none() {
        return false;
    }
    patch::flush_code(page, PAGE_BYTES);
    true
}

/// Target `i`'s first bytes become a jump to its entry stub; false when they changed under us (C's "cas").
pub fn install_target(i: u32) -> bool {
    let d = c_api::rel(i);
    let orig = c_api::target_bytes(i);
    let mut jump = [0u8; JUMP_BYTES];
    jump[0] = JMP_REL32;
    jump[1..].copy_from_slice(&d.to_le_bytes());
    c_api::swap_target(i, &orig, &jump)
}
