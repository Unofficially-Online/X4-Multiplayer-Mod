//! Verify the radar-specific code ranges and relocated vtable pointers once per image.
use x4::{Address, image};

use super::{c_api, x4_needs};

/// Hash all four ranges before reading any of the relocated pointers.
fn matches_image() -> bool {
    if c_api::base().is_null() {
        return false;
    }
    for (i, rva) in x4_needs::function_rvas().into_iter().enumerate() {
        if i == 1
            && let Some(ok) = crate::perf::camera_guard::pin_view(
                c_api::base(),
                &x4::data::camera::proposed::pin::GET_OFFSET_3DC,
            )
        {
            if !ok {
                return false;
            }
            continue;
        }
        if c_api::hash(i as u32, image::address(rva)) == 0 {
            return false;
        }
    }
    for (slot, target) in x4_needs::slots() {
        let Some(entry) = c_api::pointer(image::address(slot)) else {
            return false;
        };
        if entry != image::address(target) {
            return false;
        }
    }
    true
}

/// A cached refusal is sticky and the tests can reset the C word.
pub fn pins() -> bool {
    if c_api::pins_checked() == 0 {
        c_api::set_pins_checked(if matches_image() { 1 } else { -1 });
    }
    c_api::pins_checked() == 1
}

/// A guarded vtable read expressed in the original build's coordinates, zero outside the image.
pub fn vtable(object: Address) -> u32 {
    if object.is_null() || c_api::base().is_null() {
        return 0;
    }
    let Some(vt) = c_api::pointer(object) else {
        return 0;
    };
    if vt.value() < c_api::base().value() || image::rva900_of(vt) >= x4_needs::IMAGE_END as usize {
        return 0;
    }
    image::rva900_of(vt) as u32
}
