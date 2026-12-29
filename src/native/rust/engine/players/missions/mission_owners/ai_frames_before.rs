//! Whose an AI frame is, the way before X4MP_SCRIPT_CUTS (`ai_frames_resolve` finds it in one walk): the
//! parents walked once for each question. Kept to be compared with, and for a session that turns the
//! switch off.
use x4::Address;
use x4::c::Opaque;
use x4::data::{ai_script_context, component, object};

use super::ai_frames_resolve::{Owner, company_of, context_vtable, scrap_of, unique_company_slot};
use super::c_api::{self, script_u64};
use super::state::{STATE, count};
use super::types::{AI_ABOARD_DEPTH, SLOTS_U32};

/// The slot (2..N) seated in `ship` (its player flies it), else 0 (mpp_ai_seat_of).
fn seat_of(ship: u64) -> u32 {
    if ship == 0 {
        return 0;
    }
    (2..=SLOTS_U32)
        .find(|&i| {
            !c_api::slot_player(i).is_null()
                && c_api::slot_seated(i) != 0
                && c_api::slot_walking(i) == 0
                && c_api::slot_ship(i).value() as u64 == ship
        })
        .unwrap_or(0)
}

/// The first slot from `k` on whose player is `entity`, else 0.
fn player_slot(from: u32, entity: u64) -> u32 {
    (from..=SLOTS_U32)
        .find(|&i| {
            let player = c_api::slot_player(i);
            !player.is_null() && player.value() as u64 == entity
        })
        .unwrap_or(0)
}

/// The slot (2..N) whose player is this context's entity or its parent, who sits in the ship it is aboard,
/// or who walks in the ship this order has taken apart; 0 none (mpp_ai_slot_of).
pub(super) fn slot_of(context: Address) -> u32 {
    let Some(first) = (2..=SLOTS_U32).find(|&k| !c_api::slot_player(k).is_null()) else {
        return 0; // no slot 2..N has a player: nothing is read
    };
    if context.is_null() {
        return 0;
    }
    if script_u64(context) != Some(context_vtable()) {
        return 0;
    }
    let entity = match script_u64(context.offset(ai_script_context::ENTITY)) {
        Some(entity) if entity != 0 => entity,
        _ => return 0,
    };
    let k = player_slot(first, entity);
    if k != 0 {
        return k;
    }
    let parent_at = |object: u64| script_u64(Address::new(object as usize).offset(component::PARENT.offset));
    let mut parent = match parent_at(entity) {
        Some(parent) if parent != 0 => parent,
        _ => return company_of(entity),
    };
    let k = player_slot(first, parent);
    if k != 0 {
        return k;
    }
    let mut depth = 1;
    while parent != 0 && depth <= AI_ABOARD_DEPTH {
        let seat = seat_of(parent);
        if seat != 0 {
            count(&STATE.counts.ai_aboard);
            return seat;
        }
        match parent_at(parent) {
            Some(up) if up != parent => parent = up,
            _ => break,
        }
        depth += 1;
    }
    match scrap_of(context, entity) {
        0 => company_of(entity),
        walks => walks,
    }
}

/// This AI script context's entity is X4's own player, a child of it (its ship computer), or aboard
/// player 1's piloted ship (mpp_ai_slot1_of).
fn slot1_of(context: Address) -> bool {
    let p1 = c_api::slot_p1();
    if p1.is_null() || context.is_null() || script_u64(context) != Some(context_vtable()) {
        return false;
    }
    let entity = match script_u64(context.offset(ai_script_context::ENTITY)) {
        Some(entity) if entity != 0 => entity,
        _ => return false,
    };
    if entity == p1.value() as u64 {
        return true;
    }
    let parent_at = |obj: u64| script_u64(Address::new(obj as usize).offset(component::PARENT.offset));
    let mut parent = match parent_at(entity) {
        Some(parent) if parent != 0 => parent,
        _ => return false,
    };
    if parent == p1.value() as u64 {
        return true;
    }
    if c_api::pilot_resolved(0) == 0 {
        return false;
    }
    let ship1 = c_api::command_component(c_api::pilot_runtime(0));
    if ship1.is_null() {
        return false;
    }
    let ship1 = ship1.value() as u64;
    let mut depth = 1;
    while parent != 0 && depth <= AI_ABOARD_DEPTH {
        if parent == ship1 {
            return true;
        }
        match parent_at(parent) {
            Some(up) if up != parent => parent = up,
            _ => break,
        }
        depth += 1;
    }
    false
}

/// Walk an AI entity's parents, bounded exactly like the seated-ship check.
fn command_of(context: Address) -> u32 {
    if STATE.counts.cmd_notes.load(x4::Ordering::SeqCst) == 0
        || context.is_null()
        || script_u64(context) != Some(context_vtable())
    {
        return 0;
    }
    let Some(mut entity) = script_u64(context.offset(ai_script_context::ENTITY)) else { return 0 };
    for _ in 0..=AI_ABOARD_DEPTH {
        if entity == 0 {
            break;
        }
        let object = Address::new(entity as usize);
        let slot = super::commands::slot_of(object);
        if slot != 0 {
            return slot;
        }
        let Some(parent) = script_u64(object.offset(component::PARENT.offset)) else { break };
        if parent == entity {
            break;
        }
        entity = parent;
    }
    0
}

/// Presentation-only company slot for an autonomous fleet ship/station in own-companies mode; 0 in coop
/// or NPCs.
fn company_present_of(context: Address) -> u32 {
    if !(2..=SLOTS_U32).any(|k| !c_api::slot_player(k).is_null())
        || context.is_null()
        || script_u64(context) != Some(context_vtable())
    {
        return 0;
    }
    let Some(mut cur) = script_u64(context.offset(ai_script_context::ENTITY)) else {
        return 0;
    };
    let mut owner = 0usize;
    for _ in 0..=AI_ABOARD_DEPTH {
        if cur == 0 {
            break;
        }
        let obj = Address::new(cur as usize);
        if c_api::command_ship(obj) != 0 {
            owner = script_u64(obj.offset(object::TRUE_OWNER)).unwrap_or(0) as usize;
            break;
        }
        let Some(parent) = script_u64(obj.offset(component::PARENT.offset)) else {
            break;
        };
        if parent == cur {
            break;
        }
        cur = parent;
    }
    if owner == 0 {
        return 0;
    }
    let faction_fn = match STATE.faction_of.get() {
        Some(f) => f,
        None => return 0,
    };
    let mut factions = [0usize; SLOTS_U32 as usize];
    if !c_api::slot_p1().is_null() {
        let f: Opaque = faction_fn(1);
        factions[0] = f.value();
    }
    for k in 2..=SLOTS_U32 {
        if !c_api::slot_player(k).is_null() {
            let f: Opaque = faction_fn(k);
            factions[k as usize - 1] = f.value();
        }
    }
    unique_company_slot(owner, &factions)
}

/// Whose the frame of `context` is while `scope` is open.
pub(super) fn whose(context: Address, scope: u32) -> Owner {
    let k = slot_of(context);
    if k >= 2 {
        return Owner::Slot(k);
    }
    if scope != 0 {
        return Owner::Nobody;
    }
    if slot1_of(context) {
        return Owner::First;
    }
    let mut slot = if c_api::slot_frame_thread() != 0 { command_of(context) } else { 0 };
    if slot == 0 && c_api::slot_frame_thread() != 0 {
        slot = company_present_of(context);
    }
    if slot == 0 { Owner::Nobody } else { Owner::Shown(slot) }
}
