//! The status rows: the sound parts' fields and the present part of pilot_stock's row, written as C's snprintf
//! calls wrote them (one appender per conversion, in order; a part that does not fit makes the answer 0).
use core::ffi::c_int;

use x4::{AtomicI64, Ordering, Row, data, image};

use super::c_api;
use super::state::{FAULT_DETAIL_BYTES, STATE};

/// A counter's value.
fn count(counter: &AtomicI64) -> i64 {
    counter.load(Ordering::SeqCst)
}

/// " sound=<on>/<installed>/<scopes>/<plain>/<listener>/<faults>" (pres_sound_status).
pub fn sound(row: &mut Row) {
    row.append_text(" sound=").append_int(STATE.sound.on.get()).append_text("/");
    row.append_int(STATE.sound.installed.get()).append_text("/").append_i64(c_api::sound_scopes());
    row.append_text("/").append_i64(c_api::sound_plain()).append_text("/");
    row.append_i64(c_api::sound_listener()).append_text("/").append_i64(c_api::sound_faults());
}

/// " source=.. stop=.. warn=.." (pres_source_status): the sound start's rule, the voice stop, the warning drop.
pub fn source(row: &mut Row) {
    row.append_text(" source=").append_int(c_api::source_on()).append_text("/");
    row.append_int(c_api::source_installed()).append_text("/").append_i64(c_api::source_starts());
    row.append_text("/").append_i64(c_api::source_moved()).append_text("/");
    row.append_i64(c_api::source_kept()).append_text("/").append_i64(c_api::source_parked());
    row.append_text(" stop=").append_int(c_api::stop_installed()).append_text("/");
    row.append_i64(c_api::stop_calls()).append_text("/").append_i64(c_api::stop_moved());
    row.append_text("/").append_i64(c_api::stop_parked()).append_text(" warn=");
    let warn = if c_api::warn_refused() != 0 { -1 } else { c_api::warn_installed() };
    row.append_int(warn).append_text("/").append_u64(c_api::warn_dropped());
}

/// " play=<on>/<installed>/<starts>/<deferred>" (pres_play_status).
pub fn play(row: &mut Row) {
    row.append_text(" play=").append_int(c_api::play_on()).append_text("/");
    row.append_int(c_api::play_installed()).append_text("/").append_i64(c_api::play_starts());
    row.append_text("/").append_i64(c_api::play_deferred());
}

/// " context=<on>/<installed>/<starts>/<stops>/<faults>/<ship id hex>" (psctx_status).
pub fn context(row: &mut Row) {
    row.append_text(" context=").append_int(c_api::context_on()).append_text("/");
    row.append_int(c_api::context_installed()).append_text("/").append_i64(c_api::context_starts());
    row.append_text("/").append_i64(c_api::context_stops()).append_text("/");
    row.append_i64(c_api::context_faults()).append_text("/").append_hex_u64(c_api::context_ship_id());
}

/// The local camera's mode (universe, its player camera, the mode), -1 when a read fails or a pointer is NULL.
fn camera_mode() -> i32 {
    let universe_at = image::address_in(c_api::native_base(), data::universe::global::INSTANCE.rva);
    let Some(universe) = universe_at.read::<x4::Address>().filter(|u| !u.is_null()) else { return -1 };
    let camera = universe.offset(data::universe::proposed::PLAYER_CAMERA).read::<x4::Address>();
    let Some(camera) = camera.filter(|c| !c.is_null()) else { return -1 };
    camera.offset(data::camera::MODE).read::<i32>().unwrap_or(-1)
}

/// The fields of the present part up to the foot counters (pres_status's first snprintf).
fn present_fields(row: &mut Row, mode: i32) {
    let c = &STATE.counts;
    let life = &STATE.lifecycle;
    row.append_text(" present=").append_ctext(life.stage.get()).append_text(" present_why=");
    row.append_ctext(life.why.get()).append_text(" present_slot=").append_uint(life.slot.get());
    row.append_text(" scopes=").append_i64(count(&c.scopes)).append_text(" ui=").append_i64(count(&c.ui));
    row.append_text(" render=")
        .append_i64(count(&c.render))
        .append_text(" local=")
        .append_i64(count(&c.local));
    row.append_text(" refills=").append_i64(count(&c.refills)).append_text(" picks=");
    row.append_i64(count(&c.picks)).append_text(" skipped=").append_i64(count(&c.skipped));
    row.append_text(" refused=").append_i64(count(&c.refused)).append_text("/");
    row.append_i64(count(&c.refused_player)).append_text("/").append_ctext(life.refused_region.get());
    row.append_text(" targets=").append_i64(count(&c.targets)).append_text("/");
    row.append_hex_u64(STATE.saves.local_target.get()).append_text(" faults=").append_i64(count(&c.faults));
    row.append_text(" camera_mode=").append_int(mode).append_text(" asks=");
    row.append_hex_u64(STATE.asked_ship.get()).append_text("/").append_hex_u64(STATE.asked_controlled.get());
    row.append_text("/")
        .append_hex_u64(STATE.asked_zone.get())
        .append_text(" hud=")
        .append_int(life.hud.get());
    row.append_text("/").append_i64(count(&c.anchor_moves)).append_text(" rng_moved=");
    row.append_i64(count(&c.rng_moved)).append_text(" walk_hud=").append_int(life.walk_hud.get());
    row.append_text("/")
        .append_i64(count(&c.walk_scopes))
        .append_text(" covers=")
        .append_i64(count(&c.covers))
        .append_text(" plan=")
        .append_int(STATE.plan.state.get());
    row.append_text("/")
        .append_i64(count(&c.plan_changes))
        .append_text("/")
        .append_i64(count(&c.plan_faults));
    row.append_text("/").append_i64(count(&c.plan_unreadable)).append_text("/");
    row.append_i64(count(&c.plan_kicks)).append_text(" clicks=").append_i64(count(&c.clicks));
    row.append_text(" menu_clicks=").append_i64(count(&c.menu_clicks));
    row.append_text(" foot=")
        .append_i64(c_api::foot_scopes())
        .append_text("/")
        .append_i64(c_api::foot_moved());
}

/// A part of the (out, capacity) shape written at the row's end; false when it answered 0 (cut or failed).
fn part(row: &mut Row, write: fn(&mut [u8]) -> c_int) -> bool {
    let mut answer = 0;
    row.write_part(|rest| {
        answer = write(rest);
        answer
    });
    answer != 0
}

/// The present part of the pilot row: the fields, the sound parts, the HUD zone's, the transit's, the eye's and
/// the walking camera's parts, the restore flag and the fault; 0 when any piece does not fit (pres_status).
pub fn present(row: &mut Row) -> c_int {
    let mode = camera_mode();
    present_fields(row, mode);
    if row.is_empty() || !row.fits() {
        return 0;
    }
    sound(row);
    if !row.fits() {
        return 0;
    }
    source(row);
    if !row.fits() {
        return 0;
    }
    let parts: [fn(&mut [u8]) -> c_int; 5] = [
        c_api::hud_zone_status,
        c_api::hud_rooms_status,
        c_api::transit_status,
        c_api::eye_status,
        c_api::walk_camera_status,
    ];
    for write in parts {
        if !part(row, write) {
            return 0;
        }
    }
    let detail: [u8; FAULT_DETAIL_BYTES] = STATE.fault_detail.get().map(|c| c as u8);
    row.append_text(" present_restored=").append_int(STATE.lifecycle.restored.get());
    row.append_text(if detail[0] != 0 { " present_fault=" } else { "" }).append_chars(&detail);
    row.end()
}
