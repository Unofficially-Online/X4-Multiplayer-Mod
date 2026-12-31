//! Levels up a chain of parents, recomputed by the gate itself. X4 recomputes a zone's level only when something
//! in it moves, so when a view point arrives or leaves, its chain is recomputed on every PC; and when X4 re-parents
//! a view point (a gate, a highway, docking), its new parent's chain is raised first, as X4 does for its own player.
use x4::c::{Opaque, c_int};
use x4::data::{attention_level, sector, universe_id, zone};
use x4::{Component, Ordering};

use super::state::STATE;
use super::types::*;
use crate::determinism::creation::runtime_ids::types::{BLOCK_SHIFT, JOIN_BLOCK};

/// SetAttention's level argument that means "compute it" (what X4's own propagation passes).
const LEVEL_COMPUTE: c_int = attention_level::proposed::UNKNOWN as c_int;

/// The component itself or its nearest ancestor of class `class_id`; None when there is none.
pub fn class_find(component: Option<Component>, class_id: i32) -> Option<Component> {
    let mut link = component;
    for _ in 0..CLASS_SEARCH_DEPTH {
        let candidate = link?;
        match candidate.is_class(class_id) {
            None => return None,
            Some(true) => return Some(candidate),
            Some(false) => link = candidate.parent(),
        }
    }
    None
}

/// The zone a component is in (the latch's "did it move" test).
pub fn zone_find(component: Option<Component>) -> Option<Component> {
    class_find(component, zone::CLASS_ID)
}

/// The sector a component is in.
pub fn sector_find(component: Option<Component>) -> Option<Component> {
    class_find(component, sector::CLASS_ID)
}

/// X4's SetAttention(component, level), or the tests' replacement; a null component is passed on as given.
fn attention_set(component: Option<Component>, level: c_int) {
    match STATE.set_attention_override.get() {
        Some(replacement) => replacement(component, level),
        None => x4::handle::set_attention(component, level),
    }
}

/// The gate's own recompute of one level: never a client-local scope for the UI filter.
pub fn level_recompute(component: Component) {
    STATE.counts.refreshing.bump();
    attention_set(Some(component), LEVEL_COMPUTE);
    STATE.counts.refreshing.drop_one();
}

/// The level `level_recompute` would give the component, which keeps the one it has.
pub fn level_worked_out(component: Component) -> c_int {
    STATE.counts.refreshing.bump();
    let level = super::attention_compute::attention_hook(Some(component));
    STATE.counts.refreshing.drop_one();
    // X4 asks nothing more about this one, as it does behind a question of its own.
    super::kept_end::question_start();
    level
}

/// Recomputes the component and every ancestor that keeps its own level, bottom-up as X4 propagates (one without
/// its own level is skipped: SetAttention would set it to 1).
pub fn chain_refresh(component: Option<Component>) {
    let mut link = component;
    for _ in 0..CHAIN_DEPTH {
        let Some(current) = link else { return };
        let Some(in_universe) = current.in_universe() else { return };
        if in_universe != 0 {
            level_recompute(current);
            STATE.counts.refreshes.bump();
        }
        link = current.parent();
    }
}

/// The new parent's chain, top-down: each ancestor that keeps its own level, recomputed before those below it.
pub fn chain_raise(parent: Option<Component>) {
    let mut chain = [None; CHAIN_DEPTH];
    let mut length = 0;
    let mut link = parent;
    while let Some(current) = link {
        if length == CHAIN_DEPTH {
            break;
        }
        chain[length] = Some(current);
        length += 1;
        link = current.parent();
    }
    for current in chain[..length].iter().rev().flatten() {
        if current.in_universe().is_some_and(|in_universe| in_universe != 0) {
            level_recompute(*current);
        }
    }
}

/// True when the component is a latched view point (or a live phantom player's ship) or one of its ancestors.
/// The lock is entered without the unwind guard, as C does.
pub fn chain_find(component: Option<Component>) -> bool {
    let mut points = [None; POINTS_MAX + PHANTOMS_MAX];
    let count = STATE.lock.plain(|| {
        let mut count = 0;
        if STATE.latched.get() == 0 {
            return count;
        }
        for index in 0..(STATE.count.get() as usize).min(POINTS_MAX) {
            points[count] = STATE.points.at(index);
            count += 1;
        }
        for index in 0..(STATE.phantom_ships.count.get() as usize).min(PHANTOMS_MAX) {
            let ship = STATE.phantom_ships.ships.at(index);
            if ship.and_then(Component::runtime_id) == Some(STATE.phantom_ships.ids.at(index)) {
                points[count] = ship;
                count += 1;
            }
        }
        count
    });
    for &point in &points[..count] {
        let mut link = point;
        for _ in 0..CHAIN_DEPTH {
            let Some(current) = link else { break };
            if Some(current) == component {
                return true;
            }
            link = current.parent();
        }
    }
    false
}

/// The connect rule applies: a re-parent's recompute ('players' mode, active, the rule on).
fn connect_rule_on(object: Option<Component>, level: c_int) -> bool {
    level == LEVEL_COMPUTE
        && STATE.sites.connect_on.is_set()
        && STATE.mode.get() == Mode::PLAYERS
        && STATE.active.load(Ordering::SeqCst) != 0
        && object.is_some()
}

/// The object is this client's alone (its display made it: an ID of the interface's or the view's list), no part of the
/// simulation. A hot joiner's load list holds the simulation's own objects, so its IDs are none of these.
fn own_display(object: Option<Component>) -> bool {
    object.and_then(Component::runtime_id).is_some_and(|runtime| {
        let slot = runtime as u32 & universe_id::INDEX_MASK;
        slot.wrapping_sub(1) >> BLOCK_SHIFT != JOIN_BLOCK && super::c_api::local_runtime_slot(slot) != 0
    })
}

/// X4's SetAttention after a re-parent (ConnectTo), via the stub: a view point's new parent chain raised
/// first; then X4's call as passed, null included; with company vision every re-parented object of the simulation
/// is seen (a target box's copy of a company's ship is one PC's alone: what it stands in is no discovery).
pub fn connect_hook(object: Option<Component>, level: c_int) {
    STATE.sites.connect_calls.fetch_add(1, Ordering::SeqCst);
    if connect_rule_on(object, level)
        && chain_find(object)
        && let Some(parent) = object.and_then(Component::parent)
    {
        chain_raise(Some(parent));
        STATE.sites.connect_raises.fetch_add(1, Ordering::SeqCst);
    }
    attention_set(object, level);
    if level == LEVEL_COMPUTE
        && STATE.after_connect.get().is_some()
        && connect_rule_on(object, level)
        && (chain_find(object) || super::c_api::company_vision_all() != 0)
        && !own_display(object)
        && let Some(after) = STATE.after_connect.get()
    {
        after(Opaque::of_value(super::attention_compute::address_of(object).value()));
    }
}
