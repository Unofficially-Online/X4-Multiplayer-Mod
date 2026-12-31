//! This thread's return addresses: the gate's own stack walk (x4/unwind.h unwind_capture, which walks through
//! the gate's stub pages where RtlCaptureStackBackTrace stops), reached through the bridge.
mod arena;
mod capture;
mod directory;
mod learn;
mod registration;
mod runtime;
mod walk;

use core::ffi::c_void;

use crate::{bridge, image};

/// Windows lookup with no history table. The caller provides a DWORD64 for the resulting base.
pub fn windows_lookup(pc: u64, base: *mut u64) -> crate::Ptr {
    // SAFETY: the engine passes its caller's base word or the audit's local output word.
    unsafe { crate::os::RtlLookupFunctionEntry(pc, base, core::ptr::null_mut()) }
}

/// Up to `frames.len()` return addresses, `skip` frames above the caller left out; the count found.
#[inline(always)]
pub fn capture(skip: u32, frames: &mut [*mut c_void]) -> usize {
    // SAFETY: frames is a live buffer of frames.len() pointers.
    unsafe { bridge::x4c_unwind_capture(skip, frames.len() as u32, frames.as_mut_ptr()) as usize }
}

/// The 9.00 RVAs of the image's frames among `raw`, innermost first, into `out`; the count.
pub fn image_rvas(raw: &[*mut c_void], out: &mut [u32]) -> usize {
    let mut n = 0;
    for &frame in raw {
        let p = frame.cast::<u8>().cast_const();
        if !image::contains(p) {
            continue;
        }
        out[n] = image::r(p);
        n += 1;
    }
    n
}

/// The largest stack window a module takes (frames).
pub const WINDOW_MAX: usize = 64;

/// unwind_capture of `out.len()` frames (at most WINDOW_MAX), `skip` frames above the caller left out; the image's
/// ones as 9.00 RVAs into `out`, innermost first; the count. Inlined into the caller: the skip counts its frames.
#[inline(always)]
pub fn capture_rvas(skip: u32, out: &mut [u32]) -> usize {
    let mut raw = [core::ptr::null_mut::<c_void>(); WINDOW_MAX];
    let take = out.len().min(WINDOW_MAX);
    let found = capture(skip, &mut raw[..take]);
    image_rvas(&raw[..found], out)
}

/// The window of `capture_whole`: as far as the walk itself goes (UNWIND_DEPTH, 128).
pub const WINDOW_WHOLE: usize = 126;

/// As `capture_rvas`, for a question the outermost frames may answer: the window is `WINDOW_WHOLE`, and a frame of the
/// gate's own counts in it as X4's do. The count, and how many frames there were before X4's were picked out.
#[inline(always)]
pub fn capture_whole(skip: u32, out: &mut [u32; WINDOW_WHOLE]) -> (usize, usize) {
    let mut raw = [core::ptr::null_mut::<c_void>(); WINDOW_WHOLE];
    let found = capture(skip, &mut raw);
    (image_rvas(&raw[..found], out), found)
}

/// unwind_capture of `window` frames (at most WINDOW_MAX) when the image is known (none otherwise), `skip` frames
/// above the caller left out; the frames with image <= frame < X4P(end900) as 9.00 RVAs (X4R) into `out`, innermost
/// first, until `out` is full; the count (view_scenes' ask rows: their X4 frames below the code's end).
#[inline(always)]
pub fn capture_rvas_below(skip: u32, window: usize, end900: u32, out: &mut [u32]) -> usize {
    let mut raw = [core::ptr::null_mut::<c_void>(); WINDOW_MAX];
    let found = if image::base().is_null() { 0 } else { capture(skip, &mut raw[..window.min(WINDOW_MAX)]) };
    let (base, end) = (image::base().cast_const(), image::p(end900).cast_const());
    let mut n = 0;
    for &frame in &raw[..found] {
        if n == out.len() {
            break;
        }
        let p = frame.cast::<u8>().cast_const();
        if p >= base && p < end {
            out[n] = image::r(p);
            n += 1;
        }
    }
    n
}

/// As `capture_rvas`, by RtlCaptureStackBackTrace (which stops at the gate's stub pages).
#[inline(always)]
pub fn unwind_rvas(skip: u32, out: &mut [u32]) -> usize {
    let mut raw = [core::ptr::null_mut::<c_void>(); WINDOW_MAX];
    let take = out.len().min(WINDOW_MAX);
    let found = crate::os::capture_rtl(skip, &mut raw[..take]);
    image_rvas(&raw[..found], out)
}

/// Run debug-only unwind cache and live Windows terminal-frame self-tests (called by `engine` unit tests).
#[cfg(debug_assertions)]
pub fn self_test_unwind_cache() {
    learn::self_test();
    #[cfg(windows)]
    walk::verify_live_terminal_frame();
}
