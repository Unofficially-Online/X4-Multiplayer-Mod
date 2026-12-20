//! The faction scope: X4 keeps the player's money on g_PlayerFaction, so a slot's call runs with g_PlayerFaction
//! set to the owner of that slot's ship; the research view follows it. Opened only inside an apply on the frame
//! thread, one at a time.
use x4::c::Opaque;
use x4::{Address, Cell, Ordering, gate, os};

use super::c_api;
use super::factions_read::{balance, slot_faction};
use super::state::STATE;
use super::types::Balance;

/// Slot's company balance in cents recorded on `scope_enter(slot)` so `scope_leave()` can attribute any deferred
/// `U::PlayerMoneyUpdatedEvent` back to `slot` (presentation-only).
static SCOPE_BEFORE_MONEY: Cell<(bool, i64)> = Cell::new((false, 0));

/// Read `faction`'s balance in cents when the live gate (or a test account resolver) is available.
pub(crate) fn safe_balance(faction: Address) -> Option<i64> {
    if !gate::active() || (c_api::image_base().is_null() && STATE.account_of.get().is_none()) {
        return None;
    }
    match balance(faction) {
        Balance::Cents(cents) => Some(cents),
        _ => None,
    }
}

/// 1 opened: g_PlayerFaction is slot `slot`'s faction. 0 nothing to do, it is already. -1 refused: not inside an
/// apply on the frame thread, a scope open, or no faction because the slot has no ship (uitrade_scope_enter).
pub fn scope_enter(slot: u32) -> i32 {
    let counters = &STATE.counters;
    if STATE.scope.open.get() != 0
        || os::thread_id() != c_api::ui_thread()
        || c_api::replaying() == 0
        || c_api::presentation_open() != 0
        || c_api::stock_scope_slot() != 0
    {
        counters.scope_refused.fetch_add(1, Ordering::SeqCst);
        return -1;
    }
    let faction = slot_faction(slot);
    let now = c_api::player_faction();
    let Some(faction) = faction.filter(|_| !now.is_null()) else {
        counters.scope_refused.fetch_add(1, Ordering::SeqCst);
        return -1;
    };
    if faction == now {
        counters.scope_same.fetch_add(1, Ordering::SeqCst);
        return 0;
    }
    let before = if slot >= 2 { safe_balance(faction) } else { None };
    SCOPE_BEFORE_MONEY.set(before.map_or((false, 0), |cents| (true, cents)));
    STATE.scope.saved.set(Opaque::of_value(now.value()));
    STATE.scope.faction.set(Opaque::of_value(faction.value()));
    c_api::set_player_faction(faction);
    STATE.scope.open.set(1);
    STATE.scope.slot.set(slot);
    c_api::research_view_enter(slot);
    counters.scopes.fetch_add(1, Ordering::SeqCst);
    1
}

/// Close the scope: true as it was opened; false when something changed g_PlayerFaction inside it (it is put
/// back all the same) (uitrade_scope_leave).
pub fn scope_leave() -> bool {
    if STATE.scope.open.get() == 0 {
        return true;
    }
    let slot = STATE.scope.slot.get();
    let faction = Address::new(STATE.scope.faction.get().value());
    let (has_before, before) = SCOPE_BEFORE_MONEY.get();
    SCOPE_BEFORE_MONEY.set((false, 0));
    if has_before
        && slot >= 2
        && let Some(after) = safe_balance(faction)
        && after != before
    {
        crate::presentation::ui::menus::md_presentation::note_money_transfer(
            slot,
            before,
            after,
            gate::tick(),
        );
    }
    let ok = c_api::player_faction().value() == STATE.scope.faction.get().value();
    c_api::research_view_leave(slot);
    STATE.scope.slot.set(0);
    c_api::set_player_faction(Address::new(STATE.scope.saved.get().value()));
    STATE.scope.open.set(0);
    STATE.scope.saved.set(Opaque::NULL);
    STATE.scope.faction.set(Opaque::NULL);
    ok
}
