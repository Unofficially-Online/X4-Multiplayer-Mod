//! An object's own speed in its parent's frame as the simulation has it in a step, not as X4 published it for one PC's
//! picture: a ship with an agent has it in the bank that the pathing pass reads, every other object is asked at the
//! pass's time.
use x4::data::{
    component, navigation_agent, navigation_controller, pathing_manager, pathing_state, positional,
};
use x4::guard::{self, Filter};
use x4::{Address, image, registry};

use super::c_api;
use super::chains_read::{Chain, chain_read, parent_of};
use super::transforms_compose::pass_time;
use super::types::{IDENTITY, Matrix, Motion};

/// A speed and a spin, four floats each.
pub(crate) type Speed = [f32; 8];
/// It stands.
pub(crate) const STANDS: Speed = [0.0; 8];

/// `object`'s speed and spin; None: nobody can tell (its parents or its bank could not be read, or X4 fell over it).
pub(crate) fn speed_read(object: Address) -> Option<Speed> {
    let parent = parent_of(object)?;
    if parent.is_null() {
        return Some(STANDS);
    }
    match chain_read(object, parent).0 {
        Chain::Navigated => agent_speed(object),
        Chain::Ancestor => live_speed(object, parent),
        Chain::NotAncestor => None,
    }
}

/// The speed the agent of `object` ended the last pass with (as NavigationController's own answer reads it); a flight
/// controller without an agent moves nothing.
fn agent_speed(object: Address) -> Option<Speed> {
    let controller = object.offset(positional::MOVEMENT_CONTROLLER).read::<Address>()?;
    let banks = controller.offset(navigation_controller::STATE_SLOTS).read::<Address>()?;
    if banks.is_null() {
        return Some(STANDS);
    }
    let bank = image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_READ) as usize;
    if bank > 1 {
        return None;
    }
    banks
        .offset(bank * pathing_state::BANK_SIZE as usize)
        .offset(pathing_state::proposed::LINEAR_VELOCITY)
        .read::<Speed>()
}

/// X4's live answer at the pass's time.
fn live_speed(object: Address, parent: Address) -> Option<Speed> {
    let time = pass_time(image::load_global(&pathing_manager::global::INSTANCE))?;
    let (mut place, mut motion) = (IDENTITY, Motion(STANDS));
    guard::catch(Filter::Any, || c_api::live_motion_call(object, &mut place, &mut motion, time, parent, 0))
        .ok()
        .map(|()| motion.0)
}

/// `place` and `speed`, given in `from`'s frame, put into the frame of `to` by X4's live links at the pass's time (`to`
/// need not be a parent of `from`: X4 goes by the nearest one they share); false: nobody can tell.
pub(crate) fn carried_by(from: Address, to: Address, place: &mut Matrix, speed: &mut Speed) -> bool {
    let Some(time) = pass_time(image::load_global(&pathing_manager::global::INSTANCE)) else { return false };
    let (mut at, mut motion) = (*place, Motion(*speed));
    let done = guard::catch(Filter::Any, || c_api::live_motion_call(from, &mut at, &mut motion, time, to, 1));
    if done.is_ok() {
        (*place, *speed) = (at, motion.0);
    }
    done.is_ok()
}

/// The same between two objects by their runtime IDs; false also when one is gone.
pub(crate) fn carried(from: u64, to: u64, place: &mut Matrix, speed: &mut Speed) -> bool {
    match (registry::find(from), registry::find(to)) {
        (Some(from), Some(to)) => carried_by(from.address(), to.address(), place, speed),
        _ => false,
    }
}

/// The runtime ID of the ship whose agent this thread updates; 0: none.
pub(crate) fn asking_ship() -> u64 {
    let agent = c_api::agent_current();
    if agent.is_null() {
        return 0;
    }
    agent
        .offset(navigation_agent::COMPONENT)
        .read::<Address>()
        .filter(|ship| !ship.is_null())
        .and_then(|ship| ship.offset(component::RUNTIME_ID.offset).read::<u64>())
        .unwrap_or(0)
}
