//! A player takes a ship's controls: from the take's first moment the ship counts as that player's, so a scene the
//! take itself makes does not make it traffic; one that is traffic already leaves the scene first, by X4's own call.
use core::sync::atomic::Ordering;

use x4::Address;

use super::c_api::{free_ship, install_hand};
use super::ships_read::{find_highway, find_scene, hangs_in_scene, is_in_highway};
use super::state::STATE;

/// Before slot `k`'s take of `ship`, UI thread. False: X4's call faulted, or the hand-over's site is not X4's.
pub fn begin(k: u32, ship: Address) -> bool {
    STATE.taking_ship.set(ship);
    STATE.taking.store(k, Ordering::SeqCst);
    if !STATE.installed.is_set() {
        return true;
    }
    if !install_hand() {
        return false;
    }
    let Some(highway) = find_highway(ship).filter(|&at| is_in_highway(ship, at)) else {
        return true;
    };
    STATE.takes.fetch_add(1, Ordering::SeqCst);
    let Some(scene) = find_scene(ship, highway) else {
        return true;
    };
    STATE.freed.fetch_add(1, Ordering::SeqCst);
    free_ship(scene, ship)
}

/// Behind the take, done or not.
pub fn end() {
    if hangs_in_scene(STATE.taking_ship.get()) {
        STATE.left.fetch_add(1, Ordering::SeqCst);
    }
    STATE.taking.store(0, Ordering::SeqCst);
    STATE.taking_ship.set(Address::NULL);
}
