//! The MAP_SPECS row: installed, mode, the counters per scope, the last local call, why arming failed, the orders the
//! picture scope gave back to the player's own ship.
use core::sync::atomic::Ordering;

use x4::Row;

use super::c_api;
use super::state::STATE;
use super::types::{MODE_BLOCK, MODE_OBSERVE, MODE_OFF};

/// installed= on= mode= calls= views= local= refused= scopes= last= why= scope_orders= .. (C: mspec_status).
pub fn status(row: &mut Row) {
    let last = STATE.last.load(Ordering::SeqCst) as u64;
    let mode = STATE.mode.get();
    row.int("installed", STATE.installed.get());
    row.int("on", i32::from(mode != MODE_OFF));
    row.text(
        "mode",
        if mode == MODE_BLOCK {
            "block"
        } else if mode == MODE_OBSERVE {
            "observe"
        } else {
            "off"
        },
    );
    row.i64("calls", STATE.calls.load(Ordering::SeqCst));
    row.i64("views", STATE.views.load(Ordering::SeqCst));
    row.i64("local", STATE.local.load(Ordering::SeqCst));
    row.i64("refused", STATE.refused.load(Ordering::SeqCst));
    row.key("scopes");
    for (i, scope) in c_api::SCOPES_SHOWN.iter().enumerate() {
        if i != 0 {
            row.append_text("/");
        }
        row.append_i64(STATE.scope[*scope as usize].load(Ordering::SeqCst));
    }
    row.key("last");
    row.append_u64(last >> 8);
    row.append_text(":");
    row.append_uint(u32::from(last as u8)); // the scope in the low byte
    row.ctext("why", STATE.why.get());
    crate::players::slots::pilot_present::orders_moved::fields(row);
    super::lives::fields(row);
}
