//! The cruise under a menu: PlayerAutoPilotBehaviour's cruise speed (slot 17) and roll level (slot 5) answered
//! for slot k's ship from slot k's own replayed input, X4's own answer for every other ship; player 1's, asked by a pass
//! that runs beside the menus (X4MP_PATH_EARLY), from the inputs kept before that pass's release. FLOAT: C's f32
//! operations in C's order (the velocity reaches X4's pathing).
use x4::{Address, Ordering, data, math};

use super::c_api;
use super::slot_find::slot_of;
use super::state::STATE;
use super::types::{NEAR_ZERO, SPEED_FLOATS};
use crate::perf::pipe_path::early_player;

/// The slot 2..N whose ship this behaviour flies for a player, with its Agent; slot 0 (C: none): X4's own player's;
/// None: X4's answer holds (ptrv_cruise_slot).
fn cruise_slot(behaviour: Address) -> Option<(u32, Address)> {
    if c_api::installed() == 0 {
        return None;
    }
    let model = behaviour.offset(data::player_auto_pilot_behaviour::STEERING_MODEL).read::<Address>()?;
    if model.is_null() {
        return None;
    }
    let agent = model.offset(data::flight_control_model::proposed::AGENT).read::<Address>()?;
    if agent.is_null() {
        return None;
    }
    let own = agent.offset(data::agent::proposed::ENTITY_IS_PLAYER).read::<u8>()?;
    if own == 0 {
        return None;
    }
    let ship = agent.offset(data::agent::proposed::NAVIGATION_AGENT_COMPONENT).read::<Address>()?;
    let k = slot_of(ship);
    if k != 0 && c_api::scope_slot() == k {
        return None;
    }
    Some((k, agent))
}

/// The part of its top speed slot k's ship is asked for: the forward input, else the throttle. None: X4's answer holds.
fn wanted(k: u32) -> Option<f32> {
    if k == 0 {
        return early_player::cruise().map(|(ahead, _)| ahead);
    }
    let mut ahead = 0.0f32;
    let mut throttle = 0.0f32;
    if c_api::store_read_f32(k, data::player_input::global::LINEAR_Z.rva, &mut ahead) == 0
        || c_api::store_read_f32(k, data::player_input::global::THROTTLE_DESIRED.rva, &mut throttle) == 0
    {
        return None;
    }
    Some(if math::fabsf(ahead) < NEAR_ZERO { throttle } else { ahead })
}

/// X4's own answer at `rva` (or the tests') (ptrv_cruise_original).
fn original(rva: u32, behaviour: Address, speed: Address) -> usize {
    match STATE.tests.cruise.get() {
        Some(test) => c_api::call_cruise_test(test, rva, behaviour, speed),
        None => c_api::call_cruise(rva, behaviour, speed),
    }
}

/// The float at index i of X4's velocity array.
fn speed_at(speed: Address, i: usize) -> Address {
    speed.offset(i * size_of::<f32>())
}

/// Slot 17 for slot k's ship: the wanted velocity scaled down to slot k's own cruise speed (forward input, else
/// throttle, times the Agent's top speed), then that speed added ahead (ptrv_cruise_speed).
pub fn speed(behaviour: Address, speed: Address) -> usize {
    let rva = data::player_auto_pilot_behaviour::proposed::rva::AUTOPILOT_BEHAVIOUR_CRUISE_SPEED;
    STATE.counts.cruise_calls.fetch_add(1, Ordering::SeqCst);
    let Some((k, agent)) = cruise_slot(behaviour) else { return original(rva, behaviour, speed) };
    let Some(mut ahead) = wanted(k) else { return original(rva, behaviour, speed) };
    let Some(top) = agent.offset(data::agent::proposed::FLIGHT_LIMITS).read::<f32>() else {
        return original(rva, behaviour, speed);
    };
    STATE.counts.cruise_slots.fetch_add(i64::from(k != 0), Ordering::SeqCst);
    ahead *= top;
    let (x, y, z) = (
        speed_at(speed, 0).load_plain::<f32>(),
        speed_at(speed, 1).load_plain::<f32>(),
        speed_at(speed, 2).load_plain::<f32>(),
    );
    let square = x * x + (y * y + z * z);
    let length = math::sqrtf(square);
    if length >= NEAR_ZERO && length > ahead {
        let scale = ahead / length;
        for i in 0..SPEED_FLOATS {
            let at = speed_at(speed, i);
            at.store_plain(at.load_plain::<f32>() * scale);
        }
    }
    let forward = speed_at(speed, 2);
    forward.store_plain(forward.load_plain::<f32>() + ahead);
    0
}

/// Slot 5 for slot k's ship: it rolls level when slot k gives no roll input, its roll assist is on and its
/// player's auto-roll option is set (ptrv_cruise_roll).
pub fn roll(behaviour: Address, unused: Address) -> usize {
    let rva = data::player_auto_pilot_behaviour::proposed::function::AUTOPILOT_BEHAVIOUR_ROLLS_LEVEL.rva;
    STATE.counts.cruise_calls.fetch_add(1, Ordering::SeqCst);
    let Some((k, _agent)) = cruise_slot(behaviour) else { return original(rva, behaviour, unused) };
    if k == 0 {
        let kept = early_player::cruise();
        return kept.map_or_else(|| original(rva, behaviour, unused), |(_, level)| usize::from(level));
    }
    let mut roll = 0.0f32;
    if c_api::store_read_f32(k, data::player_input::global::ROLL.rva, &mut roll) == 0 {
        return original(rva, behaviour, unused);
    }
    STATE.counts.cruise_slots.fetch_add(1, Ordering::SeqCst);
    let levels = math::fabsf(roll) < NEAR_ZERO && c_api::roll_assist(k) != 0 && c_api::fly_rolls(k) != 0;
    usize::from(levels)
}

/// The ship a behaviour steers: its model's agent's component.
fn ship_of(behaviour: Address) -> Option<Address> {
    let model = behaviour.offset(data::player_auto_pilot_behaviour::STEERING_MODEL).read::<Address>()?;
    if model.is_null() {
        return None;
    }
    let agent = model.offset(data::flight_control_model::proposed::AGENT).read::<Address>()?;
    if agent.is_null() {
        return None;
    }
    agent.offset(data::agent::proposed::NAVIGATION_AGENT_COMPONENT).read::<Address>()
}

/// The autopilot of slot k's ship rolls it level as slot k's player has it in the options; X4's own answer is
/// the option alone, slot 1's while the simulation runs (ptrv_auto_roll).
pub fn auto_roll(behaviour: Address, unused: Address) -> usize {
    let k = if c_api::installed() == 0 { 0 } else { ship_of(behaviour).map_or(0, slot_of) };
    if k == 0 {
        return original(c_api::auto_roll_rva(), behaviour, unused);
    }
    usize::from(c_api::fly_rolls(k) != 0)
}
