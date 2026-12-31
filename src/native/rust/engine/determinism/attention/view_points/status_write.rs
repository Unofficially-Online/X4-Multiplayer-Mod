//! The VIEW_POINTS status row (gate.view_points_status, the probe's row). Tools parse it by its keys: the text is
//! byte for byte the C module's. This step's fields are 0 when no evaluation ran in it.
use x4::{Ordering, Row};

use super::c_api;
use super::changes_log;
use super::state::STATE;
use super::types::*;

/// Bytes of the ids text: 8 IDs of up to 16 hex digits with commas.
const IDS_BYTES: usize = POINTS_MAX * 18 + 2;
/// Bytes of the levels text: 11 counts with slashes.
const LEVELS_BYTES: usize = LEVELS * 21 + 1;
/// Bytes of the callers text.
const CALLERS_BYTES: usize = 640;

/// A mode's name in the row.
fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::PLAYERS => "players",
        Mode::OBSERVE => "observe",
        _ => "off",
    }
}

/// A filter mode's name in the row.
fn filter_name(mode: FilterMode) -> &'static str {
    match mode {
        FilterMode::BLOCK => "block",
        FilterMode::OBSERVE => "observe",
        _ => "off",
    }
}

/// Where the latched set came from, in the row.
fn source_name(source: LatchSource) -> &'static str {
    match source {
        LatchSource::SLOTS => "slots",
        LatchSource::PLAYER => "player",
        LatchSource::SHIP => "ship",
        _ => "none",
    }
}

/// The latched points' runtime IDs as "id,id,.." in hex.
fn ids_write(out: &mut [u8; IDS_BYTES]) {
    out[0] = b'-';
    let count = (STATE.count.get() as usize).min(POINTS_MAX);
    if count == 0 {
        return;
    }
    let mut row = Row::begin(out);
    for index in 0..count {
        if index != 0 {
            row.append_text(",");
        }
        row.append_hex_u64(STATE.ids.at(index));
    }
    row.finish();
}

/// This step's results per level 1..11 as "n/n/..".
fn levels_write(out: &mut [u8; LEVELS_BYTES], fresh: bool) {
    let mut row = Row::begin(out);
    for level in 1..LEVELS {
        if level > 1 {
            row.append_text("/");
        }
        row.append_u64(if fresh { STATE.counts.frame_levels.at(level) } else { 0 });
    }
    row.finish();
}

