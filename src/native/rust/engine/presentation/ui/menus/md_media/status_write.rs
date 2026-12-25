//! The MD_MEDIA_STATUS row: armed, the sites, the live and owned pictures, the counters, why, the conversation's.
use core::sync::atomic::AtomicI64;
use core::sync::atomic::Ordering::SeqCst;

use x4::Row;

use super::state::STATE;

/// A counter's value as the row prints it.
fn value(counter: &AtomicI64) -> i64 {
    counter.load(SeqCst)
}

/// The MD_MEDIA_STATUS row (C: mdv_status).
pub fn status(row: &mut Row) {
    let (mut live, mut owned) = (0u32, 0u32);
    for picture in STATE.pictures.iter().filter(|e| e.used.get() != 0) {
        live += 1;
        owned += u32::from(picture.owner.get() != 0);
    }
    let hooks = STATE.ui_installed.get().iter().filter(|&&installed| installed != 0).count() as u32;
    row.int("armed", STATE.armed.get());
    row.key("installed");
    row.append_int(STATE.site_installed.get());
    row.append_text("/");
    row.append_int(STATE.slot_installed.get());
    row.append_text("/");
    row.append_uint(hooks);
    row.key("live");
    row.append_uint(live);
    row.append_text("/");
    row.append_uint(owned);
    row.i64("actions", value(&STATE.actions));
    row.i64("started", value(&STATE.started));
    row.i64("replaced", value(&STATE.replaced));
    row.i64("failed", value(&STATE.failed));
    row.i64("interactive", value(&STATE.interactive));
    row.i64("full", value(&STATE.full));
    row.i64("timeouts", value(&STATE.timeouts));
    row.i64("gone", value(&STATE.gone));
    row.key("ui");
    let ui = [
        &STATE.ui_starts,
        &STATE.ui_none,
        &STATE.ui_stops,
        &STATE.ui_releases,
        &STATE.ui_hidden,
        &STATE.ui_shown,
    ];
    for (i, counter) in ui.into_iter().enumerate() {
        if i != 0 {
            row.append_text("/");
        }
        row.append_i64(value(counter));
    }
    row.ctext("why", STATE.why.get());
    row.key("conv");
    row.append_int(STATE.conv_installed.get());
    row.append_text("/");
    row.append_i64(value(&STATE.conv_adds));
    row.i64("hidden", value(&STATE.hidden_starts));
    row.i64("connected", value(&STATE.refills));
    row.key("line");
    row.append_int(STATE.line_on.get());
    row.append_text("/");
    row.append_i64(value(&STATE.line_swaps));
    row.append_text("/");
    row.append_i64(value(&STATE.line_kept));
    row.i64("present", value(&STATE.present_scope))
        .append_text("/")
        .append_i64(value(&STATE.present_world))
        .append_text("/")
        .append_i64(value(&STATE.present_cmd))
        .append_text("/")
        .append_i64(value(&STATE.present_ai));
    row.i64("answers", value(&STATE.answers))
        .append_text("/")
        .append_i64(value(&STATE.answers_gone))
        .append_text("/")
        .append_i64(value(&STATE.answers_scoped))
        .append_text("/")
        .append_i64(value(&STATE.answers_refused))
        .append_text("/")
        .append_i64(value(&STATE.answers_foreign));
    row.i64("same_key", value(&STATE.same_key));
    row.i64("menu_key", value(&STATE.same_key_menu));
}
