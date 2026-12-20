//! Pin the frame pass before installing either lock redirect. A partial install can be retried.
use x4::{Address, CText, image, patch};

use super::state::{self, STATE};
use super::x4_needs::{FRAME_CALL, LOCK_CALLS, PASS, TRY_ENTER};
use super::{c_api, event_guard, stub_write};

/// Check the live image after acquiring the slots page, then prepare the common target.
fn prepare() -> Result<Address, CText> {
    if c_api::native_base().is_null() {
        return Err(CText::of(c"no_image"));
    }
    let page = c_api::slots_page().ok_or(CText::of(c"page"))?;
    if c_api::pass_pinned() == 0 {
        return Err(CText::of(c"pin"));
    }
    let relative = image::address(FRAME_CALL).offset(1).load_plain::<i32>();
    if image::address(FRAME_CALL).load_plain::<u8>() != 0xe8 || image::rel(FRAME_CALL + 5, relative) != PASS {
        return Err(CText::of(c"frame_call"));
    }
    stub_write::write(page)
}

/// Build the six-byte indirect call for this build using the mapped end and import separately.
fn original_call(site: u32) -> [u8; 6] {
    let displacement = image::rva(TRY_ENTER).wrapping_sub(image::rva(site + 6)) as i32;
    let [a, b, c, d] = displacement.to_le_bytes();
    [0xff, 0x15, a, b, c, d]
}

/// Try both halves even after a failure, keeping the last refusal and any successful swap.
pub fn arm() -> bool {
    if state::installed() == state::SITES {
        let _ = event_guard::install();
        return true;
    }
    let stub = match prepare() {
        Ok(stub) => stub,
        Err(reason) => {
            c_api::set_reason(reason);
            return false;
        }
    };
    c_api::set_reason(CText::of(c"-"));
    for (site, call) in LOCK_CALLS.into_iter().zip(&STATE.calls) {
        if call.installed.is_set() {
            continue;
        }
        let original = original_call(site);
        call.original.set(original);
        let patched = patch::call_bytes(patch::rel32(image::address_in(c_api::native_base(), site), stub));
        call.patched.set(patched);
        if !image::bytes_are_in(c_api::native_base(), site, &original) {
            c_api::set_reason(CText::of(c"site"));
        } else if c_api::swap_call(site, &original, &patched) {
            call.installed.set(true);
        } else {
            c_api::set_reason(CText::of(c"site_swap"));
        }
    }
    if state::installed() == state::SITES {
        let _ = event_guard::install();
        return true;
    }
    false
}
