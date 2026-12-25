//! A craft's new target, put right behind the orders of the step (C: settle.h, which tells why).
//! X4 gives every real craft of the traffic its place on the lane, counted in the zone it hangs in. In the step it gets
//! another zone, its pathing agent still counts in the old one, and the order that turns the agent's numbers waits for the
//! step's end: a target written before it would be turned once more. So it is kept, and written again behind the orders.
use x4::Address;
use x4::data::{
    component, navigation_agent, navigation_controller as nav, pathing_manager, pathing_state, positional,
};
use x4::image;
use x4::math::sqrt;

use super::c_api as c;
use super::types::{KEPT, Kept};

/// The pathing agent: the runtime ID of the zone it counts in.
const AGENT_ZONE: usize = 0xef8;
/// A state bank: the two targets X4 writes, 64 bytes each.
const BANK_TARGET: usize = 0xd0;

/// The pathing agent of a craft flown by X4's own navigation.
fn agent(craft: Address) -> Option<Address> {
    if craft.is_null() {
        return None;
    }
    let controller = craft.offset(positional::MOVEMENT_CONTROLLER).read::<Address>()?;
    if controller.is_null()
        || controller.read::<Address>()? != image::address(nav::global::VTABLE.rva)
        || controller.offset(nav::OWNER).read::<Address>()? != craft
    {
        return None;
    }
    let agent = controller.offset(nav::AGENT).read::<Address>()?;
    let banks = controller.offset(nav::STATE_SLOTS).read::<Address>()?;
    (!agent.is_null() && banks == agent.offset(navigation_agent::STATE_BANKS)).then_some(agent)
}

/// The kept target, when the craft's agent does not count in the craft's zone yet.
fn apart(craft: Address, position: Address, pose: Address) -> Option<Kept> {
    let counted = agent(craft)?.offset(AGENT_ZONE).read::<u64>()?;
    let parent = craft.offset(component::PARENT.offset).read::<Address>()?;
    if parent.is_null() || position.is_null() || pose.is_null() {
        return None;
    }
    let zone = parent.offset(component::RUNTIME_ID.offset).read::<u64>()?;
    if zone == counted {
        return None;
    }
    let index = image::address(pathing_manager::global::STATE_BUFFER_INDEX_READ.rva);
    let mut target = [0.0; 32];
    target[..16].copy_from_slice(&position.load_plain::<[f32; 16]>());
    target[16..].copy_from_slice(&pose.load_plain::<[f32; 16]>());
    Some(Kept {
        craft: craft.offset(component::RUNTIME_ID.offset).read::<u64>()?,
        zone,
        bank: index.read::<u32>()? & 1,
        pad: 0,
        target,
    })
}

/// Before X4's write, on any thread of the pass.
pub fn keep(craft: Address, position: Address, pose: Address) {
    let Some(kept) = apart(craft, position, pose) else {
        return;
    };
    let at = c::count_kept() - 1;
    if at >= KEPT {
        c::count_kept_full();
        return;
    }
    c::put_kept(at, kept);
}

/// How far the first three numbers of two targets lie apart.
fn way(now: &[f32; 32], kept: &[f32; 32]) -> f64 {
    let apart = |j: usize| f64::from(now[j]) - f64::from(kept[j]);
    sqrt((0..3).map(|j| apart(j) * apart(j)).sum())
}

/// One kept target: None when the craft is gone or its agent does not count in that zone.
fn put(kept: &Kept) -> Option<()> {
    let agent = agent(c::component_by_id(kept.craft))?;
    if agent.offset(AGENT_ZONE).read::<u64>()? != kept.zone {
        return None;
    }
    let bank = navigation_agent::STATE_BANKS + kept.bank as usize * pathing_state::BANK_SIZE as usize;
    let target = agent.offset(bank + BANK_TARGET);
    let now = target.read::<[f32; 32]>()?;
    if now.map(f32::to_bits) == kept.target.map(f32::to_bits) {
        return Some(());
    }
    target.store_plain(kept.target);
    c::turned_righted.set(c::turned_righted.get() + 1);
    c::turned_step.set(c::issued() as i64);
    c::turned_metres.set(c::turned_metres.get().max(way(&now, &kept.target)));
    Some(())
}

/// Behind the step's orders and before its pathing pass, the pathing threads idle.
pub fn settle() {
    for index in 0..c::take_kept().min(KEPT) {
        c::turned_kept.set(c::turned_kept.get() + 1);
        if put(c::kept(index)).is_none() {
            c::turned_left.set(c::turned_left.get() + 1);
        }
    }
}
