//! The stubs' page and the two entries: arming (page, stubs, trampolines, then the stamp's and CreateTempZone's
//! first five bytes swapped for a jump by one 16-byte compare-and-swap each), the intact check, the restore.
use x4::data::{export, sector, zone_registry};
use x4::patch::{CodePage, CodeWriter};
use x4::{Address, Ordering, gate, image};

use super::c_api;
use super::holds;
use super::pins_verify::pins_verify;
use super::state::{STATE, why_set};
use super::types::{
    CREATE_HEAD_BYTES, CREATE_STUB, CREATE_TRAMPOLINE, JUMP_BYTES, PAGE_BYTES, REACH_MARGIN,
    STAMP_HEAD_BYTES, STAMP_STUB, STAMP_STUB_HEAD_BYTES, STAMP_TRAMPOLINE, STUBS_BYTES,
};

/// The aligned block one compare-and-swap writes.
const BLOCK: u32 = 16;

/// CreateTempZone's entry (the temp-zone creation that posts at once).
fn create_rva() -> u32 {
    sector::site::CREATE_TEMP_ZONE_POST_NOW.rva
}

/// The zone stamp's entry.
fn stamp_rva() -> u32 {
    zone_registry::function::TOUCH.rva
}

/// The image's base as an address.
fn image_base() -> Address {
    Address::new(image::base() as usize)
}

/// `value` in place of `expected` at the entry `rva`, in one 16-byte compare-and-swap (C's tzl_cas).
fn entry_swap(rva: u32, expected: &[u8], value: &[u8]) -> bool {
    x4::patch::swap_block(image_base(), rva, expected, value)
}

/// The page lies well inside a rel32 of both GetZoneAt and the stamp (C's lo / hi test).
fn page_reaches(page: CodePage<PAGE_BYTES>) -> bool {
    let start = page.address_at(0).expect("page start").value() as i64;
    let within = |rva: u32| {
        let d = start.wrapping_sub(image::address(rva).value() as i64);
        d > i64::from(i32::MIN) + REACH_MARGIN && d < i64::from(i32::MAX) - REACH_MARGIN
    };
    within(export::proposed::function::GET_ZONE_AT.rva) && within(stamp_rva())
}

/// A page near CreateTempZone that GetZoneAt and the stamp reach (C's tzl_alloc_page).
fn page_find() -> Option<CodePage<PAGE_BYTES>> {
    CodePage::<PAGE_BYTES>::near(&sector::site::CREATE_TEMP_ZONE_POST_NOW, page_reaches)
}

/// The page's code (C's arming writes): int3 over the stubs' room; CreateTempZone's stub and trampoline; the
/// stamp's stub (`mov rdx,rdi`, then the jump) and trampoline.
fn stubs_write(code: &mut CodeWriter<PAGE_BYTES>) -> bool {
    let create_head = c_api::create_head();
    let stamp_head = c_api::stamp_head();
    let stub_head = c_api::stamp_stub_head();
    code.fill_int3(0, STUBS_BYTES)
        && code.jump(CREATE_STUB, c_api::create_hook_code())
        && code.trampoline(
            CREATE_TRAMPOLINE,
            &create_head,
            image::address(create_rva()).offset(CREATE_HEAD_BYTES),
        )
        && code.copy(STAMP_STUB, &stub_head)
        && code.jump(STAMP_STUB + STAMP_STUB_HEAD_BYTES as u32, c_api::stamp_hook_code())
        && code.trampoline(
            STAMP_TRAMPOLINE,
            &stamp_head,
            image::address(stamp_rva()).offset(STAMP_HEAD_BYTES),
        )
}

/// `jmp rel32` from the entry `rva` to the stub at `offset` of the page.
fn jump_to_stub(page: CodePage<PAGE_BYTES>, rva: u32, offset: u32) -> [u8; JUMP_BYTES] {
    let stub = page.address_at(offset).expect("stub inside the page");
    x4::patch::jump_bytes(x4::patch::rel32(image::address(rva), stub))
}

/// The entry at `rva` and its next 4 bytes lie in one 16-byte block (what one compare-and-swap writes).
fn in_one_block(rva: u32) -> bool {
    ((rva + 4) & !(BLOCK - 1)) == (rva & !(BLOCK - 1))
}

/// gate.tempzone_local(1): with the runtime IDs' local lists, on the UI thread before the load: both entries ours
/// (C's tzl_arm); an identical rerun turns the hooks on again.
pub fn arm() -> bool {
    if STATE.installed.is_set() {
        if let Some(why) = holds::take() {
            why_set(why);
            return false;
        }
        STATE.on.swap(1, Ordering::SeqCst);
        return true;
    }
    if image::base().is_null() {
        why_set(c"no_image");
        return false;
    }
    if !gate::on_frame_thread() {
        why_set(c"thread");
        return false;
    }
    if !c_api::runtime_ids_local_on() {
        why_set(c"needs_runtime_ids_local");
        return false;
    }
    if !pins_verify(image_base()) {
        why_set(c"pins");
        return false;
    }
    if !in_one_block(create_rva()) || !in_one_block(stamp_rva()) {
        why_set(c"blocks");
        return false;
    }
    if STATE.page.get().is_none() {
        STATE.page.set(page_find());
    }
    let Some(page) = STATE.page.get() else {
        why_set(c"page");
        return false;
    };
    if !page.write(stubs_write) {
        why_set(c"protect");
        return false;
    }
    let create_patched = jump_to_stub(page, create_rva(), CREATE_STUB);
    let stamp_patched = jump_to_stub(page, stamp_rva(), STAMP_STUB);
    STATE.create_patched.set(create_patched);
    STATE.stamp_patched.set(stamp_patched);
    let create_head = c_api::create_head();
    let stamp_head = c_api::stamp_head();
    if !entry_swap(stamp_rva(), &stamp_head, &stamp_patched) {
        why_set(c"stamp_entry");
        return false;
    }
    if !entry_swap(create_rva(), &create_head[..JUMP_BYTES], &create_patched) {
        let _ = entry_swap(stamp_rva(), &stamp_patched, &stamp_head);
        why_set(c"create_entry");
        return false;
    }
    if let Some(why) = holds::take() {
        let _ = entry_swap(stamp_rva(), &stamp_patched, &stamp_head);
        let _ = entry_swap(create_rva(), &create_patched, &create_head[..JUMP_BYTES]);
        why_set(why);
        return false;
    }
    STATE.installed.set(true);
    why_set(c"-");
    STATE.on.swap(1, Ordering::SeqCst);
    true
}

/// Both entries and what `holds` took are still ours (another writer would bring X4's zones back to one client);
/// true when not
/// installed (C's tzl_intact).
pub fn intact() -> bool {
    if !STATE.installed.is_set() {
        return true;
    }
    image::bytes_are(create_rva(), &STATE.create_patched.get())
        && image::bytes_are(stamp_rva(), &STATE.stamp_patched.get())
        && holds::is_ours()
}

/// At the stop: the hooks off, both entries back to X4's bytes; installed cleared only when both went back
/// (C's tzl_restore).
pub fn restore() {
    STATE.on.swap(0, Ordering::SeqCst);
    if !STATE.installed.is_set() {
        return;
    }
    let create_head = c_api::create_head();
    let stamp_head = c_api::stamp_head();
    let create = entry_swap(create_rva(), &STATE.create_patched.get(), &create_head[..JUMP_BYTES]);
    let stamp = entry_swap(stamp_rva(), &STATE.stamp_patched.get(), &stamp_head);
    if holds::restore() && create && stamp {
        STATE.installed.set(false);
    }
}
