//! Resolve one saved ship, including a replacement hull and temporary stock controllers.
use core::ffi::CStr;

use x4::Address;

use super::c_api::{self as c, Registry, Slot};
use super::x4_needs as game;

/// A new ship can replace a placeholder for any slot 1..count (including slot 1 on a re-hosted continue).
const fn added_index(number: u32, count: u32, runtime: u64) -> Option<u32> {
    if number < 1 || number > count || runtime == 0 {
        return None;
    }
    Some(number - 1)
}

/// The pilot window must still be closed, and the saved ID must have no loaded ship.
pub fn made(number: u32, runtime: u64) -> bool {
    if c::armed.get() == 0 {
        return false;
    }
    let Some(index) = added_index(number, c::slot_count.get(), runtime) else {
        return false;
    };
    if c::issued() >= c::start.get() {
        return false;
    }
    let slot = c::slot(index);
    if slot.renewed() || slot.seen() || slot.dead() || c::resolved(index as usize) != 0 {
        return false;
    }
    if c::reverse(slot.saved()) != 0 {
        return false;
    }
    slot.made(runtime);
    true
}

// The gate is a static library. Exercise the bounds in both builds alongside test_pilot_slot_made.
const _: () = {
    assert!(added_index(0, 4, 1).is_none());
    assert!(matches!(added_index(1, 4, 1), Some(0)));
    assert!(added_index(5, 4, 1).is_none());
    assert!(added_index(3, 4, 0).is_none());
    assert!(matches!(added_index(2, 4, 1), Some(1)));
    assert!(matches!(added_index(4, 4, u64::MAX), Some(3)));
};

/// Match both back pointers before accepting the agent and its possibly null solver.
fn flight(object: Address, controller: &mut Address) -> Result<(Address, Address), &'static CStr> {
    if !game::read_controller(object, controller) {
        return Err(c"controller_unreadable");
    }
    if controller.is_null() {
        return Err(c"no_controller");
    }
    if game::controller_object(*controller) != Some(object) {
        return Err(c"controller_back");
    }
    let agent = game::agent(*controller).ok_or(c"no_agent")?;
    if game::agent_object(agent) != Some(object) {
        return Err(c"agent_back");
    }
    let solver = game::solver(agent).ok_or(c"solver")?;
    Ok((agent, solver))
}

/// Remember a hull without an NPC pilot only on its first stock resolution.
fn bare(slot: Slot, missing: Option<&'static CStr>) -> bool {
    if slot.is_bare() {
        return true;
    }
    if let Some(reason) = missing
        && !slot.seen()
        && slot.stock_number().is_some()
    {
        slot.mark_bare(reason);
        return true;
    }
    false
}

/// Count every highway resolution while retaining the first tick and slot only.
fn highway(number: u32) {
    c::count_highway();
    if c::highway_first.get() == 0 {
        c::highway_first.set(if c::issued() != 0 { c::issued() } else { 1 });
        c::highway_slot.set(number);
    }
}

/// A seen stock ship may lose its normal flight chain while docking or riding a highway.
fn temporary(slot: Slot, object: Address, player: Address, controller: Address) -> bool {
    if controller.is_null() {
        return false;
    }
    let Some(number) = slot.stock_number() else {
        return false;
    };
    let Some(reason) = game::temporary_controller(controller) else {
        return false;
    };
    slot.accept(object, player, None);
    slot.reason(reason);
    if reason == c"highway" {
        highway(number);
    }
    true
}

/// Reverse the stable ID once, then require a matching runtime ID on every registry lookup.
pub fn resolve(slot: Slot, registry: Registry, player: Address) -> bool {
    slot.begin();
    if slot.dead() {
        return slot.refuse(c"dead");
    }
    if !slot.reversed() {
        slot.bind(c::reverse(slot.saved()));
    }
    if slot.runtime() == 0 {
        return slot.refuse(c"no_runtime");
    }
    let Some(object) = registry.lookup(slot) else {
        return slot.refuse(c"no_registry");
    };
    slot.found(object);
    if object.is_null() {
        return slot.refuse(c"not_found");
    }
    let renewed = slot.renewed();
    let Some(id) = game::runtime(object).filter(|&id| id == slot.runtime()) else {
        return slot.refuse(if renewed { c"renewed_id" } else { c"id" });
    };
    if renewed {
        return slot.accept(object, player, None);
    }
    if c::identity(id) != slot.saved() {
        return slot.refuse(c"identity");
    }
    let mut controller = Address::NULL;
    let chain = flight(object, &mut controller);
    if bare(slot, chain.err()) {
        return slot.accept(object, player, None);
    }
    match chain {
        Ok(pair) => slot.accept(object, player, Some(pair)),
        Err(reason) => temporary(slot, object, player, controller) || slot.refuse(reason),
    }
}
