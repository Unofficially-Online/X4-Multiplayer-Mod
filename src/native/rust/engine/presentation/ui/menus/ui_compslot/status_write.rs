//! The compslot part of the UI_REPLAY status row: claims, counters and the last class.
use x4::Row;

use super::c_api;
use super::state::{STATE, count};

/// The row's fields from captured to instant= (uics_status_part).
fn status_part(row: &mut Row<'_>) {
    let counts = &STATE.counts;
    row.append_text(":").append_i64(count(&counts.captured));
    row.append_text(":").append_i64(count(&counts.refused));
    row.append_text(":").append_i64(count(&counts.applied));
    row.append_text(":").append_i64(count(&counts.stale));
    row.append_text(":").append_i64(count(&counts.passed));
    row.hex("last", STATE.call.last.get());
    row.key("seat").append_i64(count(&counts.seat_clicks));
    row.append_text(":").append_i64(count(&counts.seat_forced));
    row.append_text(":").append_i64(count(&counts.seat_plain));
    row.key("instant");
}

/// compslot=<on>:<claimed>:<captured>:<refused>:<applied>:<stale>:<passed> last= seat= instant= terminal= hack=
/// bombs= switches= other_seats= goto= posts_aboard= talk= scans= (uics_status, continuing the UI_REPLAY row).
pub fn status(row: &mut Row<'_>) {
    let counts = &STATE.counts;
    let arming = &STATE.arming;
    row.key("compslot").append_int(arming.on.raw());
    row.append_text(":").append_int(c_api::claimed_export(arming.export_index.get()));
    status_part(row);
    row.append_int(c_api::claimed_action(arming.action_index.get()));
    row.append_text(":").append_i64(count(&counts.instant));
    row.key("terminal").append_int(c_api::claimed_transport(arming.transport_index.get()));
    row.append_text(":").append_i64(count(&counts.menus));
    row.append_text(":").append_i64(count(&counts.transports));
    row.key("hack").append_int(c_api::claimed_hack(arming.hack_index.get()));
    row.append_text(":").append_i64(count(&counts.hack_menus));
    row.append_text(":").append_i64(count(&counts.hack_refused));
    row.append_text(":").append_i64(count(&counts.hack_captured));
    row.append_text(":").append_i64(count(&counts.hack_applied));
    row.append_text(":").append_i64(count(&counts.hack_stale));
    row.key("bombs").append_i64(count(&counts.bomb_applied));
    row.append_text(":").append_i64(count(&counts.bomb_stale));
    row.key("switches").append_i64(count(&counts.switch_applied));
    row.append_text(":").append_i64(count(&counts.switch_stale));
    row.append_text(":").append_i64(count(&counts.switch_refused));
    row.i64("other_seats", count(&counts.other_seats));
    if row.fits() {
        row.key("goto").append_int(c_api::claimed_teleport(arming.teleport_index.get()));
        row.append_text(":").append_i64(count(&counts.goto_captured));
        row.append_text(":").append_i64(count(&counts.goto_refused));
        row.append_text(":").append_i64(count(&counts.goto_applied));
        row.append_text(":").append_i64(count(&counts.goto_stale));
        row.append_text(":").append_i64(count(&counts.goto_suits));
        row.append_text(":").append_int(arming.goto_suit_on.raw());
    }
    row.i64("posts_aboard", count(&counts.posts_aboard));
    row.key("talk").append_i64(count(&counts.talks));
    row.append_text(":").append_i64(count(&counts.talks_taken));
    row.i64("scans", count(&counts.scans));
    row.i64("consoles", count(&counts.consoles));
    row.key("crates").append_i64(count(&counts.crate_applied));
    row.append_text(":").append_i64(count(&counts.crate_stale));
    row.append_text(" parts=").append_int(c_api::parts_on());
    row.append_text(":").append_i64(c_api::part_pressed());
    row.append_text(":").append_i64(c_api::part_toggled());
    row.append_text(":").append_i64(c_api::part_moving());
    row.append_text(":").append_i64(c_api::part_ended());
    row.append_text(":").append_i64(c_api::part_undocked());
    row.append_text(":").append_i64(c_api::part_none());
    row.append_text(":").append_i64(c_api::part_p1());
    row.append_text(" group_rest=").append_int(c_api::group_after_on());
    row.append_text(":").append_int(c_api::group_update_on());
    row.append_text(":").append_i64(c_api::group_calls());
    row.append_text(":").append_i64(c_api::group_rested());
    row.append_text(":").append_i64(c_api::update_rested());
    row.append_text(":").append_i64(c_api::group_cuts());
    row.append_text(" lift=").append_int(c_api::lift_on());
    row.append_text(":").append_i64(c_api::lift_windows());
    row.append_text("/").append_i64(c_api::lift_moved());
    row.append_text("/").append_i64(c_api::lift_held());
    row.append_text("/").append_i64(c_api::lift_ended());
    row.append_text(":").append_ctext(c_api::lift_why());
    row.append_text(" lift_shape=").append_i64(c_api::lift_forced());
    row.append_text("/").append_i64(c_api::lift_future());
    row.append_text("/").append_i64(c_api::lift_native());
    row.append_text(" lift_times=").append_i64(c_api::lift_timed());
    row.append_text("/").append_i64(c_api::lift_untimed());
    row.append_text(" lift_hull=").append_int(c_api::lift_hull_on());
    row.append_text(" lift_floor=").append_int(c_api::lift_floor_on());
    row.append_text(":").append_i64(c_api::lift_floor_used());
    row.append_text("/").append_i64(c_api::lift_floor_changed());
    if c_api::door_rest_on() != 0 {
        row.append_text(" door_rest=").append_i64(c_api::door_opened());
        row.append_text("/").append_i64(c_api::door_closed());
        row.append_text("/").append_i64(c_api::door_busy());
    }
    if c_api::lift_module_on() != 0 {
        row.append_text(" lift_module=").append_i64(c_api::lift_module_rides());
        row.append_text("/").append_i64(c_api::lift_module_missed());
    }
    row.key("seat_pick").append_int(c_api::chair_enabled());
    row.append_text(":").append_i64(count(&counts.seat_whys));
    row.append_text(":").append_i64(count(&counts.seat_picks));
    row.key("seat_why").append_ctext(c_api::chair_text());
    if c_api::seat_walked_count(0) != 0 {
        // sector loading on: seats in another ship, carried out/brought there first/lost
        row.key("seat_walked").append_i64(c_api::seat_walked_count(0));
        row.append_text("/").append_i64(c_api::seat_walked_count(1));
        row.append_text("/").append_i64(c_api::seat_walked_count(2));
    }
}
