//! The refusal rows and the UI_REPLAY_STATUS row (C's ui_replay/status.h).
use core::ffi::c_int;

use x4::{Ordering, Row};

use super::state::STATE;
use super::types::{ACT_FRAMES, ACT_ROWS, REFUSALS, ROUTE_SHOWN, family};
use super::{activities_capture, c_api};

/// The bytes of a 0-terminated text buffer before its end.
fn text_of(buffer: &[u8]) -> &[u8] {
    &buffer[..buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len())]
}

/// The refusals since the last call into `out`: "tick:what:why[:detail],..." for the probe's log; its length. A row
/// that does not fit stays for the next call (its cut text is left behind the length, as snprintf left it).
pub fn refusals_text(out: &mut [u8]) -> c_int {
    let mut n = 0usize;
    out[0] = 0;
    while STATE.refusal_tail.get() != STATE.refusal_head.get() {
        let row = STATE.refusals.at(STATE.refusal_tail.get() as usize % REFUSALS);
        let mut piece = Row::begin(&mut out[n..]);
        piece.append_text(if n != 0 { "," } else { "" });
        piece.append_u64(row.tick).append_text(":").append_ctext(row.what).append_text(":");
        piece.append_ctext(row.why);
        let detail = text_of(&row.detail);
        piece.append_text(if detail.is_empty() { "" } else { ":" }).append_chars(detail);
        piece.finish();
        let more = piece.length();
        if more < 0 || more as usize >= out.len() - n {
            break;
        }
        n += more as usize;
        STATE.refusal_tail.set(STATE.refusal_tail.get().wrapping_add(1));
    }
    n as c_int
}

/// The stage and the replay's counts: captured, applied, refused, scopes, cinematics (C's uirep_status_counts).
fn counts(row: &mut Row<'_>) {
    let load = |counter: &x4::AtomicI64| counter.load(Ordering::Relaxed);
    row.ctext("ui_replay", STATE.stage_name.get());
    row.ctext("why", STATE.why.get());
    row.hex("families", c_api::families());
    row.int("installed", STATE.installed.get());
    row.int("restored", STATE.restored.get());
    row.i64("captured", load(&STATE.captured));
    row.i64("refused", load(&STATE.refused));
    row.i64("guard", load(&STATE.guard_refused));
    row.i64("taken", load(&STATE.taken));
    row.i64("waits", load(&STATE.waits));
    row.uint("queued", STATE.queue_count.get());
    row.i64("staged", load(&STATE.staged_count));
    row.i64("native", load(&STATE.applied_native));
    row.i64("calls", load(&STATE.calls_applied));
    row.i64("lua", load(&STATE.applied_lua));
    row.i64("lua_errors", load(&STATE.lua_errors));
    row.i64("stale", load(&STATE.stale));
    row.i64("passed", load(&STATE.passed));
    row.i64("target_passed", load(&STATE.target_passed));
    row.key("scope").append_i64(load(&STATE.scope_start)).append_text("/");
    row.append_i64(load(&STATE.scope_stop)).append_text("/").append_i64(load(&STATE.scope_refused));
    row.i64("nested", load(&STATE.scope_nested));
    row.i64("unavailable", load(&STATE.unavailable));
    row.i64("travel_left", load(&STATE.travel_left));
    row.key("cine");
    for kind in 0..5 {
        row.append_i64(c_api::cine_calls(kind)).append_text("/");
    }
    row.append_i64(c_api::cine_repeats());
    row.key("cine_view").append_i64(c_api::cine_view_dropped()).append_text("/");
    row.append_i64(c_api::cine_view_replayed());
    row.key("other_ship").append_i64(c_api::other_ship_refused()).append_text("/");
    row.append_i64(c_api::other_ship_skipped());
}

/// The UI_REPLAY_STATUS row (C's uirep_status): the counts, then the queue editor's, the soft target's, the
/// autopilot places', the component slots', the reload hold's and the activity callers' parts while they fit.
pub fn status(row: &mut Row<'_>) {
    counts(row);
    super::ui_scope::status(row);
    super::step_driver::status(row);
    super::ui_half::status(row);
    super::handoff::status(row);
    if row.fits() && c_api::families() & family::QUEUE != 0 {
        let load = |counter: &x4::AtomicI64| counter.load(Ordering::Relaxed);
        let orders = &STATE.orders;
        row.key("queue").append_i64(load(&orders.captured)).append_text("/");
        row.append_i64(load(&orders.calls)).append_text("/").append_i64(load(&orders.skipped));
        row.i64("creates", load(&orders.creates));
        row.i64("mapped", load(&orders.mapped));
        row.i64("moved", load(&orders.moved));
    }
    if row.fits() && c_api::families() & family::TARGET != 0 {
        // the soft target outside the local phases: the UI's own, MD's, the last UI route (image RVAs)
        let mut route = [0u8; ROUTE_SHOWN * 9 + 2];
        let mut k = 0;
        let target = &STATE.target;
        let load = |counter: &x4::AtomicI64| counter.load(Ordering::Relaxed);
        let last = target.route_last.get();
        for (i, frame) in
            last.iter().enumerate().take((target.route_last_count.get() as usize).min(ROUTE_SHOWN))
        {
            let mut part = Row::begin(&mut route[k..]);
            part.append_text(if i != 0 { "," } else { "" }).append_hex(*frame);
            k += part.finish();
        }
        if k == 0 {
            route[0] = b'-';
        }
        row.key("target_ui").append_i64(load(&target.ui)).append_text("/");
        row.append_i64(load(&target.ui_refused));
        row.i64("target_md", load(&target.md));
        row.chars("target_route", text_of(&route));
        row.i64("route_faults", load(&target.route_faults));
    }
    if row.fits() {
        row.key("ap_place").append_i64(load_ap(&STATE.ap_placed)).append_text("/");
        row.append_i64(load_ap(&STATE.ap_rotated)).append_text("/").append_i64(load_ap(&STATE.ap_unnamed));
        let last = STATE.ap_last.get().map(|c| c as u8);
        row.chars("last_ap", text_of(&last));
    }
    if row.fits() {
        // presentation/ui/menus/ui_compslot, at the row's end
        row.write_part(c_api::compslot_status);
    }
    if row.fits() && c_api::reload_hold_armed() {
        // players/ui_reload_hold, at the row's end
        row.write_part(c_api::reload_hold_status);
    }
    if row.fits() {
        row.write_part(c_api::plan_status);
    }
    if row.fits() {
        // the last activity starts/stops' callers (diagnostics), when they fit
        let mut act = [0u8; ACT_ROWS * (48 + 9 * ACT_FRAMES)];
        let capacity = act.len();
        let more = activities_capture::act_text(&mut Row::begin(&mut act), capacity);
        if more > 0 && row.has_room(more as usize) {
            row.append_chars(text_of(&act));
        }
    }
}

/// An autopilot place counter's value.
fn load_ap(counter: &x4::AtomicI64) -> i64 {
    counter.load(Ordering::Relaxed)
}
