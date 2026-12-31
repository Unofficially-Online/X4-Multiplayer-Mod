//! AI frames of a slot's own entities (native_gate_missions_per_player_ai_frames): an AI frame whose entity is
//! slot k's player, a child of it, or aboard the ship slot k is seated in (k >= 2) runs in slot k's scope with
//! slot k's faction; slot 1's own only show for slot 1. A scope that cannot open now is not asked for.
//! Own companies (native_gate_company_ai_frames): a frame whose entity and the ship or station it serves both belong
//! to slot k's own company runs in slot k's scope too.
use x4::c::Opaque;
use x4::data::{ai_script_context, component, entity, object};
use x4::script_cuts::{self, OWNERS};
use x4::{Address, CText, Cell, gate};

use super::ai_frames_before as before;
use super::c_api::{self, script_u64};
use super::faction_apply::faction_enter;
use super::slot1_active_apply::a1_enter;
use super::state::{STATE, count};
use super::types::{
    AI_ABOARD_DEPTH, FRAME_AI_SHOW, FRAME_AI_SHOW_SHIFT, FRAME_FACTION, FRAME_SLOT_BITS, SLOTS_U32,
};

/// Number of non-host player slots (`2..=SLOTS_U32`).
const OTHER_SLOTS: usize = SLOTS_U32 as usize - 1;

/// Per-tick cache of player 1's piloted ship component pointer (frame thread only, phase 3 ticks).
#[derive(Clone, Copy)]
struct Ship1Cache {
    /// Gate tick when `ship` was resolved (`0` = empty).
    tick: u64,
    /// `pilot_slots[0].runtime` that produced `ship`.
    runtime: u64,
    /// Resolved `Component *` address (`0` if unresolved).
    ship: u64,
}

/// Per-tick cache of active player company factions (frame thread only, phase 3 ticks).
#[derive(Clone, Copy)]
struct CompanyCache {
    /// Gate tick when `factions` were resolved (`0` = empty).
    tick: u64,
    /// Address of `STATE.faction_of` callback used to populate `factions`.
    fn_addr: usize,
    /// Player 1 entity pointer when cached.
    p1: u64,
    /// Player `2..=SLOTS_U32` entity pointers when cached.
    players: [u64; OTHER_SLOTS],
    /// Resolved faction pointer per slot (`0` if absent).
    factions: [usize; SLOTS_U32 as usize],
    /// True iff at least two active slots hold distinct non-zero company factions.
    has_distinct: bool,
}

/// Frame-thread per-tick cache for `slot1`'s piloted ship lookup.
static SHIP1_CACHE: Cell<Ship1Cache> = Cell::new(Ship1Cache { tick: 0, runtime: 0, ship: 0 });
/// Frame-thread per-tick cache for `company_present_of`'s player faction snapshot.
static COMPANY_CACHE: Cell<CompanyCache> = Cell::new(CompanyCache {
    tick: 0,
    fn_addr: 0,
    p1: 0,
    players: [0; OTHER_SLOTS],
    factions: [0; SLOTS_U32 as usize],
    has_distinct: false,
});

/// True when per-tick caches are safe to use (live frame-thread gameplay, never offline tests).
#[inline]
fn tick_cache_tick() -> u64 {
    if gate::active() && gate::boot_phase() == 3 { c_api::issued() } else { 0 }
}

/// The address of X4's AI script context vtable (C's `X4P(SCRIPT_RNG_AI_VT)`).
#[inline]
pub(super) fn context_vtable() -> u64 {
    x4::image::address(ai_script_context::global::VTABLE.rva).value() as u64
}

/// Snapshot active player entities for slots `2..=SLOTS_U32`; returns `(players, any_active)`.
#[inline]
fn snapshot_other_players() -> ([u64; OTHER_SLOTS], bool) {
    let mut players = [0u64; OTHER_SLOTS];
    let mut any = false;
    for k in 2..=SLOTS_U32 {
        let p = c_api::slot_player(k).value() as u64;
        players[k as usize - 2] = p;
        any |= p != 0;
    }
    (players, any)
}

