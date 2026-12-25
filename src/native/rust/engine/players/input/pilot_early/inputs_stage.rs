//! The stock and UI sections of the inputs this step admitted, staged at the top of the pilot pass, and the word
//! that a joined slot is gone (C's pearly_fail, pearly_gone, pearly_stage).
use x4::CText;

use super::c_api::{self, CLIENTS_MAX};
use super::hex_read::unhex;
use super::ledger_note::ledger_at;
use super::state::STATE;
use super::types::{
    ABORT_BYTES, BLOB_BYTES, BLOB_FORM, BLOB_VERSION, JOIN_ABORT, JOIN_VERSION, SECTION_JOIN, SECTION_STOCK,
    SECTION_UI,
};

/// A refusal: its name noted and answered.
fn fail(name: &'static core::ffi::CStr) -> Result<(), CText> {
    let name = CText::of(name);
    STATE.why.set(name);
    Err(name)
}

/// The word that a joined slot's player is gone (ABORT), in the first row without a record of theirs: this step
/// already needs that record, so it counts from here; the probe's later call finds it done.
fn gone(slot: u32, p: &[u8], tick: u64) {
    let word =
        p.len() == ABORT_BYTES && p[0] == JOIN_VERSION && p[1] == JOIN_ABORT && u32::from(p[2]) == slot;
    if word && c_api::source_set() && c_api::abort_apply(slot, tick, c_api::lookahead()) != 0 {
        STATE.gones.set(STATE.gones.get() + 1);
    }
}

/// The pilot pass, before this tick's replays: each client's sections of the sectioned blob form staged
/// (records through pilot_stock with the ledger checked, UI events through the UI replay); Err(name) refuses.
pub fn stage(tick: u64) -> Result<(), CText> {
    if !c_api::early() || !c_api::wire_adaptive() || tick == 0 {
        return Ok(());
    }
    for i in 0..c_api::wire_clients().min(CLIENTS_MAX) {
        let slot = i + 1;
        let hex = c_api::blob_input(i);
        if hex.is_empty() {
            continue;
        }
        let mut b = [0u8; BLOB_BYTES];
        let Some(n) = unhex(hex, &mut b) else {
            return fail(c"early_blob");
        };
        if n < 2 || b[0] != BLOB_FORM || b[1] != BLOB_VERSION {
            continue; // the legacy forms carry neither section
        }
        let mut at = 2;
        while at < n {
            if n - at < 2 {
                return fail(c"early_blob");
            }
            let (kind, size) = (b[at], usize::from(b[at + 1]));
            at += 2;
            if size == 0 || size > n - at {
                return fail(c"early_blob");
            }
            let p = &b[at..at + size];
            at += size;
            if kind == SECTION_JOIN {
                gone(slot, p, tick);
            }
            if kind != SECTION_STOCK && kind != SECTION_UI {
                continue;
            }
            if size < 4 {
                return fail(c"early_blob");
            }
            let capture16 = if kind == SECTION_STOCK {
                u16::from_le_bytes([p[2], p[3]])
            } else {
                u16::from_le_bytes([p[1], p[2]])
            };
            if !c_api::source_set() || capture16 != c_api::source() as u16 {
                return fail(c"early_source");
            }
            if kind == SECTION_STOCK {
                let Some(ledger) = c_api::stock_decode_stage(slot, p, tick - 1) else {
                    return fail(c"early_refused");
                };
                let mine = if ledger.is_some() { ledger_at(c_api::source()) } else { None };
                match (ledger, mine) {
                    (Some(theirs), Some(mine)) => {
                        if mine != theirs {
                            return fail(c"early_ledger");
                        }
                        STATE.checked.set(STATE.checked.get() + 1);
                    }
                    _ => STATE.unchecked.set(STATE.unchecked.get() + 1),
                }
                STATE.staged.set(STATE.staged.get() + 1);
            } else {
                if !c_api::ui_stage(slot, p, tick - 1) {
                    return fail(c"early_ui");
                }
                STATE.ui.set(STATE.ui.get() + 1);
            }
            if c_api::source().wrapping_add(u64::from(c_api::delay_ticks())) == tick {
                STATE.same_step.set(STATE.same_step.get() + 1);
            }
        }
    }
    Ok(())
}
