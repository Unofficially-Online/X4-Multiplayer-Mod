//! The scopes: client k's presentation scope (the faction tree exchange at its entry and exit) and the build scope
//! around the simulation's update of a container a player's own faction owns (SIMULATION-AFFECTING).
use x4::c::Opaque;
use x4::data::{entity, faction_table};
use x4::{Address, CText, Ordering, image};

use super::answers_resolve::pool_faction;
use super::c_api;
use super::state::STATE;
use super::tree_read::{find, hash, holds as tree_holds, listed, named};
use super::tree_write::exchange;
use super::types::{COMPANIES, LAST_SLOT, PLAYER_ID};

/// The tree's anchor in X4's faction table (or a C test's); null when there is none (fpres_anchor).
fn anchor() -> Address {
    if let Some(test) = STATE.anchor_test.get() {
        return test();
    }
    let base = c_api::pnat_base();
    if base.is_null() {
        return Address::NULL;
    }
    match image::address_in(base, faction_table::global::INSTANCE.rva).read::<u64>() {
        Some(table) if table != 0 => {
            Address::new(table as usize).offset(faction_table::proposed::TREE_ANCHOR)
        }
        _ => Address::NULL,
    }
}

/// Whether X4's faction tree still holds `faction_at` (its node found by a walk, the faction itself never read): a
/// faction kept from an earlier read is used only while it is X4's (fpres_holds; ui_trade's slot faction).
pub fn holds(faction_at: Address) -> bool {
    !faction_at.is_null() && tree_holds(anchor(), c_api::node_of(faction_at))
}

/// The player's company with this id (`player`, a pool faction x4lan_player<k>) in X4's faction tree; null when there is
/// none (fpres_company).
pub fn company(id: &[u8]) -> Address {
    let anchor = anchor();
    let node_at = if anchor.is_null() { Address::NULL } else { find(anchor, hash(id)) };
    if node_at.is_null() {
        return Address::NULL;
    }
    let faction_at = c_api::faction_of_node(node_at);
    let company = named(faction_at, id) && (named(faction_at, PLAYER_ID) || pool_faction(faction_at));
    if company { faction_at } else { Address::NULL }
}

/// One refusal of the scope's entry: its reason, counted; always false.
fn refuse(why: &'static core::ffi::CStr) -> bool {
    STATE.why.set(CText::of(why));
    STATE.refused.fetch_add(1, Ordering::SeqCst);
    false
}

/// The universe's player character's owner and cover fields (bit 0, bit 1 of the moved mask).
fn player_fields(player: Address) -> [Address; 2] {
    [player.offset(entity::OWNER), player.offset(entity::COVER)]
}

/// At the scope's entry: the player character's owner and cover that hold the simulation's player faction
/// hold the slot's own (X4's UI reads relations from that owner directly) (fpres_player_move).
fn player_move(own: Address) {
    let player = c_api::target_player();
    let canonical = c_api::canonical().value();
    STATE.player_open.set(player);
    let mut moved = 0u32;
    if !player.is_null() {
        for (i, field) in player_fields(player).iter().enumerate() {
            let was = field.load_plain::<usize>();
            if was != 0 && was == canonical {
                field.store_plain::<usize>(own.value());
                moved |= 1 << i;
            }
        }
    }
    STATE.moved.set(moved);
    if moved != 0 {
        STATE.moves.fetch_add(1, Ordering::SeqCst);
    }
}

/// At the scope's exit (or a step's start): each moved field that still holds the slot's own back to the
/// simulation's player faction; one X4 changed meanwhile stays as X4 wrote it, counted (fpres_player_back).
fn player_back() {
    let (player, moved) = (STATE.player_open.get(), STATE.moved.get());
    if !player.is_null() {
        let (own, canonical) = (STATE.own.get().value(), c_api::canonical().value());
        for (i, field) in player_fields(player).iter().enumerate() {
            if moved & (1 << i) == 0 {
                continue;
            }
            if field.load_plain::<usize>() == own {
                field.store_plain::<usize>(canonical);
                STATE.restored.fetch_add(1, Ordering::SeqCst);
            } else {
                STATE.kept.fetch_add(1, Ordering::SeqCst);
            }
        }
    }
    STATE.moved.set(0);
    STATE.player_open.set(Address::NULL);
}

