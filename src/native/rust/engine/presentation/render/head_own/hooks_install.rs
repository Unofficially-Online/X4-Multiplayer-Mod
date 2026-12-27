//! Arming: the two stubs and the maker's trampoline on our near page, X4's functions and globals, then both
//! entries' jumps, each by one 16-byte compare-and-swap.
use core::ffi::c_int;

use x4::data::{camera, cockpit_head_camera_movement_controller as head, player_controller, universe};
use x4::patch::{self, CodePage, CodeWriter};
use x4::{CText, image};

use super::c_api;
use super::camera_owner;
use super::pins_verify::{DROP_ENTRY, MAKE_ENTRY, pins};
use super::state::STATE;
use super::types::{
    DROP_STUB, MAKE_STUB, MAKE_TRAMPOLINE, MODE_OBSERVE, MODE_OFF, MODE_ON, PAGE_BYTES, PATCH_BYTES, TELE_OFF,
};

/// Records why the arming refused; always false (hown_why).
fn refuse(why: &'static core::ffi::CStr) -> bool {
    STATE.why.set(CText::of(why));
    false
}

/// The page's bytes: the maker's stub, its trampoline (X4's first instruction, then on at the entry + 5), the
/// drop's stub (C's writes between the two protections).
fn stubs_write(code: &mut CodeWriter<PAGE_BYTES>) -> bool {
    let resume = image::address_in(c_api::image_base(), MAKE_ENTRY).offset(PATCH_BYTES);
    code.jump(MAKE_STUB, c_api::make_hook_code())
        && code.copy(MAKE_TRAMPOLINE, &c_api::make_head())
        && code.jump_back(MAKE_TRAMPOLINE + PATCH_BYTES as u32, resume)
        && code.jump(DROP_STUB, c_api::drop_hook_code())
        && camera_owner::write(code)
        && super::speed_blur::write(code)
        && super::teleport_view::write(code)
}

/// The entry's `jmp rel32` to our stub at `stub`, swapped in for X4's `head` by compare-and-swap; the jump is
/// kept in `patched` before the swap, as C writes it (hown_entry).
fn entry_write(
    page: CodePage<PAGE_BYTES>,
    rva: u32,
    stub: u32,
    head: &[u8; PATCH_BYTES],
    patched: &x4::Cell<[u8; PATCH_BYTES]>,
) -> bool {
    let base = c_api::image_base();
    let target = page.address_at(stub).expect("hown_page");
    let jump = patch::jump_bytes(patch::rel32(image::address_in(base, rva), target));
    patched.set(jump);
    patch::swap_block(base, rva, head, &jump)
}

/// gate.head_own(1) on, (2) observe, before the first tick on the frame thread; when armed, only the mode
/// changes (hown_arm).
pub fn arm(mode: c_int) -> bool {
    STATE.tele_off.set(mode & TELE_OFF != 0);
    let mode = mode & !TELE_OFF;
    if STATE.installed.is_set() {
        if mode == MODE_ON || mode == MODE_OBSERVE {
            STATE.mode.set(mode);
        }
        return STATE.mode.get() == mode;
    }
    if mode != MODE_ON && mode != MODE_OBSERVE {
        return refuse(c"mode");
    }
    let base = c_api::image_base();
    if c_api::stats_issued() != 0 || base.is_null() {
        return refuse(if c_api::stats_issued() != 0 { c"late" } else { c"no_image" });
    }
    if !pins(base) {
        return refuse(c"pins");
    }
    if STATE.page.get().is_none() {
        STATE.page.set(c_api::page_alloc());
    }
    let Some(page) = STATE.page.get() else {
        return refuse(c"page");
    };
    if !page.write(stubs_write) {
        return refuse(c"protect");
    }
    let trampoline = page.address_at(MAKE_TRAMPOLINE).expect("hown_page");
    STATE.make_original.set(c_api::make_head_at(trampoline));
    STATE
        .unlink
        .set(c_api::unlink_at(image::address_in(base, camera::proposed::function::UNLINK_CONTROLLER.rva)));
    c_api::universe_global_set(image::address_in(base, universe::global::INSTANCE.rva));
    STATE.head_vtable.set(image::address_in(base, head::global::VTABLE.rva).value());
    STATE.controller_vtable.set(image::address_in(base, player_controller::global::VTABLE.rva).value());
    STATE.mode.set(mode);
    let make_head = c_api::make_head();
    if !entry_write(page, MAKE_ENTRY, MAKE_STUB, &make_head, &STATE.make_patched) {
        STATE.mode.set(MODE_OFF);
        return refuse(c"make_entry");
    }
    if !entry_write(page, DROP_ENTRY, DROP_STUB, &c_api::drop_head(), &STATE.drop_patched) {
        patch::swap_block(base, MAKE_ENTRY, &STATE.make_patched.get(), &make_head);
        STATE.mode.set(MODE_OFF);
        return refuse(c"drop_entry");
    }
    STATE.installed.set(true);
    STATE.why.set(CText::of(c"-"));
    camera_owner::arm(page);
    super::speed_blur::arm(page);
    STATE.tele_tried.set(false); // the teleport site at the first tick (camera_owner::frame)
    true
}
