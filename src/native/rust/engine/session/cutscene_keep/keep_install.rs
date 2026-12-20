//! Boot install for `session/cutscene_keep` (`ckeep_arm`, `ckeep_arm_at`, `cutscene_keep_install`).
use core::ffi::c_int;

use x4::{Address, CText, image};

use super::state::STATE;
use super::types::{ORIGINAL, PATCHED, SITE_RVA};
use super::{pins_check, word_swap};

/// Arm the cutscene-length keep on the image at `base`, failing closed if any RVA is unmapped or pins diverge.
pub fn install_at(base: Address) -> bool {
    if STATE.armed.get() != 0 {
        return true;
    }
    if base.is_null() {
        STATE.why.set(CText::of(c"cutscene_keep_pins"));
        return false;
    }
    if !pins_check::all_mapped() {
        STATE.why.set(CText::of(c"cutscene_keep_unmapped"));
        return false;
    }
    if !pins_check::pins(base) {
        STATE.why.set(CText::of(c"cutscene_keep_pins"));
        return false;
    }
    let word = u64::from_le_bytes(image::bytes_in::<8>(base, SITE_RVA));
    if word != PATCHED && !word_swap::swap(image::address_in(base, SITE_RVA), ORIGINAL, PATCHED) {
        STATE.why.set(CText::of(c"cutscene_keep_install"));
        return false;
    }
    STATE.patched.set(1);
    STATE.why.set(CText::of(c"-"));
    STATE.armed.set(1);
    true
}

/// Arm `cutscene_keep` on the running X4 image (C's `ckeep_arm`).
pub fn arm() -> bool {
    install_at(Address::new(image::base() as usize))
}

/// Boot entry point (`native_gate_cutscene_keep`, `flags` unused).
pub fn install(_flags: c_int) -> bool {
    arm()
}
