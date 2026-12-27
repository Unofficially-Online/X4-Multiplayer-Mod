//! The pins: X4's two tests, the readers' ship walk and the two active-group getters are the pinned bytes, and
//! each of the nine sites still calls X4's function; then X4's three are kept for the trampolines' callers.
use x4::data::weapon;
use x4::image;

use super::c_api::{self, Functions};
use super::state::STATE;
use super::types::{PIN_COUNT, SITES};

/// 1 when every pin holds; the first failing one is noted for the stop's row (C: hudw_pins).
pub fn verify() -> bool {
    for pin in 0..PIN_COUNT as u32 {
        if !c_api::pin_ok(pin) {
            c_api::note_pin_failed(pin);
            return false;
        }
    }
    for site in 0..SITES as u32 {
        let want = c_api::site_call_to_x4(site);
        let mut now = [0u8; 5];
        if !image::address(c_api::site_rva(site)).read_into(&mut now) || now != want {
            c_api::note_site_failed(site);
            return false;
        }
    }
    STATE.functions.set(Functions {
        primary: Some(weapon::proposed::function::IS_PRIMARY_ACTIVE.as_c_fn()),
        secondary: Some(weapon::proposed::function::IS_SECONDARY_ACTIVE.as_c_fn()),
        refill: Some(weapon::proposed::function::REFILL_MAGAZINE.as_c_fn()),
    });
    true
}