/// Slot k's own company as this step reads it: the faction its scope puts in (mpp_faction_of) while that is a
/// pool faction x4lan_player<k>. True when some slot 2..N has one (mpp_ai_companies_read).
pub(super) fn companies_read() -> bool {
    // A shared company is X4's player faction, never a pool one, so nothing changes there. Read from the
    // simulation only (the slot table and the ships' owners), once a step.
    let step = c_api::issued().wrapping_add(1);
    if STATE.companies_step.get() != step {
        STATE.companies_step.set(step);
        let mut any = false;
        for k in 0..=SLOTS_U32 {
            let own =
                if k >= 2 && !c_api::slot_player(k).is_null() { c_api::faction_of(k) } else { Opaque::NULL };
            let own = if !own.is_null() && c_api::pool_faction(Address::new(own.value())) != 0 {
                own
            } else {
                Opaque::NULL
            };
            STATE.companies.set_at(k as usize, own);
            any |= !own.is_null();
        }
        // Player 1's, also inside another slot's scope.
        let first = if STATE.faction_open.get() != 0 {
            STATE.faction_saved.get()
        } else {
            c_api::faction_cell().map_or(Opaque::NULL, |cell| Opaque::of_value(cell.get()))
        };
        STATE.companies.set_at(1, first);
        STATE.companies_any.set(any);
    }
    STATE.companies_any.get()
}

/// X4's getter of a true owner (virtual slot 708) as its eight bytes: `mov rax, [rcx + place]; ret`.
const fn owner_getter(place: usize) -> u64 {
    0xc300_0000_0081_8b48 | (place as u64) << 24
}

/// The true owner's faction; None none. A ship or station and a person keep it at different places: the object's own
/// getter says at which, any other getter gives none. Read, not called (mpp_true_owner).
pub(super) fn true_owner(at: u64) -> Option<u64> {
    let at = Address::new(at as usize);
    let slot = Address::new(script_u64(at)? as usize).offset(component::slot::OWNER.offset());
    let code = script_u64(Address::new(script_u64(slot)? as usize))?;
    let place = [object::TRUE_OWNER, entity::OWNER].into_iter().find(|&place| code == owner_getter(place))?;
    script_u64(at.offset(place)).filter(|&owner| owner != 0)
}

/// The ship or station this object is or is aboard: its first ancestor of X4's class 0x70 within AI_ABOARD_DEPTH
/// parent steps (mpp_controllable_of).
pub(super) fn controllable_of(object: u64) -> Option<u64> {
    let mut at = object;
    let mut depth = 0;
    while at != 0 && depth <= AI_ABOARD_DEPTH {
        if c_api::command_ship(Address::new(at as usize)) != 0 {
            return Some(at);
        }
        match script_u64(Address::new(at as usize).offset(component::PARENT.offset)) {
            Some(up) if up != at => at = up,
            _ => break,
        }
        depth += 1;
    }
    None
}

/// The slot (2..N) whose own company owns this object and the ship or station it is or serves; 1 for player 1's
/// company while another slot has one of its own; 0 none. The frame thread (mpp_company_whose).
pub fn company_whose(entity: u64) -> u32 {
    if entity == 0 || !companies_read() {
        return 0;
    }
    let Some(owner) = true_owner(entity) else {
        return 0;
    };
    let Some(k) = (2..=SLOTS_U32).find(|&k| STATE.companies.at(k as usize).value() as u64 == owner) else {
        // Player 1's, or an NPC's or a shared company's.
        return u32::from(STATE.companies.at(1).value() as u64 == owner);
    };
    // Not company k's crew aboard somebody else's ship or station.
    if controllable_of(entity).and_then(true_owner) == Some(owner) { k } else { 0 }
}

