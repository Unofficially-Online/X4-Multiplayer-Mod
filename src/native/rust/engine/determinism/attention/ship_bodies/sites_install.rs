//! Arming, the stub page and both sites (sbody_arm, sbody_install, sbody_check, sbody_uninstall): each site is
//! swapped by a compare-and-swap of the 16-byte blocks it touches; a failed install leaves nothing written.
use x4::data::ship::proposed::{function, site};
use x4::patch::CodePage;
use x4::{CText, gate, image};

use super::c_api;
use super::pins_verify::pins_verify;
use super::state::STATE;
use super::stubs_write::{far_site_bytes, far_stub, zone_site_bytes, zone_stub};
use super::types::*;
use crate::perf::sector_owner;

/// gate.ship_bodies(): before the snapshot load and the first admitted frame, on the UI thread; true armed. Once
/// installed: whether a session runs.
pub fn arm() -> bool {
    if STATE.installed.is_set() {
        return gate::active();
    }
    if !gate::active()
        || gate::boot_mode() == 0
        || gate::boot_phase() != 0
        || gate::tick() != 0
        || !gate::on_frame_thread()
    {
        STATE.why.set(CText::of(c"late"));
        return false;
    }
    if !pins_verify() {
        STATE.why.set(CText::of(c"pins"));
        return false;
    }
    if !install() {
        return false;
    }
    STATE.armed.set(true);
    true
}

/// Our stub page within a rel32 of slot 876: probed outward from its rounded entry in 64 KiB steps up to C's span,
/// kept when its distance leaves 64 KiB spare at each end of a rel32 (sbody_alloc_page).
fn page_find() -> Option<CodePage<PAGE_BYTES>> {
    let anchor = image::address(function::WANTS_BODIES.rva);
    let rounded = anchor.value() & !(SEARCH_STEP - 1);
    CodePage::near(&function::WANTS_BODIES, |page| {
        let start = page.address_at(0).expect("stub page start");
        let d = (start.value() as i64).wrapping_sub(anchor.value() as i64);
        start.value().abs_diff(rounded) < SEARCH_SPAN
            && d > i64::from(i32::MIN) + REACH_SPARE
            && d < i64::from(i32::MAX) - REACH_SPARE
    })
}

/// The stubs on our page, then the two sites; false refused ("page" or "site"), nothing left written.
pub fn install() -> bool {
    if STATE.installed.is_set() {
        return true;
    }
    if STATE.page.get().is_none() {
        STATE.page.set(page_find());
    }
    let Some(page) = STATE.page.get() else {
        STATE.why.set(CText::of(c"page"));
        return false;
    };
    let base = c_api::image_base();
    let written = page.write(|writer| {
        writer.fill_int3(0, PAGE_BYTES as u32)
            && writer.copy(0, &zone_stub(base, sector_owner::is_near()))
            && writer.copy(FAR_STUB_OFFSET, &far_stub(base))
    });
    if !written {
        STATE.why.set(CText::of(c"page"));
        return false;
    }
    let zone = zone_site_bytes(page.address_at(0).expect("zone stub"));
    let far = far_site_bytes(page.address_at(FAR_STUB_OFFSET).expect("far stub"));
    STATE.zone_patched.set(zone);
    STATE.far_patched.set(far);
    STATE.installed.set(true);
    if !c_api::code_swap(site::WANTS_BODIES_PLAYER_IN_ANCHOR_ZONE_SITE.rva, &ZONE_ORIGINAL, &zone) {
        STATE.installed.set(false);
        STATE.why.set(CText::of(c"site"));
        return false;
    }
    if !c_api::code_swap(site::WANTS_BODIES_PLAYER_FAR_SITE.rva, &FAR_ORIGINAL, &far) {
        c_api::code_swap(site::WANTS_BODIES_PLAYER_IN_ANCHOR_ZONE_SITE.rva, &zone, &ZONE_ORIGINAL);
        STATE.installed.set(false);
        STATE.why.set(CText::of(c"site"));
        return false;
    }
    true
}

/// The gate tick's check (stop 228): both sites still hold our bytes; the first loss notes "site_lost".
pub fn check() -> bool {
    if !STATE.installed.is_set() {
        return true;
    }
    if site_holds(site::WANTS_BODIES_PLAYER_IN_ANCHOR_ZONE_SITE.rva, &STATE.zone_patched.get())
        && site_holds(site::WANTS_BODIES_PLAYER_FAR_SITE.rva, &STATE.far_patched.get())
    {
        return true;
    }
    if STATE.check_why.get().bytes().expect("sbody_check_why") == b"-" {
        STATE.check_why.set(CText::of(c"site_lost"));
    }
    false
}

/// The site at a 9.00 RVA reads (guarded) as `bytes`.
fn site_holds<const N: usize>(rva: u32, bytes: &[u8; N]) -> bool {
    let mut now = [0u8; N];
    image::address(rva).read_into(&mut now) && now == *bytes
}

/// At the stop: the rule answers X4's from here on, then X4's bytes back, far site first ("restore" on a miss).
pub fn uninstall() {
    if !STATE.installed.is_set() {
        return;
    }
    STATE.installed.set(false);
    if !c_api::code_swap(site::WANTS_BODIES_PLAYER_FAR_SITE.rva, &STATE.far_patched.get(), &FAR_ORIGINAL) {
        STATE.why.set(CText::of(c"restore"));
    }
    if !c_api::code_swap(
        site::WANTS_BODIES_PLAYER_IN_ANCHOR_ZONE_SITE.rva,
        &STATE.zone_patched.get(),
        &ZONE_ORIGINAL,
    ) {
        STATE.why.set(CText::of(c"restore"));
    }
}
