//! Status row formatter for `session/cutscene_keep` (`ckeep_status`, `cutscene_keep_status`).
use x4::Row;

use super::state::STATE;

/// Format `"cutscene_keep=<armed>:<patched> why=<why>"` matching C's `ckeep_status`.
pub fn status(row: &mut Row<'_>) {
    row.append_text("cutscene_keep=");
    row.append_int(STATE.armed.get());
    row.append_char(b':');
    row.append_int(STATE.patched.get());
    row.append_text(" why=");
    row.append_ctext(STATE.why.get());
}
