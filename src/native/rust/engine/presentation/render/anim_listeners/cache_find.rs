//! A cache build on a captured stack: a return address inside U::Component::BuildCache.
use x4::data::component;
use x4::image;

use super::c_api::{self, Frames};

/// A frame lies in (BuildCache's start, its end] in the image at pnat_base (C: animl_under_cache),
/// or the calling thread is inside a deferred `bank_writer` cache-build walk.
pub fn under_cache(frames: &Frames) -> bool {
    if crate::perf::bank_writer::in_walk() {
        return true;
    }
    for frame in frames.iter() {
        let base = c_api::native_base();
        if !base.is_null()
            && frame > image::address_in(base, component::function::BUILD_CACHE.rva).value()
            && frame <= image::address_in(base, component::proposed::BUILD_CACHE_END).value()
        {
            return true;
        }
    }
    false
}

/// The 9.00 RVA of a frame inside the image at pnat_base; None outside it (C's X4RB under its range test).
pub fn image_rva(at: usize) -> Option<u32> {
    let base = c_api::native_base();
    if !base.is_null() && at >= base.value() && at < image::address_in(base, image::IMAGE_SPAN).value() {
        Some(image::rva900(at - base.value()) as u32)
    } else {
        None
    }
}
