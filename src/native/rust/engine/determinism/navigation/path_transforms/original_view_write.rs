//! The original-byte view (core/gate.c fp_patch_view): other modules' pins see X4's rel32 at our sites.
use x4::Address;
use x4::data::component;

use super::state::STATE;
use super::types::{AVOID_WALK_BYTES, AVOID_WALK_PATCHES, AVOID_WALKS, SITE_CALLS, SITES};

/// Bytes of a site's rel32.
const REL_BYTES: usize = 4;

/// The address of site `i`'s rel32.
fn rel_at(i: usize) -> usize {
    x4::image::address(SITE_CALLS[i].site.rva + 1).value()
}

/// `[source, source + bytes)` overlaps the rel32 of a site or an AvoidanceCacheRefresh walk hop we patched
/// (C's ptf_overlaps).
pub fn overlaps(source: Address, bytes: usize) -> bool {
    let done = STATE.done.get();
    let walks = STATE.avoid_walks_done.get();
    if (done == 0 && walks == 0) || x4::image::address(0).is_null() || source.is_null() {
        return false;
    }
    let a = source.value();
    let b = a.wrapping_add(bytes);
    if (0..SITES).any(|i| {
        let s = rel_at(i);
        (done >> i) & 1 != 0 && s < b && s + REL_BYTES > a
    }) {
        return true;
    }
    (0..AVOID_WALKS).any(|i| {
        let s = x4::image::address(AVOID_WALK_PATCHES[i].rva).value();
        (walks >> i) & 1 != 0 && s < b && s + AVOID_WALK_BYTES > a
    })
}

/// X4's original rel32 of every patched site and original bytes of every patched AvoidanceCacheRefresh walk
/// hop written into `copy`, the `bytes` bytes of `[source, ..)` (C's ptf_unpatch_copy).
pub fn original_write(source: Address, bytes: usize, copy: &mut [u8]) {
    if !overlaps(source, bytes) {
        return;
    }
    let a = source.value();
    let end = a.wrapping_add(bytes);
    let done = STATE.done.get();
    for (i, call) in SITE_CALLS.iter().enumerate() {
        if (done >> i) & 1 == 0 {
            continue;
        }
        let site = x4::image::address(call.site.rva);
        let target = x4::image::address(if call.is_frame {
            component::proposed::function::FRAME_TRANSFORM.rva
        } else {
            component::proposed::function::GET_WORLD_TRANSFORM.rva
        });
        let rel = (x4::patch::rel32(site, target) as i32).to_le_bytes();
        let s = rel_at(i);
        for (k, byte) in rel.iter().enumerate() {
            if s + k >= a && s + k < end {
                copy[s + k - a] = *byte;
            }
        }
    }
    let walks = STATE.avoid_walks_done.get();
    for (i, patch) in AVOID_WALK_PATCHES.iter().enumerate() {
        if (walks >> i) & 1 == 0 {
            continue;
        }
        let s = x4::image::address(patch.rva).value();
        for (k, byte) in patch.original.iter().enumerate() {
            if s + k >= a && s + k < end {
                copy[s + k - a] = *byte;
            }
        }
    }
}
