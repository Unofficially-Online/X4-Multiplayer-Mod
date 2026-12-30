//! Refusals and the open batch (C's uibuild_note, uibuild_reset_open): a refusal is counted and goes into the
//! ring the Lua surface drains, when the ring has room; the open batch is emptied after it went out or was dropped.
use core::sync::atomic::Ordering::SeqCst;

use x4::CText;

use super::c_api;
use super::state::STATE;
use super::types::RING;

/// A refusal of `what` for `why`: counted, a plan commit's also as the plan's, and into the ring when it has room.
pub fn note(what: CText, why: CText) {
    STATE.refused.fetch_add(1, SeqCst);
    if c_api::is_plan_claim(what) != 0 {
        STATE.plan_refused.fetch_add(1, SeqCst);
        STATE.plan_last_why.set(why);
    }
    let head = STATE.ring_head.get();
    if head.wrapping_sub(STATE.ring_tail.get()) >= RING as u32 {
        return;
    }
    let tick = c_api::tick();
    STATE.ring.with_mut(|ring| {
        let refusal = &mut ring[head as usize % RING];
        refusal.tick = tick;
        refusal.what = what;
        refusal.why = why;
    });
    STATE.ring_head.set(head.wrapping_add(1));
}

/// The open batch emptied.
pub fn open_reset() {
    STATE.open_sale.set(super::sale_quote::Quote::EMPTY);
    STATE.open_length.set(0);
    STATE.open_records.set(0);
    STATE.open_strings.set(0);
    STATE.open_pool_length.set(0);
    STATE.open_claim.fill(0);
}
