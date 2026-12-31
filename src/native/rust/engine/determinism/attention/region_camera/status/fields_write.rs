//! The frame, calls, shape and probe counters in the mandatory part of the row.
use core::sync::atomic::Ordering::Relaxed;

use x4::data::camera;
use x4::{Address, Row};

use super::super::c_api::{self, probe_calls, stub_calls};
use super::super::slots_locate::{manager_camera, manager2_camera};
use super::super::standin_answers_get::{CONTEXT_CALL, two_sectors};
use super::super::state::{PARTS, STATE};
use super::super::types::{
    HWROW_CALL, SHAPE_INTERVAL_CALL, SHAPE_UPDATE_CALL, SOUND_CALL, XS_DISTANCE_CALL, XS_EXTERNAL_CALL,
    XS_PLAYER_CALL, XS_TARGET_CALL,
};
use super::super::world_watch::standin;

/// The frame before the first update is reported as zero.
pub fn frame(row: &mut Row<'_>) {
    row.u64("frame", if c_api::frame_tick() == u64::MAX { 0 } else { c_api::frame_tick() });
    row.hex_u64("viewpoint", c_api::viewpoint_id());
    row.hex64("key", c_api::viewpoint_key());
    row.u64("updates", c_api::updates());
    row.u64("native_frames", c_api::native_frames());
    row.int("restored", c_api::restored());
    row.ctext("stage", c_api::stage());
    row.i64("failures", c_api::failures());
}

/// Append a further unsigned count in a slash-separated sequence.
fn next(row: &mut Row<'_>, count: u64) {
    row.append_text("/").append_u64(count);
}

/// The first six stubs, installation, effects, scene stubs and camera picks.
pub fn calls(row: &mut Row<'_>, attempts: u32, culls: u32) {
    row.key("stub_calls").append_u64(stub_calls(0));
    for index in 1..=5 {
        next(row, stub_calls(index));
    }
    row.u64("install_tick", c_api::install_tick());
    row.u64("install_waits", c_api::install_waits());
    row.key("join_install").append_u64(PARTS.join_installs.get());
    next(row, PARTS.join_not_parked.get());
    next(row, PARTS.join_busy.get());
    row.key("effects").append_uint(attempts).append_text("/").append_uint(culls);
    row.u64("effect_rows", STATE.effect_rows.load(Relaxed) as u64);
    row.hex64("key2", STATE.second_key.get());
    let mut scenes = 0u64;
    for scene in 6..=10 {
        scenes = scenes.wrapping_add(stub_calls(scene));
    }
    row.u64("scene_calls", scenes);
    row.u64("context_calls", stub_calls(CONTEXT_CALL));
    row.u64("context_skipped", c_api::context_skipped());
    row.text("policy", if c_api::policy() != 0 { "sector" } else { "off" });
    row.key("picks").append_u64(c_api::picks());
    next(row, c_api::picks_two());
    row.key("highway_others").append_u64(c_api::others_set());
    next(row, c_api::others_asked());
    row.i64("pick_rows", c_api::pick_rows());
}