/// view_points_status: mode, the latched set, this step's and the session's counts, the filters, the sources.
pub fn status_write(row: &mut Row<'_>) {
    let fresh = STATE.tick.get() == x4::gate::tick();
    let this_step = |value: u64| if fresh { value } else { 0 };
    let mut ids = [0u8; IDS_BYTES];
    ids_write(&mut ids);
    let mut levels = [0u8; LEVELS_BYTES];
    levels_write(&mut levels, fresh);
    let mut callers = [0u8; CALLERS_BYTES];
    changes_log::callers_text_write(&mut callers);
    let counts = &STATE.counts;
    let filters = &STATE.filter_counts;
    let trigger = |index: usize| filters.trigger_counts.at(index);
    let scope = |scope: UiScope| filters.ui_counts.at(scope.value() as usize);

    row.text("mode", mode_name(STATE.mode.get()));
    row.int("armed", STATE.active.load(Ordering::Relaxed));
    row.int("installed", STATE.installed.raw());
    row.u64("frame", if STATE.tick.get() == u64::MAX { 0 } else { STATE.tick.get() });
    row.text("source", source_name(STATE.before.source.get()));
    row.uint("viewpoints", STATE.count.get());
    if STATE.count.get() != 0 {
        row.chars("ids", &ids);
    } else {
        row.text("ids", "-");
    }
    row.u64("calls", this_step(counts.frame_calls.get()));
    row.u64("evaluations", this_step(counts.frame_evaluations.get()));
    row.chars("levels", &levels);
    row.u64("differ", this_step(counts.frame_differ.get()));
    row.u64("total_calls", counts.calls.get());
    row.u64("total_evaluations", counts.evaluations.get());
    row.u64("total_differ", counts.differ.get());
    row.u64("first_differ", counts.first_differ.get());
    row.u64("refreshes", counts.refreshes.get());
    row.u64("latches", counts.latches.get());
    row.u64("unreadable", counts.unreadable.get());
    row.i64("foreign", STATE.arming.foreign.load(Ordering::Relaxed));
    row.int("restored", STATE.arming.restored.raw());
    row.ctext("stage", STATE.arming.stage.get());
    row.i64("failures", STATE.failures.load(Ordering::Relaxed));
    row.text("triggers", filter_name(STATE.trigger_mode.get()));
    row.append_text(":").append_u64(trigger(0));
    for index in 1..attention_camera_triggers() {
        row.append_text("/").append_u64(trigger(index));
    }
    row.u64("blocked", STATE.trigger_blocked.get());
    row.text("source_mode", if STATE.source.mode.get() == SourceMode::SHIP { "ship" } else { "player" });
    row.u64("ship_misses", STATE.source.ship_misses.get());
    row.key("cutscene").append_u64(trigger(attention_camera_triggers()));
    for index in attention_camera_triggers() + 1..TRIGGERS {
        row.append_text("/").append_u64(trigger(index));
    }
    if STATE.rows_armed.is_set() {
        row.chars("callers", &callers);
    } else {
        row.text("callers", "-");
    }
    row.u64("callers_other", STATE.rows.caller_other.get());
    row.text("ui", filter_name(STATE.ui_mode.get()));
    row.append_text(":").append_u64(scope(UiScope::PRESENT));
    for each in [UiScope::VIEW, UiScope::DISPATCH, UiScope::RENDER, UiScope::SLOT6, UiScope::CAMERA] {
        row.append_text("/").append_u64(scope(each));
    }
    row.u64("ui_blocked", filters.ui_blocked.get());
    row.u64("ui_local", filters.ui_local.get());
    row.hex("mask", STATE.source.slot_mask.get());
    row.u64("masked", STATE.source.masked.get());
    row.u64("sector_moves", STATE.refresh.sector_moves.get());
    row.uint("phantoms", STATE.phantom_ships.count.get())
        .append_text("/")
        .append_uint(STATE.phantoms.players.get());
    row.u64("moves", STATE.phantoms.moves.get());
    row.u64("gone", STATE.phantoms.gone.get());
    row.u64("point_floor", STATE.point_floors.get());
    row.int("connect", i32::from(STATE.connect_call.installed()));
    row.append_text("/").append_i64(STATE.sites.connect_raises.load(Ordering::Relaxed));
    row.append_text("/").append_i64(STATE.sites.connect_calls.load(Ordering::Relaxed));
    row.uint("suits", STATE.before.suits.get());
    row.int("present", c_api::view_present());
    row.hex("nobody", STATE.source.nobody_mask.get()).append_text("/").append_u64(STATE.source.nobody.get());
    if row.end() > 0 {
        location_write(row);
        if x4::perf_hooks::satt_mode() != 0 {
            let mark = row.mark();
            row.u64("satt_would_split", super::viewpoints_latch::satt_would_split());
            let [deep, deepest] = crate::determinism::creation::runtime_ids::frames_read::deep();
            row.u64("satt_deep", deep).append_text("/").append_u64(deepest);
            row.keep_whole_or_clear(mark, 0);
        }
        super::kept_end::status_write(row);
        super::neighbours::status_write(row);
    }
}

/// Append the teleport diagnostics as a unit, preserving the base row on short buffers.
fn location_write(row: &mut Row<'_>) {
    let slot = c_api::local_slot();
    let mut zone_id = 0;
    let mut level = -1;
    let mut inside = 0;
    if slot != 0
        && let Some(zone) = super::chains_refresh::zone_find(c_api::slot_parent(slot))
    {
        zone_id = zone.runtime_id().unwrap_or(0);
        level = zone.attention().unwrap_or(-1);
        for index in 0..(STATE.count.get() as usize).min(POINTS_MAX) {
            let point = STATE.points.at(index);
            if point.and_then(x4::Component::runtime_id) == Some(STATE.ids.at(index))
                && super::chains_refresh::zone_find(point) == Some(zone)
            {
                inside += 1;
            }
        }
    }
    let mark = row.mark();
    row.uint("follow", STATE.before.followed.get())
        .append_text("/")
        .append_u64(STATE.before.follow_latches.get());
    row.uint("here", slot).append_text(":").append_hex_u64(zone_id);
    row.append_text(":").append_int(level).append_text(":").append_uint(inside);
    row.keep_whole_or_clear(mark, 0);
}

/// The trigger table's camera handlers come first; the rest are cutscene shots.
fn attention_camera_triggers() -> usize {
    x4::data::attention::CAMERA_TRIGGERS as usize
}
