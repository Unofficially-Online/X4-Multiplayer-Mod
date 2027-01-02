//! Company vision's six sites (gate.company_vision(1), UI thread before the first tick): the pins, the stubs and
//! the live-view test's trampoline on the module's own near page, then each site by one 16-byte compare-and-swap:
//! the source test's call at the owner update, the SetKnown call at the live-view entry, the live-view test's entry,
//! the owner test of Zone and Sector slot 129 (an object entered the space). The sixth is a pointer, the entry of X4's
//! table for stations that answers "has a snapshot": a picture's affair alone, so a session goes on without it
//! (`view_pictures=2` in the COMPANY_VISION row).
//! restore() puts X4's bytes back at every site that still holds ours.
use core::ffi::CStr;

use x4::data::station;
use x4::patch;
use x4::{Address, CText, image};

use super::c_api;
use super::state::STATE;
use super::types::*;
use super::vision_apply;
use crate::perf::switches;

/// X4's source test the owner update calls: owned by the player faction (9.00 RVA).
pub const SOURCE_TARGET: u32 = x4::data::object::proposed::function::OWNED_BY_PLAYER_FACTION.rva;
/// The owner update's call of the source test (9.00 RVA).
const SOURCE_SITE: u32 = x4::data::object::site::MAKE_SPACES_KNOWN_SOURCE_CALL.rva;
/// The owner tests before Zone and Sector slot 129's SetKnown for an object that entered (9.00 RVAs).
const SPACE_SITES: [u32; 2] = [
    x4::data::zone::proposed::site::ON_OBJECT_ENTERED_OWNER_TEST_CALL.rva,
    x4::data::sector::proposed::site::ON_OBJECT_ENTERED_OWNER_TEST_CALL.rva,
];
/// The live-view entry's SetKnown call through the vtable (9.00 RVA).
const CREDIT_SITE: u32 = x4::data::object::site::ENTERED_LIVE_VIEW_SET_KNOWN_CALL.rva;
/// The live-view test's entry (9.00 RVA).
const VIEW_ENTRY: u32 = x4::data::object::site::IN_LIVE_VIEW_ENTRY.rva;
/// X4's "has a snapshot" of a station (9.00 RVA).
pub const SNAPSHOT_TARGET: u32 = station::proposed::rva::HAS_SNAPSHOT;
/// The switch of `vision_apply::pictured`: `0` counts and holds no snapshot back (the red game); else it is on.
const PICTURES_SWITCH: &CStr = c"X4MP_VISION_PICTURES";
/// The SetKnown call as X4 has it: `call [rax+0x17b0]` (slot 758).
const CREDIT_CALL: [u8; CREDIT_CALL_BYTES] = [0xff, 0x90, 0xb0, 0x17, 0x00, 0x00];
/// The live-view test's first two instructions: `push rbx; sub rsp, 0x20`.
const VIEW_HEAD: [u8; LONG_HEAD_BYTES] = [0x40, 0x53, 0x48, 0x83, 0xec, 0x20];
/// `call rel32`.
const CALL: u8 = 0xe8;

/// Records why company vision was refused; always false.
fn refuse(why: &'static CStr) -> bool {
    STATE.vision_why.set(CText::of(why));
    false
}

/// X4's call of the owner test at `site` as this image has it (`call rel32` to SOURCE_TARGET).
fn owner_call_bytes(base: Address, site: u32) -> Option<[u8; JUMP_BYTES]> {
    let call = image::bytes_in::<JUMP_BYTES>(base, site);
    let rel = i32::from_le_bytes([call[1], call[2], call[3], call[4]]);
    (call[0] == CALL && image::rel(site + JUMP_BYTES as u32, rel) == SOURCE_TARGET).then_some(call)
}

/// X4's call of the source test as this image has it.
fn source_call_bytes(base: Address) -> Option<[u8; JUMP_BYTES]> {
    owner_call_bytes(base, SOURCE_SITE)
}

/// The five sites in X4's code hold its bytes (the pins).
fn pins(base: Address) -> bool {
    source_call_bytes(base).is_some()
        && SPACE_SITES.iter().all(|&site| owner_call_bytes(base, site).is_some())
        && image::bytes_are_in(base, CREDIT_SITE, &CREDIT_CALL)
        && image::bytes_are_in(base, VIEW_ENTRY, &VIEW_HEAD)
}

/// A call from the site at `rva` to `target`, padded with `nop` to N bytes.
fn call_to<const N: usize>(base: Address, rva: u32, target: Address) -> [u8; N] {
    let call = patch::call_bytes(patch::rel32(image::address_in(base, rva), target));
    let mut out = [NOP; N];
    out[..call.len()].copy_from_slice(&call);
    out
}

/// X4's table for stations answers "has a snapshot" by our wrapper (`on`), or by X4's function again; false: something
/// else stands there.
fn swap_pictures(base: Address, on: bool) -> bool {
    let entry = image::address_in(base, station::global::VTABLE.rva)
        .offset(station::proposed::slot::HAS_SNAPSHOT.offset());
    let x4 = image::address_in(base, SNAPSHOT_TARGET);
    let ours = c_api::pictured_code().address();
    let (from, to) = if on { (x4, ours) } else { (ours, x4) };
    entry.load_plain::<Address>() == to || patch::swap_entry(entry, from, to)
}