/// At every step's start: the player character's owner and cover are simulation state (the slot's own only in
/// a presentation scope); a moved field found here is counted and put back, and first-seen radar contacts
/// pending `SetKnown` are drained deterministically on the main thread (fpres_tick).
pub fn tick() {
    if STATE.moved.get() != 0 {
        STATE.tick_moved.fetch_add(1, Ordering::SeqCst);
        STATE.why.set(CText::of(c"tick_moved"));
        player_back();
    }
    super::vision_apply::drain_known();
    if x4::gate::active() {
        crate::perf::step_begin(x4::gate::tick());
    }
}

/// Pure predicate for `needs_scope`: true when `faction_present` is armed, `slot >= 2`, and `slot`'s own faction
/// is distinct from the simulation's canonical player faction (split-company / factions mode).
pub(super) fn needs_scope_with(armed: bool, slot: u32, own: Address, player: Address) -> bool {
    armed && slot >= 2 && !own.is_null() && !player.is_null() && own.value() != player.value()
}

/// True when `slot` has its own faction distinct from the simulation's canonical player faction (split-company /
/// factions mode), so `GameRender` must run inside `fpres_enter(slot)` on the frame thread rather than on a
/// `pres_hooks` helper thread that cannot swap process-global `g_PlayerFaction` (fpres_needs_scope).
pub fn needs_scope(slot: u32) -> bool {
    if !STATE.armed.is_set() || slot < 2 {
        return false;
    }
    let own = c_api::slot_faction(slot);
    let player = Address::new(super::answers_resolve::true_player().value());
    needs_scope_with(true, slot, own, player)
}

/// The simulation's player faction, then each later player's own one; null where it has none of its own.
pub fn companies() -> [Address; COMPANIES] {
    core::array::from_fn(|n| match n as u32 + 1 {
        1 => Address::new(super::answers_resolve::true_player().value()),
        slot if needs_scope(slot) => c_api::slot_faction(slot),
        _ => Address::NULL,
    })
}

/// In pres_enter, last: the slot's faction in the player faction's place; true when it is (fpres_enter).
pub fn enter(slot: u32) -> bool {
    if STATE.armed.is_set() && x4::os::thread_id() == c_api::ui_thread() {
        STATE.view_slot.set(slot); // every slot, slot 1 too: company vision's local company
    }
    if !STATE.armed.is_set() || c_api::open() != 0 {
        return false;
    }
    let cell = c_api::cell();
    let own = c_api::slot_faction(slot);
    let player = if cell.is_null() { Address::NULL } else { Address::new(cell.load_plain::<usize>()) };
    if own.is_null() || player.is_null() {
        return refuse(c"no_faction");
    }
    if own == player {
        return false; // coop, or slot 1: its faction is the player faction
    }
    let anchor = anchor();
    if anchor.is_null() {
        return refuse(c"no_table");
    }
    if !named(player, PLAYER_ID) {
        return refuse(c"player_name");
    }
    if !listed(anchor, player) || !listed(anchor, own) {
        return refuse(c"not_listed");
    }
    exchange(anchor, c_api::node_of(player), c_api::node_of(own));
    c_api::set_canonical(Opaque::of_value(player.value()));
    STATE.own.set(own);
    STATE.anchor_open.set(anchor);
    STATE.cell_open.set(cell);
    cell.store_plain::<usize>(own.value());
    player_move(own);
    c_api::set_open(1);
    STATE.slot_last.set(slot);
    STATE.swaps.fetch_add(1, Ordering::SeqCst);
    true
}

/// A presentation frame without a scope (slot 1's UI move and render, a slot's frame outside its scope): the local
/// slot before X4's call, 0 after; an open scope keeps its own (fpres_view_mark; UI thread only).
pub fn view_mark(slot: u32) {
    if STATE.armed.is_set() && c_api::open() == 0 && x4::os::thread_id() == c_api::ui_thread() {
        STATE.view_slot.set(slot);
    }
}

