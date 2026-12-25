//! Optional sections of the status row. Each is reached only after its own capacity check.
use core::sync::atomic::Ordering::Relaxed;

use x4::Row;

use super::super::c_api;
use super::super::state::{PARTS, STATE};
use super::super::types::{EFFECT_CAMERA_CALL, EFFECT_DISTANCE, RSIM_POSITION_CALL, STANDINS, group};

/// Effect camera policy, the early sound install and the active and original distances.
pub fn effects(row: &mut Row<'_>) {
    let mut early = [0; 24];
    early[0] = b'-';
    if PARTS.early_tick.get() != u64::MAX {
        Row::begin(&mut early).append_u64(PARTS.early_tick.get());
    }
    let held = PARTS.effect_held.get() != 0;
    let original = if held { PARTS.effect_own.get() } else { c_api::own_distance() };
    row.key("effect_policy").append_u64(c_api::stub_calls(EFFECT_CAMERA_CALL));
    row.append_text("/").append_u64(STATE.effect_policy_own.load(Relaxed) as u64);
    row.append_text("/").append_u64(STATE.effect_policy_standin.load(Relaxed) as u64);
    row.append_text("/").append_u64(STATE.effect_policy_near.load(Relaxed) as u64);
    row.append_text("/").append_u64(STATE.effect_policy_first.load(Relaxed) as u64);
    row.append_text("/").append_u64(STATE.effect_policy_gone.load(Relaxed) as u64);
    row.chars("sound_early", &early).append_text("/").append_u64(PARTS.early_waits.get());
    row.key("effect_distance");
    let fixed = held || c_api::installed_groups() & (1 << group::EFFECTS) != 0;
    row.append_fixed(f64::from(if fixed { EFFECT_DISTANCE } else { original }), 2);
    row.append_text("/").append_fixed(f64::from(original), 2);
}

/// Region simulation and effect views, truncated to the original 128-byte temporary.
fn region(out: &mut [u8]) {
    let mut row = Row::begin(out);
    if c_api::armed_groups() & (1 << group::REGION) == 0 {
        row.append_text("off");
        return;
    }
    row.append_text(if STATE.rsim.get() != 0 { "sim" } else { "view" });
    row.append_text(",calls:").append_u64(c_api::stub_calls(RSIM_POSITION_CALL));
    row.append_text(",parents:").append_u64(STATE.rsim_parents.load(Relaxed) as u64);
    row.append_text(",moved:").append_u64(STATE.rsim_moved.load(Relaxed) as u64);
    row.append_text(",max:").format_f64(c"%.1f", f64::from(STATE.rsim_max.get()));
    row.append_text(",effects:").append_u64(STATE.rsim_effects.load(Relaxed) as u64);
    row.append_text(",zones:").append_u64(STATE.rsim_zones.load(Relaxed) as u64);
    row.append_text("/").append_u64(STATE.rsim_zone_calls.load(Relaxed) as u64);
    row.append_text(",effect_views:").append_int(STATE.effect_views.get());
    row.append_text("/").append_u64(STATE.ev_calls.load(Relaxed) as u64);
    row.append_text("/").append_u64(STATE.ev_moved.load(Relaxed) as u64);
}

/// Counts from the last field fill and the highway and off-thread calls.
fn views(out: &mut [u8]) {
    let mut row = Row::begin(out);
    if STATE.fill_views.get() == 0 {
        row.append_text("off");
        return;
    }
    row.append_text("points:").append_uint(STATE.fill_points.get());
    row.append_text(",keeps:").append_u64(STATE.fv_keeps.load(Relaxed) as u64);
    row.append_text(",highway:").append_u64(STATE.fv_highways.load(Relaxed) as u64);
    row.append_text(",foreign:").append_u64(STATE.fv_foreign.load(Relaxed) as u64);
}

/// Count owners after the first view and extend the store text only after complete preceding sections.
fn stores(out: &mut [u8]) {
    let mut row = Row::begin(out);
    if STATE.field_stores.get() == 0 {
        row.append_text("off");
        return;
    }
    let held = (1..STANDINS).filter(|&i| !STATE.fs_owner.at(i).is_null()).count();
    row.append_text("stores:").append_uint(held as u32);
    row.append_text("/").append_u64(STATE.fs_made.load(Relaxed) as u64);
    row.append_text(",passes:").append_u64(STATE.fs_passes.load(Relaxed) as u64);
    row.append_text(",skips:").append_u64(STATE.fs_skips.load(Relaxed) as u64);
    row.append_text(",returns:").append_u64(STATE.fs_returns.load(Relaxed) as u64);
    row.append_text(",unloads:").append_u64(STATE.fs_unloads.load(Relaxed) as u64);
    row.append_text(",failed:").append_u64(STATE.fs_failed.load(Relaxed) as u64);
    row.append_text(",relisted:").append_u64(STATE.fs_relisted.load(Relaxed) as u64);
    if STATE.fs_reader.get() != 0 && row.end() > 0 {
        row.append_text(",reader:").append_u64(STATE.fs_reader_passes.load(Relaxed) as u64);
        row.append_text("/").append_u64(STATE.fs_reader_yields.load(Relaxed) as u64);
    }
    if STATE.fs_abandoned.load(Relaxed) != 0 && row.end() > 0 {
        row.append_text(",abandoned:").append_u64(STATE.fs_abandoned.load(Relaxed) as u64);
    }
}

/// Publish the three bounded subrows, followed by the world teardown counts.
pub fn simulation(row: &mut Row<'_>) {
    let mut sim = [0; 128];
    let mut field_views = [0; 96];
    let mut field_stores = [0; 200];
    region(&mut sim);
    views(&mut field_views);
    stores(&mut field_stores);
    row.chars("region_sim", &sim);
    row.chars("field_views", &field_views);
    row.chars("field_stores", &field_stores);
    row.key("gone").append_i64(STATE.gone_offs.load(Relaxed));
    row.append_text("/").append_i64(STATE.gone_asks.load(Relaxed));
}
