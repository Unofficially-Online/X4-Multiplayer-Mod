//! The native pass's controller check while slot 1 may be off its seat: seated, leaving, walking, docked, at a
//! post; a PlayerController again is a sit-down (adopted) or another vehicle.
use x4::data::controller;
use x4::{Address, CText};

use super::posts_resolve::{
    at_post, docked_seat, in_pilot_seat, left_pilot_seat, moved_out, post_aboard, post_player, put_out,
    ship_docked_seat, ship_docks,
};
use super::state::{STATE, count};
use super::types::{FootState, GRACE_TICKS, LEAVE_TICKS};
use super::{c_api, fail, read_pointer};

/// The check's answer (pfoot_check's int).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Check {
    /// The seated checks apply (0).
    Seated,
    /// A walking pass: the controller checks are done (1).
    Walking,
    /// Failed, with pfoot_why (-1).
    Failed,
    /// Another vehicle for the caller to adopt (2).
    Adopt,
}

/// Stop reason 185 with "foot_controller".
fn controller_failed() -> Check {
    fail(c"foot_controller");
    Check::Failed
}

/// The pass's controller check; `held` is pilot_native's PlayerController, read and written as the C writes it
/// through its pointer (pfoot_check).
pub fn check(
    tick: u64,
    controller_now: Address,
    held: x4::c::Word<Address>,
    ship_now: Address,
    flight: u32,
    replayed_flight: u32,
) -> Check {
    if !STATE.armed.is_set() {
        return Check::Seated;
    }
    if STATE.state.get() == FootState::SEATED {
        // Re-entering TakeControl on the same ship (e.g. double-clicking the pilot chair across
        // input delay while flight_control == 0) allocates a fresh PlayerController on ship_now.
        // Adopt it instead of aborting the session with reason=155 (stock_controller_changed).
        if !controller_now.is_null()
            && !held.get().is_null()
            && controller_now != held.get()
            && read_pointer(controller_now.offset(controller::OBJECT)) == Some(ship_now)
        {
            held.set(controller_now);
            STATE.transition_tick.set(tick);
            count(&STATE.adopted);
            return Check::Seated;
        }
        if !controller_now.is_null() || held.get().is_null() {
            return Check::Seated;
        }
        if ship_docks(ship_now) {
            // Its ship docks: X4 replaced the PlayerController the pass held with its docking controller.
            STATE.state.set(FootState::DOCKED);
            count(&STATE.docks);
        } else if put_out(post_player(), ship_now) {
            // X4 stood its player up itself, as it does when the ship the player sits in is sold.
            STATE.state.set(FootState::WALKING);
            count(&STATE.put_outs);
        } else if moved_out(post_player(), ship_now) {
            // An X4 script put its player into another room: in a seat without a controller until they get up.
            let still_seated = in_pilot_seat(post_player());
            STATE.script_seat.set(still_seated);
            STATE.state.set(if still_seated { FootState::DOCKED } else { FootState::WALKING });
            count(&STATE.moved_outs);
        } else {
            return Check::Seated;
        }
        STATE.transition_tick.set(tick);
        held.set(Address::new(0));
    }
    if STATE.state.get() == FootState::LEAVING {
        if !controller_now.is_null() && controller_now == held.get() {
            if tick > STATE.leave_tick.get().wrapping_add(LEAVE_TICKS) {
                STATE.state.set(FootState::SEATED);
                count(&STATE.kept_seated);
            }
            return Check::Seated; // X4 has not taken the player out (yet): seated
        }
        if !controller_now.is_null() {
            return controller_failed();
        }
        // X4 deleted the seat's PlayerController with the stand-up: nothing may hold it now.
        STATE.state.set(FootState::WALKING);
        STATE.transition_tick.set(tick);
        held.set(Address::new(0));
    }
    if controller_now.is_null() {
        // Walking: flight control is the replayed SPACE state once its edge (capture + delay) is through.
        if tick > STATE.transition_tick.get().wrapping_add(GRACE_TICKS) && flight != replayed_flight {
            fail(c"foot_flight_drift");
            return Check::Failed;
        }
        // X4's fast travel or chair click puts slot 1 in the pilot's seat of a docked ship with no
        // PlayerController: docked, as a save made there starts (the docked menu's Get Up is then slot 1's
        // GET_UP). When that docked ship is another ship than ship_now (e.g. walking onto a ship docked on a
        // station or carrier, sitting down, and undocking later), adopt it immediately so Get Up works,
        // SAVE_SLOT saves it, and undocking later sees ship == ship_now. Out of that seat without a GET_UP
        // (a teleport): walking. Simulation state.
        let state = STATE.state.get();
        let player = post_player();
        if left_pilot_seat(player) {
            STATE.script_seat.set(false);
        }
        if matches!(state, FootState::WALKING | FootState::POST | FootState::DOCKED) {
            let seat_ship = if in_pilot_seat(player) && !STATE.script_seat.is_set() {
                c_api::ship_around(player)
            } else {
                Address::NULL
            };
            if !seat_ship.is_null() && seat_ship != ship_now {
                if ship_docked_seat(seat_ship) && c_api::adopt_docked(seat_ship) != 0 {
                    STATE.state.set(FootState::DOCKED);
                    STATE.transition_tick.set(tick);
                    count(&STATE.docks);
                }
            } else if (state == FootState::WALKING || state == FootState::POST)
                && docked_seat(player, ship_now)
            {
                STATE.state.set(FootState::DOCKED);
                STATE.transition_tick.set(tick);
                count(&STATE.docks);
            } else if state == FootState::DOCKED && left_pilot_seat(player) {
                STATE.state.set(FootState::WALKING);
                STATE.transition_tick.set(tick);
            }
        }
        // At a post and walking follow X4's control position (simulation state).
        if STATE.state.get() == FootState::WALKING && at_post(post_player(), ship_now) {
            STATE.state.set(FootState::POST);
            STATE.transition_tick.set(tick);
            count(&STATE.posts);
            if !post_aboard(post_player(), ship_now) {
                count(&STATE.posts_other);
            }
        } else if STATE.state.get() == FootState::POST && !at_post(post_player(), ship_now) {
            STATE.state.set(FootState::WALKING);
            STATE.transition_tick.set(tick);
            count(&STATE.post_leaves);
        }
        count(&STATE.walk_passes);
        let stage = match STATE.state.get() {
            FootState::DOCKED => c"docked",
            FootState::POST => c"post",
            _ => c"walking",
        };
        STATE.stage.set(CText::of(stage));
        return Check::Walking;
    }
    // A PlayerController again: sat down (adopted), another vehicle where one is expected or the suit X4
    // threw its player into, else stop.
    STATE.script_seat.set(false);
    let ship = match read_pointer(controller_now.offset(controller::OBJECT)) {
        Some(ship) if !ship.is_null() => ship,
        _ => return controller_failed(),
    };
    if ship != ship_now {
        if c_api::adopt_ok(tick, ship_now) == 0 && c_api::thrown(ship) == 0 {
            return controller_failed();
        }
        STATE.state.set(FootState::SEATED);
        STATE.transition_tick.set(tick);
        STATE.stage.set(CText::of(c"seated"));
        return Check::Adopt;
    }
    held.set(controller_now);
    STATE.state.set(FootState::SEATED);
    STATE.transition_tick.set(tick);
    STATE.stage.set(CText::of(c"seated"));
    count(&STATE.adopted);
    Check::Seated
}

/// Slot 1's ship died while a replayed GET_UP waited for X4's stand-up: the eject took the player into its suit,
/// so the GET_UP is void, counted as kept (pfoot_void_leave).
pub fn void_leave(tick: u64) {
    if !STATE.armed.is_set() || STATE.state.get() != FootState::LEAVING {
        return;
    }
    STATE.state.set(FootState::SEATED);
    STATE.transition_tick.set(tick);
    count(&STATE.kept_seated);
}

/// Within the grace after a transition a seated pass's flight control check waits for the replayed edge
/// (pfoot_flight_grace).
pub fn flight_grace(tick: u64) -> bool {
    STATE.armed.is_set()
        && STATE.transition_tick.get() != 0
        && tick <= STATE.transition_tick.get().wrapping_add(GRACE_TICKS)
}
