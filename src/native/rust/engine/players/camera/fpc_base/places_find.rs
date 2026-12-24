//! Whose controller X4 copies and where that player is: the canonical player's place, slot k by its controller.
use core::ffi::{c_int, c_void};

use x4::{Address, image};
use x4::data::{component, player, positional};

use super::c_api;

/// The canonical player's parent and control position as the simulation has them (a scope holds slot k's
/// saved ones); None when it has no parent (fpcb_canonical_place).
pub fn canonical_place(p1: Address) -> Option<(Address, c_int)> {
    if c_api::present_open() != 0 {
        let parent = c_api::present_parent_saved();
        let position = c_api::present_position_saved();
        return (!parent.is_null()).then_some((parent, position));
    }
    let parent = p1.offset(component::PARENT.offset).read::<Address>()?;
    if parent.is_null() {
        return None;
    }
    let position = p1.offset(player::CONTROL_POSITION).read::<c_int>()?;
    Some((parent, position))
}

/// True when `position` is X4's "no control position" (on foot); false when unreadable (e.g. unit tests
/// without an image base) (fpcb_is_position_none).
pub fn is_position_none(position: c_int) -> bool {
    let base = c_api::image_base();
    if base.is_null() {
        return false;
    }
    image::address_in(base, player::global::CONTROL_POSITION_NONE.rva)
        .read::<c_int>()
        .is_some_and(|none| none == position)
}

/// The canonical player's occupied ship and seat target for canonical `(parent, position)` through
/// `fpcb_p1_lookup_of`, inside an access-violation guard (fpcb_p1_lookup).
pub fn p1_lookup(parent: Address, position: c_int) -> (Option<Address>, Option<Address>) {
    if c_api::p1_lookup_set() == 0 {
        return (None, None);
    }
    let mut occ_ship: *mut c_void = core::ptr::null_mut();
    let caught = x4::guard::catch(x4::guard::Filter::AccessViolation, || {
        c_api::p1_lookup_call(parent, position, &mut occ_ship)
    });
    match caught {
        Ok(at) => {
            let ship = Address::new(occ_ship as usize);
            ((!ship.is_null()).then_some(ship), (!at.is_null()).then_some(at))
        }
        Err(_) => (None, None),
    }
}

/// The slot k (2..N) whose player owns the controller `fpc` (its movement controller or the one its stand-up
/// made), or 0 (fpcb_slot_of).
pub fn slot_of(fpc: Address) -> u32 {
    let mut k = 2;
    while !fpc.is_null() && k <= c_api::PILOT_SLOTS {
        let player = c_api::slot_player(k);
        if !player.is_null()
            && (c_api::foot_fpc(k) == fpc
                || player
                    .offset(positional::MOVEMENT_CONTROLLER)
                    .read::<Address>()
                    .is_some_and(|controller| controller == fpc))
        {
            return k;
        }
        k += 1;
    }
    0
}

/// The seat's own target of slot k (an L or XL bridge) through fpcb_target_of, inside an access-violation guard;
/// None without one or on a fault (fpcb_target).
pub fn seat_target(k: u32) -> Option<Address> {
    if c_api::seat_target_set() == 0 {
        return None;
    }
    x4::guard::catch(x4::guard::Filter::AccessViolation, || c_api::seat_target_call(k))
        .ok()
        .filter(|target| !target.is_null())
}
