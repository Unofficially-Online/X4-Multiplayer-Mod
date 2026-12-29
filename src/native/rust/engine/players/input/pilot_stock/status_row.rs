//! The status row of pilot stock (C: pilot_stock/status.h): stock=capture|replay, the slot, the stock slots'
//! mask, the flight, the capture's and the replay's counters, the aim hook's, the local keys, the releases,
//! the focus rule's drops, the menu hold, the pad axis and the held settings put back; then the other pilot
//! modules' fields: the view always, the slots, the present mode, death, on foot, the foot body, the foot
//! slots and the teleport when each is armed.
use core::ffi::c_int;

use x4::{Ordering, Row};

use super::c_api;
use super::keys_note::local_keys_text;
use super::settings_hold::own_values;
use super::state::STATE;
use super::types::LOCAL_KEYS;

/// One other module's status part at the row's end; false when it wrote nothing (C's `if (!more) return 0`).
fn add_part(row: &mut Row<'_>, part: impl FnOnce(&mut [u8]) -> c_int) -> bool {
    let mut more = 0;
    row.write_part(|rest| {
        more = part(rest);
        more
    });
    more != 0
}

/// The status row into `out` (0-ended, cut as snprintf cuts); its length, 0 when its own fields do not fit or
/// a part wrote nothing (C: pstk_status).
pub fn status(out: &mut [u8]) -> c_int {
    let mut keys = [0u8; LOCAL_KEYS * 32 + 2];
    local_keys_text(&mut keys);
    let keys_length = keys.iter().position(|&byte| byte == 0).unwrap_or(keys.len());
    let capturing = c_api::capturing();
    let mut row = Row::begin(out);
    row.append_text(" stock=")
        .append_text(if capturing { "capture" } else { "replay" })
        .append_text(" slot=")
        .append_uint(if capturing { c_api::capture_slot() } else { c_api::stock_slot() })
        .append_text(" slots=")
        .append_hex(c_api::slot_mask())
        .append_text(" flight=")
        .append_uint(c_api::flight())
        .append_text("/")
        .append_uint(c_api::flight_known())
        .append_text(" capture_start=")
        .append_u64(c_api::capture_start())
        .append_text(" first_apply=")
        .append_u64(c_api::first_apply())
        .append_text(" recorded=")
        .append_i64(c_api::recorded())
        .append_text(" dropped=")
        .append_i64(c_api::dropped())
        .append_text(" replayed=")
        .append_i64(c_api::replayed())
        .append_text(" records=")
        .append_i64(c_api::records())
        .append_text(" staged=")
        .append_i64(c_api::staged_count())
        .append_text(" space=")
        .append_i64(c_api::space_local())
        .append_text("/")
        .append_i64(c_api::space_replayed())
        .append_text(" cursor=")
        .append_i64(c_api::cursor_calls())
        .append_text(" injected=")
        .append_i64(c_api::injected())
        .append_text(" unfocused=")
        .append_i64(c_api::unfocused())
        .append_text(" overflows=")
        .append_i64(c_api::overflows())
        .append_text(" max_events=")
        .append_i64(c_api::max_events())
        .append_text(" settings=")
        .append_hex64(c_api::receipt_settings());
    row.append_text(" aim=")
        .append_int(c_api::aim_installed())
        .append_text("/")
        .append_i64(c_api::aim_calls())
        .append_text("/")
        .append_i64(c_api::aim_replaced())
        .append_text("/")
        .append_i64(c_api::aim_neutral())
        .append_text("/")
        .append_i64(c_api::aim_samples())
        .append_text("/")
        .append_i64(c_api::aim_sample_failures())
        .append_text("/")
        .append_i64(c_api::aim_foreign())
        .append_text(" local_keys=")
        .append_chars(&keys[..keys_length])
        .append_text(" local_ranges=")
        .append_i64(STATE.local_ranges.load(Ordering::Relaxed))
        .append_text(" local_pressed=")
        .append_i64(STATE.local_pressed.load(Ordering::Relaxed))
        .append_text(" releases=")
        .append_i64(STATE.releases.load(Ordering::Relaxed))
        .append_text("/")
        .append_i64(STATE.released_events.load(Ordering::Relaxed))
        .append_text(" unfocused_drops=")
        .append_i64(c_api::cursor_unfocused())
        .append_text("/")
        .append_i64(c_api::aim_unfocused())
        .append_text("/")
        .append_i64(c_api::local_unfocused())
        .append_text(" menu_hold=")
        .append_int(c_api::menu_hold_on())
        .append_text("/")
        .append_i64(c_api::menu_holds())
        .append_text("/")
        .append_i64(c_api::menu_hold_ends())
        .append_text(" axis=")
        .append_i64(c_api::axis_recorded())
        .append_text("/")
        .append_i64(c_api::axis_zeroed())
        .append_text("/")
        .append_i64(c_api::cursor_own())
        .append_text(" held=")
        .append_i64(STATE.held_back.load(Ordering::Relaxed))
        .append_text(" quiet_kept=")
        .append_i64(STATE.quiet_kept.load(Ordering::Relaxed))
        .append_text(" direct=")
        .append_i64(c_api::direct_kept())
        .append_text("/")
        .append_i64(c_api::direct_read());
    let own = own_values();
    row.append_text(" own=")
        .append_i64(i64::from(STATE.own_options.get()))
        .append_text("/")
        .append_i64(i64::from(own[0]))
        .append_text("/")
        .append_i64(i64::from(own[1]))
        .append_text("/")
        .append_i64(i64::from(own[2]))
        .append_text(" front_other=")
        .append_i64(STATE.front_other.load(Ordering::Relaxed))
        .append_text("/")
        .append_i64(STATE.front_ranges.load(Ordering::Relaxed))
        .append_text(" key=")
        .append_i64(c_api::keys_handed())
        .append_text("@")
        .append_u64(c_api::key_tick())
        .append_text("/")
        .append_uint(c_api::key_kind())
        .append_text("/")
        .append_int(c_api::key_id());
    if !row.fits() {
        return 0;
    }
    if !add_part(&mut row, c_api::fly_status) || !add_part(&mut row, c_api::view_status) {
        return 0;
    }
    if c_api::slots_armed() && !add_part(&mut row, c_api::slots_status) {
        return 0;
    }
    if c_api::present_armed() && !add_part(&mut row, c_api::present_status) {
        return 0;
    }
    if c_api::death_armed() && !add_part(&mut row, c_api::death_status) {
        return 0;
    }
    if c_api::foot_armed() && !add_part(&mut row, c_api::foot_status) {
        return 0;
    }
    if c_api::foot_body_armed() && !add_part(&mut row, c_api::foot_body_status) {
        return 0;
    }
    if c_api::foot_slots_armed() && !add_part(&mut row, c_api::foot_slots_status) {
        return 0;
    }
    if c_api::teleport_armed() && !add_part(&mut row, c_api::teleport_status) {
        return 0;
    }
    if c_api::foot_body_armed() {
        row.write_part(c_api::ground_status);
        row.write_part(c_api::door_status);
    }
    row.length()
}
