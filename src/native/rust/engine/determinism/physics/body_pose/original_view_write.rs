//! The original-byte view (core/gate.c fp_patch_view): other modules' pins see X4's rel32 at our sites, X4's
//! view word test and pathing's two (C's bpose_overlaps and bpose_unpatch_copy).
use x4::Address;
use x4::data::npc;

use super::dodge;
use super::sites_arm::{hierarchy_transform, rel_to};
use super::state::STATE;
use super::types::{
    ACTIVE_BYTES, ACTIVE_ORIGINAL, NAV_LAYER, NAV_LAYER_BYTES, NAV_LAYER_ORIGINAL, NAV_WALK_BYTES, NAV_WALK1,
    NAV_WALK1_ORIGINAL, NAV_WALK2, NAV_WALK2_ORIGINAL, REFS_AT, REFS_BYTES, REFS_ORIGINAL, SITE_CALLS, SITES,
};

/// Bytes of a site's rel32.
const REL_BYTES: usize = 4;

/// The address of site `i`'s rel32.
fn rel_at(i: usize) -> usize {
    x4::image::address(SITE_CALLS[i].rva + 1).value()
}

/// The address of the view word test's patched bytes.
fn active_at() -> usize {
    x4::image::address(npc::proposed::site::GREETING_TEST_VIEW_WORD_TEST.rva).value()
}

/// `[source, source + bytes)` overlaps a site's rel32 or, when ours, the view word test (C's bpose_overlaps).
pub fn overlaps(source: Address, bytes: usize) -> bool {
    if !STATE.done.is_set() || x4::image::address(0).is_null() || source.is_null() {
        return false;
    }
    let a = source.value();
    let b = a.wrapping_add(bytes);
    if (0..SITES).any(|i| {
        let s = rel_at(i);
        s < b && s + REL_BYTES > a
    }) {
        return true;
    }
    if STATE.active_done.is_set() {
        let s = active_at();
        if s < b && s + ACTIVE_BYTES > a {
            return true;
        }
    }
    if STATE.refs_done.is_set()
        && REFS_AT.iter().any(|&rva| {
            let s = x4::image::address(rva).value();
            s < b && s + REFS_BYTES > a
        })
    {
        return true;
    }
    if STATE.nav_done.is_set() {
        let nav_ranges =
            [(NAV_WALK1, NAV_WALK_BYTES), (NAV_WALK2, NAV_WALK_BYTES), (NAV_LAYER, NAV_LAYER_BYTES)];
        if nav_ranges.iter().any(|&(rva, len)| {
            let s = x4::image::address(rva).value();
            s < b && s + len > a
        }) {
            return true;
        }
    }
    let mut dodged = false;
    dodge::originals(a, b, |_, _| dodged = true);
    dodged || super::c_api::dock_overlaps(a, b)
}

/// X4's original bytes of every site and, when ours, of the view word test written into `copy`, the `bytes`
/// bytes of `[source, ..)` (C's bpose_unpatch_copy).
pub fn original_write(source: Address, bytes: usize, copy: &mut [u8]) {
    if !overlaps(source, bytes) {
        return;
    }
    let a = source.value();
    let end = a.wrapping_add(bytes);
    super::c_api::dock_original(a, copy);
    dodge::originals(a, end, |s, rel| {
        for (k, byte) in rel.iter().enumerate() {
            if s + k >= a && s + k < end {
                copy[s + k - a] = *byte;
            }
        }
    });
    for i in 0..SITES {
        let rel = rel_to(i, hierarchy_transform()).to_le_bytes();
        let s = rel_at(i);
        for (k, byte) in rel.iter().enumerate() {
            if s + k >= a && s + k < end {
                copy[s + k - a] = *byte;
            }
        }
    }
    if STATE.active_done.is_set() {
        let s = active_at();
        for (k, byte) in ACTIVE_ORIGINAL.iter().enumerate() {
            if s + k >= a && s + k < end {
                copy[s + k - a] = *byte;
            }
        }
    }
    if STATE.refs_done.is_set() {
        for rva in REFS_AT {
            let s = x4::image::address(rva).value();
            for (k, byte) in REFS_ORIGINAL.iter().enumerate() {
                if s + k >= a && s + k < end {
                    copy[s + k - a] = *byte;
                }
            }
        }
    }
    if STATE.nav_done.is_set() {
        let nav_ranges: [(u32, &[u8]); 3] = [
            (NAV_WALK1, &NAV_WALK1_ORIGINAL),
            (NAV_WALK2, &NAV_WALK2_ORIGINAL),
            (NAV_LAYER, &NAV_LAYER_ORIGINAL),
        ];
        for (rva, orig) in nav_ranges {
            let s = x4::image::address(rva).value();
            for (k, byte) in orig.iter().enumerate() {
                if s + k >= a && s + k < end {
                    copy[s + k - a] = *byte;
                }
            }
        }
    }
}