/// `PICTURES_SWITCH` is 0.
fn is_counting_alone() -> bool {
    let mut text = [0; 8];
    let length = switches::setting(PICTURES_SWITCH, &mut text) as usize;
    text.get(..length) == Some(&b"0"[..])
}

/// gate.company_vision(1): the six sites ours; true installed (or already).
pub fn arm() -> bool {
    if STATE.vision_installed.is_set() {
        STATE.vision_on.set(true);
        return true;
    }
    if !STATE.armed.is_set() || !STATE.discover_on.is_set() {
        return refuse(c"needs_discover");
    }
    let base = c_api::pnat_base();
    if base.is_null() {
        return refuse(c"base");
    }
    let Some(source_x4) = source_call_bytes(base) else {
        return refuse(c"source_pin");
    };
    if !pins(base) {
        return refuse(c"pins");
    }
    if STATE.vision_page.get().is_null() {
        STATE.vision_page.set(c_api::alloc_page());
    }
    let Some(page) = c_api::vision_page() else {
        return refuse(c"page");
    };
    let entry = image::address_in(base, VIEW_ENTRY);
    let written = page.write(|code| {
        code.fill_int3(0, VISION_WRITTEN)
            && code.jump(SOURCE_STUB, c_api::source_code())
            && code.jump(CREDIT_STUB, c_api::credit_code())
            && code.jump(VIEW_STUB, c_api::live_code())
            && code.jump(SPACE_STUB, c_api::space_code())
            && code.copy(VIEW_TRAMPOLINE, &VIEW_HEAD)
            && code.jump_back(VIEW_TRAMPOLINE + LONG_HEAD_BYTES as u32, entry.offset(LONG_HEAD_BYTES))
    });
    if !written {
        return refuse(c"protect");
    }
    vision_apply::clear();
    let stub = |offset: u32| page.address_at(offset).expect("company vision stub");
    let view = patch::jump_bytes(patch::rel32(entry, stub(VIEW_STUB)));
    let credit: [u8; CREDIT_CALL_BYTES] = call_to(base, CREDIT_SITE, stub(CREDIT_STUB));
    let source: [u8; JUMP_BYTES] = call_to(base, SOURCE_SITE, stub(SOURCE_STUB));
    STATE.view_patched.set(view);
    STATE.credit_patched.set(credit);
    STATE.source_patched.set(source);
    if !patch::swap_block(base, VIEW_ENTRY, &VIEW_HEAD[..JUMP_BYTES], &view) {
        return refuse(c"view_entry");
    }
    if !patch::swap_block(base, CREDIT_SITE, &CREDIT_CALL, &credit) {
        restore();
        return refuse(c"credit_site");
    }
    if !patch::swap_block(base, SOURCE_SITE, &source_x4, &source) {
        restore();
        return refuse(c"source_site");
    }
    for site in SPACE_SITES {
        let x4 = call_to::<JUMP_BYTES>(base, site, image::address_in(base, SOURCE_TARGET));
        if !patch::swap_block(base, site, &x4, &call_to::<JUMP_BYTES>(base, site, stub(SPACE_STUB))) {
            restore();
            return refuse(c"space_site");
        }
    }
    STATE.pictures.set(match (swap_pictures(base, true), is_counting_alone()) {
        (false, _) => PICTURES_REFUSED,
        (true, true) => PICTURES_COUNTED,
        (true, false) => PICTURES_KNOWN,
    });
    STATE.vision_installed.set(true);
    STATE.vision_on.set(true);
    STATE.vision_why.set(CText::of(c"-"));
    true
}

/// X4's bytes back at every company vision site that still holds ours (the session's end; a refused arming).
pub fn restore() {
    STATE.vision_on.set(false);
    vision_apply::clear_pending();
    let base = c_api::pnat_base();
    if base.is_null() {
        return;
    }
    if matches!(STATE.pictures.get(), PICTURES_KNOWN | PICTURES_COUNTED) {
        swap_pictures(base, false);
    }
    STATE.pictures.set(PICTURES_X4S);
    let ours = STATE.source_patched.get();
    if ours[0] == CALL && image::bytes_are_in(base, SOURCE_SITE, &ours) {
        let target = image::address_in(base, SOURCE_TARGET);
        let x4: [u8; JUMP_BYTES] = call_to(base, SOURCE_SITE, target);
        patch::swap_block(base, SOURCE_SITE, &ours, &x4);
    }
    if let Some(page) = c_api::vision_page()
        && let Some(stub) = page.address_at(SPACE_STUB)
    {
        for site in SPACE_SITES {
            let ours: [u8; JUMP_BYTES] = call_to(base, site, stub);
            if image::bytes_are_in(base, site, &ours) {
                let x4: [u8; JUMP_BYTES] = call_to(base, site, image::address_in(base, SOURCE_TARGET));
                patch::swap_block(base, site, &ours, &x4);
            }
        }
    }
    let credit = STATE.credit_patched.get();
    if credit[0] == CALL {
        patch::swap_block(base, CREDIT_SITE, &credit, &CREDIT_CALL);
    }
    let view = STATE.view_patched.get();
    if view[0] != 0 {
        patch::swap_block(base, VIEW_ENTRY, &view, &VIEW_HEAD[..JUMP_BYTES]);
    }
    STATE.source_patched.set([0; JUMP_BYTES]);
    STATE.credit_patched.set([0; CREDIT_CALL_BYTES]);
    STATE.view_patched.set([0; JUMP_BYTES]);
    STATE.vision_installed.set(false);
}