/// The slot (2..N) whose own company owns this AI entity and the controllable it serves; 0 none: an NPC's,
/// player 1's, or a shared company's (mpp_ai_company_of).
pub(super) fn company_of(entity: u64) -> u32 {
    // Such a frame runs in slot k's scope as one aboard slot k's seated ship does.
    if STATE.company_on.get() == 0 || entity == 0 {
        return 0;
    }
    if c_api::slot_frame_thread() == 0 {
        count(&STATE.counts.ai_company_thread); // the table is plain memory of the frame thread's
        return 0;
    }
    let k = company_whose(entity);
    if k < 2 {
        return 0;
    }
    count(&STATE.counts.ai_company);
    k
}

/// Snapshot seated non-walking ship pointers for slots `2..=SLOTS_U32`; returns `(ships, any_seated)`.
#[inline]
fn snapshot_seated_ships(players: &[u64; OTHER_SLOTS]) -> ([u64; OTHER_SLOTS], bool) {
    let mut ships = [0u64; OTHER_SLOTS];
    let mut any = false;
    for (idx, &player) in players.iter().enumerate() {
        let k = idx as u32 + 2;
        if player != 0 && c_api::slot_seated(k) != 0 && c_api::slot_walking(k) == 0 {
            let ship = c_api::slot_ship(k).value() as u64;
            ships[idx] = ship;
            any |= ship != 0;
        }
    }
    (ships, any)
}

/// First slot (`2..=SLOTS_U32`) matching `target` in a pre-snapshotted slot array, else 0.
#[inline]
fn find_in_slots(slots: &[u64; OTHER_SLOTS], target: u64) -> u32 {
    if target == 0 {
        return 0;
    }
    for (idx, &v) in slots.iter().enumerate() {
        if v == target {
            return idx as u32 + 2;
        }
    }
    0
}

/// X4's order that has a ship taken apart (a sold one, at the yard) waits while 'the player' is aboard and puts them off
/// after two minutes. It asks for one player, X4's own. So the order runs for the first slot 2..N on foot in that ship, one
/// after the other until none is left: without it the ship is taken apart with them inside. Any other script of a ship a
/// slot only walks in stays as it was. 0 none (mpp_ai_scrap_of).
pub(super) fn scrap_of(context: Address, entity: u64) -> u32 {
    let walks = |k: u32| {
        !c_api::slot_player(k).is_null() && c_api::slot_seated(k) != 0 && c_api::slot_walking(k) != 0
    };
    let Some(first) = (2..=SLOTS_U32).find(|&k| walks(k)) else {
        return 0;
    };
    if c_api::scrap_order(context) == 0 {
        return 0;
    }
    let ship = c_api::ship_from(Address::new(entity as usize));
    if ship.is_null() {
        return 0;
    }
    let found = (first..=SLOTS_U32).find(|&k| walks(k) && c_api::ship_from(c_api::slot_place(k)) == ship);
    if found.is_some() {
        count(&STATE.counts.ai_scrapped);
    }
    found.unwrap_or(0)
}

/// Whose an AI frame is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    /// No player's here: it runs as X4 runs it.
    Nobody,
    /// Slot 2..N's own: it runs in that slot's scope.
    Slot(u32),
    /// Slot 1's own: only what it shows.
    First,
    /// Only what it shows, for this slot: a ship under its orders, or its own company's.
    Shown(u32),
}

/// The answer of the way in force (X4MP_SCRIPT_CUTS, `OWNERS`): `now` in one walk, `before` with a walk for each
/// question. Both are asked where they are compared; the counts are the ones of the way before then.
fn either<T: PartialEq>(now: impl FnOnce() -> T, before: impl FnOnce() -> T) -> T {
    if script_cuts::taken(OWNERS) {
        return now();
    }
    let owner = before();
    if script_cuts::compares(OWNERS) {
        let of = &STATE.counts;
        let counts = [&of.ai_aboard, &of.ai_scrapped, &of.ai_company, &of.ai_company_thread];
        let were = counts.map(|count| count.load(x4::Ordering::Relaxed));
        script_cuts::compared(now() == owner);
        for (count, was) in counts.into_iter().zip(were) {
            count.store(was, x4::Ordering::Relaxed);
        }
    }
    owner
}

