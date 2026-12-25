//! Arming, readiness and the delay of the record a step applies (C's pearly_configure, pearly_ready,
//! pearly_delay).
use x4::CText;

use super::c_api::{self, DELAY_MAX};
use super::state::STATE;
use super::types::{LedgerRow, ROWS};

/// gate.pilot_early(on): before the start it sets pilot early and clears the ledger and counters; afterwards
/// only the same value is accepted.
pub fn configure(on: bool) -> bool {
    if c_api::used() {
        return c_api::early() == on;
    }
    c_api::early_set(on);
    STATE.rows.store([LedgerRow::ZERO; ROWS]);
    STATE.state.set(0);
    STATE.staged.set(0);
    STATE.ui.set(0);
    STATE.checked.set(0);
    STATE.unchecked.set(0);
    STATE.same_step.set(0);
    STATE.helds.set(0);
    STATE.gones.set(0);
    STATE.why.set(CText::of(c"-"));
    true
}

/// Every pilot slot flies by stock records (the only ones staged here); else a k+1 plan is refused.
pub fn ready() -> bool {
    let count = c_api::slot_count();
    let all = match count {
        0 => 0,
        32.. => !0u32,
        _ => (1u32 << count) - 1,
    };
    all != 0 && c_api::native_stock() && c_api::stock_slot_mask() & all == all
}

/// The pilot pass, first: the delay of the record this step applies (the proposal's lag while the adaptive
/// source is set), or a held step once the stock replay has started without one.
pub fn delay(tick: u64) {
    c_api::held_set(false);
    if !c_api::delay_follows() {
        return;
    }
    if c_api::source_set() {
        let source = c_api::source();
        if source < tick && tick - source <= DELAY_MAX {
            c_api::delay_set((tick - source) as u32);
        }
    } else if tick >= c_api::stock_first_apply() {
        c_api::held_set(true);
        STATE.helds.set(STATE.helds.get() + 1);
    }
}
