//! K1's X4 calls: the UI's first-person flag, the get-up key's context, the UI message manager's player and the
//! undock key's context, each as this client's own slot wants it, through X4's own functions (pinned; a fault
//! leaves that part to X4 from then on).
use x4::Address;
use x4::data::{game_client, input, message_manager, player, ui_controller};
use x4::guard::{self, Filter};

use super::requests_read::context_held;
use super::spaces_resolve::own_or_slot_walking;
use super::state::{STATE, count};
use super::types::{FootState, LAST_SLOT};
use super::{at, base, c_api, canonical_player, input_object, read_object, read_pointer};

/// X4's UI controller as its first-person functions find it ([[game client] + cell]); None unreadable.
fn ui_controller() -> Option<Address> {
    let root = read_object(at(game_client::global::INSTANCE.rva))?;
    let holder = read_object(root.offset(game_client::UI_CONTROLLER_CELL))?;
    read_object(holder)
}

/// The context request vector X4's withdraw takes (input + its context callbacks).
fn withdraw_target(input_of: Address) -> Address {
    input_of.offset(input::proposed::CONTEXT_CALLBACKS)
}

/// Every pass outside any scope: the UI's message manager gets X4's own player back (pfoot_k1_manager).
pub fn manager() {
    let Some(set_player) = STATE.ui_set_player.get() else { return };
    if c_api::scope_slot() != 0 {
        return;
    }
    let Some(controller) = ui_controller() else { return };
    let Some(manager_of) = read_object(controller.offset(ui_controller::proposed::MESSAGE_MANAGER)) else {
        return;
    };
    let Some(now) = read_pointer(manager_of.offset(message_manager::proposed::PLAYER)) else { return };
    let Some(player_object) = canonical_player() else { return };
    if now == player_object {
        return;
    }
    if guard::catch(Filter::AccessViolation, || c_api::call_set_player(set_player, manager_of, player_object))
        .is_err()
    {
        count(&STATE.k1_manager_faults);
        STATE.ui_set_player.set(None);
        return;
    }
    count(&STATE.k1_manager_fixed);
}

/// Whether slot `k` wants CONTEXT_GET_UP held: None while slot 1 is leaving or for out-of-range slots. `seated`:
/// slot k has a seat; for slot 1, X4's own player holds a control position (a chair that is no post counts as
/// walking).
pub(crate) fn getup_wanted(k: u32, slot1_state: FootState, seated: bool) -> Option<bool> {
    if k == 1 {
        match slot1_state {
            FootState::SEATED | FootState::DOCKED | FootState::POST => Some(true),
            FootState::WALKING => Some(seated),
            _ => None,
        }
    } else if (2..=LAST_SLOT).contains(&k) {
        Some(seated)
    } else {
        None
    }
}

/// Every pass outside any scope: the get-up key's context as this client's own slot's seat wants it
/// (pfoot_k1_getup).
pub fn getup() {
    let k = c_api::capture_slot();
    let input_of = input_object();
    let (Some(request), Some(withdraw), Some(input_of)) =
        (STATE.getup_request.get(), STATE.context_withdraw.get(), input_of)
    else {
        return;
    };
    if c_api::scope_slot() != 0 {
        return;
    }
    let seated = if k >= 2 { c_api::slot_seated(k) != 0 } else { c_api::canon_seated() != 0 };
    let Some(want) = getup_wanted(k, STATE.state.get(), seated) else {
        return;
    };
    let held = context_held(input::proposed::CONTEXT_GET_UP, input::proposed::REQUESTER_PLAYER_CONTROLLER);
    if held < 0 {
        count(&STATE.k1_getup_unreadable);
        return;
    }
    if i32::from(want) == held {
        return;
    }
    let called = guard::catch(Filter::AccessViolation, || {
        if want {
            request();
        } else {
            c_api::call_withdraw(
                withdraw,
                withdraw_target(input_of),
                input::proposed::CONTEXT_GET_UP as i32,
                input::proposed::REQUESTER_PLAYER_CONTROLLER as i32,
            );
        }
    });
    if called.is_err() {
        STATE.getup_request.set(None);
        count(&STATE.k1_getup_unreadable);
        return;
    }
    count(if want { &STATE.k1_getup_asked } else { &STATE.k1_getup_withdrawn });
}

