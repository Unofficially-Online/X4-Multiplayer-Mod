//! Attack notifications follow the slot that X4's listener belongs to. A guest's seated ship also
//! needs the guest's listener when X4 did not already send it the event.
use core::sync::atomic::Ordering;

use x4::{Address, gate};

use super::c_api;
use super::state::STATE;

/// No player, the first player, or the guest slot owning this player object.
fn owner(player: Address) -> u32 {
    if player.is_null() {
        return 0;
    }
    if c_api::first_player() == player {
        return 1;
    }
    (2..=c_api::PLAYER_SLOTS).find(|&k| c_api::slot_player(k) == player).unwrap_or(0)
}

/// Sounds unrelated to a player pass through, as do all sounds outside a session.
fn audible(slot: u32, client: u32, active: bool) -> bool {
    slot == 0 || !active || slot == client
}

/// The alert sound on the native listener's call.
pub fn keep(player: Address) -> bool {
    let slot = owner(player);
    if slot == 0 {
        STATE.alert_other.fetch_add(1, Ordering::SeqCst);
    } else if !audible(slot, c_api::own_slot(), STATE.on.get() != 0 && gate::active()) {
        STATE.alert_dropped.fetch_add(1, Ordering::SeqCst);
        return false;
    } else {
        STATE.alert_own.fetch_add(1, Ordering::SeqCst);
    }
    true
}

/// Only guest clients synthesize a listener call. X4 always handles slot one.
pub fn enabled() -> bool {
    STATE.alert_on.get() != 0
        && STATE.on.get() != 0
        && gate::active()
        && (2..=c_api::PLAYER_SLOTS).contains(&c_api::own_slot())
}

/// Check both parties to the event. The C call borrows the local cooldown and restores it on unwind.
pub fn alert(ship: Address, now: f64) {
    let k = c_api::own_slot();
    if !(2..=c_api::PLAYER_SLOTS).contains(&k) || ship.is_null() || !c_api::slot_seated(k) {
        return;
    }
    let player = c_api::slot_player(k);
    if player.is_null() || c_api::slot_ship(k) != ship || c_api::ship_given(k, ship) != 0 {
        return;
    }
    if c_api::already_piloted(ship, player) != 0 {
        STATE.alert_x4.fetch_add(1, Ordering::SeqCst);
        return;
    }
    c_api::call_alert(k, player, now);
}

#[cfg(test)]
mod tests {
    use super::audible;

    /// Check shared audio, local delivery and the disabled switch for every tested slot.
    #[test]
    fn scoped_alerts_only_play_on_their_own_client() {
        for k in [1, 3, 8] {
            assert!(audible(0, k, true));
            assert!(audible(k, k, true));
            let other = (k % 8) + 1;
            assert!(!audible(other, k, true));
            assert!(audible(other, k, false));
        }
    }
}