/// The slot (2..N) whose player is this AI script context's entity or that entity's parent, or whose seated ship
/// the entity is aboard, or who walks in the ship this order has taken apart; 0 none (mpp_ai_slot_of).
pub fn slot_of(context: Address) -> u32 {
    either(|| slot_in_one_walk(context), || before::slot_of(context))
}

/// slot_of, by one walk up the parents.
fn slot_in_one_walk(context: Address) -> u32 {
    let (players, any_other) = snapshot_other_players();
    if !any_other || context.is_null() || script_u64(context) != Some(context_vtable()) {
        return 0;
    }
    let Some(entity) = script_u64(context.offset(ai_script_context::ENTITY)).filter(|&e| e != 0) else {
        return 0;
    };
    let k = find_in_slots(&players, entity);
    if k != 0 {
        return k;
    }
    let mut chain = [0u64; CHAIN];
    let len = walk_chain(entity, &mut chain);
    slot_behind(context, &players, &chain[..len])
}

/// slot_of for an entity that is no player itself, by the parents behind it in `chain`: the one search for the frames that
/// are opened and for whoever only asks.
fn slot_behind(context: Address, players: &[u64; OTHER_SLOTS], chain: &[u64]) -> u32 {
    let &[entity, parent, ..] = chain else {
        return chain.first().map_or(0, |&entity| company_of(entity));
    };
    let k = find_in_slots(players, parent);
    if k != 0 {
        return k;
    }
    let (ships, any_seated) = snapshot_seated_ships(players);
    if any_seated && let Some(seat) = chain[1..].iter().map(|&at| find_in_slots(&ships, at)).find(|&k| k != 0)
    {
        count(&STATE.counts.ai_aboard);
        return seat;
    }
    // Nobody is aboard at a seat of their own, but the ship they walk in may be the one taken apart.
    match scrap_of(context, entity) {
        0 => company_of(entity),
        walks => walks,
    }
}

/// What a player's own AI scripts show is that player's: slot k's frames on the stack (mpp_ai_show_enter).
fn show_enter(k: u32) -> u32 {
    if !(1..=SLOTS_U32).contains(&k) || c_api::slot_frame_thread() == 0 {
        return 0;
    }
    STATE.ai_show_depth.bump_at(k as usize);
    count(if k == 1 { &STATE.counts.ai_show1_frames } else { &STATE.counts.ai_show_frames });
    FRAME_AI_SHOW | (k << FRAME_AI_SHOW_SHIFT)
}

/// ...and their end, by the frame's code (mpp_ai_show_leave).
pub fn show_leave(code: u32) {
    let k = (code >> FRAME_AI_SHOW_SHIFT) & FRAME_SLOT_BITS;
    if (1..=SLOTS_U32).contains(&k) && STATE.ai_show_depth.at(k as usize) != 0 {
        let depth = STATE.ai_show_depth.at(k as usize);
        STATE.ai_show_depth.set_at(k as usize, depth - 1);
    }
}

/// Resolve player 1's piloted ship component pointer, cached per tick during phase-3 gameplay.
fn ship1_component(tick: u64) -> u64 {
    if c_api::pilot_resolved(0) == 0 {
        return 0;
    }
    let runtime = c_api::pilot_runtime(0);
    if tick != 0 {
        let cached = SHIP1_CACHE.get();
        if cached.tick == tick && cached.runtime == runtime {
            return cached.ship;
        }
    }
    let ship = c_api::command_component(runtime).value() as u64;
    if tick != 0 {
        SHIP1_CACHE.set(Ship1Cache { tick, runtime, ship });
    }
    ship
}

/// True iff at least two active slots hold distinct non-zero company factions (own-companies mode).
fn has_distinct_companies(active_factions: &[usize]) -> bool {
    let mut first = 0usize;
    for &faction in active_factions {
        if faction == 0 {
            continue;
        }
        if first == 0 {
            first = faction;
        } else if faction != first {
            return true;
        }
    }
    false
}

