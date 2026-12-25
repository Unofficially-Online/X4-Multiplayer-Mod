//! The status row (C's pearly_status).
use x4::Row;

use super::c_api;
use super::state::STATE;

/// "on=.. delay=.. lookahead=.. staged=.. ui=.. same_step=.. checked=.. unchecked=.. follows=.. held=..
/// gone=.. why=..".
pub fn status(row: &mut Row<'_>) {
    row.append_text("on=").append_int(i32::from(c_api::early()));
    row.append_text(" delay=").append_uint(c_api::delay_ticks());
    row.append_text(" lookahead=").append_uint(c_api::lookahead());
    row.append_text(" staged=").append_u64(STATE.staged.get());
    row.append_text(" ui=").append_u64(STATE.ui.get());
    row.append_text(" same_step=").append_u64(STATE.same_step.get());
    row.append_text(" checked=").append_u64(STATE.checked.get());
    row.append_text(" unchecked=").append_u64(STATE.unchecked.get());
    row.append_text(" follows=").append_int(i32::from(c_api::delay_follows()));
    row.append_text(" held=").append_u64(STATE.helds.get());
    row.append_text(" gone=").append_u64(STATE.gones.get());
    row.append_text(" why=").append_ctext(STATE.why.get());
}
