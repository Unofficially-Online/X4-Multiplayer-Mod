//! The foot part of the stock status row (tools parse its keys) and the tick's receipt part.
use x4::Row;
use x4::data::walking_bank;

use super::base;
use super::rows_write::diag;
use super::state::{STATE, n};
use super::types::FootState;

/// The fields foot_why= to foot_restored= (pfoot_status_foot_why).
fn foot_why(row: &mut Row<'_>) {
    row.ctext("foot_why", STATE.why.get());
    row.uint("foot_state", STATE.state.get().value());
    row.int("foot_on", STATE.on.raw());
    row.int("foot_local", STATE.local_fp.get());
    row.key("edges").append_i64(n(&STATE.edges_local)).append_text("/").append_i64(n(&STATE.edges_recorded));
    row.append_text("/").append_i64(n(&STATE.edges_replayed));
    row.key("mouselook")
        .append_i64(n(&STATE.split_local))
        .append_text("/")
        .append_i64(n(&STATE.split_recorded));
    row.append_text("/").append_i64(n(&STATE.split_replayed));
    row.key("getup")
        .append_i64(n(&STATE.getups_claimed))
        .append_text("/")
        .append_i64(n(&STATE.getups_replayed));
    row.i64("walk", n(&STATE.walk_passes));
    row.i64("adopted", n(&STATE.adopted));
    row.i64("kept", n(&STATE.kept_seated));
    row.i64("pick_refused", n(&STATE.refused_pick));
    row.i64("aim_off_seat", n(&STATE.aim_off_seat));
    row.int("foot_restored", STATE.restored.raw());
}

/// The entries, the K1 fixes and the looks, while the row fits (pfoot_status_counts).
fn counts(row: &mut Row<'_>) {
    if row.fits() {
        // k1_fp: request byte, X4's count, passes without the seat
        row.key("foot_entries")
            .append_uint(STATE.entries.get())
            .append_text("/")
            .append_i64(n(&STATE.entries_late));
        row.key("k1").append_i64(n(&STATE.k1_ignored)).append_text("/").append_i64(n(&STATE.k1_fixed));
        row.i64("foot_clock", n(&STATE.clock_calls));
        row.key("k1_fp");
        let has_base = !base().is_null();
        let requested = if has_base {
            i32::from(super::at(walking_bank::global::CONTEXTS_REQUESTED.rva).load_plain::<u8>())
        } else {
            -1
        };
        row.append_int(requested);
        row.append_text("/");
        let seats =
            if has_base { super::at(walking_bank::global::SEAT_COUNT.rva).load_plain::<u32>() } else { 0 };
        row.append_uint(seats);
        row.append_text("/").append_i64(n(&STATE.k1_unseated));
    }
    if row.fits() {
        row.i64("k1_stale", n(&STATE.stale_episodes));
        row.append_text("/").append_i64(n(&STATE.stale_passes));
        row.append_text("/").append_i64(n(&STATE.unstuck_calls));
        row.append_text("/").append_int(STATE.lua_menus.get());
        row.i64("k1_kept", n(&STATE.stale_kept));
        row.i64("k1_chair", n(&STATE.seat_bare));
    }
    if row.fits() {
        row.key("look").append_int(STATE.look_patched.raw()).append_text("/").append_i64(n(&STATE.look_held));
        let [off, on] = STATE.fp_ui.get();
        row.key("k1_ui").append_int(i32::from(off.is_some() && on.is_some()));
        row.append_text("/")
            .append_i64(n(&STATE.k1_ui_fixed))
            .append_text("/")
            .append_i64(n(&STATE.k1_ui_faults));
        row.key("k1_en").append_i64(n(&STATE.k1_enabled)).append_text("/").append_i64(n(&STATE.k1_turned));
        row.append_text("/").append_int(STATE.k1_held.get());
        row.key("k1_gu").append_i64(n(&STATE.k1_getup_asked)).append_text("/");
        row.append_i64(n(&STATE.k1_getup_withdrawn))
            .append_text("/")
            .append_i64(n(&STATE.k1_getup_unreadable));
        row.key("k1_mgr").append_i64(n(&STATE.k1_manager_fixed)).append_text("/");
        row.append_i64(n(&STATE.k1_manager_faults));
        row.i64("k1_lock", n(&STATE.k1_unlocked));
        row.key("k1_ud").append_i64(n(&STATE.k1_undock_changed)).append_text("/");
        row.append_i64(n(&STATE.k1_undock_faults)).append_text("/").append_i64(n(&STATE.k1_undock_stale));
    }
}

/// The foot part of the stock row (pfoot_status): its status_end.
pub fn status(row: &mut Row<'_>) -> i32 {
    row.ctext("foot", STATE.stage.get());
    foot_why(row);
    counts(row);
    if row.fits() {
        row.key("posts").append_i64(n(&STATE.posts)).append_text("/").append_i64(n(&STATE.post_leaves));
        row.append_text("/").append_i64(n(&STATE.posts_other));
        row.i64("docked_starts", n(&STATE.docked_starts));
        row.i64("walking_starts", n(&STATE.walking_starts));
        row.i64("put_outs", n(&STATE.put_outs));
        row.i64("moved_outs", n(&STATE.moved_outs));
        row.i64("chair_leaves", n(&STATE.chair_leaves));
    }
    if row.fits() && STATE.armed.is_set() && (STATE.state.get() != FootState::SEATED || STATE.on.is_set()) {
        // at the row's end
        row.write_part(|out| {
            let d = diag(out);
            if d > 0 { d } else { 0 }
        });
    }
    row.end()
}

/// The receipt part "|W<state>.<on>:<bank hash>" into `out`: its length, 0 when it does not fit
/// (pfoot_frame_text).
pub fn frame_text(row: &mut Row<'_>, capacity: usize) -> i32 {
    let flag = u32::from(STATE.frame_flag.get());
    row.append_text("|W");
    row.append_uint((flag & 3) | ((flag >> 1) & 4));
    row.append_text(".");
    row.append_uint((flag >> 2) & 1);
    row.append_text(":");
    row.append_hex_u64_digits(STATE.frame_hash.get(), 16);
    let written = row.length();
    if written > 0 && (written as usize) < capacity { written } else { 0 }
}