/// Choose the unique active slot owning `owner` when another active slot holds a distinct company faction.
pub(super) fn unique_company_slot(owner: usize, active_factions: &[usize]) -> u32 {
    if owner == 0 {
        return 0;
    }
    let mut matched = 0u32;
    let mut matches = 0u32;
    let mut has_other_company = false;
    for (idx, &faction) in active_factions.iter().enumerate() {
        if faction == 0 {
            continue;
        }
        if faction == owner {
            matched = idx as u32 + 1;
            matches += 1;
        } else {
            has_other_company = true;
        }
    }
    if matches == 1 && has_other_company { matched } else { 0 }
}

/// Snapshot active player company factions (cached per tick in phase-3 gameplay); `None` in co-op mode.
fn active_company_factions(
    tick: u64,
    p1: u64,
    players: &[u64; OTHER_SLOTS],
) -> Option<[usize; SLOTS_U32 as usize]> {
    let faction_fn = STATE.faction_of.get()?;
    let fn_addr = faction_fn as usize;
    if tick != 0 {
        let cached = COMPANY_CACHE.get();
        if cached.tick == tick && cached.fn_addr == fn_addr && cached.p1 == p1 && cached.players == *players {
            return cached.has_distinct.then_some(cached.factions);
        }
    }
    let mut factions = [0usize; SLOTS_U32 as usize];
    if p1 != 0 {
        let f: Opaque = faction_fn(1);
        factions[0] = f.value();
    }
    for (idx, &player) in players.iter().enumerate() {
        if player != 0 {
            let f: Opaque = faction_fn(idx as u32 + 2);
            factions[idx + 1] = f.value();
        }
    }
    let has_distinct = has_distinct_companies(&factions);
    if tick != 0 {
        COMPANY_CACHE.set(CompanyCache { tick, fn_addr, p1, players: *players, factions, has_distinct });
    }
    has_distinct.then_some(factions)
}

/// An entity and its parents up to `AI_ABOARD_DEPTH`.
pub(super) const CHAIN: usize = AI_ABOARD_DEPTH as usize + 1;

/// Walk `entity` and up to `AI_ABOARD_DEPTH` parents once into `chain`; returns length (`>= 1`).
#[inline]
pub(super) fn walk_chain(entity: u64, chain: &mut [u64; CHAIN]) -> usize {
    chain[0] = entity;
    let mut len = 1usize;
    let mut cur = entity;
    while len < CHAIN {
        let Some(parent) = script_u64(Address::new(cur as usize).offset(component::PARENT.offset)) else {
            break;
        };
        if parent == 0 || parent == cur {
            break;
        }
        chain[len] = parent;
        len += 1;
        cur = parent;
    }
    len
}

/// An AI frame begins (script_rng_enter): its code for frame_leave (mpp_ai_frame_enter).
pub fn frame_enter(context: Address) -> u32 {
    let a1 = a1_enter(false);
    enter_slot(context) | a1
}

/// Whose the frame of `context` is while `scope` is open: the context, its entity and the parents read once.
fn whose_in_one_walk(context: Address, scope: u32) -> Owner {
    let (players, any_other) = snapshot_other_players();
    if !any_other && scope != 0 {
        return Owner::Nobody;
    }
    if context.is_null() || script_u64(context) != Some(context_vtable()) {
        return Owner::Nobody;
    }
    let Some(entity) = script_u64(context.offset(ai_script_context::ENTITY)).filter(|&e| e != 0) else {
        return Owner::Nobody;
    };
    let k = if any_other { find_in_slots(&players, entity) } else { 0 };
    if k != 0 {
        return Owner::Slot(k);
    }
    let mut chain = [0u64; CHAIN];
    let len = walk_chain(entity, &mut chain);
    let chain = &chain[..len];
    let k = if any_other { slot_behind(context, &players, chain) } else { 0 };
    if k >= 2 {
        return Owner::Slot(k);
    }
    // Slot 1's own, a ship under a slot's orders or its company's: only outside any slot's scope.
    if scope != 0 {
        return Owner::Nobody;
    }
    let tick = tick_cache_tick();
    let p1 = c_api::slot_p1().value() as u64;
    if p1 != 0 {
        if chain[0] == p1 || chain.get(1) == Some(&p1) {
            return Owner::First;
        }
        if chain.len() > 1 {
            let ship1 = ship1_component(tick);
            if ship1 != 0 && chain[1..].contains(&ship1) {
                return Owner::First;
            }
        }
    }
    if c_api::slot_frame_thread() == 0 {
        return Owner::Nobody;
    }
    if STATE.counts.cmd_notes.load(x4::Ordering::Relaxed) != 0
        && let Some(slot) =
            chain.iter().map(|&at| super::commands::slot_of(Address::new(at as usize))).find(|&slot| slot != 0)
    {
        return Owner::Shown(slot);
    }
    if any_other
        && let Some(factions) = active_company_factions(tick, p1, &players)
        && let Some(ship) =
            chain.iter().map(|&at| Address::new(at as usize)).find(|&at| c_api::command_ship(at) != 0)
    {
        let owner = script_u64(ship.offset(object::TRUE_OWNER)).unwrap_or(0) as usize;
        let slot = unique_company_slot(owner, &factions);
        if slot != 0 {
            return Owner::Shown(slot);
        }
    }
    Owner::Nobody
}

