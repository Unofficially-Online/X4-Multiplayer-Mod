//! Pin verification for `CutsceneManager::destroy` with fail-closed `image::mapped` guards.
use x4::{Address, image};

use super::types::{
    AFTER_BYTES, AFTER_RVA, BEFORE_BYTES, BEFORE_RVA, CALL_RVA, CALL_SIZE, DESTROY_RVA, LIST_FREE_TARGET,
    LOAD_SIZE, ORIGINAL, PATCHED, ROOT_LOAD_PREFIX, ROOT_LOAD_RVA, ROOT_RVA, SITE_RVA, TARGET_RVA,
};

/// Return true only when every 9.00 RVA read or patched by `cutscene_keep` is mapped on the running build.
pub fn all_mapped() -> bool {
    const RVAS: [u32; 9] = [
        DESTROY_RVA,
        BEFORE_RVA,
        CALL_RVA,
        SITE_RVA,
        ROOT_LOAD_RVA,
        AFTER_RVA,
        TARGET_RVA,
        LIST_FREE_TARGET,
        ROOT_RVA,
    ];
    RVAS.iter().all(|&rva| image::mapped(rva))
}

/// Verify the destructor pins on the image at `base`: `all_mapped()`, list-free call, root load, loop end, and word.
pub fn pins(base: Address) -> bool {
    if base.is_null() || !all_mapped() {
        return false;
    }
    if !image::bytes_are_in(base, BEFORE_RVA, &BEFORE_BYTES) {
        return false;
    }
    let call_bytes = image::bytes_in::<5>(base, CALL_RVA);
    let call_rel = i32::from_le_bytes([call_bytes[1], call_bytes[2], call_bytes[3], call_bytes[4]]);
    if image::rel(CALL_RVA + CALL_SIZE, call_rel) != LIST_FREE_TARGET {
        return false;
    }
    if !image::bytes_are_in(base, AFTER_RVA, &AFTER_BYTES) {
        return false;
    }
    let load = image::bytes_in::<LOAD_SIZE>(base, ROOT_LOAD_RVA);
    if load[0..3] != ROOT_LOAD_PREFIX {
        return false;
    }
    let root_rel = i32::from_le_bytes([load[3], load[4], load[5], load[6]]);
    let root_rva_now = image::address_in(base, ROOT_LOAD_RVA)
        .value()
        .wrapping_add(LOAD_SIZE)
        .wrapping_add_signed(root_rel as isize)
        .wrapping_sub(base.value());
    if root_rva_now != image::rva(ROOT_RVA) {
        return false;
    }
    let word = u64::from_le_bytes(image::bytes_in::<8>(base, SITE_RVA));
    word == ORIGINAL || word == PATCHED
}
