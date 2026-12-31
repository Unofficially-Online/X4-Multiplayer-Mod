//! K1: this client's input contexts follow its own slot. The input contexts are one set per process and X4 asks
//! about its own player, slot 1: a SPACE edge of another slot's stand-up or sit-down is not recorded as this
//! client's own.
use x4::data::{player, player_controller};

use super::posts_resolve::walking;
use super::state::{STATE, count};
use super::types::LAST_SLOT;
use super::{at, base, c_api, canonical_player};

/// K1 applies: this client captures a slot; for slot 1 only once slots can walk (pfoot_k1).
pub fn k1() -> bool {
    STATE.armed.is_set()
        && c_api::capturing() != 0
        && c_api::capture_slot() >= 1
        && c_api::capture_slot() <= LAST_SLOT
        && (c_api::capture_slot() >= 2 || c_api::slots_armed() != 0)
}

/// This client's own slot holds its ship's controls: slot k seated or dead; slot 1 its PlayerController
/// (pfoot_own_seated).
pub fn own_seated() -> bool {
    let k = c_api::capture_slot();
    if k == 1 {
        return !c_api::native_controller().is_null();
    }
    if !(2..=LAST_SLOT).contains(&k) {
        return false;
    }
    c_api::pilot_dead(k) != 0 || !c_api::slot_controller(k).is_null()
}

/// This client's own slot k (2..N) walks: pilot_foot_slots' answer as it gives it (pfoot_own_walking).
pub fn own_walking() -> i32 {
    c_api::own_walking()
}

/// pilot_stock's SPACE refresh answer on this client as C's char; X4's is whether the canonical player has a
/// controller (pfoot_refresh_answer).
pub fn refresh_answer(canonical: i8) -> i8 {
    if k1() && c_api::capture_slot() >= 2 { i8::from(own_seated()) } else { canonical }
}

/// The canonical player's eject holds one count of the controls' deactivation; read outside every scope only
/// (pfoot_canon_lock).
pub fn canon_lock() -> bool {
    if c_api::scope_slot() != 0 || base().is_null() {
        return false;
    }
    canonical_player()
        .and_then(|player_object| player_object.offset(player::EJECT_LOCK).read::<u8>())
        .is_some_and(|lock| lock != 0)
}

/// The menus, the map and the locks of this client's own that hold the controls: X4's count, without the canonical
/// player's eject on a client of slot 2..N.
fn own_holds() -> u32 {
    let share = at(player_controller::global::CONTROLS_DEACTIVATION_COUNT.rva).load_plain::<u32>();
    if c_api::capture_slot() >= 2 && share != 0 && canon_lock() { share - 1 } else { share }
}

/// This client's own slot flies its ship by hand: it holds its controls, and nothing of this client's holds them back.
pub fn own_flies() -> bool {
    own_seated() && own_holds() == 0
}

/// A SPACE edge on this client that is not to be recorded as its slot's (true), or one that is (false)
/// (pfoot_space_foreign).
pub fn space_foreign(active: bool) -> bool {
    if !k1() {
        return false;
    }
    let own = c_api::capture_slot();
    let scope = c_api::scope_slot();
    // The answer to an edge that was not recorded.
    let held = STATE.k1_held.get();
    if if active { held > 0 } else { held < 0 } {
        STATE.k1_held.set(0);
        count(&STATE.k1_ignored);
        return true;
    }
    let foreign = if scope != 0 && scope != own {
        true // another slot's stand-up or sit-down, replayed in its scope
    } else {
        // The edge of another slot's change arrives outside every scope: who holds controls now tells.
        let share = own_holds();
        let holds = if own >= 2 { own_seated() } else { c_api::canonical_has_controller() != 0 };
        if !active {
            // Whatever clears the enabled byte outside a scope is X4 acting for its own player: client 1 only.
            holds
                && share == 0
                && (own >= 2
                    || at(player_controller::global::INPUT_CONTROLS_STARTED.rva).load_plain::<u8>() != 0)
        } else {
            // X4 asks for the contexts (0xd9cc30) only while nothing holds the controls back: under this client's own
            // open map or menu the edge comes of another slot's seat, taken in that slot's scope.
            scope == 0 && (!holds || share != 0)
        }
    };
    if foreign {
        STATE.k1_held.set(if active { -1 } else { 1 });
        count(&STATE.k1_ignored);
        return true;
    }
    STATE.k1_held.set(0);
    false // a menu, the map, a lock, its own stand-up or seat: this client's own, recorded
}

/// The UI's first-person flag wants: this client's own slot walks (slot 1: X4's own walking state).
pub fn own_or_slot_walking() -> bool {
    if c_api::capture_slot() >= 2 { walk_controls() } else { walking() }
}

/// An active choice wheel consumes the walking player's pointer.
pub fn walk_controls() -> bool {
    own_walking() != 0 && c_api::own_choices(c_api::capture_slot()) == 0
}
