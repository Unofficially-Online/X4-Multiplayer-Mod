//! The ledger: what each tick applied, hashed into a running FNV-1a 64 (C's pearly_ledger_at, pearly_note).
use super::c_api::{self, PILOT_SLOTS, STOCK_DOMAIN};
use super::state::STATE;
use super::types::{LedgerRow, ROWS};

/// The row of `tick`.
fn slot(tick: u64) -> usize {
    (tick % ROWS as u64) as usize
}

/// The ledger's hash at `tick`: None while pilot early is off, for tick 0, when the row holds another tick, or
/// once a held stop dropped a pass here (core/gate/split_hold_pilot.h): the running hash lacks that step.
pub fn ledger_at(tick: u64) -> Option<u32> {
    let row = STATE.rows.at(slot(tick));
    if !c_api::early() || tick == 0 || row.tick != tick || c_api::pass_dropped() {
        return None;
    }
    Some(row.hash)
}

/// The pilot pass, after this tick's replays: the tick, the UI frame's hash and each stock slot's record hash
/// of it (0 for one not of this tick) join the ledger.
pub fn note(tick: u64) {
    if !c_api::early() {
        return;
    }
    let mut row = [0u64; 2 + PILOT_SLOTS];
    row[0] = tick;
    row[1] = if c_api::ui_frame_tick() == tick { c_api::ui_frame_hash() } else { 0 };
    for k in 1..=PILOT_SLOTS {
        row[1 + k] = if c_api::stock_slot_mask() >> (k - 1) & 1 == 0 {
            0
        } else if k == 1 {
            c_api::stock_frame_hash()
        } else if c_api::stock_slot_frame_tick(k - 1) == tick {
            c_api::stock_slot_frame_hash(k - 1)
        } else {
            0
        };
    }
    let mut bytes = [0u8; 8 * (2 + PILOT_SLOTS)];
    for (out, value) in bytes.chunks_exact_mut(8).zip(row) {
        out.copy_from_slice(&value.to_le_bytes());
    }
    let state = c_api::stock_fnv(&bytes, STATE.state.get() ^ STOCK_DOMAIN);
    STATE.state.set(state);
    STATE.rows.set_at(slot(tick), LedgerRow { tick, hash: (state ^ state >> 32) as u32, pad: [0; 4] });
}
