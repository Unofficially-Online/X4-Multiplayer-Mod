//! X4's "in the universe" mark of a slot's player: MD's distance asks it, so a seated slot's player carries it
//! from its seat's tick until the seat ends.
use x4::data::component;
use x4::{Address, Ordering};

use super::c_api;
use super::state::STATE;
use super::types::LAST_SLOT;

/// Whether a component's "in the universe" byte reads as set.
fn placed(component: Address) -> bool {
    component.offset(component::IN_UNIVERSE.offset).read::<u8>().is_some_and(|byte| byte != 0)
}

/// At a seat's end: the mark off (pfbody_unplace).
pub fn unplace(player: Address) {
    if STATE.mark.get().is_none() || player.is_null() || !placed(player) {
        return;
    }
    c_api::mark(player, 0);
    STATE.unmarks.fetch_add(1, Ordering::SeqCst);
}

/// From the tick of a seat: the mark from the ship, so a script asking before the body comes finds the player
/// (pfbody_place_seat).
pub fn place_seat(k: u32) {
    if !(2..=LAST_SLOT).contains(&k)
        || STATE.mark.get().is_none()
        || c_api::slot_seated(k) == 0
        || c_api::slot_player(k).is_null()
    {
        return;
    }
    let ship = c_api::slot_ship(k);
    let anchor = if ship.is_null() { c_api::slot_at(k) } else { ship };
    if anchor.is_null() || !placed(anchor) {
        return;
    }
    if placed(c_api::slot_player(k)) {
        return;
    }
    c_api::mark(c_api::slot_player(k), 1);
    STATE.marks.fetch_add(1, Ordering::SeqCst);
}
