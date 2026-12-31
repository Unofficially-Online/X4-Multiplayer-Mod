//! Arming on the UI thread before the first frame (a joiner alike): the mode and state checked, the world
//! identities, every place X4's, the pins, the page found and its five stubs written, their unwind entries, the
//! counters zeroed, each place's jump swapped in (C: corient_alloc_page, corient_unwind, corient_arm).
use x4::data::jolt_contact_constraint_manager::proposed::CODE_NEAR;
use x4::image::address;
use x4::os::thread_id;
use x4::patch::{UnwindOp, add_unwind};
use x4::{Address, CText, Ordering};

use super::c_api::{self, helper_address};
use super::hook_restore::restore;
use super::site_verify::{pins_ok, rel, state_of, stub_at};
use super::state::STATE;
use super::stub_write::write_stub;
use super::types::{JUMP_OPCODE, OBSERVE, OFF, ON, PAGE, PATCH_BYTES, REACH_MARGIN, REVERSE, SITES, STUB};
use super::types::{STUB_ALLOC_AT, STUB_FRAME};

/// Every place reaches a page at `page` with room to spare (C's corient_alloc_page's acceptance).
fn page_fits(page: Address) -> bool {
    (0..SITES).all(|i| {
        let at = address(STATE.sites.get()[i].rva).value() as i64;
        let lo = (page.value() as i64).wrapping_sub(at + PATCH_BYTES as i64);
        let hi = (page.value() as i64 + PAGE as i64).wrapping_sub(at);
        lo > i64::from(i32::MIN) + REACH_MARGIN && hi < i64::from(i32::MAX) - REACH_MARGIN
    })
}

/// A fresh page every place reaches, searched outward from the contact manager's code; NULL when none.
fn find_page() -> Address {
    c_api::alloc_page_near(address(CODE_NEAR), PAGE, page_fits)
}

/// The image the stubs' targets lie in.
fn image() -> Address {
    Address::new(x4::image::base() as usize)
}

/// Each stub's unwind entry: it runs in its place's function frame, the replayed instructions first, then its own
/// allocation down to its call (C's corient_unwind).
fn add_unwinds() -> bool {
    (0..SITES).all(|i| {
        let site = STATE.sites.get()[i];
        let mut want = [0u8; STUB];
        let size = write_stub(&mut want, stub_at(i), &site, i as u32, image(), helper_address());
        let ops = [UnwindOp::alloc(site.pre_n + STUB_ALLOC_AT, STUB_FRAME)];
        size != 0 && add_unwind(image(), c"contact_orient", stub_at(i), size as u32, site.rva, &ops)
    })
}

/// Refused at `why`; false.
fn refuse(why: &'static core::ffi::CStr) -> bool {
    STATE.stage.set(CText::of(why));
    false
}

/// The five stubs written on the page; Some(true) written, Some(false) a stub refused, None the page's protection.
fn write_stubs() -> Option<bool> {
    let mut stub_failed = false;
    let written = c_api::write_page(STATE.page.get(), |writer| {
        for i in 0..SITES {
            let site = STATE.sites.get()[i];
            let mut stub = [0u8; STUB];
            if write_stub(&mut stub, stub_at(i), &site, i as u32, image(), helper_address()) == 0
                || !writer.copy((STUB * i) as u32, &stub)
            {
                stub_failed = true;
                return false;
            }
        }
        true
    });
    if written {
        Some(true)
    } else if stub_failed {
        Some(false)
    } else {
        None
    }
}

/// The counters back to zero, as C's assignments order them.
fn zero_counters() {
    for i in 0..SITES {
        STATE.flips[i].store(0, Ordering::SeqCst);
        STATE.calls[i].store(0, Ordering::SeqCst);
    }
    for count in
        [&STATE.last_vtable, &STATE.last_owner, &STATE.failures, &STATE.agree, &STATE.bodyid, &STATE.unkeyed]
    {
        count.store(0, Ordering::SeqCst);
    }
    [&STATE.nobodys, &STATE.nobodys_why].into_iter().for_each(|count| count.store(0, Ordering::SeqCst));
}

/// Arm `mode` (OBSERVE, ON or REVERSE); an armed module answers whether it runs in that mode.
pub fn arm(mode: i32) -> bool {
    if STATE.installed.is_set() {
        return c_api::stats_active() != 0 && STATE.mode.get() == mode;
    }
    if mode != OBSERVE && mode != ON && mode != REVERSE {
        return refuse(c"mode");
    }
    if c_api::stats_active() == 0
        || (c_api::boot_mode() != 0 && c_api::boot_phase() != 0)
        || c_api::stats_issued() != 0
        || thread_id() != c_api::ui_thread()
    {
        return false;
    }
    if c_api::identities_installed() == 0 {
        return refuse(c"needs");
    }
    if (0..SITES).any(|i| state_of(i) != 0) {
        return refuse(c"site");
    }
    if !pins_ok() {
        return refuse(c"pins");
    }
    if STATE.page.get().is_null() {
        STATE.page.set(find_page());
    }
    if STATE.page.get().is_null() {
        return refuse(c"page");
    }
    match write_stubs() {
        Some(true) => {}
        Some(false) => return refuse(c"stub"),
        None => return refuse(c"page"),
    }
    if !add_unwinds() {
        return refuse(c"unwind");
    }
    zero_counters();
    STATE.restored.set(false);
    STATE.mode.set(mode);
    STATE.installed.set(true);
    for i in 0..SITES {
        let d = rel(i).to_le_bytes();
        let patch = [JUMP_OPCODE, d[0], d[1], d[2], d[3]];
        if !c_api::swap_bytes(STATE.sites.get()[i].rva, &STATE.sites.get()[i].orig, &patch) {
            STATE.stage.set(CText::of(c"cas"));
            restore();
            STATE.installed.set(false);
            STATE.mode.set(OFF);
            return false;
        }
        STATE.done.set(STATE.done.get() | 1 << i);
    }
    STATE.stage.set(CText::of(c"armed"));
    true
}
