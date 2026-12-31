//! The original-byte view: a copy of X4 memory with every module's code patch in it undone, so a pin hashed
//! or a byte compared sees X4's own bytes whatever is installed. Outside X4's executable sections (read once
//! per image from its headers) no patches are needed.
use x4::{Address, image};

use super::c_api;
use super::sections_read;
use super::types::FP_VIEW_IMAGE_SPAN;

/// C's fp_patch_overlaps: some module's code patch lies inside the `bytes` at `source` (in C's order).
pub fn overlaps(source: Address, bytes: usize) -> bool {
    if !c_api::image_base().is_null() {
        let (lo, hi) = span();
        if source.value() >= hi.value() || source.value().wrapping_add(bytes) <= lo.value() {
            return false;
        }
    }
    (0..c_api::PATCHERS).any(|module| c_api::patcher_overlaps(module, source, bytes))
        || crate::perf::camera_guard::overlaps(source, bytes)
        || crate::perf::pipe_events::overlaps(source, bytes)
        || crate::perf::fight_move::overlaps(source, bytes)
        || crate::perf::pose_guard::overlaps(source, bytes)
        || crate::players::factions::company_accounts::overlaps(source, bytes)
        || crate::perf::fight_move::overlaps(source, bytes)
}

/// C's fp_view_span: X4's executable span, read once per image and published after its bounds.
fn span() -> (Address, Address) {
    let base = c_api::image_base();
    if !base.is_null() && c_api::view_image() == base {
        return (c_api::view_lo(), c_api::view_hi());
    }
    let (lo, hi) = match sections_read::exec_span_read(base) {
        Some((lo, hi)) => (base.offset(lo as usize), base.offset(hi as usize)),
        None => (base, image::address(FP_VIEW_IMAGE_SPAN)),
    };
    c_api::view_publish(base, lo, hi);
    (lo, hi)
}

/// C's fp_patch_view: `copy` holds bytes read at `source`; every module's patch in place is undone in it.
pub fn patch_view(source: Address, copy: &mut [u8]) {
    if !c_api::image_base().is_null() {
        let (lo, hi) = span();
        if source.value() >= hi.value() || source.value().wrapping_add(copy.len()) <= lo.value() {
            return;
        }
    }
    for module in 0..c_api::PATCHERS {
        c_api::patcher_unpatch(module, source, copy);
    }
    crate::perf::camera_guard::unpatch_copy(source, copy);
    crate::perf::pipe_events::unpatch_copy(source, copy);
    crate::perf::fight_move::unpatch_copy(source, copy);
    crate::perf::pose_guard::unpatch_copy(source, copy);
    crate::players::factions::company_accounts::unpatch_copy(source, copy);
    crate::perf::fight_move::unpatch_copy(source, copy);
}