/// In pres_leave, first: every byte back, the player character's fields first (fpres_leave).
pub fn leave() {
    STATE.view_slot.set(0);
    if c_api::open() == 0 {
        return;
    }
    if STATE.cell_open.get().is_null() {
        // The other thread's exit gave everything back already: only this thread's flag is left.
        c_api::set_open(0);
        STATE.why.set(CText::of(c"left_empty"));
        STATE.broken.fetch_add(1, Ordering::SeqCst);
        return;
    }
    player_back();
    STATE.left.fetch_add(1, Ordering::SeqCst);
    let (cell, own, anchor) = (STATE.cell_open.get(), STATE.own.get(), STATE.anchor_open.get());
    if cell.load_plain::<usize>() != own.value() {
        STATE.changed.fetch_add(1, Ordering::SeqCst);
    }
    let canonical = Address::new(c_api::canonical().value());
    exchange(anchor, c_api::node_of(canonical), c_api::node_of(own));
    cell.store_plain::<usize>(canonical.value());
    let canonical = Address::new(c_api::canonical().value());
    if !named(canonical, PLAYER_ID) || !listed(anchor, canonical) || !listed(anchor, STATE.own.get()) {
        STATE.why.set(CText::of(c"broken"));
        STATE.broken.fetch_add(1, Ordering::SeqCst);
    }
    c_api::set_open(0);
    c_api::set_canonical(Opaque::NULL);
    STATE.own.set(Address::NULL);
    STATE.anchor_open.set(Address::NULL);
    STATE.cell_open.set(Address::NULL);
}

/// Around the simulation's update of a container: its owner as X4's player faction when that is a slot's own
/// faction; true opened (fpres_sim_enter). Frame thread only, not inside another scope.
pub fn sim_enter(container: Opaque) -> bool {
    if !STATE.armed.is_set()
        || c_api::open() != 0
        || c_api::sim_slot() != 0
        || container.is_null()
        || c_api::trade_scope_open() != 0
        || c_api::stock_scope_slot() != 0
        || x4::os::thread_id() != c_api::ui_thread()
    {
        return false;
    }
    let cell = c_api::cell();
    let now = if cell.is_null() { Address::NULL } else { Address::new(cell.load_plain::<usize>()) };
    let owner = c_api::owner_of(container);
    if now.is_null() || owner.is_null() || owner == now || !pool_faction(owner) {
        return false;
    }
    for k in 2..=LAST_SLOT {
        if c_api::slot_faction(k) != owner {
            continue;
        }
        // Slot k's library in X4's player: asked while the player faction is still the simulation's.
        c_api::research_view_enter(k);
        c_api::set_sim_saved(Opaque::of_value(now.value()));
        cell.store_plain::<usize>(owner.value());
        c_api::set_sim_slot(k);
        STATE.sim_scopes.fetch_add(1, Ordering::SeqCst);
        return true;
    }
    false
}

/// The simulation's player faction and X4's player library back (fpres_sim_leave).
pub fn sim_leave() {
    if c_api::sim_slot() == 0 {
        return;
    }
    let cell = c_api::cell();
    let k = c_api::sim_slot();
    cell.store_plain::<usize>(c_api::sim_saved().value());
    c_api::set_sim_slot(0);
    c_api::set_sim_saved(Opaque::NULL);
    c_api::research_view_leave(k);
}

#[cfg(test)]
mod tests {
    use x4::Address;

    use super::needs_scope_with;

    /// `needs_scope_with` returns true only for armed split-company Client 2+ slots whose faction differs from
    /// Player 1's canonical faction (never for Client 1, coop mode, unarmed, or missing factions).
    #[test]
    fn needs_scope_distinguishes_factions_mode_from_coop_and_host() {
        let p1 = Address::new(0x1000_0000);
        let p2 = Address::new(0x2000_0000);

        assert!(!needs_scope_with(false, 2, p2, p1));
        assert!(!needs_scope_with(true, 0, p2, p1));
        assert!(!needs_scope_with(true, 1, p1, p1));
        assert!(!needs_scope_with(true, 1, p2, p1));
        assert!(!needs_scope_with(true, 2, p1, p1));
        assert!(!needs_scope_with(true, 2, Address::NULL, p1));
        assert!(!needs_scope_with(true, 2, p2, Address::NULL));
        assert!(needs_scope_with(true, 2, p2, p1));
        assert!(needs_scope_with(true, 3, p2, p1));
    }
}
