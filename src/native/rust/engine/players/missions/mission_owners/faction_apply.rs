//! The mission's faction: a mission scope of slot k runs with g_PlayerFaction = slot k's faction, the owner of its
//! ship; X4's own player faction again when it closes (a change inside the scope is counted and not kept).
use x4::c::Opaque;
use x4::{Address, Cell, gate};

use super::c_api;
use super::state::{STATE, count};

/// Slot `k`'s company balance in cents recorded on `faction_enter(k)` so `faction_leave(k)` can attribute any
/// deferred `U::PlayerMoneyUpdatedEvent` back to slot `k` (presentation-only).
static FACTION_BEFORE_MONEY: Cell<(bool, i64)> = Cell::new((false, 0));

/// The C default of mpp_faction_of: ui_trade's faction of slot k (mpp_faction_of_native).
pub extern "C" fn faction_of_native(k: u32) -> Opaque {
    c_api::slot_faction(k)
}

/// A mission scope of slot k opens: the player faction becomes slot k's; true when this call opened it, false
/// when there is nothing to do or a mission scope further out holds it already (mpp_faction_enter).
pub fn faction_enter(k: u32) -> bool {
    let cell = c_api::faction_cell();
    let Some(cell) = cell.filter(|_| STATE.faction_open.get() == 0) else {
        return false;
    };
    let faction = c_api::faction_of(k);
    let now = Opaque::of_value(cell.get());
    if faction.is_null() || now.is_null() {
        return false;
    }
    if faction == now {
        count(&STATE.counts.faction_same);
        return false;
    }
    let before = if k >= 2 {
        crate::presentation::ui::menus::ui_trade::safe_balance(Address::new(faction.value()))
    } else {
        None
    };
    FACTION_BEFORE_MONEY.set(before.map_or((false, 0), |cents| (true, cents)));
    STATE.faction_saved.set(now);
    STATE.faction_put.set(faction);
    cell.set(faction.value());
    STATE.faction_open.set(k);
    count(&STATE.counts.faction_swaps);
    true
}

/// ...and closes (mpp_faction_leave).
pub fn faction_leave(k: u32) {
    let cell = c_api::faction_cell();
    let Some(cell) = cell.filter(|_| k != 0 && STATE.faction_open.get() == k) else {
        return;
    };
    let (has_before, before) = FACTION_BEFORE_MONEY.get();
    FACTION_BEFORE_MONEY.set((false, 0));
    if has_before && k >= 2 {
        let faction = Address::new(STATE.faction_put.get().value());
        if let Some(after) = crate::presentation::ui::menus::ui_trade::safe_balance(faction)
            && after != before
        {
            crate::presentation::ui::menus::md_presentation::note_money_transfer(k, before, after, gate::tick());
        }
    }
    if Opaque::of_value(cell.get()) != STATE.faction_put.get() {
        count(&STATE.counts.faction_changed);
    }
    cell.set(STATE.faction_saved.get().value());
    STATE.faction_open.set(0);
    STATE.faction_saved.set(Opaque::NULL);
    STATE.faction_put.set(Opaque::NULL);
}
