//! gate.poll: the gate's counters and many modules' state as one Lua table (its keys are the probe's
//! interface), nil off the UI thread. The keys are set in C's order: the schema numbers, the origin
//! counters (read together under the registry's lock), the MD registry, the wire's inputs (C's
//! push_inputs), the gate's own counters (a copy of C's gate_stats), the dynamic ships' manifest, evidence
//! and first navigation update, the snapshot's boundary, then every module's counters, the flight and shape
//! init totals and this thread's RNG word. Every value is C's (other lanes' state through imports, made a
//! double by C as its pushnumber did). A text is cut where C's buffer ends (no count of ships reaches it).

use core::ffi::CStr;

use x4::lua::Lua;
use x4::{Row, tls};

use super::c_api;
use super::types::{ACTOR_CAPACITY, GateStats, LOCKSTEP_RNG_SCHEMA, SHAPE_RECORDS};

/// One number of the table: its key and C's value.
type Number = (&'static CStr, extern "C" fn() -> f64);

/// The largest snapshot boundary text.
const BOUNDARY_TEXT: usize = 768;
/// The largest flight init totals text.
const FLIGHT_TEXT: usize = 1024;
/// The largest shape init totals text.
const SHAPE_TEXT: usize = 4096;
/// The two docks' first actor index (C's shape_extra[i - 12]: actors 13 and 14).
const DOCK_FIRST_INDEX: u32 = 12;

/// The snapshot's bound, prepared and enrolled counts and its failures.
const SNAPSHOTS: [Number; 4] = [
    (c"snapshot_bound", c_api::snapshot_bound_c),
    (c"snapshot_prepared", c_api::snapshot_prepared_c),
    (c"snapshot_enrolled", c_api::snapshot_enrolled_count_c),
    (c"snapshot_failures", c_api::snapshot_failures_c),
];

/// The pathing pass, seeds, boot, dt, flight, shield and spline counters, in C's order.
const PATHS: [Number; 30] = [
    (c"path_joins", c_api::path_joins_c),
    (c"path_restored", c_api::path_restored_c),
    (c"rng_seeds", c_api::rng_seeds_c),
    (c"boot_phase", c_api::boot_phase_c),
    (c"path_boot_passes_menu", c_api::path_boot_passes_menu_c),
    (c"path_boot_passes_load", c_api::path_boot_passes_load_c),
    (c"dt_restored", c_api::dt_restored_c),
    (c"flight_restored", c_api::flight_restored_c),
    (c"flight_calls", c_api::flight_calls_c),
    (c"flight_failures", c_api::flight_failures_c),
    (c"flight_refreshes", c_api::flight_refreshes_c),
    (c"flight_avoidance_truncated", c_api::flight_avoidance_truncated_c),
    (c"flight_inits", c_api::flight_inits_c),
    (c"flight_ctor_calls", c_api::flight_ctor_calls_c),
    (c"flight_ctor_restored", c_api::flight_ctor_restored_c),
    (c"flight_registration_inits", c_api::flight_registration_inits_c),
    (c"shield_refresh_calls", c_api::shield_refresh_calls_c),
    (c"shield_refresh_failures", c_api::shield_refresh_failures_c),
    (c"spline_calls", c_api::spline_calls_c),
    (c"spline_failures", c_api::spline_failures_c),
    (c"spline_restored", c_api::spline_restored_c),
    (c"spline_refreshes", c_api::spline_refreshes_c),
    (c"spline_joins", c_api::spline_joins_c),
    (c"spline_waits", c_api::spline_waits_c),
    (c"spline_timeouts", c_api::spline_timeouts_c),
    (c"spline_join_all", c_api::spline_join_all_c),
    (c"spline_all_joins", c_api::spline_all_joins_c),
    (c"spline_all_waits", c_api::spline_all_waits_c),
    (c"spline_all_timeouts", c_api::spline_all_timeouts_c),
    (c"spline_all_failures", c_api::spline_all_failures_c),
];

/// Every other module's counters (AI to shapes), in C's order.
const MODULES: [Number; 119] = [
    (c"ai_restored", c_api::ai_restored_c),
    (c"ai_calls", c_api::ai_calls_c),
    (c"ai_failures", c_api::ai_failures_c),
    (c"radar_restored", c_api::radar_restored_c),
    (c"radar_calls", c_api::radar_calls_c),
    (c"radar_failures", c_api::radar_failures_c),
    (c"gravidar_restored", c_api::gravidar_restored_c),
    (c"gravidar_frames", c_api::gravidar_frames_c),
    (c"gravidar_waits", c_api::gravidar_waits_c),
    (c"gravidar_timeouts", c_api::gravidar_timeouts_c),
    (c"gravidar_calls", c_api::gravidar_calls_c),
    (c"gravidar_failures", c_api::gravidar_failures_c),
    (c"gravidar_inits", c_api::gravidar_inits_c),
    (c"interrupt_seeds", c_api::interrupt_seeds_c),
    (c"interrupt_restored", c_api::interrupt_restored_c),
    (c"interrupt_calls", c_api::interrupt_calls_c),
    (c"interrupt_failures", c_api::interrupt_failures_c),
    (c"interrupt_step_calls", c_api::interrupt_step_calls_c),
    (c"nested_action_calls", c_api::nested_action_calls_c),
    (c"npc_action_calls", c_api::npc_action_calls_c),
    (c"npc_trigger_calls", c_api::npc_trigger_calls_c),
    (c"npc_cause_calls", c_api::npc_cause_calls_c),
    (c"npc_trigger_seen", c_api::npc_trigger_seen_c),
    (c"npc_trigger_foreign_thread", c_api::npc_trigger_foreign_thread_c),
    (c"npc_trigger_unsupported", c_api::npc_trigger_unsupported_c),
    (c"npc_provenance_calls", c_api::npc_provenance_calls_c),
    (c"npc_provenance_unresolved", c_api::npc_provenance_unresolved_c),
    (c"npc_provenance_unowned", c_api::npc_provenance_unowned_c),
    (c"npc_provenance_failures", c_api::npc_provenance_failures_c),
    (c"npc_provenance_overflows", c_api::npc_provenance_overflows_c),
    (c"npc_pilot_calls", c_api::npc_pilot_calls_c),
    (c"npc_pilot_failures", c_api::npc_pilot_failures_c),
    (c"npc_pilot_overflows", c_api::npc_pilot_overflows_c),
    (c"npc_pilot_foreign", c_api::npc_pilot_foreign_c),
    (c"npc_pilot_unmapped", c_api::npc_pilot_unmapped_c),
    (c"npc_pilot_unreadable", c_api::npc_pilot_unreadable_c),
    (c"npc_pilot_retired", c_api::npc_pilot_retired_c),
    (c"npc_pilot_after_unresolved", c_api::npc_pilot_after_unresolved_c),
    (c"npc_exec_calls", c_api::npc_exec_calls_c),
    (c"npc_exec_restored", c_api::npc_exec_restored_c),
    (c"npc_speak_calls", c_api::npc_speak_calls_c),
    (c"npc_speak_restored", c_api::npc_speak_restored_c),
    (c"npc_speak_seen", c_api::npc_speak_seen_c),
    (c"npc_speak_foreign_thread", c_api::npc_speak_foreign_thread_c),
    (c"npc_speak_unowned", c_api::npc_speak_unowned_c),
    (c"npc_enqueue_calls", c_api::npc_enqueue_calls_c),
    (c"npc_enqueue_restored", c_api::npc_enqueue_restored_c),
    (c"npc_finish_calls", c_api::npc_finish_calls_c),
    (c"npc_finish_restored", c_api::npc_finish_restored_c),
    (c"npc_finish_seen", c_api::npc_finish_seen_c),
    (c"npc_finish_foreign_thread", c_api::npc_finish_foreign_thread_c),
    (c"npc_finish_unowned", c_api::npc_finish_unowned_c),
    (c"npc_ready_calls", c_api::npc_ready_calls_c),
    (c"npc_ready_seen", c_api::npc_ready_seen_c),
    (c"npc_ready_foreign", c_api::npc_ready_foreign_c),
    (c"npc_ready_foreign_thread", c_api::npc_ready_foreign_thread_c),
    (c"npc_ready_restored", c_api::npc_ready_restored_c),
    (c"npc_deadline_calls", c_api::npc_deadline_calls_c),
    (c"npc_deadline_seen", c_api::npc_deadline_seen_c),
    (c"npc_deadline_foreign", c_api::npc_deadline_foreign_c),
    (c"npc_deadline_foreign_thread", c_api::npc_deadline_foreign_thread_c),
    (c"npc_deadline_restored", c_api::npc_deadline_restored_c),
    (c"nested_action_restored", c_api::nested_action_restored_c),
    (c"world_identity_calls", c_api::world_identity_calls_c),
    (c"world_hash_scans", c_api::world_hash_scans_c),
    (c"world_hash_failures", c_api::world_hash_failures_c),
    (c"world_identity_count", c_api::world_identity_count_c),
    (c"world_identity_rev_builds", c_api::world_identity_rev_builds_c),
    (c"world_identity_rev_build_us", c_api::world_identity_rev_build_us_c),
    (c"world_identity_rev_hits", c_api::world_identity_rev_hits_c),
    (c"world_identity_rev_walks", c_api::world_identity_rev_walks_c),
    (c"world_identity_late", c_api::world_identity_late_c),
    (c"world_identity_failures", c_api::world_identity_failures_c),
    (c"world_identity_restored", c_api::world_identity_restored_c),
    (c"interrupt_step_restored", c_api::interrupt_step_restored_c),
    (c"shape_lifetime_calls", c_api::shape_lifetime_calls_c),
    (c"agent_restored", c_api::agent_restored_c),
    (c"agent_calls", c_api::agent_calls_c),
    (c"agent_failures", c_api::agent_failures_c),
    (c"ship_restored", c_api::ship_restored_c),
    (c"ship_calls", c_api::ship_calls_c),
    (c"ship_failures", c_api::ship_failures_c),
    (c"params_calls", c_api::params_calls_c),
    (c"weapon_restored", c_api::weapon_restored_c),
    (c"weapon_calls", c_api::weapon_calls_c),
    (c"weapon_failures", c_api::weapon_failures_c),
    (c"weapon_registered", c_api::weapon_registered_c),
    (c"params_restored", c_api::params_restored_c),
    (c"params_trace_calls", c_api::params_trace_calls_c),
    (c"params_trace_failures", c_api::params_trace_failures_c),
    (c"nav_restored", c_api::nav_restored_c),
    (c"nav_calls", c_api::nav_calls_c),
    (c"nav_failures", c_api::nav_failures_c),
    (c"nav_inits", c_api::nav_inits_c),
    (c"velocity_restored", c_api::velocity_restored_c),
    (c"velocity_calls", c_api::velocity_calls_c),
    (c"velocity_failures", c_api::velocity_failures_c),
    (c"attention_restored", c_api::attention_restored_c),
    (c"attention_calls", c_api::attention_calls_c),
    (c"attention_failures", c_api::attention_failures_c),
    (c"attention_inits", c_api::attention_inits_c),
    (c"death_restored", c_api::death_restored_c),
    (c"death_calls", c_api::death_calls_c),
    (c"death_failures", c_api::death_failures_c),
    (c"breakup_installed", c_api::breakup_installed_c),
    (c"breakup_keyed", c_api::breakup_keyed_c),
    (c"breakup_other", c_api::breakup_other_c),
    (c"breakup_lost", c_api::breakup_lost_c),
    (c"bullet_restored", c_api::bullet_restored_c),
    (c"bullet_calls", c_api::bullet_calls_c),
    (c"bullet_created", c_api::bullet_created_c),
    (c"bullet_failures", c_api::bullet_failures_c),
    (c"bullet_unknown", c_api::bullet_unknown_c),
    (c"bullet_outside", c_api::bullet_outside_c),
    (c"bullet_unsupported", c_api::bullet_unsupported_c),
    (c"shape_restored", c_api::shape_restored_c),
    (c"shape_calls", c_api::shape_calls_c),
    (c"shape_failures", c_api::shape_failures_c),
    (c"shape_inits", c_api::shape_inits_c),
];

/// The docks' shape registrations.
const SHAPES: [Number; 3] = [
    (c"shape_dock_registered", c_api::shape_dock_registered_c),
    (c"shape_extra_registered", c_api::shape_extra_registered_c),
    (c"shape_extra_replaced", c_api::shape_extra_replaced_c),
];

/// The shape refreshes forced (after the docks' calls).
const SHAPES_LAST: [Number; 1] = [(c"shape_forced_refreshes", c_api::shape_forced_refreshes_c)];

/// One number under its key.
fn number(lua: &mut Lua, key: &CStr, value: f64) {
    lua.push_number(value);
    lua.set_field(-2, key);
}

/// Every number of a table, in its order.
fn numbers(lua: &mut Lua, table: &[Number]) {
    for (key, value) in table {
        number(lua, key, value());
    }
}

/// A text under its key: what C's buffer `out` held (`length` counts past a cut, as snprintf's).
fn text(lua: &mut Lua, key: &CStr, out: &[u8], length: usize) {
    lua.push_text(&out[..length.min(out.len() - 1)]);
    lua.set_field(-2, key);
}

/// The first gate counters: steps issued and completed, waits, the report tick, the game and real clocks.
fn stats_first(lua: &mut Lua, s: &GateStats) {
    number(lua, c"issued", s.issued as f64);
    number(lua, c"completed", s.completed as f64);
    number(lua, c"waits", s.waits as f64);
    number(lua, c"report_tick", s.report_tick as f64);
    number(lua, c"game", s.game);
    number(lua, c"real", s.real);
}

/// The last gate counters: the wait's game delta, the largest dt error, active, reason, restored, slot.
fn stats_last(lua: &mut Lua, s: &GateStats) {
    number(lua, c"wait_game_delta", s.wait_game_delta);
    number(lua, c"max_dt_error", s.max_dt_error);
    number(lua, c"active", f64::from(s.active));
    number(lua, c"reason", f64::from(s.reason));
    number(lua, c"restored", f64::from(s.restored));
    number(lua, c"slot", f64::from(s.slot));
}

/// The 12 views as digits (C's join_views_text), or "-" when every view is 0.
fn views_text(views: [u8; 12], out: &mut [u8; 12]) -> &[u8] {
    for (digit, view) in out.iter_mut().zip(views) {
        *digit = b'0' + view % 10;
    }
    if views.iter().any(|&v| v != 0) { &out[..] } else { &b"-"[..] }
}

/// snapshot_boundary: the last stage and attempt, the bank phases, both views and the refused check.
fn snapshot_boundary(lua: &mut Lua) {
    let fixture: [u8; 12] = core::array::from_fn(|i| c_api::fixture_view_c(i as u32));
    let bound: [u8; 12] = core::array::from_fn(|i| c_api::bound_view_c(i as u32));
    let (mut fixture_digits, mut bound_digits) = ([0u8; 12], [0u8; 12]);
    let mut out = [0u8; BOUNDARY_TEXT];
    let n = {
        let mut row = Row::begin(&mut out);
        row.append_text("stage=").append_ctext(c_api::snapshot_stage_c());
        row.append_text(" actor=").append_uint(c_api::snapshot_attempt_actor_c());
        row.append_text(" tick=").append_u64(c_api::snapshot_attempt_tick_c());
        row.append_text(" ui=").append_uint(c_api::snapshot_attempt_ui_c());
        row.append_text(" main=").append_uint(c_api::snapshot_attempt_main_c());
        row.append_text(" view=").append_uint(c_api::snapshot_attempt_view_c());
        row.append_text(" time=").append_hex64(c_api::snapshot_attempt_time_c());
        row.append_text(" model=").append_hex(c_api::snapshot_attempt_model_c());
        row.append_text(" bind_banks=").append_uint(c_api::bound_banks_read_c());
        row.append_char(b'/').append_uint(c_api::bound_banks_write_c());
        row.append_text(" prepare_banks=").append_uint(c_api::prepared_banks_read_c());
        row.append_char(b'/').append_uint(c_api::prepared_banks_write_c());
        row.append_text(" views=").append_chars(views_text(fixture, &mut fixture_digits));
        row.append_char(b'/').append_chars(views_text(bound, &mut bound_digits));
        row.append_char(b' ').append_ctext(c_api::snapshot_check_c());
        row.len()
    };
    text(lua, c"snapshot_boundary", &out, n);
}

/// flight_init_totals: every ship actor's flight init generation (actor/generation).
fn flight_init_totals(lua: &mut Lua) {
    let Some(first) = (0..ACTOR_CAPACITY).find(|&i| c_api::actor_is_ship_c(i + 1) != 0) else {
        lua.push_text(b"");
        lua.set_field(-2, c"flight_init_totals");
        return;
    };
    let mut out = [0u8; FLIGHT_TEXT];
    let n = {
        let mut row = Row::begin(&mut out);
        for i in first..ACTOR_CAPACITY {
            if c_api::actor_is_ship_c(i + 1) != 0 {
                let separator = if !row.is_empty() { "," } else { "" };
                row.append_text(separator).append_uint(i + 1);
                row.append_char(b'/').append_u64(c_api::flight_generation_c(i));
            }
        }
        row.len()
    };
    text(lua, c"flight_init_totals", &out, n);
}

/// shape_init_totals (actor/record/init total: a ship's two records, a dock's used ones); the docks' extra
/// records' calls and all their records' calls.
fn shape_init_totals(lua: &mut Lua) -> (u64, u64) {
    let docking = c_api::shape_docking_c() != 0;
    let mut enrolled = [0u8; ACTOR_CAPACITY as usize];
    let mut any = false;
    for (idx, slot) in enrolled.iter_mut().enumerate() {
        let i = idx as u32;
        let dock = c_api::actor_is_dock_c(i + 1) != 0;
        if c_api::actor_is_ship_c(i + 1) != 0 || (docking && dock) {
            *slot = if dock { 2 } else { 1 };
            any = true;
        }
    }
    if !any {
        lua.push_text(b"");
        lua.set_field(-2, c"shape_init_totals");
        return (0, 0);
    }
    let (mut extra_calls, mut dock_calls) = (0u64, 0u64);
    let mut out = [0u8; SHAPE_TEXT];
    let n = {
        let mut row = Row::begin(&mut out);
        for (idx, &kind) in enrolled.iter().enumerate() {
            if kind == 0 {
                continue;
            }
            let i = idx as u32;
            let dock = kind == 2;
            for j in 0..(if dock { SHAPE_RECORDS } else { 2 }) {
                if j >= 2 && c_api::shape_extra_record_c(i - DOCK_FIRST_INDEX, j - 2) == 0 {
                    continue;
                }
                let separator = if !row.is_empty() { "," } else { "" };
                row.append_text(separator).append_uint(i + 1).append_char(b'/').append_uint(j);
                row.append_char(b'/').append_u64(c_api::shape_init_total_c(i, j));
                let calls = c_api::shape_total_calls_c(i, j);
                if j >= 2 {
                    extra_calls = extra_calls.wrapping_add(calls);
                }
                if dock {
                    dock_calls = dock_calls.wrapping_add(calls);
                }
            }
        }
        row.len()
    };
    text(lua, c"shape_init_totals", &out, n);
    (extra_calls, dock_calls)
}

/// rng: this thread's X4 random word in hex (observation only; left out when the thread has no X4 block).
fn thread_rng(lua: &mut Lua) {
    if let Some(rng) = tls::random_word() {
        let mut out = [0u8; 17];
        let n = {
            let mut row = Row::begin(&mut out);
            row.append_hex64(rng);
            row.len()
        };
        text(lua, c"rng", &out, n);
    }
}

/// The breakup RNG counters needed on active step ticks (logged every 500 steps).
const BREAKUP_STEP: [Number; 4] = [
    (c"breakup_installed", c_api::breakup_installed_c),
    (c"breakup_keyed", c_api::breakup_keyed_c),
    (c"breakup_other", c_api::breakup_other_c),
    (c"breakup_lost", c_api::breakup_lost_c),
];

/// gate.poll([mode]): the counters and many modules' state as one table; nil off the UI thread.
/// Passing `'step'` while `s.active != 0` returns only the ~23 live-step fields needed per tick
/// (skipping ~150 stop-only module counters and 6 KB of formatted snapshot/flight/shape strings);
/// on stop (`s.active == 0`) or with no argument, returns the full table unchanged.
pub fn poll(lua: &mut Lua) -> i32 {
    let mut s = GateStats::default();
    if c_api::poll_c(&mut s) == 0 {
        lua.push_nil();
        return 1;
    }
    let fast_step =
        s.active != 0 && !lua.state().is_null() && lua.text(1) == Some(b"step".as_slice());
    if fast_step {
        lua.new_table(0, 32);
        c_api::push_inputs_c(lua.state());
        stats_first(lua, &s);
        stats_last(lua, &s);
        number(lua, c"boot_phase", c_api::boot_phase_c());
        number(lua, c"rng_schema", f64::from(LOCKSTEP_RNG_SCHEMA));
        numbers(lua, &BREAKUP_STEP);
        thread_rng(lua);
        return 1;
    }
    lua.new_table(0, 256);
    c_api::push_inputs_c(lua.state());
    stats_first(lua, &s);
    numbers(lua, &SNAPSHOTS);
    snapshot_boundary(lua);
    stats_last(lua, &s);
    numbers(lua, &PATHS);
    flight_init_totals(lua);
    number(lua, c"rng_schema", f64::from(LOCKSTEP_RNG_SCHEMA));
    numbers(lua, &MODULES);
    let (extra_calls, dock_calls) = shape_init_totals(lua);
    numbers(lua, &SHAPES);
    number(lua, c"shape_extra_calls", extra_calls as f64);
    number(lua, c"shape_dock_calls", dock_calls as f64);
    numbers(lua, &SHAPES_LAST);
    thread_rng(lua);
    1
}