/// The shape update and interval, mining decisions, crystal probes and external-view requests.
pub fn shape(row: &mut Row<'_>) {
    row.key("shape_refresh").append_u64(stub_calls(SHAPE_UPDATE_CALL));
    next(row, stub_calls(SHAPE_INTERVAL_CALL));
    row.u64("aligned", STATE.shape_aligned.load(Relaxed) as u64);
    row.u64("unmapped", STATE.shape_unmapped.load(Relaxed) as u64);
    row.u64("near", STATE.shape_near.load(Relaxed) as u64);
    row.u64("far", STATE.shape_far.load(Relaxed) as u64);
    row.u64("shape_native", STATE.shape_native.load(Relaxed) as u64);
    row.key("mining").append_u64(STATE.mining_calls.load(Relaxed) as u64);
    next(row, STATE.mining_near_count.load(Relaxed) as u64);
    next(row, STATE.mining_foreign.load(Relaxed) as u64);
    row.key("crystal").append_u64(probe_calls(0, 0));
    next(row, probe_calls(0, 1));
    next(row, probe_calls(0, 2));
    row.append_text(",far:").append_u64(STATE.probe_crystal_far.load(Relaxed) as u64);
    row.key("xs").append_u64(stub_calls(XS_EXTERNAL_CALL));
    next(row, stub_calls(XS_DISTANCE_CALL));
    next(row, STATE.xs_near.load(Relaxed) as u64);
    next(row, STATE.xs_far.load(Relaxed) as u64);
    row.key("xs_target").append_u64(stub_calls(XS_TARGET_CALL));
    next(row, STATE.xs_targets.load(Relaxed) as u64);
    row.key("xs_player").append_u64(stub_calls(XS_PLAYER_CALL));
    next(row, stub_calls(XS_PLAYER_CALL + 1));
    next(row, STATE.xs_players.load(Relaxed) as u64);
    row.key("repair_box").append_u64(STATE.repair_boxes.load(Relaxed) as u64);
    next(row, STATE.repair_apart.load(Relaxed) as u64);
    row.append_text(",x4:").append_hex64(STATE.repair_x4.load(Relaxed) as u64);
    row.append_text(",ours:").append_hex64(STATE.repair_ours.load(Relaxed) as u64);
    row.key("script_place");
    for (i, (asked, apart)) in STATE.place_asked.iter().zip(&STATE.place_apart).enumerate() {
        row.append_text(if i != 0 { "," } else { "" }).append_u64(asked.load(Relaxed) as u64);
        next(row, apart.load(Relaxed) as u64);
    }
    row.append_text(",x4:").append_hex64(STATE.place_x4.load(Relaxed) as u64);
    row.append_text(",ours:").append_hex64(STATE.place_ours.load(Relaxed) as u64);
    row.append_text(",none:").append_u64(STATE.place_none.load(Relaxed) as u64);
    row.append_text(",helper:").append_u64(STATE.place_helper.load(Relaxed) as u64);
    row.append_text(if PARTS.place_on.get() != 0 { ",on" } else { ",off" });
    row.key("trade_place").append_u64(STATE.trade_bays.load(Relaxed) as u64);
    next(row, STATE.trade_apart.load(Relaxed) as u64);
    row.append_text(",x4:").append_hex64(STATE.trade_x4.load(Relaxed) as u64);
    row.append_text(",rest:").append_hex64(STATE.trade_rest.load(Relaxed) as u64);
}

/// The two booster probes contribute one combined count per thread class.
fn booster(class: u32) -> u64 {
    probe_calls(10, class).wrapping_add(probe_calls(11, class))
}

/// The walk totals were sampled before any output. Booster and zone counts are read here.
pub fn probes(row: &mut Row<'_>, walk: [u64; 3]) {
    row.key("probe").append_text("walk:").append_u64(walk[0]);
    next(row, walk[1]);
    next(row, walk[2]);
    row.append_text(",booster:").append_u64(booster(0));
    next(row, booster(1));
    next(row, booster(2));
    row.append_text(",zone921:").append_u64(probe_calls(12, 0));
    next(row, probe_calls(12, 1));
    next(row, probe_calls(12, 2));
}

/// Active stand-in count: 2 + extra when in two sectors or when policy has 2+ distinct stand-ins in one sector.
fn standins() -> u32 {
    if two_sectors() {
        return 2u32.wrapping_add(STATE.more.load(Relaxed) as u32);
    }
    if c_api::page().is_null() {
        return 0;
    }
    let cam0 = Address::new(manager_camera().load_plain::<usize>());
    if cam0.is_null() {
        return 0;
    }
    if c_api::policy() != 0 {
        let cam1 = standin(manager2_camera());
        if !cam1.is_null() && !c_api::vp2_sector().is_null() {
            let vp0 = cam0.offset(camera::ANCHOR).load_plain::<usize>();
            let vp1 = cam1.offset(camera::ANCHOR).load_plain::<usize>();
            let more = STATE.more.load(Relaxed);
            if more > 0 || (vp0 != 0 && vp1 != 0 && vp0 != vp1) {
                return 2u32.wrapping_add(more as u32);
            }
        }
    }
    1
}

/// Highway movement, sound and the coverage of the current stand-ins.
pub fn highways(row: &mut Row<'_>) {
    row.key("highway_rows").append_u64(stub_calls(HWROW_CALL));
    next(row, stub_calls(HWROW_CALL + 1));
    next(row, stub_calls(HWROW_CALL + 2));
    row.append_text(",rows:").append_i64(STATE.hw_rows.load(Relaxed));
    row.key("highway_speed").append_u64(STATE.hw_speed_keyed.load(Relaxed) as u64);
    next(row, STATE.hw_speed_unmapped.load(Relaxed) as u64);
    row.key("sound").append_u64(stub_calls(SOUND_CALL));
    next(row, stub_calls(SOUND_CALL + 1));
    row.key("standins").append_uint(standins()).append_text("/").append_uint(STATE.standins_max.get());
    row.key("uncovered").append_u64(c_api::uncovered_ticks());
    row.append_text("/").append_uint(c_api::uncovered());
    row.u64("shape_unkeyed", STATE.shape_unkeyed.load(Relaxed) as u64);
}
