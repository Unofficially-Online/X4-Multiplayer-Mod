//! The status row; tools parse its keys.
use x4::Ordering::SeqCst;
use x4::Row;

use super::claims::COUNT as CLAIM_COUNT;
use super::state::STATE;

/// ui_faction=armed|off why= claims= captured= refused= out=<records>/<parts> dropped= in=<records>/<parts> torn=
/// ran= skipped= scopes=<own>/<same> tokens=<mapped>/<unknown> views=<opened>/<nested>/<refused> (uifac_status).
pub fn status(row: &mut Row<'_>) {
    row.text("ui_faction", if STATE.armed.is_set() { "armed" } else { "off" });
    row.ctext("why", STATE.why.get());
    row.uint("claims", CLAIM_COUNT as u32);
    row.i64("captured", STATE.captured.load(SeqCst));
    row.i64("refused", STATE.refused.load(SeqCst));
    row.key("out");
    row.append_i64(STATE.records_out.load(SeqCst));
    row.append_text("/");
    row.append_i64(STATE.parts_out.load(SeqCst));
    row.i64("dropped", STATE.dropped.load(SeqCst));
    row.key("in");
    row.append_i64(STATE.records_in.load(SeqCst));
    row.append_text("/");
    row.append_i64(STATE.parts_in.load(SeqCst));
    row.i64("torn", STATE.torn.load(SeqCst));
    row.i64("ran", STATE.ran.load(SeqCst));
    row.i64("skipped", STATE.skipped.load(SeqCst));
    row.key("scopes");
    row.append_i64(STATE.scopes.load(SeqCst));
    row.append_text("/");
    row.append_i64(STATE.scope_same.load(SeqCst));
    row.key("tokens");
    row.append_i64(STATE.tokens_mapped.load(SeqCst));
    row.append_text("/");
    row.append_i64(STATE.tokens_unknown.load(SeqCst));
    row.key("views");
    row.append_i64(STATE.views.load(SeqCst));
    row.append_text("/");
    row.append_i64(STATE.views_nested.load(SeqCst));
    row.append_text("/");
    row.append_i64(STATE.views_refused.load(SeqCst));
    row.i64("reads", STATE.reads_mapped.load(SeqCst));
    row.i64("friends", STATE.friends_rules.load(SeqCst));
    row.i64("owners", STATE.owners_calls.load(SeqCst));
}
