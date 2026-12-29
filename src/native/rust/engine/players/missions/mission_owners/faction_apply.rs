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
            crate::presentation::ui::menus::md_presentation::note_money_transfer(
                k,
                before,
                after,
                gate::tick(),
            );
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

/// Resolve a constant-folded `faction.player` literal pointer when a split-company slot `2..=N` faction
/// scope is open on the frame thread; returns `value` unchanged in co-op, slot 1, or off-thread.
pub fn resolve_faction_literal(
    value: usize,
    open: u32,
    saved: usize,
    put: usize,
    on_frame_thread: bool,
) -> usize {
    if value != 0 && open >= 2 && on_frame_thread && saved != 0 && put != 0 && value == saved {
        put
    } else {
        value
    }
}

/// Live entry point called by the expression literal and constant attribute hooks (`mpp_faction_literal`).
pub fn faction_literal(value: usize) -> usize {
    let open = STATE.faction_open.get();
    if open < 2 || value == 0 {
        return value;
    }
    resolve_faction_literal(
        value,
        open,
        STATE.faction_saved.get().value(),
        STATE.faction_put.get().value(),
        x4::gate::on_frame_thread(),
    )
}

#[cfg(test)]
mod faction_literal_tests {
    use super::resolve_faction_literal;

    /// Verifies constant-folded `faction.player` rewrites only inside slot 2..N frame-thread scopes.
    #[test]
    fn rewrites_canonical_player_faction_only_in_slot2_plus_scope_on_frame_thread() {
        let p1 = 0x1000usize;
        let p2 = 0x2000usize;
        let argon = 0x3000usize;
        // Split-company slot 2 frame: constant-folded faction.player -> player_2.
        assert_eq!(resolve_faction_literal(p1, 2, p1, p2, true), p2);
        // Other factions (e.g. faction.argon) are untouched.
        assert_eq!(resolve_faction_literal(argon, 2, p1, p2, true), argon);
        // Null is untouched.
        assert_eq!(resolve_faction_literal(0, 2, p1, p2, true), 0);
        // Co-op or slot 1 (open == 0 or 1): untouched.
        assert_eq!(resolve_faction_literal(p1, 0, p1, p2, true), p1);
        assert_eq!(resolve_faction_literal(p1, 1, p1, p2, true), p1);
        // Off the frame thread: untouched.
        assert_eq!(resolve_faction_literal(p1, 2, p1, p2, false), p1);
    }
}
