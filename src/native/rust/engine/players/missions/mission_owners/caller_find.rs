//! Who is behind a call, for the log alone: the ship or station by its number, whose company it is and whose the last
//! order was. Everything is read as `ai_frames_resolve` reads it to choose who sees the call; nothing is changed.
use x4::Address;
use x4::data::{ai_script_context, component};

use super::ai_frames_resolve::{CHAIN, context_vtable, true_owner, walk_chain};
use super::c_api::{self, script_u64};
use super::commands;
use super::types::SLOTS_U32;

/// What the log says about a caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Caller {
    /// Runtime ID of the ship or station the caller is or is aboard; 0 none.
    pub ship: u64,
    /// The players whose company owns it, a digit each (13: players 1 and 3); 0 nobody's of the players.
    pub company: u32,
    /// The player of the last order; 0 none.
    pub ordered: u32,
    /// That order was given to what the ship is docked at, not to the ship.
    pub outer: bool,
}

impl Caller {
    /// No ship is known.
    pub const NONE: Self = Self { ship: 0, company: 0, ordered: 0, outer: false };
}

/// The caller behind this AI script context.
pub(crate) fn caller_of_script(context: Address) -> Caller {
    if context.is_null() || script_u64(context) != Some(context_vtable()) {
        return Caller::NONE;
    }
    script_u64(context.offset(ai_script_context::ENTITY)).map_or(Caller::NONE, caller_at)
}

/// The caller with this runtime ID.
pub(crate) fn caller_of_person(id: u64) -> Caller {
    caller_at(c_api::command_component(id).value() as u64)
}

/// The players in the company `owner`, a digit each.
fn members(owner: u64, faction_of: impl Fn(u32) -> u64) -> u32 {
    (1..=SLOTS_U32).filter(|&k| owner != 0 && faction_of(k) == owner).fold(0, |digits, k| digits * 10 + k)
}

/// The company player k is in; 0 where nobody plays.
fn company_of_player(k: u32) -> u64 {
    let player = if k == 1 { c_api::slot_p1() } else { c_api::slot_player(k) };
    if player.is_null() { 0 } else { c_api::faction_of(k).value() as u64 }
}

/// The caller at this object, by its parents.
fn caller_at(entity: u64) -> Caller {
    if entity == 0 || c_api::slot_frame_thread() == 0 {
        return Caller::NONE;
    }
    let mut chain = [0u64; CHAIN];
    let len = walk_chain(entity, &mut chain);
    let chain = &chain[..len];
    let Some(place) = chain.iter().position(|&at| c_api::command_ship(Address::new(at as usize)) != 0) else {
        return Caller::NONE;
    };
    let ship = chain[place];
    let order = chain
        .iter()
        .enumerate()
        .map(|(at, &object)| (at, commands::slot_of(Address::new(object as usize))))
        .find(|&(_, slot)| slot != 0);
    Caller {
        ship: script_u64(Address::new(ship as usize).offset(component::RUNTIME_ID.offset)).unwrap_or(0),
        company: members(true_owner(ship).unwrap_or(0), company_of_player),
        ordered: order.map_or(0, |(_, slot)| slot),
        outer: order.is_some_and(|(at, _)| at > place),
    }
}

/// The digits of a company.
#[cfg(test)]
mod tests {
    use super::members;

    /// Two players share a company, one has their own, an NPC's ship is nobody's.
    #[test]
    fn company_digits() {
        let of = |k: u32| match k {
            1 | 3 => 0x10,
            2 => 0x20,
            _ => 0,
        };
        assert_eq!(members(0x10, of), 13);
        assert_eq!(members(0x20, of), 2);
        assert_eq!(members(0x90, of), 0);
        assert_eq!(members(0, of), 0);
    }
}