/// Every pass outside any scope: X4's own routine decides the undock key's context again for this client's own
/// player; a request the routine does not know of is withdrawn first (pfoot_k1_undock).
pub fn undock() {
    let k = c_api::capture_slot();
    let Some(undock_set) = STATE.undock_set.get() else { return };
    if c_api::scope_slot() != 0 || base().is_null() || !(1..=LAST_SLOT).contains(&k) {
        return;
    }
    let player_object = if k >= 2 { Some(c_api::slot_player(k)) } else { canonical_universe_player() };
    let Some(player_object) = player_object.filter(|player_object| !player_object.is_null()) else { return };
    let before =
        context_held(input::proposed::CONTEXT_UNDOCK_ACTION, input::proposed::REQUESTER_PLAYER_CONTROLLER);
    let input_of = input_object();
    if before == 1
        && let (Some(withdraw), Some(input_of)) = (STATE.context_withdraw.get(), input_of)
        && at(player::global::UNDOCK_CONTEXT_REQUESTED.rva).read::<u8>() == Some(0)
    {
        let withdrawn = guard::catch(Filter::AccessViolation, || {
            c_api::call_withdraw(
                withdraw,
                withdraw_target(input_of),
                input::proposed::CONTEXT_UNDOCK_ACTION as i32,
                input::proposed::REQUESTER_PLAYER_CONTROLLER as i32,
            );
            count(&STATE.k1_undock_stale);
        });
        if withdrawn.is_err() {
            STATE.undock_set.set(None);
            count(&STATE.k1_undock_faults);
            return;
        }
    }
    if guard::catch(Filter::AccessViolation, || c_api::call_undock_set(undock_set, player_object, 0)).is_err()
    {
        STATE.undock_set.set(None);
        count(&STATE.k1_undock_faults);
        return;
    }
    if before >= 0
        && context_held(input::proposed::CONTEXT_UNDOCK_ACTION, input::proposed::REQUESTER_PLAYER_CONTROLLER)
            != before
    {
        count(&STATE.k1_undock_changed);
    }
}

/// X4's own player as the universe holds it, the player read without a null check (the undock's form).
fn canonical_universe_player() -> Option<Address> {
    let universe = read_object(at(x4::data::universe::global::INSTANCE.rva))?;
    read_pointer(universe.offset(x4::data::universe::PLAYER.offset))
}

/// Every pass: the UI's first-person flag as this client's own slot wants it (pfoot_k1_ui).
pub fn ui() {
    let [Some(_), Some(_)] = STATE.fp_ui.get() else { return };
    let Some(controller) = ui_controller() else { return };
    let Some(flag) = controller.offset(ui_controller::proposed::FIRST_PERSON).read::<u8>() else { return };
    // Client 1 as well: a slot 2..N's edges run X4's two functions on this process's one UI too.
    let want = own_or_slot_walking() || c_api::local_active() == 1;
    if (flag != 0) == want {
        return;
    }
    let turn = STATE.fp_ui.get()[usize::from(want)].expect("pfoot_fp_ui");
    if guard::catch(Filter::AccessViolation, || turn()).is_err() {
        count(&STATE.k1_ui_faults);
        STATE.fp_ui.set([None, None]);
        return;
    }
    count(&STATE.k1_ui_fixed);
}

#[cfg(test)]
mod tests {
    use super::{FootState, LAST_SLOT, getup_wanted};

    /// Slot 1 seated, docked, or at a secondary post must keep CONTEXT_GET_UP active.
    #[test]
    fn slot1_seated_states_request_getup_context() {
        assert_eq!(getup_wanted(1, FootState::SEATED, false), Some(true));
        assert_eq!(getup_wanted(1, FootState::DOCKED, false), Some(true));
        assert_eq!(getup_wanted(1, FootState::POST, false), Some(true));
    }

    /// Slot 1 walking withdraws CONTEXT_GET_UP, in a chair that is no post it keeps the key; slot 1 leaving
    /// defers to X4's stand-up transition.
    #[test]
    fn slot1_walking_withdraws_and_leaving_defers() {
        assert_eq!(getup_wanted(1, FootState::WALKING, false), Some(false));
        assert_eq!(getup_wanted(1, FootState::WALKING, true), Some(true));
        assert_eq!(getup_wanted(1, FootState::LEAVING, true), None);
    }

    /// Slots 2..N follow their seat state and invalid slot numbers are ignored.
    #[test]
    fn guest_slots_follow_seat_and_invalid_slots_ignore() {
        assert_eq!(getup_wanted(0, FootState::SEATED, true), None);
        assert_eq!(getup_wanted(LAST_SLOT + 1, FootState::SEATED, true), None);
        for k in 2..=LAST_SLOT {
            assert_eq!(getup_wanted(k, FootState::WALKING, true), Some(true));
            assert_eq!(getup_wanted(k, FootState::SEATED, false), Some(false));
        }
    }
}
