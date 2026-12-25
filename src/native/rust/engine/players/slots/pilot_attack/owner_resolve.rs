//! vfunc126's owner call (0x6d0b99): the attacker's true owner, a slot's own company answered as X4's player
//! faction of the moment, the slot remembered for the post that follows on this thread.
use x4::{Address, Ordering};

use super::c_api::{self, PLAYER_SLOTS};
use super::state::STATE;

/// The attacker's owner for X4's player test: X4's player faction when the owner is the own company of a slot's
/// ship (the slot kept in the thread's owner slot), else the true owner (patk_owner_answer).
pub fn owner_answer(object: Address) -> Address {
    let owner = c_api::true_owner(object);
    let cell = c_api::faction_cell();
    let now = if cell.is_null() { Address::NULL } else { cell.load_plain::<Address>() };
    c_api::set_owner_slot(0);
    if owner.is_null() || now.is_null() || owner == now {
        return owner;
    }
    let slots = c_api::slot_count().min(PLAYER_SLOTS as u32);
    for slot in 2..=slots {
        let ship = c_api::slot_object(slot - 1);
        if ship.is_null() {
            continue;
        }
        // a ship they gave to another player names that one's company, not theirs
        let company = if c_api::ship_given(slot, ship) != 0 {
            c_api::slot_faction(slot)
        } else {
            c_api::true_owner(ship)
        };
        if company == owner {
            c_api::set_owner_slot(slot);
            STATE.counts.company[slot as usize].fetch_add(1, Ordering::SeqCst);
            return now;
        }
    }
    owner
}