/// Slot k's scope and faction for a frame of its own entities, as it can be opened now
/// (mpp_ai_frame_enter_slot).
fn enter_slot(context: Address) -> u32 {
    if c_api::armed() == 0 || STATE.ai_on.get() == 0 {
        return 0;
    }
    let scope = c_api::scope_slot();
    let k = match either(|| whose_in_one_walk(context, scope), || before::whose(context, scope)) {
        Owner::Nobody => return 0,
        Owner::First => return show_enter(1),
        Owner::Shown(slot) => {
            STATE.cmd_show_depth.bump_at(slot as usize);
            count(&STATE.counts.cmd_frames);
            return super::commands::SHOW | (slot << FRAME_AI_SHOW_SHIFT);
        }
        Owner::Slot(k) => k,
    };
    count(&STATE.counts.ai_frames);
    if scope == k {
        count(&STATE.counts.ai_inside);
        let faction = if faction_enter(k) { FRAME_FACTION } else { 0 };
        return faction | show_enter(k);
    }
    if scope != 0 {
        count(&STATE.counts.ai_conflicts);
        return 0;
    }
    if c_api::slot_length(k) == 0
        || c_api::presentation_open() != 0
        || c_api::reentry_clear() == 0
        || c_api::slot_scope_begin(k, CText::of(c"ai_frame")) == 0
    {
        count(&STATE.counts.ai_refused);
        return 0;
    }
    count(&STATE.counts.ai_entered);
    let faction = if faction_enter(k) { FRAME_FACTION } else { 0 };
    k | faction | show_enter(k)
}

#[cfg(test)]
mod company_present_tests {
    use super::{has_distinct_companies, unique_company_slot};

    /// Own-companies mode isolates P1 and P2 autonomous fleet ships; coop and NPCs remain shared/unowned.
    #[test]
    fn unique_company_slot_separates_own_companies_and_shares_coop() {
        let f1 = 0x1000;
        let f2 = 0x2000;
        let npc = 0x9000;
        // Own companies: P1=f1, P2=f2.
        let own = [f1, f2, 0, 0, 0, 0, 0, 0];
        assert!(has_distinct_companies(&own));
        assert_eq!(unique_company_slot(f1, &own), 1);
        assert_eq!(unique_company_slot(f2, &own), 2);
        assert_eq!(unique_company_slot(npc, &own), 0);
        // Coop: P1=f1, P2=f1 (shared company).
        let coop = [f1, f1, 0, 0, 0, 0, 0, 0];
        assert!(!has_distinct_companies(&coop));
        assert_eq!(unique_company_slot(f1, &coop), 0);
        // Single resolved company (P2 not resolved yet): stay shared/safe.
        let partial = [f1, 0, 0, 0, 0, 0, 0, 0];
        assert!(!has_distinct_companies(&partial));
        assert_eq!(unique_company_slot(f1, &partial), 0);
        assert_eq!(unique_company_slot(0, &own), 0);
    }
}
