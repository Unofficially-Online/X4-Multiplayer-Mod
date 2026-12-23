//! The pins: X4's base copy with its first bytes and the seat anchor at arming; the entry's jump every tick; other
//! modules' pins of the hooked function seeing X4's own five bytes.
use core::ffi::c_int;

use x4::data::{component, first_person_controller as fpc_class};
use x4::{Address, CText, image};

use super::c_api;
use super::state::STATE;
use super::types::PATCH_BYTES;

/// X4's base copy's entry (FPCB_FN).
pub const COPY_ENTRY: u32 = fpc_class::proposed::site::COPY_CAMERA_BASE_ENTRY.rva;

/// Whether the base copy (pinned whole, its first bytes X4's) and the seat anchor are X4's, at arming.
pub fn pins(base: Address) -> bool {
    c_api::pin_holds_in(base, &fpc_class::proposed::pin::COPY_CAMERA_BASE)
        && image::bytes_are_in(base, COPY_ENTRY, &c_api::head::<PATCH_BYTES>())
        && c_api::pin_holds_in(base, &component::proposed::pin::SEAT_UI_ANCHOR)
}

/// Every gate tick: the entry still jumps to us; false when lost (fpcb_intact).
pub fn intact() -> bool {
    !STATE.installed.is_set() || image::bytes_are_in(c_api::image_base(), COPY_ENTRY, &STATE.patched.get())
}

/// Another module's pin of `size` bytes at `rva` in the image at `base`: head_own's view first, then the base
/// copy with X4's five bytes in place of our jump, else the bytes as they are (fpcb_pin_hash).
pub fn pin_hash(base: Address, rva: u32, size: u32, sha: CText) -> c_int {
    let mut seen = 0;
    if c_api::own_pin_view(base, rva, size, sha, &mut seen) != 0 {
        return seen;
    }
    let mut copy = [0u8; 0x400];
    if let Some(len) = crate::perf::camera_guard::unmask_bytes(base, rva, size, &mut copy) {
        return c_api::hash_buffer(&copy[..len], sha);
    }
    let pinned = fpc_class::proposed::pin::COPY_CAMERA_BASE.size;
    if rva != COPY_ENTRY || !STATE.installed.is_set() || base != c_api::image_base() || size > pinned {
        return c_api::hash_in(base, rva, size, sha);
    }
    c_api::hash_with_head(base, rva, size, sha)
}
