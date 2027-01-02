#include "diagnostics/tests/test_wide_snprintf.h" /* the test program's snprintf: vsnprintf, or every integer at its widest (diagnostics/tests/test_status_row.h) */
#define snprintf test_wide_snprintf
#include "core/gate.c"
#ifdef X4_RUST_BRIDGE
/* the Rust modules' constants and struct layouts against C's (tools/dev/rust_shell.py) */
#include "x4/rust_checks.h"
#endif
#ifdef NDEBUG
#undef NDEBUG
#endif
#include <assert.h>
#include "core/tests/test_go_on.h" /* a failed check is printed and the program goes on: one run names them all */
#include "core/net/tests/test_udp_ready.h"
#include "x4/tests/test_unwind.h"
#include "diagnostics/tests/test_status_row.h"
#include "diagnostics/tests/test_status_builder.h"
#include "diagnostics/tests/test_status_dump.h" /* off unless X4LAN_STATUS_DUMP: the rows to a file */
#include "players/on_foot/tests/test_pilot_foot_agent.h"
#include "diagnostics/tests/test_mem_count.h"
#include "x4/tests/test_code_protect.h"
#include "determinism/scripts/tests/test_world_wait.h"
#include "determinism/scripts/tests/test_ai_wait_rng.h"
#include "determinism/scripts/npc/tests/test_npc_deadline.h"
#include "determinism/navigation/tests/test_path_determinism.h"
#include "determinism/navigation/tests/test_travel_determinism.h"
#include "determinism/threads/tests/test_area_jobs.h"
#include "determinism/navigation/tests/test_travel_snapshot.h"
#include "determinism/navigation/tests/test_path_perf.h"
#include "determinism/scripts/radar/tests/test_gravidar_round_robin.h"
#include "determinism/scripts/tests/test_event_order.h"
#include "determinism/scripts/radar/tests/test_gravidar_watch.h"
#include "determinism/scripts/npc/tests/test_speech_time.h"
#include "presentation/render/tests/test_render_rng.h"
#include "core/net/tests/test_relay_host.h"
#include "core/tests/test_digest.h"
#include "core/tests/test_pins.h"
#include "core/tests/test_check_split.h"
#include "core/tests/test_owned_turns.h"
#include "core/tests/test_verify.h"
#include "core/tests/test_sites.h"
#include "core/tests/test_gate_answers.h"
#include "core/tests/test_gate_owned.h"
#include "core/tests/test_gate_actor.h"
#include "core/tests/test_gate_poll.h"
#include "core/tests/test_gate_step.h"
#include "core/tests/test_gate_release.h"
#include "core/tests/test_gate_finish.h"
#include "core/tests/test_split_hold.h" /* a consistency stop held out of sync */
#include "core/tests/test_gate_tick.h"
#include "core/tests/test_gate_start.h"
#ifdef X4MP_TEST_LUAOPEN
#include "core/tests/test_gate_luaopen.h"
#endif
#include "core/tests/test_sample.h"
#include "session/tests/test_world_reader.h"
#include "determinism/physics/tests/test_bullet_cadence.h"
#include "determinism/scripts/npc/tests/test_speak_timer.h"
#include "presentation/ui/tests/test_speech_clock.h"
#include "determinism/attention/tests/test_cutscene_ready.h"
#include "x4/tests/physics/test_shield_settle.h"
#include "determinism/physics/tests/test_shield_canonical.h"
#include "determinism/navigation/tests/test_nav_cadence.h"
#include "determinism/navigation/tests/test_nav_player.h"
#include "presentation/ui/tests/test_ship_sound.h"
#include "determinism/random/tests/test_move_rng.h"
#include "presentation/ui/replay/tests/test_ui_holds.h"
#include "determinism/attention/tests/test_view_events.h"
#include "presentation/ui/tests/test_map_specs.h"
#include "presentation/ui/tests/test_local_audio.h"
#include "players/slots/tests/test_pilot_collect.h"
#include "players/camera/tests/test_fpc_base.h"
#include "presentation/render/tests/test_head_own.h"
#include "players/on_foot/tests/test_foot_figure.h"
#include "players/on_foot/tests/test_pilot_foot_transport.h"
#include "players/tests/test_player_timer.h"
#include "determinism/scripts/tests/test_hazard_check.h"
#include "determinism/random/tests/test_warp_rng.h"
#include "determinism/physics/tests/test_island_order.h"
#include "determinism/flight/tests/test_solver_init.h"
#include "determinism/navigation/tests/test_tempzone_order.h"
#include "determinism/scripts/radar/tests/test_gravidar_posts.h"
#include "determinism/scripts/radar/tests/test_gravidar_wide.h"
#include "determinism/attention/view_points/tests/test_view_points.h"
#include "diagnostics/census/tests/test_sample_profile.h"
#include "diagnostics/census/tests/test_attention_census.h"
#include "presentation/ui/replay/tests/test_ui_keys.h"
#include "determinism/physics/tests/test_mass_traffic.h"
#include "players/tests/test_player_gone.h"
#include "session/tests/test_leave.h"
#include "diagnostics/watches/tests/test_step_watch.h"
#include "determinism/scripts/radar/tests/test_gravidar_digest.h"
#include "determinism/attention/tests/test_attention_all.h"
#include "determinism/attention/tests/test_view_scenes.h"
#include "determinism/attention/tests/test_region_camera.h"
#include "determinism/attention/tests/test_field_scan.h"
#include "determinism/attention/tests/test_quiet_cells.h"
#include "determinism/attention/tests/test_mining_near.h"
#include "determinism/physics/tests/test_weapon_fire.h"
#include "determinism/scripts/tests/test_engine_event.h"
#include "determinism/random/tests/test_engine_rng.h"
#include "determinism/float/tests/test_portable_math.h"
#include "x4/tests/test_speech_language.h"
#include "players/camera/tests/test_talk_look.h"
#include "determinism/navigation/tests/test_path_parallel.h"
#include "determinism/navigation/tests/test_path_stamp.h"
#include "determinism/scripts/radar/tests/test_gravidar_overlap.h"
#include "determinism/scripts/radar/tests/test_gravidar_players.h"
#include "determinism/scripts/radar/tests/test_gravidar_still_working.h"
#include "determinism/scripts/radar/tests/test_gravidar_shadow.h" /* after the image mapper (determinism/float/tests/test_portable_math.h) */
#include "determinism/float/tests/test_exact_reciprocal.h"
#include "determinism/float/tests/test_area_range.h"
#include "determinism/float/tests/test_fp_env.h"
#include "core/tests/test_tick.h"
#include "determinism/navigation/tests/test_path_budget.h"
#include "core/tests/test_scope_flags.h"
#include "determinism/threads/tests/test_traffic_signal.h"
#include "determinism/physics/tests/test_physics_calls.h"
#include "diagnostics/tests/test_damage_ring.h"
#include "diagnostics/tests/test_desync_rings.h"
#include "determinism/scripts/radar/tests/test_radar_walk.h"
#include "presentation/render/tests/test_texture_find.h"
#include "determinism/threads/tests/test_worker_layout.h"
#include "determinism/physics/tests/test_contact_orient.h"
#include "determinism/float/tests/test_decimal.h"
#include "diagnostics/tests/test_motion_digest.h"
#include "players/input/tests/test_pilot_inputs.h"
#include "players/input/tests/test_pilot_native.h"
#include "players/input/tests/test_pilot_aim.h"
#include "presentation/render/tests/test_pilot_aim_present.h"
#include "presentation/ui/tests/test_speech_local.h"
#include "x4/tests/test_builds.h"
#include "players/slots/tests/test_player_sound.h"
#include "players/input/tests/test_pilot_stock.h"
#include "players/input/tests/test_item_keys.h"
#include "presentation/ui/tests/test_input_feedback.h"
#include "players/slots/tests/test_pilot_slots.h"
#include "players/slots/tests/test_pilot_room_attention.h"
#include "players/camera/tests/test_pilot_eye.h"
#include "players/camera/tests/test_pilot_walk_camera.h"
#include "players/camera/tests/test_pilot_hud_zone.h"
#include "players/camera/tests/test_pilot_hud_rooms.h"
#include "players/slots/tests/test_pilot_transit.h"
#include "determinism/navigation/tests/test_highway_players.h"
#include "determinism/flight/tests/test_dock_store.h"
#include "players/slots/tests/test_pilot_travel.h"
#include "determinism/attention/tests/test_ship_bodies.h"
#include "determinism/navigation/tests/test_gate_sweep.h"
#include "players/slots/tests/test_turret_assist.h"
#include "determinism/random/tests/test_turret_boot.h"
#include "presentation/ui/tests/test_hud_weapons.h"
#include "players/slots/tests/test_pilot_bomb.h"
#include "players/slots/tests/test_cover_slots.h"
#include "presentation/ui/replay/tests/test_ui_replay.h"
#include "presentation/ui/replay/tests/test_ui_guard.h"
#include "presentation/ui/menus/tests/test_ui_build.h"
#include "presentation/ui/menus/tests/test_ui_bulk.h"
#include "players/missions/tests/test_ui_missions.h"
#include "presentation/ui/menus/tests/test_ui_trade.h"
#include "players/factions/tests/test_ui_faction.h"
#include "presentation/ui/menus/tests/test_ui_construct.h"
#include "players/on_foot/tests/test_pilot_foot.h"
#include "players/on_foot/tests/test_pilot_foot_slots.h"
#include "players/slots/tests/test_pilot_join.h"
#include "session/join/tests/test_join_passes.h"
#include "session/join/tests/test_join_pctl.h"
#include "players/slots/tests/test_pilot_death_foot.h"
#include "players/input/tests/test_pilot_slot_made.h"
#include "players/input/tests/test_pilot_predict.h"
#include "presentation/render/tests/test_own_predict.h"
#include "players/input/tests/test_pilot_early.h"
#include "players/input/tests/test_input_times.h"
#include "players/input/tests/test_pilot_fresh.h"
#include "determinism/flight/tests/test_own_solver.h"
#include "presentation/render/tests/test_render_ahead.h"
#include "presentation/render/tests/test_own_throttle.h"
#include "determinism/physics/tests/test_hit_claims.h"
#include "determinism/physics/tests/test_hit_native.h"
#include "players/slots/tests/test_pilot_fire.h"
#include "players/slots/tests/test_pilot_attack.h"
#include "players/slots/tests/test_virtual_players.h"
#include "session/join/tests/test_load_hold.h"
#include "x4/tests/navigation/test_dock_line.h"
#include "session/join/tests/test_join.h"
#include "determinism/scripts/npc/tests/test_speak_order.h"
#include "session/join/tests/test_deflate.h"
#include "session/own_snap/tests/test_own_snap_scope.h"
#ifdef X4_RUST_BRIDGE
#include "session/own_snap/tests/test_own_snap_parts.h"
#endif
#include "x4/save_lanes/test_line.h"
#include "session/tests/test_periodic_save.h"
#include "players/factions/tests/test_research_owner.h"
#include "session/tests/test_world_nav_hash.h"
static uint64_t test_rng;
static unsigned test_calls, test_cheap, test_action_throw, test_action_stop;
static void test_action_native_maybe_throw(void) {
    if (!test_action_throw) {
        return;
    }
    if (test_action_stop) {
        stats.active = 0;
    }
    RaiseException(0xe04d5044, 0, 0, NULL);
}
static void *test_flight_self;
static unsigned test_random_calls;
static void *test_radar_context, *test_radar_source;
static void test_radar_original(void *context, void *source, unsigned flags) {
    assert(context == test_radar_context && source == test_radar_source && flags == 1234);
    ++test_calls;
}
static HANDLE test_gravidar_thread;
static DWORD WINAPI test_gravidar_publish(LPVOID worker) {
    unsigned char *w = worker;
    Sleep(20);
    test_gov_ready(w, 1);
    return 0;
}
/* A pass that ends 1.2 s after its publish: a busy save's first pass after the load. */
static DWORD WINAPI test_gravidar_publish_late(LPVOID worker) {
    unsigned char *w = worker;
    Sleep(1200);
    test_gov_ready(w, 1);
    return 0;
}
static void test_gravidar_original(void *worker, unsigned char reset) {
    assert(!reset && gravidar_in_frame);
    ++test_calls;
    unsigned char *w = worker;
    test_gov_ready(w, 0);
    test_gravidar_thread = CreateThread(NULL, 0, test_gravidar_publish, w, 0, NULL);
    assert(test_gravidar_thread);
}
/* native_gate_spline_join_all: the status the native update sees when it runs. */
static unsigned char *test_spline_all_request;
static volatile uint32_t test_spline_all_seen;
static unsigned test_spline_all_calls;
static void test_spline_all_original(void *self, void *slot, float dt, double time, unsigned char cheap,
                                     unsigned char player) {
    (void)self;
    (void)slot;
    (void)dt;
    (void)time;
    (void)cheap;
    (void)player;
    EnterCriticalSection((CRITICAL_SECTION *)(X4P(0x3d74938)));
    test_spline_all_seen = *(uint32_t *)(test_spline_all_request + 0xa8);
    LeaveCriticalSection((CRITICAL_SECTION *)(X4P(0x3d74938)));
    ++test_spline_all_calls;
}
static DWORD WINAPI test_spline_publish(LPVOID request) {
    Sleep(20);
    EnterCriticalSection((CRITICAL_SECTION *)(X4P(0x3d74938)));
    *(uint32_t *)((unsigned char *)request + 0xac) = 0x01000001;
    *(uint32_t *)((unsigned char *)request + 0xa8) = 1;
    LeaveCriticalSection((CRITICAL_SECTION *)(X4P(0x3d74938)));
    return 0;
}
static float test_flight_random(uint64_t *state, float limit) {
    uint32_t bits;
    memcpy(&bits, &limit, 4);
    assert(bits == (test_random_calls % 2 ? 0x40490fdbu : 0x40c90fdbu));
    ++test_random_calls;
    *state = *state * 6364136223846793005ULL + 1442695040888963407ULL;
    return (float)(*state & 65535) / 65536.0f * limit;
}
#ifndef X4_RUST_BRIDGE
/* A constructor that draws twice. */
static void *test_flight_make(void *self, void *agent) {
    (void)agent;
    test_flight_word = lockstep_mix(lockstep_mix(test_flight_word));
    return self;
}
#endif
static void test_flight_original(void *self, void *slot, float dt, double time, unsigned char cheap,
                                 unsigned char player) {
    assert(self == test_flight_self && dt == 1.0f / 60.0f && time == 7.0 && player == 0);
    ++test_calls;
    test_cheap = cheap;
    test_rng = test_rng * 6364136223846793005ULL + 1442695040888963407ULL;
    *(uint64_t *)slot = test_rng;
}
static void test_ai_original(void *output) {
    ++test_calls;
    test_rng = test_rng * 6364136223846793005ULL + 1442695040888963407ULL;
    *(uint64_t *)output = test_rng;
}
static void test_gravidar_unit_original(void *unit, void *queue, void *result) {
    assert(queue == &test_calls && result == &test_rng);
    test_ai_original(unit);
}
static uintptr_t test_interrupt_original(void *exec, void *program, uint64_t begin, uint64_t end,
                                         unsigned char mode) {
    assert(exec && program == &test_calls && begin == 11 && end == 22 && mode == 1);
    ++test_calls;
    test_rng += 123;
    return 0x1234567812345678ULL;
}
static void test_interrupt_step_original(void *exec) {
    ++test_calls;
    test_action_native_maybe_throw();
    ++*(uint64_t *)((unsigned char *)exec + 0x18);
    test_rng += 7;
    *(uint16_t *)((unsigned char *)exec + 0x30) = 1;
}
static void *test_nested_child;
static void test_nested_original(void *node, void *exec, void *frame) {
    assert(frame == (unsigned char *)exec + 0x38);
    ++test_calls;
    test_action_native_maybe_throw();
    test_rng += 11;
    if (test_nested_child) {
        void *child = test_nested_child;
        test_nested_child = NULL;
        assert(nested_current && nested_current->depth == 1);
        nested_action_observe(test_nested_original, node, child, (unsigned char *)child + 0x38, &test_rng);
        assert(nested_current && nested_current->depth == 1);
    }
    *(uint64_t *)((unsigned char *)exec + 0x18) = 2;
}
/* A frame the observer refuses to vouch for still reaches the native action. */
static void test_nested_any_frame(void *node, void *exec, void *frame) {
    (void)node;
    (void)exec;
    (void)frame;
    ++test_calls;
}
static void test_npc_string(unsigned char *address, const char *value) {
    size_t length = strlen(value);
    assert(length < 16);
    memset(address, 0, 32);
    memcpy(address, value, length);
    *(uint64_t *)(address + 16) = length;
    *(uint64_t *)(address + 24) = 15;
}
static uint64_t test_npc_draw;
static int test_npc_recurse;
static void test_npc_exec_original(void *exec) {
    ++test_calls;
    assert(exec);
    test_npc_draw = test_rng;
    test_rng += 11;
}
static void test_npc_exec_recursive(void *exec) {
    ++test_calls;
    assert(npc_exec_current && npc_exec_current->depth == 1);
    test_rng += 7;
    if (test_npc_recurse) {
        test_npc_recurse = 0;
        npc_exec_observe(test_npc_exec_original, exec, &test_rng);
    }
    assert(npc_exec_current && npc_exec_current->depth == 1);
    test_rng += 9;
}
#include "determinism/scripts/npc/tests/test_npc_trigger.h"
#include "determinism/scripts/npc/tests/test_npc_provenance.h"
#include "determinism/scripts/npc/tests/test_npc_pilot.h"
#include "determinism/scripts/npc/tests/test_npc_early.h"
#include "determinism/scripts/tests/test_interrupt_origin.h"
/* An NPC_UseCases cue's name: its static cue's path from the cue's own fields (determinism/scripts/md/cue_name.h). */
static void test_npc_names(void) {
    unsigned char exec[0x50] = {0}, cue[0x180] = {0}, definition[0x180] = {0}, module[0x100] = {0},
                  manager[0x180] = {0};
    char name[256];
    *(uint32_t *)(exec + 0x38) = 0x5d;
    *(void **)(exec + 0x40) = cue + 0xb0;
    *(void **)(cue + 0x160) = definition;
    *(void **)definition = X4P(CUE_PATH_VT);
    *(void **)(definition + 0x160) = definition;
    *(void **)(definition + 0x150) = module;
    test_npc_string(module + 0x18, "NPC_UseCases");
    test_npc_string(definition + 0xc8, "UseCase");
    cue_path_refusals = 0;
    assert(npc_cue_name(exec, name) == 1 && !strcmp(name, "NPC_UseCases.UseCase"));
    unsigned char action[40] = {0};
    uintptr_t entries[] = {(uintptr_t)action};
    uintptr_t program[] = {(uintptr_t)entries, (uintptr_t)(entries + 1)};
    *(void **)action = X4P(0x1000);
    *(void **)(exec + 0x10) = program;
    test_calls = 0;
    test_rng = 999;
    npc_exec_observe(test_npc_exec_original, exec, &test_rng);
    uint64_t selected = test_npc_draw;
    assert(test_calls == 1 && test_rng == 999 && npc_exec_calls == 1 && npc_exec_count == 1 &&
           !interrupt_failures);
    assert(npc_exec_samples[0].before == 999 && npc_exec_samples[0].scoped == selected &&
           npc_exec_samples[0].after == selected + 11 && npc_exec_samples[0].restored == 999 &&
           npc_exec_samples[0].call == 1);
    memset(npc_exec_keys, 0, sizeof(npc_exec_keys));
    test_rng = 123;
    npc_exec_observe(test_npc_exec_original, exec, &test_rng);
    assert(test_rng == 123 && test_npc_draw == selected); /* Caller RNG and addresses are not seed inputs. */
    test_npc_recurse = 1;
    test_calls = 0;
    npc_exec_observe(test_npc_exec_recursive, exec, &test_rng);
    assert(test_calls == 2 && test_rng == 123 && !npc_exec_current && npc_exec_samples[2].call == 2 &&
           npc_exec_samples[3].call == 3);
    assert(npc_exec_samples[3].parent == npc_exec_samples[2].ordinal && npc_exec_samples[3].depth == 2 &&
           npc_exec_samples[2].after == npc_exec_samples[2].scoped + 16);
    npc_exec_count = NPC_EXEC_LIMIT;
    npc_exec_observe(test_npc_exec_original, exec, &test_rng);
    assert(test_calls == 3 && interrupt_failures == 1 && npc_exec_calls == 4);
    npc_exec_count = 0;
    npc_exec_calls = 0;
    interrupt_failures = 0;
    memset(npc_exec_keys, 0, sizeof(npc_exec_keys));
    test_npc_trigger_legacy_only(exec);
    test_npc_trigger_identity(exec, action);
    test_npc_provenance(exec, cue, action);
    /* Below a root: the path, each name encoded. */
    memset(npc_names, 0, sizeof(npc_names));
    test_npc_string(definition + 0xc8, "child name");
    *(void **)manager = X4P(CUE_PATH_VT);
    *(void **)(manager + 0x160) = manager;
    *(void **)(manager + 0x150) = module;
    test_npc_string(manager + 0xc8, "UseCaseManager");
    *(void **)(definition + 0x158) = manager;
    assert(npc_cue_name(exec, name) == 1 && !strcmp(name, "NPC_UseCases.UseCaseManager.child%20name") &&
           !cue_path_refusals);
    /* A nameless root is refused, counted and unnamed: not a known different module. */
    memset(npc_names, 0, sizeof(npc_names));
    test_npc_string(manager + 0xc8, "");
    strcpy(name, "unreadable");
    assert(npc_cue_name(exec, name) == 0 && !strcmp(name, "unreadable") && cue_path_refusals == 1 &&
           !strncmp(cue_path_refusal, "check=static_root,", 18));
    *(void **)(manager + 0x158) = definition;
    assert(npc_cue_name(exec, name) == 0 &&
           cue_path_refusals == 2); /* A parent cycle ends at the level limit. */
    cue_path_refusals = 0;
    snprintf(cue_path_refusal, sizeof(cue_path_refusal), "-");
    test_npc_string(module + 0x18, "Other");
    assert(npc_cue_name(exec, name) == 2);
    *(uint64_t *)(module + 0x28) = 96;
    assert(npc_cue_name(exec, name) == 0);
    *(uint32_t *)(exec + 0x38) = 0x66;
    assert(npc_cue_name(exec, name) == 2);
    memset(npc_names, 0, sizeof(npc_names));
}
static void test_npc_speak_original(void *self) {
    ++test_calls;
    test_rng += 11;
    unsigned char *s = self;
    *(uint32_t *)(s + 0x10) = 5;
    *(uint32_t *)(s + 0x28) = 123;
    *(uint32_t *)(s + 0x2c) = 456;
    *(double *)(s + 0x18) = 1.5;
    *(double *)(s + 0x20) = 2.0;
}
static unsigned test_enqueue_calls, test_enqueue_immediate, test_enqueue_nested, test_enqueue_accept = 1;
static unsigned test_finish_calls;
static void test_npc_finish_original(void *self, unsigned char interrupted) {
    assert(self && interrupted == 1);
    ++test_finish_calls;
    test_rng += 13;
}
static unsigned char test_npc_enqueue_original(void *self, void *vector, int priority,
                                               unsigned char interrupt, void *recipient, void *source,
                                               unsigned flags, void *text) {
    assert(vector && priority == -7 && interrupt == 1 && !recipient && !source && flags == 6 &&
           text == &test_calls);
    ++test_enqueue_calls;
    test_rng += 3;
    if (test_enqueue_nested) {
        test_enqueue_nested = 0;
        unsigned saved_accept = test_enqueue_accept;
        test_enqueue_accept = 1;
        assert(npc_enqueue_observe(test_npc_enqueue_original, self, vector, priority, interrupt, recipient,
                                   source, flags, text, &test_rng));
        test_enqueue_accept = saved_accept;
    }
    if (test_enqueue_immediate) {
        npc_speak_observe(test_npc_speak_original, self, &test_rng, 1234);
    }
    return (unsigned char)test_enqueue_accept;
}
static void test_npc_speech(void) {
    unsigned char speaker[0xa0] = {0};
    *(uint64_t *)(speaker + 8) = 123;
    unsigned char line[0x30] = {0};
    *(uint32_t *)line = 123;
    *(uint32_t *)(line + 4) = 456;
    uintptr_t vector[3] = {(uintptr_t)line, (uintptr_t)line + sizeof(line), (uintptr_t)line + sizeof(line)};
    npc_action_sample action = {0};
    action.state.ordinal = 9;
    action.state.action = 0xbf1e80;
    npc_current = npc_speech_owner = &action;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities && world_identity_record(123, 456));
    test_calls = 0;
    test_rng = 100;
    test_enqueue_immediate = 1;
    assert(npc_enqueue_observe(test_npc_enqueue_original, speaker, vector, -7, 1, NULL, NULL, 6, &test_calls,
                               &test_rng) == 1);
    assert(test_enqueue_calls == 1 && test_calls == 1 && test_rng == 114 && npc_speak_count == 1 &&
           npc_speak_calls == 1 && !interrupt_failures);
    assert(npc_enqueue_count == 1 && npc_enqueues[0].lines[0][0] == 123 &&
           npc_enqueues[0].lines[0][1] == 456 && npc_enqueues[0].result == 1);
    assert(npc_speaks[0].saved == 456 && npc_speaks[0].action == 9 && npc_speaks[0].b.page == 123 &&
           npc_speaks[0].b.line == 456 && npc_speaks[0].a.state == 0 && npc_speaks[0].b.state == 5 &&
           npc_speaks[0].enqueue == 1 && npc_speaks[0].origin == 9);
    assert(npc_speaker_find(speaker, 123, 0)->active_valid &&
           npc_speaker_find(speaker, 123, 0)->active_page == 123);
    npc_current = NULL;
    npc_speak_observe(test_npc_speak_original, speaker, &test_rng, 1234);
    assert(test_calls == 2 && npc_speak_count == 2 && !npc_speaks[1].action && npc_speaks[1].enqueue == 1);
    npc_current = &action;
    test_enqueue_immediate = 0;
    test_enqueue_accept = 0;
    assert(!npc_enqueue_observe(test_npc_enqueue_original, speaker, vector, -7, 1, NULL, NULL, 6, &test_calls,
                                &test_rng));
    assert(test_enqueue_calls == 2 &&
           npc_speaker_find(speaker, 123, 0)->enqueue == 1); /* Refusal preserves prior owner. */
    test_enqueue_nested = 1;
    assert(!npc_enqueue_observe(test_npc_enqueue_original, speaker, vector, -7, 1, NULL, NULL, 6, &test_calls,
                                &test_rng));
    assert(test_enqueue_calls == 4 && npc_speaker_find(speaker, 123, 0)->enqueue ==
                                              4); /* Outer refusal cannot erase newer nested acceptance. */
    unsigned char audio[0x80] = {0};
    audio[0x78] = 1;
    *(void **)(X4P(0x6cf15b8)) = audio;
    *(double *)(X4P(0x6b60e48)) = 3.0;
    npc_finish_observe(test_npc_finish_original, speaker, 1, &test_rng, 0x563f7b);
    assert(test_finish_calls == 1 && npc_finish_count == 1 && !interrupt_failures &&
           npc_finishes[0].audio == 1 && npc_finishes[0].enqueue == 1 && npc_finishes[0].origin == 9 &&
           npc_finishes[0].saved == 456 && npc_finishes[0].state.line == 456);
    assert(npc_finishes[0].after ==
           npc_finishes[0].before + 13); /* Pending request4 cannot relabel active request1. */
    npc_current = NULL;
    *(uint64_t *)(speaker + 8) = 987;
    npc_speak_observe(test_npc_speak_original, speaker, &test_rng, 1234);
    assert(test_calls == 3 && npc_speak_count == 2); /* Reused pointer is not the registered speaker. */
    npc_current = &action;
    test_enqueue_accept = 1;
    assert(npc_enqueue_observe(test_npc_enqueue_original, speaker, vector, -7, 1, NULL, NULL, 6, &test_calls,
                               &test_rng));
    assert(test_enqueue_calls == 5 && npc_enqueue_count == 5 && interrupt_failures == 1 &&
           !npc_enqueues[4].saved);
    npc_speak_observe(test_npc_speak_original, speaker, &test_rng, 1234);
    assert(test_calls == 4 && npc_speak_count == 3 && interrupt_failures == 2 && !npc_speaks[2].saved);
    assert(npc_speak_seen == 4 && npc_speak_unowned == 1 && !npc_speak_foreign_thread);
    /* A foreign accepted request must not inherit the last NPC ownership;
     * rejection must preserve it, even when the same SpeakData is reused. */
    *(uint64_t *)(speaker + 8) = 123;
    test_enqueue_immediate = 1;
    interrupt_failures = 0;
    assert(npc_enqueue_observe(test_npc_enqueue_original, speaker, vector, -7, 1, NULL, NULL, 6, &test_calls,
                               &test_rng));
    npc_speaker *registered = npc_speaker_find(speaker, 123, 0);
    uint64_t owned_request = registered->enqueue;
    npc_current = &action;
    npc_speech_owner = NULL;
    test_enqueue_immediate = 0;
    test_enqueue_accept = 0;
    assert(!npc_enqueue_observe(test_npc_enqueue_original, speaker, vector, -7, 1, NULL, NULL, 6, &test_calls,
                                &test_rng));
    assert(registered->enqueue == owned_request && registered->active_enqueue == owned_request);
    test_enqueue_accept = 1;
    test_enqueue_immediate = 1;
    assert(npc_enqueue_observe(test_npc_enqueue_original, speaker, vector, -7, 1, NULL, NULL, 6, &test_calls,
                               &test_rng));
    assert(!registered->enqueue && !registered->active_enqueue && !registered->active_valid &&
           !interrupt_failures);
    unsigned finished = npc_finish_count;
    npc_finish_observe(test_npc_finish_original, speaker, 1, &test_rng, 0x563f7b);
    assert(npc_finish_count == finished && npc_finish_unowned == 1);
    npc_current = npc_speech_owner = NULL;
    npc_speak_count = 0;
    npc_speak_calls = 0;
    interrupt_failures = 0;
    memset(npc_speakers, 0, sizeof(npc_speakers));
    npc_enqueue_count = 0;
    npc_enqueue_calls = 0;
    npc_speak_seen = npc_speak_unowned = npc_speak_foreign_thread = 0;
    npc_request_serial = 0;
    npc_finish_count = 0;
    npc_finish_calls = 0;
    npc_finish_seen = npc_finish_unowned = npc_finish_foreign_thread = 0;
    *(void **)(X4P(0x6cf15b8)) = NULL;
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = NULL;
    world_identity_count = 0;
    npc_exec_original_word = 123;
    npc_exec_patched_word = 456;
    *(uint64_t *)(X4P(NPC_EXEC_ENTRY)) = 123;
    assert(npc_exec_swap(123, 456));
    npc_exec_installed = 1;
    *(uint64_t *)(X4P(NPC_EXEC_ENTRY)) = 789;
    assert(!npc_exec_restore() && npc_exec_installed);
    *(uint64_t *)(X4P(NPC_EXEC_ENTRY)) = 456;
    assert(npc_exec_restore() && !npc_exec_installed);
    npc_speak_original_word = 123;
    npc_speak_patched_word = 456;
    *(uint64_t *)(X4P(NPC_SPEAK_ENTRY)) = 123;
    assert(npc_speak_swap(123, 456));
    npc_speak_installed = 1;
    *(uint64_t *)(X4P(NPC_SPEAK_ENTRY)) = 789;
    assert(!npc_speak_restore() && npc_speak_installed);
    *(uint64_t *)(X4P(NPC_SPEAK_ENTRY)) = 456;
    assert(npc_speak_restore() && !npc_speak_installed);
    npc_enqueue_original_word = 123;
    npc_enqueue_patched_word = 456;
    *(uint64_t *)(X4P(NPC_ENQUEUE_ENTRY)) = 123;
    assert(npc_enqueue_swap(123, 456));
    npc_enqueue_installed = 1;
    *(uint64_t *)(X4P(NPC_ENQUEUE_ENTRY)) = 789;
    assert(!npc_enqueue_restore() && npc_enqueue_installed);
    *(uint64_t *)(X4P(NPC_ENQUEUE_ENTRY)) = 456;
    assert(npc_enqueue_restore() && !npc_enqueue_installed);
    npc_finish_original_word = 123;
    npc_finish_patched_word = 456;
    *(uint64_t *)(X4P(NPC_FINISH_ENTRY)) = 123;
    assert(npc_finish_swap(123, 456));
    npc_finish_installed = 1;
    *(uint64_t *)(X4P(NPC_FINISH_ENTRY)) = 789;
    assert(!npc_finish_restore() && npc_finish_installed);
    *(uint64_t *)(X4P(NPC_FINISH_ENTRY)) = 456;
    assert(npc_finish_restore() && !npc_finish_installed);
}
static void test_interrupt_event_original(void *context) {
    ++test_calls;
    test_rng += 234;
    *(uint32_t *)((unsigned char *)context + 0x188) |= 4;
}
static void test_dock_shape_identity(void) {
    unsigned char anchors[2][0x78] = {{0}}, modules[2][0x78] = {{0}}, middle[0x78] = {0};
    for (unsigned i = 0; i < 2; i++) {
        *(uint64_t *)(anchors[i] + 8) = 100 + i;
        *(uint64_t *)(modules[i] + 8) = 200 + i;
        *(void **)modules[i] = X4P(0x2adbdc0);
        *(void **)(modules[i] + 0x70) = anchors[i];
    }
    assert(!shape_bind_dock(0, anchors[0], modules[0]));
    assert(!shape_bind_dock(1, anchors[1], modules[0]));
    *(void **)modules[0] = X4P(123);
    assert(!shape_bind_dock(1, anchors[0], modules[0]));
    *(void **)modules[0] = X4P(0x2adbdc0);
    *(void **)(modules[0] + 0x70) = middle;
    *(void **)(middle + 0x70) = anchors[0];
    assert(shape_bind_dock(1, anchors[0], modules[0]) && shape_dock_registered == 1);
    assert(shape_bind_dock(1, anchors[0], modules[0]) && shape_dock_registered == 1);
    assert(!shape_bind_dock(2, anchors[0], modules[0]));
    *(uint64_t *)(modules[0] + 8) = 300;
    assert(!shape_bind_dock(1, anchors[0], modules[0]));
    *(uint64_t *)(modules[0] + 8) = 200;
    assert(shape_bind_dock(2, anchors[1], modules[1]) && shape_dock_registered == 2);
    memset(shape_dock_objects, 0, sizeof(shape_dock_objects));
    memset(shape_dock_anchors, 0, sizeof(shape_dock_anchors));
    memset(shape_dock_ids, 0, sizeof(shape_dock_ids));
    memset(shape_dock_anchor_ids, 0, sizeof(shape_dock_anchor_ids));
    shape_dock_registered = 0;
}
static void test_dock_extra_shape_identity(void) {
    unsigned char object[0x78] = {0}, record[0x28] = {0}, other[0x28] = {0}, xbody[0x10] = {0};
    unsigned char scene[0x28] = {0}, system[0x1c0] = {0}, iface[0x10] = {0}, manager[0x18] = {0},
                  body[0x80] = {0};
    void *bodies[1] = {body};
    unsigned which = 0;
    shape_dock_objects[0] = object;
    shape_dock_ids[0] = 77;
    *(uint64_t *)(object + 8) = 77;
    *(void **)record = object;
    *(void **)(record + 0x10) = xbody;
    *(uint32_t *)(xbody + 8) = 0x800000u;
    *(void **)(record + 0x18) = scene;
    *(void **)(X4P(0x38f0748)) = scene;
    *(void **)(scene + 0x20) = system;
    *(void **)(system + 0x1b8) = iface;
    *(void **)(iface + 8) = manager;
    *(uint64_t *)manager = 1;
    *(void **)(manager + 0x10) = bodies;
    *(void **)(body + 0x50) = record;
    *(uint32_t *)(body + 0x70) = 0x800000u;
    *(uint16_t *)(body + 0x74) = 1;
    assert(shape_extra_role(0, record, &which) && which == 3 && shape_extra_registered == 1);
    assert(shape_extra_role(0, record, &which) && shape_extra_registered == 1);
    memcpy(other, record, sizeof(record));
    *(void **)(body + 0x50) = other;
    assert(!shape_extra_role(0, other, &which)); /* Ambiguous same scene/layer. */
    *(void **)(body + 0x50) = record;
    /* Reused record, new BodyID generation in the registered body's slot: that
     * body is provably gone, so the role is re-registered (same role and seed). */
    *(uint32_t *)(xbody + 8) = 0x1000000u;
    *(uint32_t *)(body + 0x70) = 0x1000000u;
    assert(shape_extra_role(0, record, &which) && which == 3 && shape_extra_registered == 1 &&
           shape_extra_replaced == 1);
    assert(shape_extra[0][1].record == record && shape_extra[0][1].body_id == 0x1000000u &&
           shape_extra[0][1].replaced == 1);
    assert(shape_extra_role(0, record, &which) && shape_extra_replaced == 1); /* Stable afterwards. */
    *(uint32_t *)(xbody + 8) = 0x800000u;
    *(uint32_t *)(body + 0x70) = 0x800000u;
    assert(shape_extra_role(0, record, &which) && shape_extra_replaced == 2); /* 0x1000000 is gone again. */
    *(uint64_t *)(object + 8) = 78;
    assert(!shape_extra_role(0, record, &which));
    *(uint64_t *)(object + 8) = 77;
    *(uint16_t *)(body + 0x74) = 5;
    assert(!shape_extra_role(0, record, &which));
    *(uint16_t *)(body + 0x74) = 1;
    *(uint64_t *)manager = 0;
    assert(!shape_extra_role(0, record, &which));
    *(uint64_t *)manager = 1;
    *(void **)(X4P(0x38f0748)) = NULL;
    assert(!shape_extra_role(0, record, &which));
    *(void **)(X4P(0x38f0748)) = scene;
    /* A second body in slot 1 under another record (the attention round trip:
     * old body freed, new body elsewhere). */
    unsigned char xother[0x10] = {0}, second[0x80] = {0};
    void *two[2] = {body, second};
    *(void **)(manager + 0x10) = two;
    *(uint64_t *)manager = 2;
    memcpy(other, record, sizeof(record));
    *(void **)(other + 0x10) = xother;
    *(uint32_t *)(xother + 8) = 0x800001u;
    *(void **)(second + 0x50) = other;
    *(uint32_t *)(second + 0x70) = 0x800001u;
    *(uint16_t *)(second + 0x74) = 1;
    assert(shape_extra[0][1].record == record && shape_extra[0][1].body_id == 0x800000u);
    assert(!shape_extra_role(0, other, &which) &&
           shape_extra[0][1].record == record); /* True duplicate: slot 0 still live. */
    two[0] = (void *)((uintptr_t)body | 1); /* Slot 0 freed (Jolt free-list encoding). */
    assert(shape_extra_role(0, other, &which) && which == 3 && shape_extra_replaced == 3 &&
           shape_extra_registered == 1);
    assert(shape_extra[0][1].record == other && shape_extra[0][1].body_id == 0x800001u &&
           shape_extra[0][1].replaced == 3);
    /* Back to record in slot 0 while slot 1 is live: duplicate. */
    two[0] = body;
    assert(!shape_extra_role(0, record, &which));
    /* Unreadable registered slot (index beyond the manager's count) fails closed. */
    *(uint64_t *)manager = 1;
    assert(!shape_extra_role(0, record, &which) && shape_extra[0][1].record == other);
    /* A replacement never crosses roles: another layer registers its own role. */
    *(uint64_t *)manager = 2;
    two[1] = (void *)((uintptr_t)second | 1);
    *(uint16_t *)(body + 0x74) = 2;
    assert(shape_extra_role(0, record, &which) && which == 4 && shape_extra_registered == 2 &&
           shape_extra[0][1].record == other);
    *(uint16_t *)(body + 0x74) = 1;
    memset(shape_extra, 0, sizeof(shape_extra));
    shape_extra_registered = shape_extra_replaced = 0;
    shape_dock_objects[0] = NULL;
    shape_dock_ids[0] = 0;
    puts("dock extra shape role registration, provable replacement and duplicate refusal tests PASS");
}
static void test_agent_original(void *self, void *commands, float dt, double time, unsigned char cheap) {
    assert(!self && dt == 1.0f / 60.0f && time == 7.0);
    test_cheap = cheap;
    test_ai_original(commands);
}
static void test_params_original(void *self, void *destination, unsigned char flag) {
    assert(self == &test_rng && destination == &test_calls && flag == 0);
    ++test_calls;
}
static void test_nav_original(void *self, double time) {
    assert(time == 7.0);
    test_ai_original(self);
}
static void test_shape_original(void *self, unsigned char flag) {
    test_cheap = flag;
    test_ai_original(self);
}
static double test_shape_due_seen;
static void test_shape_deadline_original(void *self, unsigned char flag) {
    ++test_calls;
    test_cheap = flag;
    test_shape_due_seen = *(double *)((unsigned char *)self + 0x28);
    *(double *)((unsigned char *)self + 0x28) = 1000.0;
    test_rng ^= 12345;
}
/* Break-up RNG (determinism/random/breakup_rng.h): a stand-in break-up that draws from the word it finds. */
static uint64_t test_brk_word_value, test_brk_seen;
static uint64_t *test_brk_word_at(void) {
    return &test_brk_word_value;
}
static uint64_t test_brk_original(void *self, void *pieces, uint64_t a, uint64_t b, uint64_t c, uint64_t d,
                                  uint64_t e) {
    (void)self, (void)pieces, (void)a, (void)b, (void)c, (void)d, (void)e;
    test_brk_seen = test_brk_word_value;
    test_brk_word_value = lockstep_mix(test_brk_word_value); /* the draws move the word */
    return 77;
}
static void test_death_original(void *self, void *source, double time, unsigned reason, void *killer) {
    assert(self == source && time == 7.0 && reason == 6 && killer == &test_calls);
    test_ai_original(self);
}

static unsigned char test_world_identity_original(void *object, void *source) {
    assert(object && source);
    ++test_calls;
    return (unsigned char)test_cheap;
}
static void test_world_identity(void) {
    unsigned char source[32] = {0}, object[16] = {0};
    uint64_t saved = 0;
    memcpy(source, "[0xae79c]", 10);
    *(uint64_t *)(source + 16) = 9;
    *(uint64_t *)(source + 24) = 15;
    assert(world_identity_parse(source, &saved) && saved == 0xae79c);
    char large[] = "[0xffffffffffffffff]";
    *(void **)source = large;
    *(uint64_t *)(source + 16) = 20;
    *(uint64_t *)(source + 24) = 31;
    assert(world_identity_parse(source, &saved) && saved == UINT64_MAX);
    large[3] = 'g';
    assert(!world_identity_parse(source, &saved));
    large[3] = 'f';
    *(uint64_t *)(source + 16) = 21;
    assert(!world_identity_parse(source, &saved));
    memset(source, 0, 32);
    memcpy(source, "[0xae79c]", 10);
    *(uint64_t *)(source + 16) = 9;
    *(uint64_t *)(source + 24) = 15;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    *(uint64_t *)(object + 8) = 0x2000000000000001ULL;
    test_calls = 0;
    test_cheap = 1;
    assert(world_identity_observe(test_world_identity_original, object, source, 1) == 1);
    assert(test_calls == 1 && world_identity_calls == 1 && world_identity_count == 1 &&
           !world_identity_failures);
    assert(world_identity_lookup(0x2000000000000001ULL) == 0xae79c && !world_identity_lookup(1));
    assert(world_identity_record(0x2000000000000001ULL, 0xae79c) && world_identity_count == 1);
    assert(!world_identity_record(0x2000000000000001ULL, 0xae79d));
    uint64_t collision = 2;
    while (world_identity_bucket(collision) != world_identity_bucket(0x2000000000000001ULL)) {
        ++collision;
    }
    assert(world_identity_record(collision, 123) && world_identity_lookup(collision) == 123);
    world_identity_count = WORLD_IDENTITY_CAPACITY / 2;
    assert(!world_identity_record(12345, 23456));
    world_identity_count = 2;
    test_cheap = 0;
    assert(!world_identity_observe(test_world_identity_original, object, source, 1));
    assert(test_calls == 2 && world_identity_failures == 1);
    test_cheap = 1;
    source[0] = '!';
    assert(world_identity_observe(test_world_identity_original, object, source, 1) == 1);
    assert(test_calls == 3 && world_identity_failures == 2 && world_identity_count == 2);
    assert(world_identity_observe(test_world_identity_original, object, source, 0) == 1);
    assert(test_calls == 4 && world_identity_late == 1 && world_identity_calls == 3 &&
           world_identity_failures == 2);
    /* Saved -> runtime: before the seal a walk, after it the sorted index, the same answers (one runtime ID, 0 for none or
     * several), and gate.runtime_of's first entry in table order when several share a saved ID. */
    assert(world_identity_record(0x3001, 0x5005) && world_identity_record(0x3002, 0x5006) &&
           world_identity_record(0x3003, 0x5006));
    const LONG64 walks0 = world_identity_rev_walks;
    assert(world_identity_reverse(0xae79c) == 0x2000000000000001ULL &&
           world_identity_reverse(0x5005) == 0x3001 && !world_identity_reverse(0x5006) &&
           !world_identity_reverse(0x5007) && !world_identity_reverse(0) &&
           world_identity_rev_walks == walks0 + 4);
    uint64_t first = 0;
    for (unsigned i = 0; i < WORLD_IDENTITY_CAPACITY && !first; i++) {
        if (world_identities[i].saved == 0x5006) {
            first = world_identities[i].runtime;
        }
    }
    assert(world_identity_runtime_of(0x5006) == first && (first == 0x3002 || first == 0x3003));
    const LONG sealed_before = world_identity_sealed;
    const LONG64 builds0 = world_identity_rev_builds, hits0 = world_identity_rev_hits;
    world_identity_seal();
    assert(world_identity_sealed && world_identity_rev_builds == builds0 + 1 &&
           world_identity_rev_n == (uint32_t)world_identity_count);
    assert(world_identity_reverse(0xae79c) == 0x2000000000000001ULL &&
           world_identity_reverse(0x5005) == 0x3001 && !world_identity_reverse(0x5006) &&
           !world_identity_reverse(0x5007) && world_identity_reverse(123) == collision &&
           world_identity_rev_hits == hits0 + 5);
    assert(world_identity_runtime_of(0x5005) == 0x3001 && world_identity_runtime_of(0x5006) == first &&
           !world_identity_runtime_of(0x5007));
    assert(pilot_reverse(0x5005) == 0x3001 && !pilot_reverse(0x5006));
    /* Another table or count is another index (the tests swap tables). */
    InterlockedIncrement64(&world_identity_count);
    assert(!world_identity_rev_valid());
    assert(world_identity_reverse(0x5005) == 0x3001 && world_identity_rev_builds == builds0 + 2 &&
           world_identity_rev_valid());
    InterlockedDecrement64(&world_identity_count);
    world_identity_sealed = sealed_before;
    InterlockedExchange64(&world_id_epoch, 0); /* unsealed again: no per-thread cache */
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = NULL;
    world_identity_count = world_identity_calls = world_identity_failures = world_identity_late = 0;
    assert(!world_identity_install());
    world_identity_original_word = 123;
    world_identity_patched_word = 456;
    *(uint64_t *)(X4P(WORLD_IDENTITY_ENTRY)) = 123;
    assert(world_identity_swap(123, 456));
    world_identity_installed = 1;
    *(uint64_t *)(X4P(WORLD_IDENTITY_ENTRY)) = 789;
    world_identity_restore();
    assert(!world_identity_restored && world_identity_installed &&
           *(uint64_t *)(X4P(WORLD_IDENTITY_ENTRY)) == 789);
    *(uint64_t *)(X4P(WORLD_IDENTITY_ENTRY)) = 456;
    world_identity_restore();
    assert(world_identity_restored && !world_identity_installed &&
           *(uint64_t *)(X4P(WORLD_IDENTITY_ENTRY)) == 123);
}

static unsigned char *test_snapshot_objects[12];
static void *test_snapshot_find(void *map, uint64_t runtime, unsigned flags) {
    assert(map && flags == 4);
    return runtime >= 100 && runtime < 112 ? test_snapshot_objects[runtime - 100] : NULL;
}
static void test_snapshot_fixture(void) {
    *(uint32_t *)(X4P(0x38f4ee4)) = 0;
    *(uint32_t *)(X4P(0x2f4b6f4)) = 1;
    world_bank_phase phase;
    assert(world_banks_read(&phase) && phase.read == 0 && phase.write == 1);
    *(uint32_t *)(X4P(0x38f4ee4)) = 1;
    assert(!world_banks_read(&phase));
    *(uint32_t *)(X4P(0x2f4b6f4)) = 0;
    assert(world_banks_read(&phase) && phase.read == 1 && phase.write == 0);
    *(uint32_t *)(X4P(0x38f4ee4)) = 2;
    assert(!world_banks_read(&phase));
    *(uint32_t *)(X4P(0x38f4ee4)) = 0;
    *(uint32_t *)(X4P(0x2f4b6f4)) = 1;
    unsigned char objects[12][0x288] = {{0}}, controllers[12][0xe0] = {{0}}, agents[12][0x1200] = {{0}},
                  macros[12][0x40] = {{0}};
    char manifest[204], duplicate[204];
    for (unsigned i = 0; i < 12; i++) {
        snprintf(manifest + i * 17, sizeof(manifest) - i * 17, "%016llx%s", (unsigned long long)(1000 + i),
                 i < 11 ? "," : "");
    }
    memcpy(duplicate, manifest, sizeof(manifest));
    memcpy(duplicate + 17, manifest, 16);
    assert(!snapshot_manifest(duplicate, 203) && !snapshot_manifest(manifest, 202));
    stats.active = 1;
    stats.issued = 0;
    boot_mode = 1;
    boot_phase = 0;
    ui_thread = GetCurrentThreadId();
    world_identity_installed = 1;
    path_installed = 1;
    path_options = 1;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    assert(snapshot_manifest(manifest, 203));
    boot_phase = 2;
    assert(snapshot_manifest(manifest, 203));
    duplicate[0] = '1';
    assert(!snapshot_manifest(duplicate, 203));
    *(void **)(X4P(0x2ba5430) + 18 * 8) = X4P(0xefb10);
    for (unsigned i = 0; i < 12; i++) {
        const char *macro = i < 6 ? "ship_arg_s_fighter_01_a_macro" : "ship_xen_s_fighter_01_a_macro";
        test_snapshot_objects[i] = objects[i];
        *(void **)objects[i] = X4P(0x2b7feb8);
        *(uint64_t *)(objects[i] + 8) = 100 + i;
        *(void **)(objects[i] + 0x60) = macros[i];
        *(void **)macros[i] = X4P(0x2ba5430);
        *(const char **)(macros[i] + 0x20) = macro;
        *(uint64_t *)(macros[i] + 0x30) = strlen(macro);
        *(uint64_t *)(macros[i] + 0x38) = 31;
        *(void **)(objects[i] + 0x200) = controllers[i];
        *(void **)controllers[i] = X4P(0x2c51158);
        *(void **)(controllers[i] + 0x28) = objects[i];
        *(void **)(controllers[i] + 0x30) = agents[i] + 0xad0;
        *(void **)(controllers[i] + 0x40) = agents[i];
        *(void **)(agents[i] + 0xef0) = objects[i];
        assert(world_identity_record(100 + i, 1000 + i));
        if (i < 11) {
            snapshot_import_capture(objects[i], 100 + i, 1000 + i);
        }
    }
    boot_phase = 3;
    assert(!snapshot_bind(test_snapshot_find, objects));
    assert(!actor_components[0]);
    snapshot_import_capture(objects[11], 111, 1011);
    *(void **)objects[5] = X4P(0x2b7feb0);
    assert(!snapshot_bind(test_snapshot_find, objects));
    assert(!actor_components[0]);
    *(void **)objects[5] = X4P(0x2b7feb8);
    *(const char **)(macros[5] + 0x20) = "ship_xen_s_fighter_01_a_macro";
    assert(!snapshot_bind(test_snapshot_find, objects));
    assert(!actor_components[0]);
    *(const char **)(macros[5] + 0x20) = "ship_arg_s_fighter_01_a_macro";
    assert(snapshot_bind(test_snapshot_find, objects) && snapshot_bound == 12 && snapshot_bound_tick == 0 &&
           snapshot_bound_views[6] == SNAPSHOT_VIEW_NAV);
    /* The session's views at its join capture (session/join/join.h): what its gate binds now. J1 j1-9: actor 8 died at tick 508 and
     * kept its LinearDecelerationController (drift); also no controller (bare), another class (other), the object gone (lost). */
    {
        unsigned char views[12], ldc[0xc0] = {0}, foreign[0xc0] = {0};
        *(void **)ldc = X4P(SNAPSHOT_DRIFT_VTABLE);
        *(void **)foreign = X4P(0x2c3f788);
        join_tables jt;
        memset(&jt, 0, sizeof(jt));
        memset(&join_cap, 0, sizeof(join_cap));
        join_capture_fixture(&jt, test_snapshot_find, objects);
        for (unsigned i = 0; i < 12; i++) {
            assert(jt.gate.fixture[i] == SNAPSHOT_VIEW_NAV && join_cap.fixture[i] == SNAPSHOT_VIEW_NAV);
        }
        *(void **)(objects[7] + 0x200) = ldc;
        *(void **)(objects[8] + 0x200) = NULL;
        *(void **)(objects[9] + 0x200) = foreign;
        test_snapshot_objects[10] = NULL;
        assert(snapshot_session_views(views, test_snapshot_find, objects) && views[0] == SNAPSHOT_VIEW_NAV &&
               views[7] == SNAPSHOT_VIEW_DRIFT && views[8] == SNAPSHOT_VIEW_BARE &&
               views[9] == SNAPSHOT_VIEW_OTHER && views[10] == SNAPSHOT_VIEW_LOST);
        unsigned char *slots;
        assert(snapshot_actor_view(10, test_snapshot_find, objects, &slots) == SNAPSHOT_VIEW_LOST &&
               strstr(snapshot_check, "check=object:find ctrl=null "));
        assert(snapshot_actor_view(9, test_snapshot_find, objects, &slots) == SNAPSHOT_VIEW_OTHER && !slots &&
               strstr(snapshot_check, "check=vtable ctrl=set ctrl_vt=2c3f788 "));
        *(void **)(controllers[6] + 0x28) = objects[5];
        assert(snapshot_actor_view(6, test_snapshot_find, objects, &slots) == SNAPSHOT_VIEW_OTHER &&
               strstr(snapshot_check, "check=owner ") && strstr(snapshot_check, " owner=other "));
        *(void **)(controllers[6] + 0x28) = objects[6];
        for (unsigned i = 7; i < 10; i++) {
            *(void **)(objects[i] + 0x200) = controllers[i];
        }
        test_snapshot_objects[10] = objects[10];
        snapshot_bound = 0;
        assert(!snapshot_session_views(views, test_snapshot_find, objects) && !views[0]);
        snapshot_bound = 12;
        memset(&join_cap, 0, sizeof(join_cap));
    }
    unsigned char model[0x3a0] = {0};
    flight_installed = 1;
    assert(snapshot_flight_register(1, agents[0] + 0xad0) && !strcmp(snapshot_flight_kinds[0], "none"));
    *(void **)(agents[0] + 0xf10) = model;
    *(void **)model = X4P(SPLINE_ENTRY) - 0x70;
    *(void **)(model + 0x10) = agents[0];
    assert(snapshot_flight_register(1, agents[0] + 0xad0) && !strcmp(snapshot_flight_kinds[0], "spline") &&
           !flight_samples[0].model);
    *(void **)(model + 0x10) = agents[1];
    assert(!snapshot_flight_register(1, agents[0] + 0xad0));
    *(void **)(model + 0x10) = agents[0];
    *(void **)model = X4P(1);
    assert(!snapshot_flight_register(1, agents[0] + 0xad0));
    *(void **)model = X4P(FLIGHT_ENTRY) - 0x70;
    assert(snapshot_flight_register(1, agents[0] + 0xad0) && !strcmp(snapshot_flight_kinds[0], "steering") &&
           flight_samples[0].model == model);
    flight_installed = 0;
    memset(flight_samples, 0, sizeof(flight_samples));
    stats.issued = 1;
    ++ui_thread;
    assert(!snapshot_prepare());
    --ui_thread;
    stats.issued = 2;
    assert(!snapshot_prepare());
    stats.issued = 1;
    assert(!snapshot_enroll(1, 100));
    snapshot_prepared = 12;
    assert(!snapshot_enroll(1, 101));
    assert(snapshot_enroll(1, 100) && snapshot_enroll(1, 100) && snapshot_enrolled == 1);
    for (unsigned i = 1; i < 12; i++) {
        assert(snapshot_enroll(i + 1, 100 + i));
    }
    assert(snapshot_enrolled == 12);
    nav_sample s = {.tick = 1, .calls = 1, .initialized = 1, .deadline_after = 123};
    snapshot_nav_observe(6, &s);
    s.tick = 2;
    s.deadline_after = 456;
    snapshot_nav_observe(6, &s);
    assert(snapshot_actors[5].first_nav.tick == 1 && snapshot_actors[5].first_nav.deadline_after == 123);
    snapshot_import_capture(objects[0], 100, 1000);
    assert(snapshot_failures == 1);
    /* A hot joiner (J1 j1-8: SNAPSHOT_BIND_STOP bound=0 failures=1, stop 74): its admission sets the tick base T, so the bind
     * runs at T, not at 0; the import passed the session's portable keys (the snapshot's saved IDs) for the join save's IDs.
     * It binds each actor as the session's gate saw it at T (the package's views): actor 7 died before T. j1-9: its wreck keeps
     * a drift controller (refused then by 'a wreck has no controller'); a wreck without a controller binds too. */
    memset(snapshot_actors, 0, sizeof(snapshot_actors));
    snapshot_bound = snapshot_prepared = snapshot_enrolled = 0;
    snapshot_failures = 0;
    memset(actor_components, 0, sizeof(actor_components));
    memset(actor_ids, 0, sizeof(actor_ids));
    snapshot_configured = 0;
    stats.issued = 0;
    boot_phase = 0;
    assert(snapshot_manifest(manifest, 203));
    for (unsigned i = 0; i < 12; i++) {
        snapshot_import_capture(objects[i], 100 + i, 1000 + i);
    }
    *(void **)(objects[6] + 0x200) = NULL;
    boot_phase = 3;
    assert(!snapshot_bind(test_snapshot_find, objects) && snapshot_attempt_actor == 7 &&
           !strcmp(snapshot_prepare_stage, "bind_actor"));
    assert(strstr(snapshot_check, "check=controller_null ctrl=null "));
    memset(&join_rx, 0, sizeof(join_rx));
    join_rx.based = 1;
    join_rx.loaded = 1;
    join_rx.t.gate.tick = 633;
    assert(!snapshot_bind(test_snapshot_find, objects) &&
           !strcmp(snapshot_prepare_stage, "bind_guard")); /* tick 0 is not T */
    stats.issued = 633;
    for (unsigned i = 0; i < 12; i++) {
        join_rx.t.gate.fixture[i] = SNAPSHOT_VIEW_NAV;
    }
    unsigned char wreck[0xc0] = {0};
    *(void **)wreck = X4P(SNAPSHOT_DRIFT_VTABLE);
    *(void **)(objects[6] + 0x200) =
            wreck; /* j1-9's case before the views: the session's actor is not a wreck */
    assert(!snapshot_bind(test_snapshot_find, objects) && snapshot_attempt_actor == 7 &&
           !strcmp(snapshot_prepare_stage, "bind_joiner_view") &&
           !strncmp(snapshot_check, "session=nav joiner=drift check=vtable ctrl=set ctrl_vt=2c3f5f0 owner=- ",
                    71) &&
           !actor_components[0]);
    join_rx.t.gate.fixture[6] = SNAPSHOT_VIEW_DRIFT;
    *(void **)(objects[6] + 0x200) = controllers[6]; /* a live ship where the session had a wreck */
    assert(!snapshot_bind(test_snapshot_find, objects) && snapshot_attempt_actor == 7 &&
           strstr(snapshot_check, "session=drift joiner=nav check=ok "));
    *(void **)(objects[6] + 0x200) = NULL;
    assert(!snapshot_bind(test_snapshot_find, objects) &&
           strstr(snapshot_check, "session=drift joiner=bare check=controller_null "));
    *(void **)(objects[6] + 0x200) = controllers[5];
    join_rx.t.gate.fixture[6] = SNAPSHOT_VIEW_NAV; /* another ship's controller */
    assert(!snapshot_bind(test_snapshot_find, objects) &&
           strstr(snapshot_check, "session=nav joiner=other check=owner "));
    join_rx.t.gate.fixture[6] = SNAPSHOT_VIEW_OTHER; /* equal, but nothing the joiner can bind */
    assert(!snapshot_bind(test_snapshot_find, objects) &&
           strstr(snapshot_check, "session=other joiner=other "));
    join_rx.t.gate.fixture[6] = SNAPSHOT_VIEW_BARE;
    *(void **)(objects[6] + 0x200) = NULL; /* a wreck without a controller */
    assert(snapshot_bind(test_snapshot_find, objects) && snapshot_joiner_dead == 1 &&
           snapshot_bound_views[6] == SNAPSHOT_VIEW_BARE && !strcmp(snapshot_check, "-"));
    memset(actor_components, 0, sizeof(actor_components));
    memset(actor_ids, 0, sizeof(actor_ids));
    snapshot_bound = 0;
    join_rx.t.gate.fixture[6] = SNAPSHOT_VIEW_DRIFT;
    *(void **)(objects[6] + 0x200) = wreck; /* j1-9: the wreck with its drift */
    assert(snapshot_bind(test_snapshot_find, objects) && snapshot_bound == 12 && snapshot_bound_tick == 633 &&
           snapshot_joiner_dead == 1 && snapshot_dead[6] && !snapshot_dead[5] &&
           actor_components[6] == objects[6] && actor_ids[6] == 106 &&
           snapshot_bound_views[6] == SNAPSHOT_VIEW_DRIFT && snapshot_bound_views[5] == SNAPSHOT_VIEW_NAV);
    /* Prepared at T+1 on the UI thread only; the modules registered without the session-start writes, all twelve enrolled. */
    stats.issued = 634;
    ++ui_thread;
    assert(!snapshot_prepare());
    --ui_thread;
    int radar_initial = gravidar_initial;
    gravidar_initial = 0;
    params_enabled = 1;
    flight_installed = 1;
    flight_initial = 1;
    unsigned char steering[0x3a0] = {0};
    *(void **)(agents[0] + 0xf10) = steering;
    *(void **)steering = X4P(FLIGHT_ENTRY) - 0x70;
    *(void **)(steering + 0x10) = agents[0];
    *(void **)(agents[1] + 0xf10) = model;
    *(void **)model = X4P(SPLINE_ENTRY) - 0x70;
    *(void **)(model + 0x10) = agents[1];
    unsigned char foreign[0x3a0] = {0};
    *(void **)foreign = X4P(1);
    *(void **)(foreign + 0x10) = agents[2];
    *(void **)(agents[2] + 0xf10) = foreign;
    uint64_t inits = flight_inits;
    unsigned calls = params_calls;
    assert(!snapshot_joiner_prepare(test_snapshot_find, objects) && snapshot_attempt_actor == 3 &&
           !strcmp(snapshot_prepare_stage, "joiner_steering"));
    snapshot_flight_kinds[0] = snapshot_flight_kinds[1] = NULL;
    memset(params_done, 0, sizeof(params_done));
    params_kept = 0;
    flight_registration_kept = 0;
    memset(flight_samples, 0, sizeof(flight_samples));
    {
        unsigned char spline[12][0x3a0];
        memset(spline, 0, sizeof(spline));
        for (unsigned i = 1; i < 12; i++) {
            *(void **)(agents[i] + 0xf10) = spline[i];
            *(void **)spline[i] = X4P(SPLINE_ENTRY) - 0x70;
            *(void **)(spline[i] + 0x10) = agents[i];
        }
        assert(snapshot_joiner_prepare(test_snapshot_find, objects) && snapshot_prepared == 12 &&
               snapshot_prepared_tick == 634 && snapshot_enrolled == 12 &&
               !strcmp(snapshot_prepare_stage, "joiner_complete"));
    }
    assert(params_kept == 11 && params_calls == calls && !params_done[6] && params_done[0] &&
           flight_inits == inits && flight_registration_kept == 1 &&
           flight_samples[0].initialized_model == steering && flight_samples[0].model == steering &&
           !flight_samples[0].init_generation && !strcmp(snapshot_flight_kinds[0], "steering") &&
           !strcmp(snapshot_flight_kinds[1], "spline") && !flight_samples[6].agent);
    for (unsigned i = 0; i < 12; i++) {
        assert(snapshot_actors[i].enrolled);
    }
    gravidar_initial = radar_initial;
    params_enabled = 0;
    flight_installed = 0;
    flight_initial = 0;
    memset(flight_samples, 0, sizeof(flight_samples));
    memset(params_done, 0, sizeof(params_done));
    params_kept = 0;
    flight_registration_kept = 0;
    snapshot_joiner_dead = 0;
    memset(snapshot_dead, 0, sizeof(snapshot_dead));
    memset(&join_rx, 0, sizeof(join_rx));
    memset(snapshot_bound_views, 0, sizeof(snapshot_bound_views));
    snprintf(snapshot_check, sizeof(snapshot_check), "-");
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = NULL;
    world_identity_count = 0;
    memset(snapshot_actors, 0, sizeof(snapshot_actors));
    snapshot_configured = snapshot_bound = snapshot_prepared = snapshot_enrolled = 0;
    snapshot_bound_tick = snapshot_prepared_tick = 0;
    snapshot_failures = 0;
    snapshot_prepare_stage = "none";
    snapshot_attempt_tick = snapshot_attempt_time = 0;
    snapshot_attempt_actor = snapshot_attempt_ui = snapshot_attempt_main = snapshot_attempt_view =
            snapshot_attempt_model = 0;
    memset(snapshot_flight_kinds, 0, sizeof(snapshot_flight_kinds));
    memset(actor_components, 0, sizeof(actor_components));
    memset(actor_ids, 0, sizeof(actor_ids));
    stats.active = 0;
    stats.issued = 0;
    boot_mode = 0;
    boot_phase = 0;
    world_identity_installed = 0;
    path_installed = 0;
    path_options = 0;
}
static void test_world_hash_semantics(void) {
    assert(!world_hash_watch_add("0000000000000000", 16));
    assert(!world_hash_watch_add("00000000000000gg", 16));
    assert(world_hash_watch_add("ffffffffffffffff", 16));
    assert(world_hash_watch_add("0000000000000001", 16));
    assert(world_hash_watches[0].saved == 1 && world_hash_watches[1].saved == UINT64_MAX);
    assert(!world_hash_watch_add("0000000000000001", 16));
    world_hash_scans = 1;
    assert(!world_hash_watch_add("0000000000000002", 16));
    world_hash_scans = 0;
    for (unsigned i = 2; i < 64; i++) {
        char id[17];
        snprintf(id, sizeof(id), "%016x", i);
        assert(world_hash_watch_add(id, 16));
    }
    assert(!world_hash_watch_add("0000000000000040", 16));
    world_hash_watch_count = 0;
    unsigned char object[0x300] = {0}, parent[16] = {0}, controller[0x80] = {0};
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities && world_identity_record(9001, 444) && world_identity_record(9002, 444));
    world_class_count = 1;
    world_classes[0] = (world_class_cache){(uintptr_t)(X4P(0x4000)), 3};
    *(void **)object = X4P(0x4000);
    *(uint64_t *)(object + 8) = 100;
    *(void **)(object + 0x70) = parent;
    *(uint64_t *)(parent + 8) = 9001;
    *(double *)(object + 0x280) = 100.0;
    *(void **)(object + 0x200) = controller;
    *(void **)controller = X4P(0x2a34b38);
    *(void **)(X4P(0x2a34b38) + 0x30) = X4P(0x10ba20);
    for (unsigned i = 0; i < 16; i++) {
        ((uint32_t *)(controller + 0x10))[i] = 100 + i;
    }
    world_hash_item item = {.runtime = 100, .saved = 77};
    world_hash_data a[4] = {0}, b[4] = {0};
    assert(world_hash_record(&item, a, object) && item.parent == 444 && item.flags == 7);
    *(uint64_t *)(parent + 8) = 9002;
    *(uint32_t *)(controller + 0x10 + 12) = 0xdeadbeef;
    assert(world_hash_record(&item, b, object) &&
           !memcmp(a, b, sizeof(a))); /* runtime identity and vector padding excluded */
    memset(b, 0, sizeof(b));
    *(double *)(object + 0x280) = 99.0;
    assert(world_hash_record(&item, b, object) && memcmp(&a[1], &b[1], sizeof(a[1])));
    assert(!memcmp(&a[0], &b[0], sizeof(a[0])) && !memcmp(&a[2], &b[2], sizeof(a[2])) &&
           !memcmp(&a[3], &b[3], sizeof(a[3])));
    unsigned char nav[0xe0] = {0}, slots[0x340] = {0};
    *(void **)nav = X4P(0x2c51158);
    *(void **)(nav + 0x30) = slots;
    *(void **)(object + 0x200) = nav;
    *(unsigned *)(X4P(0x38f4ee4)) = 0;
    memset(a, 0, sizeof(a));
    memset(b, 0, sizeof(b));
    assert(world_hash_record(&item, a, object));
    *(uint32_t *)(slots + 0xcc) = 0x33;
    *(double *)(slots + 0x150) = 1.0;
    slots[0x159] = 1;
    assert(world_hash_record(&item, b, object) && memcmp(&a[2], &b[2], sizeof(a[2])) &&
           memcmp(&a[3], &b[3], sizeof(a[3])));
    assert(!memcmp(&a[0], &b[0], sizeof(a[0])) && !memcmp(&a[1], &b[1], sizeof(a[1])));
    *(uint64_t *)(object + 8) = 101;
    memset(b, 0, sizeof(b));
    assert(!world_hash_record(&item, b, object));
    *(uint64_t *)(object + 8) = 100;
    *(uint64_t *)(parent + 8) = 9999;
    memset(b, 0, sizeof(b));
    assert(world_hash_record(&item, b, object) && (item.flags & 16));
    memset(b, 0, sizeof(b));
    assert(world_hash_record(&item, b, NULL) && !item.flags && !item.type);
    BCRYPT_ALG_HANDLE algorithm = NULL;
    BCRYPT_HASH_HANDLE hash = NULL;
    unsigned char raw[32];
    char text[65];
    assert(BCryptOpenAlgorithmProvider(&algorithm, BCRYPT_SHA256_ALGORITHM, NULL, 0) >= 0);
    assert(BCryptCreateHash(algorithm, &hash, NULL, 0, NULL, 0, BCRYPT_HASH_REUSABLE_FLAG) >= 0);
    for (unsigned i = 0; i < 2; i++) {
        assert(BCryptHashData(hash, (PUCHAR) "abc", 3, 0) >= 0 && BCryptFinishHash(hash, raw, 32, 0) >= 0);
        hex32(raw, text);
        assert(!strcmp(text, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
    }
    BCryptDestroyHash(hash);
    BCryptCloseAlgorithmProvider(algorithm, 0);
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = NULL;
    world_identity_count = 0;
    world_class_count = 0;
}
static void test_actor_registry_roles(void) {
    for (unsigned i = 1; i <= 12; i++) {
        assert(actor_is_ship(i) && !actor_is_dock(i));
        assert(actor_seed(7, 11, i, 13, 17, 19) == lockstep_seed(7, 11, i, 13, 17, 19));
    }
    assert(actor_is_dock(13) && actor_is_dock(14));
    assert(!actor_is_ship(13) && !actor_is_ship(14) && !actor_is_ship(15));
    dynamic_ships[0].handle = 0x0000000500000003ULL;
    assert(actor_is_ship(15) && !actor_is_dock(15));
    assert(!actor_number_is_ship(NAN) && !actor_number_is_ship(15.5) && !actor_number_is_ship(31));
    uint64_t seed = actor_seed(7, 11, 15, 13, 17, 19);
    assert(seed == lockstep_seed(7, 11, 0x8000000500000003ULL, 13, 17, 19));
    assert(seed != actor_seed(7, 11, 3, 13, 17, 19));
    dynamic_ships[1] = dynamic_ships[0];
    memset(&dynamic_ships[0], 0, sizeof(dynamic_ships[0]));
    assert(actor_seed(7, 11, 16, 13, 17, 19) == seed);
    ++dynamic_ships[1].handle;
    assert(actor_seed(7, 11, 16, 13, 17, 19) != seed);
    memset(dynamic_ships, 0, sizeof(dynamic_ships));
}
#include "determinism/scripts/md/tests/test_script_rng.h"
#include "determinism/scripts/md/tests/test_script_rng_md.h"
#include "determinism/scripts/md/tests/test_script_rng_perf.h"
#include "determinism/scripts/md/tests/test_md_resume_rng.h"
#include "determinism/scripts/md/tests/test_cue_name.h"
#include "determinism/scripts/tests/test_find_order.h"
#include "determinism/random/tests/test_region_rng.h"
#include "determinism/scripts/radar/tests/test_gravidar_deadlines.h"
#include "core/tests/test_options.h"
#include "diagnostics/traces/tests/test_request.h"
#include "x4/tests/test_thunk_page.h"
#include "x4/tests/test_thunk_unwind.h"
#include "core/net/tests/test_portable_clocks.h"
#include "x4/tests/core/test_foreign_patches.h"
#include "core/tests/test_shared_image.h"
#include "core/net/tests/test_wire_v3.h"
#include "core/net/tests/test_lookahead.h"
#include "presentation/render/tests/test_render_frames.h"
#include "presentation/render/tests/test_render_midstep.h"
#include "presentation/ui/tests/test_ui_frames.h"
#include "x4/tests/graphics/test_ui_half.h"
#include "core/net/tests/test_adaptive.h"
#include "core/net/tests/test_bulk_lane.h"
#include "session/own_snap/tests/test_piece_lane.h"
#include "core/tests/test_tick_rate.h" /* the dynamic step rate (core/tick_rate.h) */
#include "core/net/tests/test_wire_crypto_gate.h"
#include "presentation/render/tests/test_render_display.h"
#include "presentation/render/tests/test_render_radar.h"
#include "presentation/render/tests/test_render_shots.h"
#include "presentation/render/tests/test_render_foot.h"
#include "presentation/render/tests/test_render_smooth.h"
#include "players/on_foot/tests/test_foot_predict.h"
#include "presentation/render/tests/test_walk_smooth.h"
#include "players/on_foot/tests/test_foot_look.h"
#include "core/net/tests/test_peer.h"
#include "determinism/creation/tests/test_world_created.h"
#include "session/tests/test_image_restore.h"
#include "x4/tests/session/test_value_lists.h"
#include "determinism/creation/tests/test_runtime_ids.h"
#include "determinism/creation/tests/test_recycle.h"
#include "determinism/creation/tests/test_id_maps.h"
#include "session/join/tests/test_join_ids.h"
#include "determinism/creation/tests/test_guidance_local.h"
#include "determinism/random/tests/test_swarm_seed.h"
#include "x4/tests/loading/test_slot_walk.h"
#include "x4/tests/scripts/test_region_spawn.h"
#include "x4/tests/scripts/test_library_quiet.h"
#include "x4/tests/physics/test_mining_nodes.h"
#include "x4/tests/physics/test_write_back.h"
#include "determinism/random/tests/test_frame_word.h"
#include "x4/tests/test_fpc_seat.h"
#include "x4/ui/tests/test_ui_plan_events.h"
#include "presentation/ui/replay/tests/test_ui_codes.h"
#include "determinism/creation/tests/test_portable_created.h"
#include "determinism/creation/tests/test_created_load.h"
#include "determinism/random/tests/test_spawn_rng.h"
#include "determinism/random/tests/test_actor_all.h"
#include "determinism/random/tests/test_ship_ml.h"
#include "determinism/navigation/tests/test_nav_params_created.h"
#include "diagnostics/traces/tests/test_physics_trace.h"
#include "determinism/physics/tests/test_shape_order.h"
#include "determinism/navigation/tests/test_nav_octree.h"
#include "determinism/navigation/tests/test_nav_mesh.h"
#include "presentation/render/tests/test_character_play.h"
#include "determinism/random/tests/test_event_rng.h"
#include "determinism/random/tests/test_build_rng.h"
#include "presentation/ui/replay/tests/test_ui_lazy.h"
#include "presentation/ui/replay/tests/test_ui_exports.h"
#include "session/tests/test_userdata.h"
#include "presentation/ui/menus/tests/test_ui_compslot.h"
#include "players/tests/test_ui_reload_hold.h"
#include "determinism/scripts/tests/test_loadout_order.h"
#include "determinism/scripts/tests/test_order_canon.h"
#include "determinism/scripts/tests/test_pick_order.h"
#include "determinism/creation/tests/test_macro_arena.h"
#include "core/tests/test_give_back.h"
#include "determinism/random/tests/test_economy_load.h"
#include "determinism/navigation/tests/test_nav_local_hold.h"
#include "determinism/random/tests/test_load_steer.h"
#include "determinism/random/tests/test_load_keys.h"
#include "determinism/physics/tests/test_body_look.h"
#include "determinism/physics/tests/test_body_parts.h"
#include "presentation/render/tests/test_anim_clock.h"
#include "presentation/render/tests/test_anim_load.h"
#include "determinism/random/tests/test_present_rng.h"
#include "players/missions/tests/test_mission_owners.h"
#include "players/missions/tests/test_mission_waypoint.h"
#include "players/missions/tests/test_offer_discovery.h"
#include "presentation/ui/menus/tests/test_md_presentation.h"
#include "presentation/ui/menus/tests/test_md_media.h"
#include "x4/ui/tests/test_speech_line.h"
#include "presentation/ui/menus/tests/test_md_fullscreen.h"
#include "determinism/attention/tests/test_view_cameras.h"
#include "presentation/ui/tests/test_scan_long.h"
#include "determinism/scripts/tests/test_timed_sweep.h"
#include "players/input/tests/test_ctl_setpoint.h"
#include "players/input/tests/test_start_hands.h"
#include "presentation/ui/tests/test_scan_mode.h"
#include "session/tests/test_seta.h"
#include "presentation/render/tests/test_picture_wait.h"
#include "presentation/render/tests/test_picture_fit.h"
#include "presentation/render/tests/test_framegen_left.h"
#include "presentation/ui/tests/test_held_sound.h"
#include "presentation/ui/tests/test_call_open.h"
#include "presentation/render/tests/test_parked.h"
#include "players/slots/tests/test_pilot_deliver.h"
#include "players/slots/tests/test_pilot_place.h" /* a slot's place events for the scripts nobody owns */
#include "players/factions/tests/test_faction_notices.h" /* company notices about a slot's ship or company */
#include "presentation/render/tests/test_anim_listeners.h"
#include "presentation/ui/tests/test_undock_screen.h"
#include "session/tests/test_cutscene_keep.h"
#include "determinism/navigation/tests/test_tempzone_local.h"
#include "determinism/physics/tests/test_zone_pending.h"
#include "players/factions/tests/test_faction_present.h"
#include "players/factions/tests/test_company_accounts.h"
#include "players/factions/tests/test_price_owner.h"
#include "presentation/render/tests/test_escort_present.h"
#include "presentation/ui/menus/tests/test_order_drag.h"
#include "players/tests/test_player_colours.h"
#include "presentation/ui/tests/test_mode_tint.h"
#include "presentation/ui/tests/test_hud_events.h"
#include "diagnostics/census/tests/test_render_stats.h"
#include "diagnostics/census/tests/test_sound_census.h"
#include "presentation/ui/tests/test_ship_open.h"
#include "presentation/ui/tests/test_hud_boxes.h"
#include "presentation/ui/replay/tests/test_conversation_owner.h"
#include "presentation/ui/replay/tests/test_conversation_gone.h"
#include "players/on_foot/tests/test_pilot_foot_doors.h" /* after the image mapper (determinism/float/tests/test_portable_math.h) */
#include "players/on_foot/tests/test_pilot_foot_people.h"
#include "players/slots/tests/test_pilot_teleport.h" /* after the image mapper and the slots' fixtures */
#include "players/slots/tests/test_pilot_helm.h" /* after the image mapper */
#include "determinism/flight/tests/test_spline_phase.h"
#include "determinism/navigation/tests/test_nav_search.h"
#include "determinism/navigation/tests/test_path_transforms.h"
#include "determinism/physics/tests/test_body_pose.h"
#include "presentation/ui/menus/tests/test_player_settings.h"
#include "x4/tests/test_unwind_image.h"
#include "core/tests/test_cpu_home.h"
/* The heavy checks' turns: every check exactly once in any N gate ticks in a row, with N checks or more never two in one
 * tick; 1 is every tick. */
static void test_check_turns(void) {
    const unsigned turns = gate_check_turns;
    const uint64_t calls = gate_check_calls;
    assert(turns == GATE_CHECK_TURNS && CHECK_TURN_COUNT <= GATE_CHECK_TURNS);
    for (uint64_t start = 0; start < 40; start++) {
        unsigned due[CHECK_TURN_COUNT] = {0};
        for (unsigned i = 0; i < GATE_CHECK_TURNS; i++) {
            unsigned now = 0;
            gate_check_calls = start + i;
            for (unsigned k = 0; k < CHECK_TURN_COUNT; k++) {
                if (check_turn(k)) {
                    ++due[k];
                    ++now;
                }
            }
            assert(now <= 1);
        }
        for (unsigned k = 0; k < CHECK_TURN_COUNT; k++) {
            assert(due[k] == 1);
        }
    }
    /* the phase: check k at the ticks k before a multiple of the turns (k = 0 at tick 0) */
    gate_check_calls = 0;
    assert(check_turn(0) && !check_turn(1));
    gate_check_calls = GATE_CHECK_TURNS - 1;
    assert(check_turn(1) && !check_turn(0));
    gate_check_turns = 1;
    for (unsigned k = 0; k < CHECK_TURN_COUNT; k++) {
        for (gate_check_calls = 0; gate_check_calls < 3; gate_check_calls++) {
            assert(check_turn(k));
        }
    }
    gate_check_turns = turns;
    gate_check_calls = calls;
}
/* Not optimized: main calls every test once, so clang inlined them all into it, one function the optimizer needed over
 * half an hour for. The tests and the gate they call are optimized as before. */
__attribute__((noinline, optnone)) int main(int argc, char **argv) {
    setvbuf(stdout, NULL, _IONBF, 0); /* unbuffered: a crash keeps every line before it */
#ifdef X4MP_TEST_LUAOPEN
    if (argc > 1 && !strcmp(argv[1], "--luaopen")) {
        test_gate_luaopen(argc, argv);
        return test_failed_exit();
    }
#endif
    assert(argc <= 2);
#ifdef X4_RUST_BRIDGE
    printf("rust shells: %u constants and layout values of the Rust modules equal C's PASS\n",
           x4_rust_shell_checks());
#endif
    /* Check the shared defaults before any image or synthetic test can reset the modules. */
    assert(pilot_controls_authority == 2 && !strcmp(pilot_stage, "off"));
    assert(noct_keys_hash == 14695981039346656037ull); /* FNV-1a offset basis */
    assert(noct_join_hold_ms == 300000u);
    assert(rc_stop == RC_STOP_REASON && rc_tick == UINT64_MAX);
    assert(rc_early_tick == UINT64_MAX && !rc_early_waits);
    unwind_added_hook =
            test_unwind_check_added; /* every stub entry a test adds is checked (x4/tests/test_unwind.h) */
    lookahead_redundant =
            0; /* the wire tests count every datagram; the redundancy has its own test (test_lookahead_wait) */
    /* The step cuts are on when their variable is unset (determinism/step_checks.rs); the tests of the original
     * paths run with them off, and each cut's own test sets 1 or 2 and puts 0 back. The picture's sample ring is on
     * when unset too: test_render_display checks the way without it; the ring has only its Rust tests. */
    static const char *const step_cuts[] = {"X4MP_PM_FAST", "X4MP_PATH_COLLECT", "X4MP_PLAIN_STAMPS",
                                            "X4MP_ID_STEP", "X4MP_REGION_DELTA", "X4MP_PICTURE_RING"};
    for (size_t i = 0; i < sizeof(step_cuts) / sizeof(step_cuts[0]); i++) {
        assert(SetEnvironmentVariableA(step_cuts[i], "0"));
    }
    /* Off unless a host asks for it (area_jobs/probe_scans.rs); test_area_jobs_probe is about the scans on the job threads. */
    assert(SetEnvironmentVariableA("X4MP_PROBE_SCANS", "1"));
    if (argc == 2) {
        x4_select_file(argv[1]); /* the build of the image the native checks read (x4/builds.h) */
    }
    test_build_map();
    if (argc == 2) {
        test_request_native_image(argv[1]);
        test_shared_native_image(argv[1]);
        test_event_order_native_image(argv[1]);
        test_render_rng_native_image(argv[1]);
        test_fo_native_image(argv[1]);
        test_pilot_native_image(argv[1]);
        test_pilot_native_controls_image(argv[1]);
        test_pilot_stock_image(argv[1]);
        test_input_feedback_image(argv[1]);
        test_virtual_players_image(argv[1]);
        test_mdt_native_image(argv[1]);
        test_mdr_native_image(argv[1]);
        test_region_rng_native_image(argv[1]);
        test_created_native_image(argv[1]);
        test_bullet_cadence_native_image(argv[1]);
        test_speak_timer_native_image(argv[1]);
        test_speech_language_native_image(argv[1]);
        test_speech_clock_native_image(argv[1]);
        test_shield_canonical_native_image(argv[1]);
        test_gate_actor_native_image(argv[1]); /* gate.c part 10 (core/tests/test_gate_actor.h) */
        test_nav_cadence_native_image(argv[1]);
        test_nav_player_native_image(argv[1]);
        test_region_camera_native_image(argv[1]);
        test_weapon_fire_native_image(argv[1]);
        test_view_points_native_image(argv[1]);
        test_mass_traffic_native_image(argv[1]);
        test_predict_native_image(argv[1]);
        test_spawn_rng_native_image(argv[1]);
        test_hitn_native_image(argv[1]);
        test_pfire_native_image(argv[1]);
        test_gdl_native_image(argv[1]);
        test_ship_sound_native_image(argv[1]);
        test_physics_trace_native_image(argv[1]);
        test_shape_order_native_image(argv[1]);
        test_character_play_native_image(argv[1]);
        test_player_timer_native_image(argv[1]);
        test_hazard_check_native_image(argv[1]);
        test_engine_rng_native_image(argv[1]);
        test_nav_octree_native_image(argv[1]);
        test_nav_mesh_native_image(argv[1]);
        test_warp_rng_native_image(argv[1]);
        test_tempzone_order_native_image(argv[1]);
        test_gravidar_posts_native_image(argv[1]);
        test_event_rng_native_image(argv[1]);
        test_build_rng_native_image(argv[1]);
        test_ui_lazy_native_image(argv[1]);
        test_gravidar_wide_native_image(argv[1]);
        test_portable_math_native_image(argv[1]);
        test_exact_reciprocal_native_image(argv[1]);
        test_area_range_native_image(argv[1]);
        test_fp_env_native_image(argv[1]);
        test_tick_native_image(argv[1]);
        test_tick_rate_native_image(argv[1]);
        test_path_budget_native_image(argv[1]);
        test_scope_flags_native_image(argv[1]);
        test_traffic_signal_native_image(argv[1]);
        test_physics_calls_native_image(argv[1]);
        test_damage_ring_native_image(argv[1]);
        test_radar_walk_native_image(argv[1]);
        test_texture_find_native_image(argv[1]);
        test_worker_layout_native_image(argv[1]);
        test_contact_orient_native_image(argv[1]);
        test_decimal_native_image(argv[1]);
        test_loadout_order_native_image(argv[1]);
        test_order_canon_native_image(argv[1]);
        test_pick_order_native_image(argv[1]);
        test_macro_arena_native_image(argv[1]);
        test_economy_load_native_image(argv[1]);
        test_load_steer_native_image(argv[1]);
        test_load_keys_native_image(argv[1]);
        test_patk_native_image(argv[1]);
        test_pilot_slots_image(argv[1]);
        test_pilot_room_attention_image(argv[1]);
        test_pilot_eye_image(argv[1]);
        test_pilot_walk_camera_image(argv[1]);
        test_pilot_hud_zone_image(argv[1]);
        test_pilot_hud_rooms_image(argv[1]);
        test_pilot_transit_image(argv[1]);
        test_highway_players_image(argv[1]);
        test_pilot_travel_image(argv[1]);
        test_ship_bodies_image(argv[1]);
        test_gate_sweep_image(argv[1]);
        test_path_parallel_image(argv[1]);
        test_gravidar_players_image(argv[1]);
        test_turret_assist_image(argv[1]);
        test_turret_boot_image(argv[1]);
        test_dock_store_image(argv[1]);
        test_hud_weapons_image(argv[1]);
        test_pilot_bomb_image(argv[1]);
        test_anim_clock_image(argv[1]);
        test_anim_load_image(argv[1]);
        test_ship_ml_image(argv[1]);
        test_cover_slots_image(argv[1]);
        test_pilot_foot_image(argv[1]);
        test_present_rng_image(argv[1]);
        test_player_gone_image(argv[1]);
        test_id_maps_image(argv[1]);
#ifdef X4_RUST_BRIDGE
        test_own_snap_parks_image(argv[1]);
#endif
    }
    if (argc == 2) {
        test_path_stamp_image(argv[1]);
    }
    if (argc == 2) {
        test_wq_image_path = argv[1];
        test_wq_image_build = x4_build;
    }
    if (argc == 2) {
        test_runtime_ids_native_image(argv[1]);
    }
    if (argc == 2) {
        test_guidance_local_native_image(argv[1]);
    }
    if (argc == 2) {
        test_gravidar_shadow_native_image(argv[1]);
    }
    if (argc == 2) {
        test_swarm_seed_native_image(argv[1]);
    }
    if (argc == 2) {
        test_slot_walk_native_image(argv[1]);
    }
    if (argc == 2) {
        test_library_quiet_native_image(argv[1]);
        test_mining_nodes_native_image(argv[1]);
        test_write_back_native_image(argv[1]);
        test_fpc_seat_native_image(argv[1]);
        test_fpc_external_native_image(argv[1]);
        test_ui_plan_events_native_image(argv[1]);
    }
    if (argc == 2) {
        test_ui_codes_native_image(argv[1]);
    }
    if (argc == 2) {
        test_solver_init_native_image(argv[1]);
    }
    if (argc == 2) {
        test_view_events_native_image(argv[1]);
    }
    if (argc == 2) {
        test_map_specs_native_image(argv[1]);
    }
    if (argc == 2) {
        test_periodic_save_native_image(argv[1]);
    }
    if (argc == 2) {
        test_local_audio_native_image(argv[1]);
    }
    if (argc == 2) {
        test_pilot_collect_native_image(argv[1]);
    }
    if (argc == 2) {
        test_fpc_base_native_image(argv[1]);
    }
    if (argc == 2) {
        test_talk_look_native_image(argv[1]);
        test_head_own_native_image(argv[1]);
    }
    if (argc == 2) {
        test_undock_screen_native_image(argv[1]);
        test_speech_pick_native_image(argv[1]);
    }
    if (argc == 2) {
        test_cutscene_keep_native_image(argv[1]);
        test_tempzone_local_native_image(argv[1]);
    }
    if (argc == 2) {
        test_ui_replay_native_image(argv[1]);
    }
    if (argc == 2) {
        test_pilot_place_native_image(argv[1]);
    }
    if (argc == 2) {
        test_shared_kinds_native_image(argv[1]);
    }
    if (argc == 2) {
        test_faction_notices_native_image(argv[1]);
    }
    if (argc == 2) {
        test_ui_guard_native_image(argv[1]);
    }
    if (argc == 2) {
        test_ui_build_native_image(argv[1]);
    }
    if (argc == 2) {
        test_ui_construct_native_image(argv[1]);
    }
    if (argc == 2) {
        test_md_presentation_native_image(argv[1]);
    }
    if (argc == 2) {
        test_md_media_native_image(argv[1]);
    }
    if (argc == 2) {
        test_md_fullscreen_native_image(argv[1]);
    }
    if (argc == 2) {
        test_view_cameras_native_image(argv[1]);
    }
    if (argc == 2) {
        test_player_sound_native_image(argv[1]);
    }
    if (argc == 2) {
        test_scan_long_native_image(argv[1]);
    }
    if (argc == 2) {
        test_timed_sweep_native_image(argv[1]);
        test_ctl_setpoint_native_image(argv[1]);
        test_start_hands_native_image(argv[1]);
    }
    if (argc == 2) {
        test_display_clock_native_image(argv[1]);
    }
    if (argc == 2) {
        test_scan_mode_native_image(argv[1]);
    }
    if (argc == 2) {
        test_seta_native_image(argv[1]);
    }
    if (argc == 2) {
        test_park_native_image(argv[1]);
    }
    if (argc == 2) {
        test_conversation_owner_native_image(argv[1]);
        test_conversation_cancel_native_image(argv[1]);
        test_pilot_foot_doors_native_image(argv[1]);
        test_pilot_foot_people_native_image(argv[1]);
        test_pilot_teleport_image(argv[1]);
        test_pilot_helm_image(argv[1]);
        test_mission_owners_native_image(argv[1]);
        test_mission_waypoint_native_image(argv[1]);
        test_offer_discovery_native_image(argv[1]);
        test_pilot_aim_native_image(argv[1]);
        test_pilot_aim_present_native_image(argv[1]);
        test_ui_missions_native_image(argv[1]);
    }
    if (argc == 2) {
        test_ui_trade_native_image(argv[1]);
    }
    if (argc == 2) {
        test_userdata_native_image(argv[1]);
    }
    if (argc == 2) {
        test_ui_faction_native_image(argv[1]);
    }
    if (argc == 2) {
        test_faction_present_native_image(argv[1]);
    }
    if (argc == 2) {
        test_escort_present_native_image(argv[1]);
    }
    if (argc == 2) {
        test_order_drag_native_image(argv[1]);
    }
    if (argc == 2) {
        test_player_colours_native_image(argv[1]);
    }
    if (argc == 2) {
        test_mode_tint_native_image(argv[1]);
    }
    if (argc == 2) {
        test_hud_events_native_image(argv[1]);
    }
    if (argc == 2) {
        test_render_stats_native_image(argv[1]);
    }
    if (argc == 2) {
        test_sound_census_native_image(argv[1]);
    }
    if (argc == 2) {
        test_ship_open_native_image(argv[1]);
    }
    if (argc == 2) {
        test_player_settings_native_image(argv[1]);
    }
    if (argc == 2) {
        test_nav_refresh_predicate_native_image(argv[1]);
    }
    if (argc == 2) {
        test_spline_phase_native_image(argv[1]);
    }
    if (argc == 2) {
        test_nav_search_native_image(argv[1]);
    }
    if (argc == 2) {
        test_path_transforms_native_image(argv[1]);
    }
    if (argc == 2) {
        test_body_pose_native_image(argv[1]);
    }
    if (argc == 2) {
        test_own_solver_native_image(argv[1]);
    }
    if (argc == 2) {
        test_join_native_image(argv[1]);
    }
    if (argc == 2) {
        test_cue_path_native_image(argv[1]);
    }
    if (argc == 2) {
        test_render_frames_native_image(argv[1]);
        test_render_display_native_image(argv[1]);
    }
    if (argc == 2) {
        test_render_midstep_native_image(argv[1]);
    }
    if (argc == 2) {
        test_ui_frames_native_image(argv[1]);
        test_ui_half_native_image(argv[1]);
    }
    if (argc == 2) {
        test_render_radar_native_image(argv[1]);
        test_render_shots_native_image(argv[1]);
        test_render_foot_native_image(argv[1]);
        test_foot_figure_native_image(argv[1]);
    }
    if (argc == 2) {
        test_own_throttle_native_image(argv[1]);
    }
    if (argc == 2) {
        test_unwind_native_image(argv[1]);
        test_save_lanes_native_image(argv[1]);
    }
    x4_build =
            0; /* the synthetic tests below build 9.00's layout; the image tests select the image's build (test_wq_build_enter) */
    test_mem_count();
    test_mem_session_release();
    test_code_protect();
    test_actor_registry_roles();
    char first[9] = "unchange", second[9] = "unchange";
    const char *prefix = "NGGO|2|test|1|61";
    assert(gate_permit_inputs("NGGO|2|test|1|61|02010000|01070100", prefix, 1, "02010000", first, second) ==
           1);
    assert(!strcmp(first, "02010000") && !strcmp(second, "01070100"));
    assert(gate_permit_inputs("NGGO|2|test|1|61|02010000|01070100", prefix, 2, "02010000", first, second) ==
           -1);
    assert(!gate_permit_inputs("NGGO|2|test|1|62|02010000|01070100", prefix, 1, "02010000", first, second));
    assert(!gate_permit_inputs("NGGO|2|test|1|61|02010000|0107010G", prefix, 1, "02010000", first, second));
    assert(!gate_permit_inputs("NGGO|2|test|1|61|02010000|01070100extra", prefix, 1, "02010000", first,
                               second));
    assert(!gate_permit_inputs("NGGO|2|test|1|61", prefix, 1, "02010000", first, second));
    test_wire_v3();
    const char *token = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const char *hash = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    assert(x4gate_start(0, 12345, token, 1000, hash) == 10);
    assert(x4gate_start(1, 12345, token, 1000, hash) == 11); /* Never patches a non-X4 process. */
    assert(!installed && !used);
    test_gate_start();
    test_boot_option_composition();
    assert(boot_next(0, 0) == 0 && boot_next(0, 1) == 0);
    assert(boot_next(1, 0) == 1 && boot_next(1, 1) == 2);
    assert(boot_next(2, 1) == 2 && boot_next(2, 0) == 3 && boot_next(3, 1) == 3);
    image = VirtualAlloc(NULL, 0x6fa9000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    test_status_builder();
    test_status_row(); /* first: the modules as the program starts them */
    test_status_dump("start");
    test_pilot_foot_agent();
    assert(image);
    assert(image);
    test_dock_shape_identity();
    test_dock_extra_shape_identity();
    test_world_identity();
    test_world_hash_semantics();
    test_world_reader_equivalence();
    test_snapshot_fixture();
    test_world_wait();
    test_ai_wait();
    test_path_determinism();
    test_path_det_restamp();
    test_path_det_player_orders();
    test_path_det_fast();
    test_travel_determinism();
    test_path_parallel();
    test_path_stamp();
    test_gravidar_overlap();
    test_gravidar_still_working();
    test_gravidar_shadow();
    test_gravidar_players();
    test_gravidar_turn();
    test_area_jobs();
    test_travel_snapshot();
    test_path_transforms();
    test_body_pose();
    test_path_perf_equivalence();
    { /* native_gate_full_speed: this process out of power throttling (Windows 10 1709+: execution speed; 11: and the timer),
       * read back with GetProcessInformation; a second call keeps the first answer. */
        const unsigned flags = full_speed_arm();
        assert((flags == 5u || flags == 1u) && full_speed_arm() == flags);
        typedef BOOL(WINAPI * get_fn)(HANDLE, int, LPVOID, DWORD);
        get_fn get =
                (get_fn)(void *)GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "GetProcessInformation");
        full_speed_state back = {1u, 0u, 0u};
        if (get && get(GetCurrentProcess(), 4, &back, sizeof(back))) {
            assert((back.ControlMask & 1u) && !(back.StateMask & 1u));
        }
        printf("full speed: power throttling off (flags %u) PASS\n", flags);
    }
    test_cpu_home();
    test_ai_schedule();
    test_event_order();
    test_desync_rings();
    test_gravidar_watch();
    test_speech_time();
    test_world_created();
    test_world_dead_zone();
    test_deflate();
    test_save_lanes();
    test_join();
    test_own_snap_scope();
#ifdef X4_RUST_BRIDGE
    test_own_snap_parts();
#endif
    test_speak_order();
    test_periodic_save();
    test_research_owner();
    test_world_nav_hash();
    test_join_body();
    test_runtime_ids();
    test_runtime_ids_recycle();
    test_id_maps();
    test_runtime_ids_local();
    test_runtime_ids_again();
    test_runtime_ids_again_evict();
    test_runtime_ids_again_many();
    test_runtime_ids_again_foreign();
    test_image_restore();
    test_again_values();
    test_players_drop();
    test_gravidar_time_again();
    test_gravidar_again_zero();
    test_join_ids();
    test_guidance_local();
    test_runtime_ids_ui_elements();
    test_runtime_ids_rows();
    test_render_rng();
    test_relay_host();
    test_digest();
    test_pins();
#ifndef X4MP_RUST_GATE
    test_pin_turns();
    test_check_split();
    test_owned_turns();
#endif
    test_verify();
    test_sites();
    test_gate_answers();
    test_gate_owned();
    test_sample_primitives();
    test_bullet_cadence();
    test_speak_timer();
    test_speech_language();
    test_speech_clock();
    test_speech_clock_again();
    test_cutscene_ready();
    test_cutscene_keep();
    test_nav_cadence();
    test_nav_probe_init();
    test_nav_player();
    test_nav_player_branch();
    test_nav_params_init();
    test_ship_sound();
    test_move_rng();
    test_ui_holds();
    test_view_events();
    test_map_specs();
    test_local_audio();
    test_local_audio_alert();
    test_pilot_collect();
    test_fpc_base();
    test_talk_look();
    test_head_own();
    test_head_own_judge();
    test_head_own_blur();
    test_head_own_tele();
    test_head_own_ext();
    test_head_own_stream();
    test_foot_figure();
    test_pilot_foot_transport();
    test_pilot_foot_doors();
    test_pilot_foot_door_why();
    test_pilot_foot_door_comes();
    test_pilot_foot_door_locks();
    test_pilot_foot_people();
    test_pilot_foot_people_look();
    test_pilot_helm();
    test_pilot_stand_seed();
    test_pilot_stand_settle();
    test_player_timer();
    test_hazard_check();
    test_warp_rng();
    test_island_order();
    test_solver_init();
    test_contact_orient();
    test_tempzone_order();
    test_gravidar_posts();
    test_gravidar_wide();
    test_gravidar_wide_sort();
    test_view_points();
    test_view_connect();
    test_view_rows();
    test_view_ui();
    test_view_source();
    test_view_mask();
    test_view_present();
    test_view_phantoms();
    test_sample_profile();
    test_attention_census();
    test_ui_keys();
    test_mass_traffic();
    test_mass_traffic_nowait();
    test_mass_traffic_quit();
    test_closed_window();
    test_player_gone();
    test_leave();
    test_step_watch();
    test_mass_traffic_pose();
    test_mass_traffic_early();
    test_gravidar_digest();
    test_attention_all();
    test_region_camera();
    test_rc_load_traffic();
    test_region_camera_poses();
    test_mining_near_core();
    test_rc_field_fill();
    test_rc_region_sim_views();
    test_rc_field_stores();
    test_rc_traffic_rows();
    test_rc_traffic_pass();
    test_rc_traffic_keep();
    test_rc_standins();
    test_field_scan();
    test_quiet_cells();
    test_view_scenes();
    test_weapon_fire();
    test_engine_rng();
    test_engine_event();
    test_portable_math();
    test_nav_refresh_predicate();
    test_nav_local_hold();
    test_body_look();
    test_body_parts();
    test_anim_clock();
    test_anim_clock_contexts();
    test_anim_clock_catch_up();
    test_anim_load();
    test_present_rng();
    test_fpc_seat();
    test_fpc_external();
    test_ui_plan_events();
    test_ui_codes();
#ifdef X4_RUST_BRIDGE
    {
        /* Whose a script is: every question of these tests asked both ways, and the answers alike. */
        uint64_t before[2], behind[2];
        x4_test_script_cuts(SCRIPT_CUT_OWNERS, &before);
        test_mission_owners();
        x4_test_script_cuts(0, &behind);
        assert(behind[0] > before[0] + 20 && behind[1] == before[1]);
    }
#else
    test_mission_owners();
#endif
    test_mission_owner_switch();
    test_mission_owner_hold();
    test_mission_owner_leaks();
    test_mission_owner_mods();
    test_mission_waypoint();
    test_offer_discovery();
    test_md_presentation();
    test_md_signal_carry();
    test_md_media();
    test_md_media_line();
    test_md_fullscreen();
    test_md_fullscreen_keys();
    test_md_menu_state();
    test_view_cameras();
    test_scan_long();
    test_timed_sweep();
    test_ctl_setpoint();
    test_start_hands();
    test_display_clock();
    test_display_clock_main();
    test_scan_mode();
    test_picture_wait();
    test_picture_fit();
    test_framegen_left();
    test_held_sound();
    test_scan_mode_hud();
    test_seta();
    test_park();
    test_pilot_deliver();
    test_pilot_place();
    test_shared_chains();
    test_shared_kinds();
    test_faction_notices();
    test_player_sound_stubs();
    test_player_sound_rules();
    test_hazard_click_rules();
    test_hazard_click_client();
    test_autopilot_bar();
    test_autopilot_hold();
    test_player_sound_play();
    test_anim_listeners();
    test_undock_screen();
    test_tempzone_local();
    test_zone_pending();
    test_near_page();
    test_unwind();
    test_faction_present();
    test_company_accounts();
    test_price_owner();
    test_escort_present();
    test_order_drag();
    test_player_colours();
    test_render_stats();
    test_sound_census();
    test_ship_open();
    test_hud_boxes();
    test_conversation_owner();
    test_conversation_gone();
    test_conversation_cancel();
    test_conversation_cancel_input();
    test_pilot_aim();
    test_pilot_aim_present();
    test_speech_local();
    test_input_feedback();
    test_spline_phase();
    test_nav_search();
    test_exact_reciprocal();
    test_area_range();
    test_fp_env();
    test_tick();
    test_fast_reads();
    test_path_budget_emit();
    test_decimal();
    test_event_rng();
    test_build_rng();
    test_ui_lazy();
    test_ui_exports();
    test_userdata();
    test_ui_compslot();
    test_ui_reload_hold();
    test_ui_reload_starts_again();
    test_ui_reload_wait();
    test_ui_reload_leave();
    test_loadout_order();
    test_order_canon();
    test_pick_order();
    test_macro_arena();
    test_economy_load();
    test_load_steer();
    test_load_keys();
    test_slot_walk();
    test_region_spawn();
    test_frame_word();
    test_motion_digest();
    test_physics_trace();
    test_shape_order();
    test_give_back();
    test_nav_octree();
    test_nav_octree_deadline();
    test_nav_octree_agreed();
    test_nav_octree_join_native();
    test_nav_mesh();
    test_nav_mesh_async();
    test_nav_mesh_split();
    test_character_play();
    test_character_play_apart();
    test_nav_octree_snapshot();
    /* The presented eye's default is the slot's own seat (players/camera/pilot_eye.h); the flows below run on images that are not
     * X4's, where the seat function is not callable: they keep the pose with D, test_pilot_eye covers the own seat. */
    assert(peye_own_seat == 1);
    peye_own_seat = 0;
    test_pilot_inputs();
    test_pilot_native_controls();
    test_pilot_stock();
    test_item_keys();
    test_pilot_slots();
    test_pilot_slot_made();
    test_gate_poll();
    test_gate_step();
    test_pdeath_cause();
    test_psuit_slots();
    test_pvehk_menu_conversation();
    test_pvehk_menu_undock();
    test_pdeath_release_held_foot();
    test_pilot_room_attention();
    test_pilot_player_attention();
    test_pilot_slots_post();
    test_pilot_slots_mine();
    test_pilot_slots_cockpit();
    test_pilot_join_players();
    test_pilot_join_tables();
    test_pilot_join_modules();
    test_pilot_join_attn();
    test_pilot_join_ofd_memory();
    test_join_passes();
    test_join_pctl();
    test_pilot_eye();
    test_pilot_walk_camera();
    test_pilot_hud_zone();
    test_pilot_hud_zone_events();
    test_pilot_hud_rooms();
    test_pilot_transit();
    test_pilot_transit_field();
    test_highway_players();
    test_dock_store();
    test_pilot_travel();
    test_ship_bodies();
    test_gate_sweep();
    test_turret_assist();
    test_turret_boot();
    test_hud_weapons();
    test_pilot_bomb();
    test_cover_slots();
    test_pilot_foot();
    test_pilot_foot_diag();
    test_pilot_foot_clock();
    test_crash_note();
    /* The interface's tests are written for sector loading off, where another identity under a number stops the
     * session; with it on that object is gone (uirep_resolve). The tests of that case switch it by themselves. */
    const uint32_t loading_was = x4perf_satt_mode_test(0);
    test_ui_replay();
    test_ui_guard();
    test_ui_build();
    test_ui_bulk();
    test_ui_missions();
    test_ui_trade();
    test_ui_faction();
    x4perf_satt_mode_test(loading_was);
    test_ui_construct();
    test_player_settings();
    test_pilot_predict();
    test_own_predict();
    test_pilot_early();
    test_input_times();
    test_pilot_fresh();
    test_own_solver();
    test_near_solver();
    test_render_ahead();
    test_own_solver_drawn();
    test_own_throttle();
    test_hit_claims();
    test_hit_native();
    test_hit_native_layout();
    test_hit_native_places();
#ifndef X4MP_RUST_HIT_NATIVE
    test_hit_native_key_index();
#endif
    test_pilot_fire();
    test_pilot_attack();
    test_virtual_players();
    test_vpl_regions_every_build();
    test_lookahead();
    test_render_frames();
    test_render_midstep();
    test_ui_frames();
    test_ui_half();
    test_adaptive();
    test_bulk_lane();
#ifdef X4_RUST_BRIDGE
    test_piece_lane();
#endif
    test_tick_rate();
    test_wire_crypto_gate();
    test_render_display();
    test_render_radar();
    test_render_radar_bars();
    test_render_shots();
    test_render_shots_far();
    test_render_shots_bend();
    test_render_foot();
    test_render_smooth();
    test_foot_predict();
    test_walk_smooth();
    test_foot_look();
    test_peer();
    assert(image);
    unsigned char radar_worker[0x7000] = {0};
    *(void **)radar_worker = X4P(0x2c68860);
    *(uint32_t *)(radar_worker + 0x40) = 2;
    *(uint32_t *)(radar_worker + 0x44) = 1;
    radar_worker[0x6988] = 1;
    InitializeCriticalSection((CRITICAL_SECTION *)(radar_worker + 0x6960));
    test_calls = 0;
    assert(gravidar_frame(test_gravidar_original, radar_worker, 1000));
    WaitForSingleObject(test_gravidar_thread, 1000);
    CloseHandle(test_gravidar_thread);
    assert(test_calls == 1 && gravidar_frames == 1 && gravidar_waits == 1 && !gravidar_timeouts &&
           !gravidar_in_frame);
    radar_worker[0x6988] = 0;
    assert(!gravidar_frame(test_gravidar_original, radar_worker, 0));
    assert(test_calls == 1 && gravidar_timeouts == 1 && !gravidar_in_frame);
    radar_worker[0x6988] = 1;
    *(uint32_t *)(radar_worker + 0x44) = 2;
    assert(!gravidar_wait(radar_worker, 0));
    *(uint32_t *)(radar_worker + 0x44) = 1;
    *(uint32_t *)(radar_worker + 0x40) = 0;
    assert(!gravidar_wait(radar_worker, 0));
    /* The step waits: STEP_PASS_WAIT_MS in every step, long after the load too; three of them end before the relay lets a busy player go
     * (120 s). A pass of 1.2 s is waited for at step 5,000; one that does not come ends the wait at its bound. */
    {
        uint64_t saved_issued = stats.issued;
        stats.issued = 5000;
        assert(STEP_WAIT_MS(1000) == 30000u && STEP_WAIT_MS(5000) == 30000u &&
               STEP_WAIT_MS(60000) == 60000u && 3u * STEP_PASS_WAIT_MS < 120000u);
        *(uint32_t *)(radar_worker + 0x40) = 2;
        radar_worker[0x6988] = 0;
        gravidar_timeouts = 0;
        HANDLE late = CreateThread(NULL, 0, test_gravidar_publish_late, radar_worker, 0, NULL);
        assert(late);
        ULONGLONG t0 = GetTickCount64();
        assert(gravidar_wait(radar_worker, STEP_WAIT_MS(1000)) && !gravidar_timeouts);
        assert(GetTickCount64() - t0 >= 1000);
        WaitForSingleObject(late, INFINITE);
        CloseHandle(late);
        radar_worker[0x6988] = 0;
        t0 = GetTickCount64();
        assert(!gravidar_wait(radar_worker, 300) && gravidar_timeouts == 1 && GetTickCount64() - t0 < 5000);
        stats.issued = saved_issued;
        radar_worker[0x6988] = 1;
    }
    DeleteCriticalSection((CRITICAL_SECTION *)(radar_worker + 0x6960));
    gravidar_frames = gravidar_waits = gravidar_timeouts = 0;
    test_calls = 0;
    assert(!gravidar_install(0, 0));
    gravidar_original_word = 123;
    gravidar_patched_word = 456;
    *(uint64_t *)(X4P(GRAVIDAR_WORD)) = 123;
    assert(gravidar_swap(123, 456) && !gravidar_swap(123, 789));
    gravidar_installed = 1;
    *(void **)(X4P(GRAVIDAR_UNIT_ENTRY)) = X4P(GRAVIDAR_UNIT_APPLY);
    assert(gravidar_unit_swap(X4P(GRAVIDAR_UNIT_APPLY), (void *)gravidar_unit));
    gravidar_unit_installed = 1;
    *(void **)(X4P(GRAVIDAR_UNIT_ENTRY)) = NULL;
    gravidar_restore();
    assert(!gravidar_restored && !gravidar_installed && gravidar_unit_installed &&
           !*(void **)(X4P(GRAVIDAR_UNIT_ENTRY)));
    *(void **)(X4P(GRAVIDAR_UNIT_ENTRY)) = (void *)gravidar_unit;
    gravidar_restore();
    assert(gravidar_restored && !gravidar_unit_installed);
    assert(!shield_refresh_native(NULL) && !shield_refresh_verified && !shield_refresh_calls);
    assert(!spline_install(0, 0) && !spline_installed);
    void *spline_original = X4P(SPLINE_UPDATE);
    memcpy(X4P(SPLINE_ENTRY), &spline_original, 8);
    assert(spline_swap(spline_original, (void *)spline_update));
    assert(!spline_swap(spline_original, NULL));
    spline_installed = 1;
    spline_restore();
    assert(spline_restored && !spline_installed && *(void **)(X4P(SPLINE_ENTRY)) == spline_original);
    uint64_t value = 0x1122334455667788ULL, changed = 0x11223344aabbccddULL;
    memcpy(X4P(WORD_RVA), &value, 8);
    assert(swap_word(value, changed));
    assert(*(uint64_t *)(X4P(WORD_RVA)) == changed);
    assert(!swap_word(value, 0));
    assert(*(uint64_t *)(X4P(WORD_RVA)) == changed);
    assert(swap_word(changed, value));
    memcpy(X4P(FLIGHT_CTOR), &value, 8);
    assert(flight_ctor_swap(value, changed));
    assert(!flight_ctor_swap(value, 0));
    flight_ctor_original_word = value;
    flight_ctor_patched_word = changed;
    flight_ctor_installed = 1;
    flight_restore();
    assert(flight_ctor_restored && !flight_ctor_installed && *(uint64_t *)(X4P(FLIGHT_CTOR)) == value);
    if (IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128)) {
        unsigned __int128 a = ((unsigned __int128)value << 64) | changed;
        unsigned __int128 b = ((unsigned __int128)changed << 64) | value;
        memcpy(X4P(0xef4610), &a, 16);
        assert(swap_path(a, b));
        assert(*(unsigned __int128 *)(X4P(0xef4610)) == b);
        assert(!swap_path(a, 0));
        assert(*(unsigned __int128 *)(X4P(0xef4610)) == b);
        assert(swap_path(b, a));
    }
    original_word = value;
    patched_word = changed;
    installed = 1;
    stats.active = 1;
    memcpy(X4P(WORD_RVA), &changed, 8);
    finish(1);
    assert(stats.restored && !installed && !stats.active && stats.reason == 1);
    installed = 1;
    stats.active = 1;
    stats.restored = 0;
    memcpy(X4P(WORD_RVA), &value, 8); /* A different owner has already changed it. */
    finish(3);
    assert(!stats.restored && !stats.active && installed);
    assert(*(uint64_t *)(X4P(WORD_RVA)) == value); /* Never overwrite a foreign patch. */
    test_gate_release();
    test_gate_finish();
    test_split_hold();
    test_gate_tick();
    *(unsigned short *)(X4P(0xfa3302)) = 0x0874;
    assert(swap_dt_branch(0x0874, 0x9066));
    assert(!swap_dt_branch(0x0874, 0));
    saved_dt_bits = value;
    fixed_dt_bits = changed;
    *(uint64_t *)(X4P(0x6adfc60)) = changed;
    dt_installed = 1;
    restore_dt();
    assert(dt_restored && !dt_installed);
    assert(*(uint64_t *)(X4P(0x6adfc60)) == value && *(unsigned short *)(X4P(0xfa3302)) == 0x0874);
    dt_installed = 1;
    dt_restored = 0;
    *(unsigned short *)(X4P(0xfa3302)) = 0xcccc;
    *(uint64_t *)(X4P(0x6adfc60)) = 0;
    restore_dt();
    assert(!dt_restored && dt_installed);
    assert(*(unsigned short *)(X4P(0xfa3302)) == 0xcccc && !*(uint64_t *)(X4P(0x6adfc60)));
    assert(flight_seed(1, 1, 1) != flight_seed(1, 2, 1));
    assert(flight_seed(1, 1, 1) != flight_seed(2, 1, 1));
    assert(flight_seed(1, 1, 1) != flight_seed(1, 1, 2));
    /* Legacy XOR packing made actor2/slot1 and actor1/slot2 identical. */
    assert(lockstep_seed(7, 1, 2, 1, 1, 0) != lockstep_seed(7, 1, 1, 2, 1, 0));
    assert(lockstep_seed(7, 1, 1, 0, 1, 0) != lockstep_seed(7, 1, 0, 1, 1, 0));
    assert(lockstep_seed(7, 1, 1, 1, 1, 0) != lockstep_seed(8, 1, 1, 1, 1, 0));
    assert(lockstep_seed(7, 1, 1, 1, 1, 0) != lockstep_seed(7, 1, 1, 0, 0, 0));
    assert(lockstep_seed(7, 1, 1, 1, 1, 0) != lockstep_seed(7, 1, 1, 1, 1, 1));
    *(void **)(X4P(FLIGHT_ENTRY)) = X4P(FLIGHT_UPDATE);
    assert(flight_swap(X4P(FLIGHT_UPDATE), (void *)flight_update));
    assert(!flight_swap(X4P(FLIGHT_UPDATE), NULL));
    flight_installed = 1;
    flight_restore();
    assert(flight_restored && !flight_installed);
    assert(*(void **)(X4P(FLIGHT_ENTRY)) == X4P(FLIGHT_UPDATE));
    flight_sample sample = {0};
    sample.calls = 1;
    uint64_t out1, out2;
    stats.issued = 14;
    flight_seeded = 1;
    flight_full = 1;
    test_rng = 111;
    flight_execute(test_flight_original, &sample, 3, &test_rng, NULL, &out1, 1.0f / 60.0f, 7.0, 1, 0);
    assert(test_rng == 111 && test_calls == 1 && test_cheap == 0);
    test_rng = 222;
    flight_execute(test_flight_original, &sample, 3, &test_rng, NULL, &out2, 1.0f / 60.0f, 7.0, 1, 0);
    assert(test_rng == 222 && test_calls == 2 && out1 == out2);
    flight_seeded = 0;
    flight_full = 0;
    flight_execute(test_flight_original, &sample, 3, &test_rng, NULL, &out2, 1.0f / 60.0f, 7.0, 1, 0);
    assert(test_rng == out2 && test_calls == 3 && test_cheap == 1);
    unsigned char context[0x200] = {0}, pilot[0x200] = {0}, ship[0x200] = {0}, script[0x80] = {0};
    *(void **)(context + 0x120) = pilot;
    *(void **)(pilot + 0x70) = ship;
    *(uint64_t *)(ship + 8) = 123;
    actor_components[2] = ship;
    actor_ids[2] = 123;
    assert(ai_actor(context) == 3);
    actor_ids[2] = 456;
    assert(ai_actor(context) == 0); /* Pointer reuse alone is not identity. */
    *(void **)(pilot + 0x70) = pilot;
    assert(ai_actor(context) == 0);
    *(void **)(context + 0xd8) = script;
    strcpy((char *)script + 0x10, "test.attack");
    *(uint64_t *)(script + 0x20) = 11;
    *(uint64_t *)(script + 0x28) = 15;
    char name[96];
    assert(ai_script(context, name) && !strcmp(name, "test.attack"));
    *(uint64_t *)(script + 0x20) = 96;
    assert(!ai_script(context, name));
    assert(!radar_install());
    *(void **)(X4P(RADAR_ENTRY)) = X4P(RADAR_HANDLER);
    assert(radar_swap(X4P(RADAR_HANDLER), (void *)radar_handler));
    assert(!radar_swap(X4P(RADAR_HANDLER), NULL));
    radar_installed = 1;
    radar_restore();
    assert(radar_restored && !radar_installed);
    *(uint64_t *)(script + 0x20) = 11;
    actor_ids[2] = 123;
    *(void **)(pilot + 0x70) = ship;
    test_radar_context = context;
    test_radar_source = ship;
    test_calls = 0;
    stats.active = 1;
    boot_phase = 3;
    ui_thread = GetCurrentThreadId();
    radar_execute(test_radar_original, context, ship, 1234, 0);
    assert(test_calls == 1 && radar_calls == 1 && radar_event_count == 1 && !radar_failures);
    assert(radar_events[0].actor == 3 && radar_events[0].source == 3 && radar_events[0].flags == 1234 &&
           radar_events[0].ordinal == 1 && radar_events[0].tick == stats.issued &&
           !strcmp(radar_events[0].script, "test.attack"));
    test_radar_source = NULL;
    radar_execute(test_radar_original, context, NULL, 1234, 0);
    assert(test_calls == 2 && radar_events[1].source == 0 && radar_events[1].ordinal == 2);
    radar_event_count = RADAR_EVENT_LIMIT;
    radar_execute(test_radar_original, context, NULL, 1234, 0);
    assert(test_calls == 3 && !radar_failures && radar_dropped == 1 &&
           radar_event_count == RADAR_EVENT_LIMIT);
    radar_dropped = 0;
    ui_thread = GetCurrentThreadId() + 1;
    radar_execute(test_radar_original, context, NULL, 1234, 0);
    assert(test_calls == 4 && radar_failures == 1 && radar_calls == 3);
    /* Play mode records nothing; another thread stays a stop, the serial radar key depends on it. */
    ui_thread = GetCurrentThreadId();
    gate_play_mode = 1;
    radar_event_count = 0;
    radar_execute(test_radar_original, context, NULL, 1234, 0);
    assert(test_calls == 5 && !radar_event_count && radar_calls == 4 && radar_failures == 1);
    gate_play_mode = 0;
    --radar_calls;
    test_calls = 4;
    ui_thread = GetCurrentThreadId() + 1;
    ui_thread = GetCurrentThreadId();
    radar_event_count = 0;
    radar_failures = 0;
    radar_calls = 0;
    actor_ids[2] = 456;
    radar_execute(test_radar_original, context, NULL, 1234, 0);
    assert(test_calls == 5 && !radar_calls && !radar_event_count && !radar_failures);
    actor_ids[2] = 123;
    test_calls = 0;
    test_rng = 100;
    unsigned char irq_exec[0x50] = {0};
    *(uint32_t *)(irq_exec + 0x38) = 0x66;
    *(uintptr_t *)(irq_exec + 0x40) = (uintptr_t)context + 0xa8;
    *(uint32_t *)(context + 0x18) = 0x506;
    *(uint64_t *)(context + 0x140) = 368;
    assert(interrupt_observe(test_interrupt_original, &test_rng, irq_exec, &test_calls, 11, 22, 1, 0) ==
           0x1234567812345678ULL);
    assert(test_calls == 1 && test_rng == 223 && interrupt_calls == 1 && interrupt_count == 1 &&
           !interrupt_failures);
    assert(interrupt_samples[0].actor == 3 && interrupt_samples[0].kind == 1 &&
           interrupt_samples[0].pc == 368 && interrupt_samples[0].begin == 11 &&
           interrupt_samples[0].end == 22 && interrupt_samples[0].rng_before == 100 &&
           interrupt_samples[0].rng_after == 223);
    interrupt_event_observe(test_interrupt_event_original, &test_rng, context, 0);
    assert(test_calls == 2 && test_rng == 457 && interrupt_calls == 2 &&
           interrupt_samples[1].flags_before == 0 && interrupt_samples[1].flags_after == 4);
    interrupt_seeded = 1;
    test_rng = 999;
    interrupt_actor_tick[2] = 0;
    interrupt_observe(test_interrupt_original, &test_rng, irq_exec, &test_calls, 11, 22, 1, 0);
    uint64_t irq_seed = interrupt_samples[2].rng_before, irq_after = interrupt_samples[2].rng_after;
    assert(test_rng == 999 && irq_after == irq_seed + 123 && interrupt_seeds == 1);
    test_rng = 12345;
    interrupt_actor_tick[2] = 0;
    interrupt_observe(test_interrupt_original, &test_rng, irq_exec, &test_calls, 11, 22, 1, 0);
    assert(test_rng == 12345 && interrupt_samples[3].rng_before == irq_seed &&
           interrupt_samples[3].rng_after == irq_after);
    interrupt_observe(test_interrupt_original, &test_rng, irq_exec, &test_calls, 11, 22, 1, 0);
    assert(test_rng == 12345 && interrupt_samples[4].rng_before != irq_seed && interrupt_seeds == 3);
    interrupt_seeded = 0;
    test_calls = 2;
    /* A full table stops recording and the game goes on; only the key that samples it stops the gate. */
    ifault_reset();
    interrupt_count = INTERRUPT_LIMIT;
    interrupt_event_observe(test_interrupt_event_original, &test_rng, context, 0);
    assert(test_calls == 3 && !interrupt_failures && interrupt_dropped == 1 && !ifault_total &&
           interrupt_count == INTERRUPT_LIMIT);
    interrupt_seeded = 1;
    interrupt_event_observe(test_interrupt_event_original, &test_rng, context, 0);
    assert(test_calls == 4 && interrupt_failures == 1 && interrupt_dropped == 2);
    interrupt_seeded = 0;
    /* Another thread: a fault with a row, and a stop only for that key. */
    interrupt_failures = 0;
    interrupt_count = 0;
    ifault_reset();
    ui_thread = GetCurrentThreadId() + 1;
    interrupt_event_observe(test_interrupt_event_original, &test_rng, context, 0);
    assert(test_calls == 5 && !interrupt_failures && ifault_counts[IFAULT_THREAD] == 1 && !interrupt_count);
    char fault_row[256];
    assert(ifault_row(0, fault_row, sizeof(fault_row)) > 0 && strstr(fault_row, "site=thread actor=3 "));
    assert(!ifault_row(1, fault_row, sizeof(fault_row)));
    ui_thread = GetCurrentThreadId();
    /* Play mode: nothing is recorded and nothing faults. */
    gate_play_mode = 1;
    interrupt_calls = 0;
    ifault_reset();
    interrupt_event_observe(test_interrupt_event_original, &test_rng, context, 0);
    assert(test_calls == 6 && !interrupt_count && !interrupt_calls && !ifault_total);
    gate_play_mode = 0;
    interrupt_count = 0;
    interrupt_failures = 0;
    interrupt_calls = 0;
    ifault_reset();
    unsigned char step_exec[0x40] = {0}, step_node[0x28] = {0};
    uintptr_t step_nodes[] = {(uintptr_t)step_node};
    uintptr_t step_program[] = {(uintptr_t)step_nodes, (uintptr_t)(step_nodes + 1)};
    *(void **)step_node = X4P(0x1000);
    *(void **)(X4P(0x1018)) = X4P(0x2000);
    *(unsigned *)(step_node + 0x10) = 17;
    *(void **)(step_exec + 0x10) = step_program;
    interrupt_sample step_parent = {0};
    step_parent.actor = 3;
    step_parent.ordinal = 42;
    interrupt_current = &step_parent;
    test_calls = 0;
    test_rng = 100;
    interrupt_step_observe(test_interrupt_step_original, step_exec, &test_rng);
    assert(test_calls == 1 && test_rng == 107 && interrupt_step_count == 1 && interrupt_step_calls == 1 &&
           !interrupt_failures);
    interrupt_step_sample *st = &interrupt_steps[0];
    assert(st->parent == 42 && st->actor == 3 && st->pc == 0 && st->next == 1 && st->type == 0x1000 &&
           st->action == 0x2000 && st->chance == 17 && st->flags_before == 0 && st->flags_after == 1 &&
           st->rng_before == 100 && st->rng_after == 107);
    assert(step_nodes[0] == (uintptr_t)step_node && *(unsigned *)(step_node + 0x10) == 17);
    /* Invalid program bounds still call the original once; the fault is named and nothing stops. */
    strcpy(step_parent.script, "test.script");
    interrupt_step_observe(test_interrupt_step_original, step_exec, &test_rng);
    assert(test_calls == 2 && !interrupt_failures && ifault_counts[IFAULT_STEP_READ] == 1);
    assert(ifault_row(0, fault_row, sizeof(fault_row)) > 0 &&
           strstr(fault_row, "site=step_read actor=3 pc=1 depth=0 script=test.script"));
    interrupt_current = NULL;
    interrupt_step_observe(test_interrupt_step_original, step_exec, &test_rng);
    assert(test_calls == 3 && interrupt_step_count == 2 && ifault_total == 1);
    interrupt_current = &step_parent;
    interrupt_step_count = INTERRUPT_STEP_LIMIT;
    interrupt_step_observe(test_interrupt_step_original, step_exec, &test_rng);
    assert(test_calls == 4 && !interrupt_failures && interrupt_step_dropped == 1 &&
           interrupt_step_count == INTERRUPT_STEP_LIMIT);
    /* With the key that samples these, the same read stops the gate, alike on every client. */
    interrupt_step_count = 2;
    interrupt_seeded = 1;
    interrupt_step_observe(test_interrupt_step_original, step_exec, &test_rng);
    assert(test_calls == 5 && interrupt_failures == 1 && ifault_counts[IFAULT_STEP_READ] == 2);
    interrupt_seeded = 0;
    /* The rows of one site are bounded, its count is not. */
    for (unsigned i = 0; i < 20; i++) {
        interrupt_fault(IFAULT_STEP_READ, 3, 1, 0, "x");
    }
    assert(ifault_counts[IFAULT_STEP_READ] == 22 && ifault_rows == IFAULT_ROWS_PER_SITE);
    char fault_status[1024];
    assert(ifault_status(fault_status, sizeof(fault_status)) > 0 && strstr(fault_status, "faults=22 ") &&
           strstr(fault_status, "sites=step_read:22"));
    interrupt_current = NULL;
    interrupt_step_count = 0;
    interrupt_step_calls = 0;
    interrupt_failures = 0;
    ifault_reset();
    unsigned char nested_exec[0x50] = {0}, nested_child[0x50] = {0};
    *(void **)(nested_exec + 0x10) = step_program;
    *(uint64_t *)(nested_exec + 0x18) = 1;
    *(uint32_t *)(nested_exec + 0x38) = 0x5d;
    memcpy(nested_child, nested_exec, sizeof(nested_child));
    interrupt_step_sample nested_step = {0};
    nested_step.ordinal = 77;
    interrupt_current = &step_parent;
    interrupt_step_active = &nested_step;
    test_nested_child = nested_child;
    test_rng = 100;
    test_calls = 0;
    nested_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38, &test_rng);
    assert(test_calls == 2 && test_rng == 122 && nested_action_count == 2 && nested_action_calls == 2 &&
           !interrupt_failures && !nested_current);
    assert(nested_actions[0].step == 77 && nested_actions[0].interrupt == 42 &&
           nested_actions[0].owner == 0x5d && nested_actions[0].depth == 1 && !nested_actions[0].parent &&
           nested_actions[0].before == 100 && nested_actions[0].after == 122);
    assert(nested_actions[1].parent == 1 && nested_actions[1].depth == 2 && nested_actions[1].before == 111 &&
           nested_actions[1].after == 122 && nested_actions[1].program == nested_actions[0].program &&
           nested_actions[1].pc == 0 && nested_actions[1].next == 2);
    interrupt_step_active = NULL;
    nested_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38, &test_rng);
    assert(test_calls == 3 && nested_action_calls == 2 && !interrupt_failures);
    interrupt_step_active = &nested_step;
    nested_action_count = NESTED_ACTION_LIMIT;
    nested_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38, &test_rng);
    assert(test_calls == 4 && !interrupt_failures && nested_action_dropped == 1 && nested_action_calls == 2);
    /* The observer's own checks, each named, none fatal. */
    nested_action_count = 0;
    ifault_reset();
    *(uint64_t *)(nested_exec + 0x18) = 1;
    nested_action_observe(test_nested_any_frame, step_node, nested_exec, nested_exec, &test_rng);
    assert(test_calls == 5 && !interrupt_failures && ifault_counts[IFAULT_ACTION_FRAME] == 1);
    *(uint64_t *)(nested_exec + 0x18) = 1;
    step_nodes[0] = (uintptr_t)step_exec;
    nested_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38, &test_rng);
    assert(test_calls == 6 && !interrupt_failures && ifault_counts[IFAULT_ACTION_READ] == 1);
    step_nodes[0] = (uintptr_t)step_node;
    interrupt_step_active = NULL;
    interrupt_current = NULL;
    nested_action_count = 0;
    nested_action_calls = 0;
    interrupt_failures = 0;
    ifault_reset();
    test_npc_names();
    test_npc_pilot();
    test_npc_provenance_early();
    test_interrupt_origin();
    test_npc_speech();
    test_npc_stub_abi(0);
    test_npc_stub_abi(1);
    test_npc_deadline_eligibility();
    test_npc_completion_lifetime();
    test_npc_ready_lifetime();
    *(uint64_t *)(nested_exec + 0x18) = 1;
    *(uintptr_t *)(nested_exec + 0x40) = 0;
    test_calls = 0;
    test_rng = 100;
    /* play26-long, reason 68 at tick 15547: nothing reads these rows without native_gate_npc_lifecycle or
     * native_gate_npc_diag, so nothing records them; past the limit is as good as before it. */
    uint64_t kept_options = boot_options;
    boot_options &= ~281474976710656ULL;
    npc_action_rows = 0;
    for (unsigned i = 0; i < NPC_ACTION_LIMIT + 76u; i += 4096) {
        npc_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38, &test_rng);
        assert(!npc_action_count && !npc_action_calls && !interrupt_failures && !ifault_total);
    }
    assert(test_calls == 5);
    test_calls = 0;
    /* With a reader: a full table loses rows and keeps the session. */
    npc_action_rows = 1;
    npc_action_count = NPC_ACTION_LIMIT;
    npc_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38, &test_rng);
    assert(test_calls == 1 && npc_action_dropped == 1 && !interrupt_failures &&
           npc_action_count == NPC_ACTION_LIMIT);
    npc_action_count = 0;
    test_calls = 0;
    test_rng = 100;
    ifault_reset();
    npc_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38, &test_rng);
    assert(test_calls == 1 && test_rng == 111 && npc_action_count == 1 && npc_action_calls == 1 &&
           !interrupt_failures && ifault_counts[IFAULT_NPC_NAME] == 1);
    assert(!npc_actions[0].named && !strcmp(npc_actions[0].cue, "unreadable"));
    assert(ifault_row(0, fault_row, sizeof(fault_row)) > 0 && strstr(fault_row, "site=npc_name") &&
           strstr(fault_row, "script=unreadable"));
    /* Play mode wins over a reader. */
    gate_play_mode = 1;
    npc_action_count = 0;
    npc_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38, &test_rng);
    assert(!npc_action_count);
    gate_play_mode = 0;
    ifault_reset();
    /* Always-installed observers must unwind even with NPC47/48 disabled.
     * Their previous pointers may be non-null; never just clear everything. */
    test_action_throw = 1;
    for (unsigned stop = 0; stop < 2; stop++) {
        for (unsigned path = 0; path < 3; path++) {
            stats.active = 1;
            test_action_stop = stop;
            test_calls = 0;
            test_nested_child = NULL;
            interrupt_failures = 0;
            ifault_reset();
            interrupt_step_count = nested_action_count = npc_action_count = 0;
            interrupt_step_calls = nested_action_calls = npc_action_calls = 0;
            *(uint64_t *)(step_exec + 0x18) = 0;
            *(uint64_t *)(nested_exec + 0x18) = 1;
            interrupt_current = &step_parent;
            interrupt_step_active = &nested_step;
            nested_action_sample old_nested = {0};
            nested_current = &old_nested;
            npc_action_sample old_npc = {0}, old_speech = {0};
            npc_current = &old_npc;
            npc_speech_owner = &old_speech;
            unsigned caught = 0;
            __try {
                if (path == 0) {
                    interrupt_step_observe(test_interrupt_step_original, step_exec, &test_rng);
                } else if (path == 1) {
                    nested_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38,
                                          &test_rng);
                } else {
                    npc_action_observe(test_nested_original, step_node, nested_exec, nested_exec + 0x38,
                                       &test_rng);
                }
            } __except (GetExceptionCode() == 0xe04d5044 ? EXCEPTION_EXECUTE_HANDLER
                                                         : EXCEPTION_CONTINUE_SEARCH) {
                caught = 1;
            }
            assert(caught && test_calls == 1 && !interrupt_failures && ifault_total &&
                   interrupt_current == &step_parent && interrupt_step_active == &nested_step &&
                   nested_current == &old_nested && npc_current == &old_npc &&
                   npc_speech_owner == &old_speech);
            if (path == 0) {
                assert(interrupt_step_count == 1 && !interrupt_steps[0].next &&
                       !interrupt_steps[0].rng_after);
            } else {
                assert(nested_action_count == 1 && !nested_actions[0].next && !nested_actions[0].after);
            }
            if (path == 2) {
                assert(npc_action_count == 1 && !npc_actions[0].state.next && !npc_actions[0].state.after);
            }
            interrupt_current = NULL;
            interrupt_step_active = NULL;
            nested_current = NULL;
            npc_current = NULL;
            npc_speech_owner = NULL;
        }
    }
    test_action_throw = test_action_stop = 0;
    stats.active = 1;
    interrupt_step_count = nested_action_count = 0;
    interrupt_step_calls = nested_action_calls = 0;
    npc_action_count = 0;
    npc_action_calls = 0;
    interrupt_failures = 0;
    ifault_reset();
    npc_action_rows = 0;
    boot_options = kept_options;
    nested_action_original = 123;
    nested_action_patched = 456;
    *(unsigned __int128 *)(X4P(NESTED_ACTION_WORD)) = 123;
    assert(nested_action_swap(123, 456));
    nested_action_installed = 1;
    *(unsigned __int128 *)(X4P(NESTED_ACTION_WORD)) = 789;
    assert(!nested_action_restore() && nested_action_installed);
    assert(*(unsigned __int128 *)(X4P(NESTED_ACTION_WORD)) == 789);
    *(unsigned __int128 *)(X4P(NESTED_ACTION_WORD)) = 456;
    assert(nested_action_restore() && !nested_action_installed);
    interrupt_step_original_word = 123;
    interrupt_step_patched_word = 456;
    *(uint64_t *)(X4P(INTERRUPT_STEP_ENTRY)) = 123;
    assert(interrupt_step_swap(123, 456));
    interrupt_step_installed = 1;
    *(uint64_t *)(X4P(INTERRUPT_STEP_ENTRY)) = 789;
    assert(!interrupt_step_restore() && interrupt_step_installed);
    assert(*(uint64_t *)(X4P(INTERRUPT_STEP_ENTRY)) == 789);
    *(uint64_t *)(X4P(INTERRUPT_STEP_ENTRY)) = 456;
    assert(interrupt_step_restore() && !interrupt_step_installed);
    interrupt_original_word = 0x1122334455667788ULL;
    interrupt_patched_word = 0x11909012345678e9ULL;
    *(uint64_t *)(X4P(INTERRUPT_ENTRY)) = interrupt_original_word;
    *(void **)(X4P(INTERRUPT_EVENT_ENTRY)) = X4P(INTERRUPT_EVENT_HANDLER);
    assert(interrupt_swap(interrupt_original_word, interrupt_patched_word));
    assert(interrupt_event_swap(X4P(INTERRUPT_EVENT_HANDLER), (void *)interrupt_event));
    interrupt_installed = interrupt_event_installed = 1;
    interrupt_restore();
    assert(interrupt_restored && !interrupt_installed && !interrupt_event_installed &&
           *(uint64_t *)(X4P(INTERRUPT_ENTRY)) == interrupt_original_word);
    *(uint64_t *)(X4P(INTERRUPT_ENTRY)) = 0x9999;
    interrupt_installed = 1;
    interrupt_restore();
    assert(!interrupt_restored && interrupt_installed && *(uint64_t *)(X4P(INTERRUPT_ENTRY)) == 0x9999);
    interrupt_installed = 0;
    stats.active = 0;
    boot_phase = 0;
    unsigned char radar_unit[0xc0] = {0};
    *(void **)radar_unit = X4P(0x2c67610);
    *(uint64_t *)(radar_unit + 8) = 321;
    actor_ids[11] = 321;
    InitializeCriticalSection((CRITICAL_SECTION *)(radar_unit + 0x18));
    *(double *)(radar_unit + 0xa8) = 4;
    *(double *)(radar_unit + 0xb0) = 5;
    *(double *)(radar_unit + 0xb8) = 3;
    assert(gravidar_initialize_unit(12, radar_unit, 7.0) && gravidar_inits == 1);
    assert(*(double *)(radar_unit + 0xa8) == 7.0 - 1.0 / 60.0 &&
           *(double *)(radar_unit + 0xb0) == 7.0 - 1.0 / 60.0 && *(double *)(radar_unit + 0xb8) == 7.0);
    assert(gravidar_initialize_unit(12, radar_unit, 8.0) && gravidar_inits == 1 &&
           *(double *)(radar_unit + 0xb8) == 7.0);
    /* Bounded radar snapshots preserve the native vectors and copy identities,
     * including contacts outside our twelve-ship fixture. */
    uint64_t radar_ids[] = {321, 999};
    uintptr_t radar_vector[] = {(uintptr_t)radar_ids, (uintptr_t)(radar_ids + 2), (uintptr_t)(radar_ids + 2)};
    gravidar_contacts radar_copy = {0};
    assert(gravidar_read_contacts(radar_vector, &radar_copy));
    assert(radar_copy.present && radar_copy.count == 2 && radar_copy.ids[0] == 321 &&
           radar_copy.ids[1] == 999);
    radar_ids[1] = 1234;
    assert(radar_copy.ids[1] == 999);
    radar_ids[1] = 999;
    /* A crowded unit is shown truncated: rows of a watched unit, not worth a stop. */
    static uint64_t crowded_ids[GRAVIDAR_CONTACT_LIMIT + 5];
    for (unsigned i = 0; i < GRAVIDAR_CONTACT_LIMIT + 5; i++) {
        crowded_ids[i] = i + 1;
    }
    uintptr_t crowded[] = {(uintptr_t)crowded_ids, (uintptr_t)(crowded_ids + GRAVIDAR_CONTACT_LIMIT + 5),
                           (uintptr_t)(crowded_ids + GRAVIDAR_CONTACT_LIMIT + 5)};
    gravidar_contacts_truncated = 0;
    assert(gravidar_read_contacts(crowded, &radar_copy));
    assert(radar_copy.present && radar_copy.count == GRAVIDAR_CONTACT_LIMIT &&
           radar_copy.ids[GRAVIDAR_CONTACT_LIMIT - 1] == GRAVIDAR_CONTACT_LIMIT &&
           gravidar_contacts_truncated == 1);
    uintptr_t invalid_vector[] = {radar_vector[0], radar_vector[0] + 8 * (GRAVIDAR_CONTACT_LIMIT + 1),
                                  radar_vector[0] + 8 * (GRAVIDAR_CONTACT_LIMIT + 1)};
    invalid_vector[1] = radar_vector[0] - 8;
    assert(!gravidar_read_contacts(invalid_vector, &radar_copy));
    invalid_vector[1] = radar_vector[0] + 1;
    assert(!gravidar_read_contacts(invalid_vector, &radar_copy));
    assert(gravidar_read_contacts(NULL, &radar_copy) && !radar_copy.present && !radar_copy.count);
    uintptr_t empty_vector[3] = {0};
    assert(gravidar_read_contacts(empty_vector, &radar_copy) && radar_copy.present && !radar_copy.count);
    unsigned char radar_result[0x40] = {0};
    memcpy(radar_result + 0x10, radar_vector, 24);
    memcpy(radar_unit + 0x68, radar_vector, 24);
    *(void **)(radar_unit + 0x98) = radar_vector;
    *(void **)(radar_unit + 0xa0) = empty_vector;
    gravidar_sample radar_observed = {0};
    assert(gravidar_snapshot_contacts(&radar_observed, radar_unit, radar_result, 0));
    assert(gravidar_snapshot_contacts(&radar_observed, radar_unit, radar_result, 1));
    assert(radar_observed.contacts[0].count == 2 && radar_observed.contacts[1].count == 2 &&
           radar_observed.contacts[2].count == 2 && radar_observed.contacts[3].count == 0 &&
           radar_observed.contacts[4].count == 2 && radar_observed.contacts[5].count == 2 &&
           radar_observed.contacts[6].present && !radar_observed.contacts[6].count &&
           radar_observed.contacts[7].present);
    assert(!memcmp(radar_unit + 0x68, radar_vector, 24) && !memcmp(radar_result + 0x10, radar_vector, 24) &&
           radar_ids[1] == 999);
    radar_ids[1] = 0;
    assert(!gravidar_read_contacts(radar_vector, &radar_copy));
    radar_ids[1] = 999;
    /* A hot joiner's fixture actor: registered, its times as loaded (the session wrote its start times at tick 1). */
    gravidar_initialized[11] = NULL;
    *(double *)(radar_unit + 0xa8) = 4;
    *(double *)(radar_unit + 0xb0) = 5;
    *(double *)(radar_unit + 0xb8) = 3;
    assert(gravidar_initialize_unit_with(12, radar_unit, 9.0, 1) && gravidar_initialized[11] == radar_unit &&
           gravidar_kept == 1 && gravidar_inits == 1);
    assert(*(double *)(radar_unit + 0xa8) == 4 && *(double *)(radar_unit + 0xb0) == 5 &&
           *(double *)(radar_unit + 0xb8) == 3);
    assert(gravidar_initialize_unit_with(12, radar_unit, 9.0, 1) && gravidar_kept == 1);
    gravidar_kept = 0;
    *(uint64_t *)(radar_unit + 8) = 322;
    assert(!gravidar_initialize_unit(12, radar_unit, 7.0));
    DeleteCriticalSection((CRITICAL_SECTION *)(radar_unit + 0x18));
    gravidar_inits = 0;
    gravidar_initialized[11] = NULL;
    actor_ids[11] = 0;
    gravidar_sample grs = {0};
    grs.calls = 1;
    gravidar_seeded = 1;
    test_calls = 0;
    test_rng = 111;
    gravidar_execute(test_gravidar_unit_original, &grs, 3, &test_rng, &out1, &test_calls, &test_rng);
    assert(test_calls == 1 && test_rng == 111 && grs.rng_after == out1);
    test_rng = 222;
    gravidar_execute(test_gravidar_unit_original, &grs, 3, &test_rng, &out2, &test_calls, &test_rng);
    assert(test_calls == 2 && test_rng == 222 && out1 == out2);
    gravidar_seeded = 0;
    gravidar_execute(test_gravidar_unit_original, &grs, 3, &test_rng, &out2, &test_calls, &test_rng);
    assert(test_calls == 3 && test_rng == out2);
    if (IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128)) {
        ai_original_word = 1;
        ai_patched_word = 2;
        *(unsigned __int128 *)(X4P(AI_WORD)) = 1;
        assert(ai_swap(1, 2));
        assert(!ai_swap(1, 3));
        ai_installed = 1;
        ai_restore();
        assert(ai_restored && !ai_installed && *(unsigned __int128 *)(X4P(AI_WORD)) == 1);
    }
    ai_sample ais = {0};
    ais.calls = 1;
    ais.script_hash = 123;
    ais.pc_before = 5;
    ai_seeded = 1;
    test_rng = 111;
    test_calls = 0;
    ai_execute(test_ai_original, &ais, 2, &test_rng, &out1);
    assert(test_calls == 1 && test_rng == 111);
    test_rng = 222;
    ai_execute(test_ai_original, &ais, 2, &test_rng, &out2);
    assert(test_calls == 2 && test_rng == 222 && out1 == out2);
    ai_seeded = 0;
    ai_execute(test_ai_original, &ais, 2, &test_rng, &out2);
    assert(test_calls == 3 && test_rng == out2);
    agent_original_rel = 123;
    agent_patched_rel = 456;
    *(int32_t *)(X4P(AGENT_REL)) = 123;
    X4P(AGENT_REL - 1)[0] = 0xe8;
    X4P(AGENT_REL + 4)[0] = 0xab;
    assert(agent_swap(123, 456) && !agent_swap(123, 789));
    assert(X4P(AGENT_REL - 1)[0] == 0xe8 && X4P(AGENT_REL + 4)[0] == 0xab);
    agent_installed = 1;
    agent_restore();
    assert(agent_restored && !agent_installed && *(int32_t *)(X4P(AGENT_REL)) == 123);
    agent_sample ags = {0};
    ags.calls = 1;
    agent_seeded = 1;
    agent_full = 1;
    test_rng = 111;
    test_calls = 0;
    agent_execute(test_agent_original, &ags, 3, &test_rng, NULL, &out1, 1.0f / 60.0f, 7.0, 1);
    assert(test_calls == 1 && test_rng == 111 && test_cheap == 0);
    test_rng = 222;
    agent_execute(test_agent_original, &ags, 3, &test_rng, NULL, &out2, 1.0f / 60.0f, 7.0, 1);
    assert(test_calls == 2 && test_rng == 222 && out1 == out2);
    agent_full = agent_seeded = 0;
    agent_execute(test_agent_original, &ags, 3, &test_rng, NULL, &out2, 1.0f / 60.0f, 7.0, 1);
    assert(test_calls == 3 && test_rng == out2 && test_cheap == 1);
    unsigned char object[0x208] = {0}, ctrl[0x38] = {0}, path_agent[0xf18] = {0};
    actor_components[0] = object;
    actor_ids[0] = 123;
    *(uint64_t *)(object + 8) = 123;
    *(void **)(object + 0x200) = ctrl;
    *(void **)ctrl = X4P(0x2c51158);
    *(void **)(ctrl + 0x30) = path_agent + 0xad0;
    assert(agent_identity(0, path_agent));
    *(uint64_t *)(object + 8) = 456;
    assert(!agent_identity(0, path_agent));
    *(uint64_t *)(object + 8) = 123;
    *(void **)(ctrl + 0x30) = path_agent + 0xad8;
    assert(!agent_identity(0, path_agent));
    *(void **)(X4P(SHIP_ENTRY)) = X4P(SHIP_MOVE);
    assert(ship_swap(X4P(SHIP_MOVE), (void *)ship_move) && !ship_swap(X4P(SHIP_MOVE), NULL));
    ship_owned_slots = 1;
    ship_installed = 1;
    ship_restore();
    assert(ship_restored && !ship_installed && *(void **)(X4P(SHIP_ENTRY)) == X4P(SHIP_MOVE));
    *(void **)(X4P(SHIP_XL_ENTRY)) = object;
    assert(!ship_install_slots() && !ship_installed && !ship_owned_slots && ship_restored);
    assert(*(void **)(X4P(SHIP_ENTRY)) == X4P(SHIP_MOVE) && *(void **)(X4P(SHIP_XL_ENTRY)) == object);
    *(void **)(X4P(SHIP_XL_ENTRY)) = X4P(SHIP_MOVE);
    assert(ship_install_slots() && ship_owned_slots == 3 && !ship_install_slots());
    *(void **)(X4P(SHIP_ENTRY)) = object;
    ship_restore();
    assert(!ship_restored && ship_installed && ship_owned_slots == 1 &&
           *(void **)(X4P(SHIP_ENTRY)) == object);
    assert(*(void **)(X4P(SHIP_XL_ENTRY)) ==
           X4P(SHIP_MOVE)); /* Restore other owned slot despite first conflict. */
    *(void **)(X4P(SHIP_ENTRY)) = (void *)ship_move;
    ship_restore();
    assert(ship_restored && !ship_installed && !ship_owned_slots);
    ship_sample ships = {0};
    ships.calls = 1;
    ship_seeded = 1;
    test_rng = 111;
    test_calls = 0;
    ship_execute(test_ai_original, &ships, 6, &test_rng, &out1);
    assert(test_calls == 1 && test_rng == 111);
    test_rng = 222;
    ship_execute(test_ai_original, &ships, 6, &test_rng, &out2);
    assert(test_calls == 2 && test_rng == 222 && out1 == out2);
    ship_seeded = 0;
    ship_execute(test_ai_original, &ships, 6, &test_rng, &out2);
    assert(test_calls == 3 && test_rng == out2);
    test_calls = 0;
    assert(!params_once(test_params_original, 0, &test_rng, &test_calls));
    assert(params_once(test_params_original, 1, &test_rng, &test_calls));
    assert(params_once(test_params_original, 1, &test_rng, &test_calls));
    assert(test_calls == 1 && params_calls == 1);
    *(void **)(X4P(WEAPON_ENTRY)) = X4P(WEAPON_MOVE);
    assert(weapon_swap(0, X4P(WEAPON_MOVE), (void *)weapon_move) && !weapon_swap(0, X4P(WEAPON_MOVE), NULL));
    weapon_installed = 1;
    weapon_restore();
    assert(weapon_restored && !weapon_installed && *(void **)(X4P(WEAPON_ENTRY)) == X4P(WEAPON_MOVE));
    *(void **)(X4P(weapon_entries[1])) = X4P(WEAPON_MOVE);
    assert(weapon_swap(1, X4P(WEAPON_MOVE), (void *)weapon_move));
    weapon_installed = 2;
    assert(weapon_owned());
    *(void **)(X4P(weapon_entries[1])) = NULL;
    assert(!weapon_owned());
    weapon_restore();
    assert(!weapon_restored && weapon_installed == 2);
    *(void **)(X4P(weapon_entries[1])) = (void *)weapon_move;
    weapon_restore();
    assert(weapon_restored && !weapon_installed);
    weapon_sample ws = {0};
    ws.calls = 1;
    weapon_seeded = 1;
    test_rng = 111;
    test_calls = 0;
    weapon_context = &weapon_samples[0][0];
    weapon_context_actor = 1;
    weapon_context_slot = 1;
    weapon_execute(test_ai_original, &ws, 6, 2, &test_rng, &out1);
    assert(test_calls == 1 && test_rng == 111);
    assert(weapon_context == &weapon_samples[0][0] && weapon_context_actor == 1 && weapon_context_slot == 1);
    test_rng = 222;
    weapon_execute(test_ai_original, &ws, 6, 2, &test_rng, &out2);
    assert(test_calls == 2 && test_rng == 222 && out1 == out2);
    weapon_execute(test_ai_original, &ws, 6, 3, &test_rng, &out2);
    assert(out1 != out2 && test_rng == 222);
    weapon_seeded = 0;
    weapon_execute(test_ai_original, &ws, 6, 2, &test_rng, &out2);
    assert(test_calls == 4 && test_rng == out2);
    unsigned char gun[0x80] = {0};
    *(void **)gun = X4P(0x2b68278);
    *(uint64_t *)(gun + 8) = 789;
    *(void **)(gun + 0x70) = object;
    assert(weapon_register(gun, 789, 1, 2));
    assert(weapon_register(gun, 789, 1, 2));
    assert(weapon_registered == 1);
    assert(!weapon_register(gun, 789, 1, 3));
    assert(!weapon_register(gun, 789, 2, 2));
    assert(!weapon_register(gun, 790, 1, 2));
    assert(!weapon_register(gun, 789, 0, 2));
    assert(!weapon_register(gun, 789, 1, 33));
    *(uint64_t *)(object + 8) = 999;
    assert(!weapon_register(gun, 789, 1, 2));
    if (IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128)) {
        params_original_word = ((unsigned __int128)0x4857515355415241ULL << 64) | 1;
        params_patched_word = ((unsigned __int128)0x4890000000000000ULL << 64) | 2;
        *(unsigned __int128 *)(X4P(PARAMS_ENTRY)) = params_original_word;
        assert(params_swap(params_original_word, params_patched_word));
        assert(!params_swap(params_original_word, 0));
        params_installed = 1;
        params_restore();
        assert(params_restored && !params_installed);
        assert(*(unsigned __int128 *)(X4P(PARAMS_ENTRY)) == params_original_word);
        assert(X4P(PARAMS_ENTRY + 15)[0] == 0x48);
    }
    *(void **)(X4P(NAV_ENTRY)) = X4P(NAV_MOVE);
    assert(nav_swap(X4P(NAV_MOVE), (void *)nav_move));
    assert(!nav_swap(X4P(NAV_MOVE), NULL));
    nav_installed = 1;
    nav_restore();
    assert(nav_restored && !nav_installed && *(void **)(X4P(NAV_ENTRY)) == X4P(NAV_MOVE));
    nav_sample ns = {0};
    ns.calls = 1;
    nav_seeded = nav_initial_refresh = 1;
    unsigned char nav_object[0xd8] = {0};
    *(double *)(nav_object + 0xd0) = 20.0;
    test_rng = 111;
    test_calls = 0;
    nav_execute(test_nav_original, &ns, 1, &test_rng, nav_object, 7.0);
    out1 = *(uint64_t *)nav_object;
    assert(test_calls == 1 && test_rng == 111 && ns.initialized == 1 && nav_inits == 1);
    assert(*(double *)(nav_object + 0xd0) == 7.0 - 1.0 / 60.0);
    *(double *)(nav_object + 0xd0) = 21.0;
    test_rng = 222;
    nav_execute(test_nav_original, &ns, 1, &test_rng, nav_object, 7.0);
    assert(out1 == *(uint64_t *)nav_object && test_rng == 222);
    assert(ns.initialized == 0 && nav_inits == 1 && *(double *)(nav_object + 0xd0) == 21.0);
    nav_seeded = 0;
    nav_execute(test_nav_original, &ns, 1, &test_rng, nav_object, 7.0);
    assert(test_rng == *(uint64_t *)nav_object);
    unsigned char health_object[0x298] = {0}, group[0xa8] = {0}, group_copy[0xa8];
    char shield[192];
    assert(shield_state(health_object, shield) && !strcmp(shield, "none"));
    *(void **)(health_object + 0x290) = group;
    assert(!shield_state(health_object, shield));
    *(void **)(group + 0x90) = X4P(0x2b19700);
    *(void **)(group + 0x98) = group;
    *(uintptr_t *)(group + 0x10) = 8;
    *(uintptr_t *)(group + 0x18) = 24;
    *(double *)(group + 0x68) = 2.5;
    memcpy(group_copy, group, sizeof(group));
    assert(shield_state(health_object, shield));
    assert(!strncmp(shield, "4004000000000000", 16) && !memcmp(group_copy, group, sizeof(group)));
    *(uintptr_t *)(group + 0x18) = 7;
    assert(!shield_state(health_object, shield));
    /* world hash shields: scene2's 6f27e (value 1156.6 at 3.08, max 1196, delay 15, rate 1 x 50, one generator) is full
     * from about 18.866; client 1's UI had left it at value=max, time=0. Both hash alike once full, and only then. */
    {
        *(uintptr_t *)(group + 0x18) = 16;
        uint64_t v = 0x40921278d4fdf3b6ULL, c = 0x4008aaa8eb463498ULL;
        double max = 1196.0, delay = 15.0;
        float r = 1.0f, f = 50.0f;
        memcpy(group + 0x68, &v, 8);
        memcpy(group + 0x70, &c, 8);
        memcpy(group + 0x40, &max, 8);
        memcpy(group + 0x48, &delay, 8);
        memcpy(group + 0x28, &r, 4);
        memcpy(group + 0x50, &f, 4);
        *(void **)(group + 0x78) = group + 0x90;
        char raw[192], canon[192], ui[192];
        double before = 18.87, after = 18.88;
        assert(shield_state(health_object, raw) && shield_state_at(health_object, canon, &before) &&
               !strcmp(raw, canon) && !shield_canonical_count);
        assert(shield_state_at(health_object, canon, &after) && strcmp(raw, canon) &&
               shield_canonical_count == 1);
        assert(!strncmp(canon, "4092b000000000000000000000000000", 32) && !strcmp(canon + 32, raw + 32));
        uint64_t v2;
        memcpy(&v2, group + 0x68, 8);
        assert(v2 == v); /* nothing written */
        uint64_t full = 0x4092b00000000000ULL, zero = 0;
        memcpy(group + 0x68, &full, 8);
        memcpy(group + 0x70, &zero, 8);
        assert(shield_state(health_object, ui) && !strcmp(ui, canon) &&
               shield_state_at(health_object, ui, &after) && !strcmp(ui, canon) &&
               shield_canonical_count == 1);
        memcpy(group + 0x68, &v, 8);
        memcpy(group + 0x70, &c, 8);
        /* The getters: modifiers scale max (+0x18), delay (+0x1c) and rate (+0x20); generators divide delay and rate. */
        double m = 0;
        const float none[3] = {1, 1, 1}, slow[3] = {1.0f, 2.0f, 0.5f};
        assert(!shield_full_at(1156.6, 3.08, 1196, 15, 1, 50, 1, none, 18.80, &m) &&
               shield_full_at(1156.6, 3.08, 1196, 15, 1, 50, 1, none, 18.87, &m) && m == 1196.0);
        assert(!shield_full_at(1156.6, 3.08, 1196, 15, 1, 50, 1, slow, 34.0, &m) &&
               shield_full_at(1156.6, 3.08, 1196, 15, 1, 50, 1, slow, 34.7, &m));
        assert(!shield_full_at(1156.6, 3.08, 1196, 15, 1, 50, 2, none, 10.0, &m) &&
               !shield_full_at(1156.6, 3.08, 1196, 15, 1, 50, 2, none, 12.0, &m) &&
               shield_full_at(1156.6, 3.08, 1196, 15, 1, 50, 2, none, 12.2, &m));
        assert(shield_full_at(1156.6, 3.08, 1196, 15, 1, 50, 0, none, 4.0,
                              &m)); /* no generator: no delay, the rate undivided */
        assert(shield_full_at(1196.0, 3.08, 1196, 15, 1, 50, 1, none, 99.0, &m) && m == 1196.0 &&
               shield_full_at(1196.0, 3.08, 1196, 15, 1, 50, 1, none, 1.0, &m) &&
               !shield_full_at(0, 0, 0, 15, 1, 50, 1, none, 99.0,
                               &m)); /* already full (any time: the changed time is no state), no maximum */
        assert(!shield_full_at(1156.6, 3.08, 1196, 15, 0.00005f, 1, 1, none, 1e9, &m)); /* no recharge */
        assert(!shield_full_at(NAN, 3.08, 1196, 15, 1, 50, 1, none, 99.0, &m) &&
               !shield_full_at(1156.6, 3.08, 1196, 15, 1, 50, 1, none, NAN, &m));
        /* The source must be the group's ShieldRechargeSource. */
        *(void **)(group + 0x78) = group;
        assert(!shield_state_at(health_object, canon, &after));
        *(void **)(health_object + 0x290) = NULL;
        assert(shield_state_at(health_object, canon, &after) && !strcmp(canon, "none"));
        *(void **)(health_object + 0x290) = group;
        shield_canonical = 0;
        shield_canonical_count = 0;
    }
    unsigned char dock_controller[0x130] = {0}, dock_copy[0x130];
    char dock_text[512], dock_before[512];
    *(void **)dock_controller = X4P(DOCK_CONTROLLER_VTABLE);
    *(void **)(dock_controller + 0x70) = health_object;
    *(double *)(dock_controller + 0x60) = 7.0;
    *(unsigned *)(dock_controller + 0x120) = 1;
    dock_controller[0x124] = 1;
    memcpy(dock_copy, dock_controller, sizeof(dock_copy));
    assert(dock_controller_state(dock_controller, health_object, dock_text) && strlen(dock_text) == 377);
    assert(!memcmp(dock_copy, dock_controller, sizeof(dock_copy)));
    strcpy(dock_before, dock_text);
    *(unsigned *)(dock_controller + 0x2c) = 0x7fc00000; /* vector padding is not a coordinate */
    assert(dock_controller_state(dock_controller, health_object, dock_text) &&
           !strcmp(dock_before, dock_text));
    *(double *)(dock_controller + 0x60) = 8.0;
    assert(dock_controller_state(dock_controller, health_object, dock_text) &&
           strcmp(dock_before, dock_text));
    assert(!dock_controller_state(dock_controller, NULL, dock_text));
    *(unsigned *)(dock_controller + 0x24) = 0x7fc00000;
    assert(!dock_controller_state(dock_controller, health_object, dock_text));
    *(unsigned *)(dock_controller + 0x24) = 0;
    dock_controller[0x124] = 2;
    assert(!dock_controller_state(dock_controller, health_object, dock_text));
    dock_controller[0x124] = 1;
    *(void **)dock_controller = NULL;
    assert(!dock_controller_state(dock_controller, health_object, dock_text));
    *(void **)dock_controller = X4P(UNDOCK_CONTROLLER_VTABLE);
    assert(dock_controller_state(dock_controller, health_object, dock_text) && strlen(dock_text) == 233 &&
           !strncmp(dock_text, "UNDOCKCTL_1:", 11));
    strcpy(dock_before, dock_text);
    *(float *)(dock_controller + 0x84) = 2.0f;
    assert(dock_controller_state(dock_controller, health_object, dock_text) &&
           strcmp(dock_before, dock_text));
    dock_controller[0xc4] = 2;
    assert(!dock_controller_state(dock_controller, health_object, dock_text));
    *(void **)(X4P(VELOCITY_ENTRY)) = X4P(VELOCITY_MOVE);
    assert(velocity_swap(X4P(VELOCITY_MOVE), (void *)velocity_move));
    assert(!velocity_swap(X4P(VELOCITY_MOVE), NULL));
    velocity_installed = 1;
    velocity_restore();
    assert(velocity_restored && !velocity_installed);
    unsigned char velocity_slots[0x340] = {0};
    uint32_t velocities[8];
    *(void **)(ctrl + 0x30) = velocity_slots;
    *(unsigned *)(X4P(0x38f4ee4)) = 1;
    *(unsigned *)(velocity_slots + 0x1a0 + 0x40) = 0x3f800000;
    assert(velocity_state(ctrl, velocities) && velocities[0] == 0x3f800000);
    *(unsigned *)(X4P(0x38f4ee4)) = 2;
    assert(!velocity_state(ctrl, velocities));
    char body_text[1024];
    assert(body_state(health_object, 0, body_text) && !strcmp(body_text, "none"));
    assert(!body_state(health_object, 2, body_text));
    unsigned char record[0x80] = {0}, xb[0x10] = {0}, scene[0x28] = {0}, system[0x1c0] = {0},
                  iface[0x10] = {0};
    unsigned char manager[0x18] = {0}, body[0x80] = {0}, motion[0x80] = {0};
    void *body_array[1] = {body};
    *(void **)(health_object + 0x260) = record;
    *(void **)record = health_object;
    *(void **)(record + 0x10) = xb;
    *(void **)(record + 0x18) = scene;
    *(void **)(scene + 0x20) = system;
    *(void **)(system + 0x1b8) = iface;
    *(void **)(iface + 8) = manager;
    *(uint64_t *)manager = 1;
    *(void **)(manager + 0x10) = body_array;
    *(void **)(body + 0x48) = motion;
    *(void **)(body + 0x50) = record;
    assert(body_state(health_object, 0, body_text));
    { /* The text is the per-word %08x layout (hex_words keeps it byte for byte). */
        for (unsigned i = 0; i < 8; i++) {
            ((uint32_t *)body)[i] = 0x01234567u * (i + 1);
            ((uint32_t *)(record + 0x40))[i] = 0xfedcba98u - i;
            ((uint32_t *)(record + 0x60))[i] = i * 0x11111111u;
        }
        for (unsigned i = 0; i < 32; i++) {
            ((uint32_t *)motion)[i] = 0x9e3779b9u * (i + 3);
        }
        for (unsigned i = 0; i < 8; i++) {
            if (i != 4) {
                ((uint32_t *)(body + 0x60))[i] = 0xa5a5a5a5u ^ i;
            }
        }
        *(uint32_t *)(record + 0x38) = 0x2a;
        char expected[1024];
        int n = snprintf(expected, sizeof(expected), "flags=%08x shape_due=%016llx body_id=%08x pose=", 0x2au,
                         0ULL, 0u);
        for (unsigned i = 0; i < 8; i++) {
            n += snprintf(expected + n, sizeof(expected) - (size_t)n, "%08x", ((uint32_t *)body)[i]);
        }
        n += snprintf(expected + n, sizeof(expected) - (size_t)n, " motion=");
        for (unsigned i = 0; i < 32; i++) {
            n += snprintf(expected + n, sizeof(expected) - (size_t)n, "%08x", ((uint32_t *)motion)[i]);
        }
        n += snprintf(expected + n, sizeof(expected) - (size_t)n, " pre=");
        for (unsigned i = 0; i < 8; i++) {
            n += snprintf(expected + n, sizeof(expected) - (size_t)n, "%08x",
                          ((uint32_t *)(record + 0x40))[i]);
        }
        n += snprintf(expected + n, sizeof(expected) - (size_t)n, " delta=");
        for (unsigned i = 0; i < 8; i++) {
            n += snprintf(expected + n, sizeof(expected) - (size_t)n, "%08x",
                          ((uint32_t *)(record + 0x60))[i]);
        }
        n += snprintf(expected + n, sizeof(expected) - (size_t)n, " meta=");
        for (unsigned i = 0; i < 8; i++) {
            n += snprintf(expected + n, sizeof(expected) - (size_t)n, "%08x",
                          i == 4 ? 0u : ((uint32_t *)(body + 0x60))[i]);
        }
        int at = n;
        n += snprintf(expected + n, sizeof(expected) - (size_t)n,
                      " shape=ffff/ffff:-1"); /* no shape at Body+0x40 */
        assert(body_state(health_object, 0, body_text) && !strcmp(body_text, expected));
        /* X4's decorated user shape (type 2, subtype 0x11) over a compound (type 1) of 31 sub-shapes: Linux's Argon body1 */
        unsigned char shape[0x28] = {0}, inner[0x58] = {0};
        shape[0x18] = 0x02;
        shape[0x19] = 0x11;
        *(void **)(shape + 0x20) = inner;
        inner[0x18] = 0x01;
        inner[0x19] = 0x08;
        *(uint64_t *)(inner + 0x50) = 31;
        *(void **)(body + 0x40) = shape;
        snprintf(expected + at, sizeof(expected) - (size_t)at, " shape=0211/0108:31");
        assert(body_state(health_object, 0, body_text) && !strcmp(body_text, expected));
        shape[0x18] = 0x05; /* not decorated: no inner shape */
        snprintf(expected + at, sizeof(expected) - (size_t)at, " shape=0511/ffff:-1");
        assert(body_state(health_object, 0, body_text) && !strcmp(body_text, expected));
        memset(body, 0, 0x48);
        memset(motion, 0, sizeof(motion));
        memset(record + 0x38, 0, 0x48);
        memset(body + 0x60, 0, 0x20);
    }
    *(unsigned *)(body + 0x70) = 1;
    assert(!body_state(health_object, 0, body_text));
    *(unsigned *)(body + 0x70) = 0;
    *(uint64_t *)manager = 0;
    assert(!body_state(health_object, 0, body_text));
    { /* determinism/physics/body_mass.h: the manager behind the record, then the census over a planted manager: dynamic bodies
       * (Body +0x78 = 2) over the defined-mass shape and a mutable compound whose record (+0x50) fixes the mass (+0x3a = 1),
       * one with the fallback and one with a hull tensor; one whose mass follows its parts (+0x3a = 0: updated); a
       * kinematic one; one over another inner shape; a free slot and an empty one. */
        assert(body_mass_manager(sample_read, health_object, record, 0x1b8u) == manager);
        assert(!body_mass_manager(sample_read, image, record, 0x1b8u)); /* another owner */
        static unsigned char bm_body[5][0x80], bm_motion[5][0x80], bm_record[5][0x40], bm_shape[2][0x28],
                bm_inner[2][0x58], bm_manager[0x18];
        memset(bm_body, 0, sizeof(bm_body));
        memset(bm_motion, 0, sizeof(bm_motion));
        memset(bm_record, 0, sizeof(bm_record));
        memset(bm_shape, 0, sizeof(bm_shape));
        memset(bm_inner, 0, sizeof(bm_inner));
        void *bm_array[7] = {bm_body[0], bm_body[1], bm_body[2],
                             bm_body[3], bm_body[4], (void *)(uintptr_t)0x0000000000000203ULL,
                             NULL};
        *(uint64_t *)bm_manager = 7;
        *(void **)(bm_manager + 0x10) = bm_array;
        for (unsigned s = 0; s < 2; s++) {
            bm_shape[s][0x18] = 0x02;
            bm_shape[s][0x19] = 0x11;
            *(void **)(bm_shape[s] + 0x20) = bm_inner[s];
            bm_inner[s][0x18] = 0x01;
        }
        bm_inner[0][0x19] = 0x08;
        bm_inner[1][0x19] = 0x06; /* a mutable compound; something else */
        const float inv_mass = 1.0f / 6.0f, lane = 2.5f * inv_mass;
        uint32_t lane_bits;
        memcpy(&lane_bits, &lane, 4);
        assert(lane_bits == 0x3ed55556u);
        const uint32_t fallback[8] = {lane_bits, lane_bits, lane_bits, lane_bits, 0, 0, 0, 0x3f800000u};
        const uint32_t hull[8] = {0x39704e20u, 0x39a5fc21u, 0x3a2cadd6u, 0x7f800000u,
                                  0x3f06b05fu, 0x3ef1dde2u, 0x3f06b1f0u, 0x3ef1e2e4u};
        for (unsigned b = 0; b < 5; b++) {
            *(void **)(bm_body[b] + 0x40) = bm_shape[b == 3];
            *(void **)(bm_body[b] + 0x48) = bm_motion[b];
            *(void **)(bm_body[b] + 0x50) = bm_record[b];
            bm_body[b][0x77] = b == 2 ? 2 : 1;
            bm_body[b][0x78] = b == 2 ? 1 : 2; /* +0x77 is the broadphase layer, not the type */
            bm_record[b][0x3a] = b == 4 ? 0 : 1;
            memcpy(bm_motion[b] + 0x20, b == 1 || b == 4 ? hull : fallback, 32);
            memcpy(bm_motion[b] + 0x58, &inv_mass, 4);
        }
        body_mass_census_t census;
        char census_text[256];
        assert(body_mass_census(sample_read, bm_manager, &census) && census.bodies == 5 &&
               census.dynamic == 4 && census.seen == 2 && census.fallback == 1 && census.differ == 1 &&
               census.updated == 1 && census.unreadable == 0);
        assert(body_mass_census_text(&census, census_text, sizeof(census_text)) > 0 &&
               !strcmp(census_text, "bodies=5 dynamic=4 seen=2 fallback=1 differ=1 updated=1 unreadable=0"));
        ((uint32_t *)(bm_motion[0] + 0x30))[0] = 0x80000000u; /* -0: not the identity's words */
        assert(body_mass_census(sample_read, bm_manager, &census) && census.fallback == 0 &&
               census.differ == 2);
        *(void **)(bm_body[0] + 0x50) = NULL; /* no record: unreadable, not compared */
        assert(body_mass_census(sample_read, bm_manager, &census) && census.seen == 1 &&
               census.unreadable == 1);
        *(uint64_t *)bm_manager = 0x800001u;
        assert(!body_mass_census(sample_read, bm_manager, &census));
        assert(!body_mass_census(sample_read, NULL, &census));
    }
    shape_original_word = 0x89485708245c8948ULL;
    shape_patched_word = 0x89485700000000e9ULL;
    memcpy(X4P(SHAPE_ENTRY), &shape_original_word, 8);
    assert(shape_swap(shape_original_word, shape_patched_word));
    assert(!shape_swap(shape_original_word, 0));
    shape_installed = 1;
    shape_restore();
    assert(shape_restored && !shape_installed);
    assert(*(uint64_t *)(X4P(SHAPE_ENTRY)) == shape_original_word);
    unsigned char holder[0x30] = {0};
    *(double *)(holder + 0x28) = 99.0;
    *(uint64_t *)(holder + 8) = 100;
    shape_sample ss = {0};
    ss.calls = 1;
    /* A body generation transition at the same holder address must be visible
     * even when the existing initializer considers that address already seen. */
    shape_lifetime *life = shape_lifetime_observe(1, 0, record, holder);
    assert(life && !life->before.present && life->after.body_id == 0 && !life->seen && life->due_before != 0);
    assert(!shape_lifetime_observe(1, 0, record, holder));
    shape_initialized[0][0] = (shape_holder_key){holder, 100};
    *(uint32_t *)(xb + 8) = 0x800000;
    life = shape_lifetime_observe(1, 0, record, holder);
    assert(life && life->before.holder == life->after.holder && life->before.body_id == 0 &&
           life->after.body_id == 0x800000 && life->seen);
    assert(*(double *)(holder + 0x28) == 99.0);
    shape_initialized[0][0] = (shape_holder_key){0};
    unsigned lifetime_count = shape_lifetime_count;
    shape_lifetime_count = SHAPE_LIFETIMES;
    uint64_t previous_shape_failures = shape_failures;
    *(uint32_t *)(xb + 8) = 0x1000000;
    assert(!shape_lifetime_observe(1, 0, record, holder));
    /* Full: a row lost, the identity still tracked, no stop; the same identity again is not counted twice. */
    assert(shape_failures == previous_shape_failures && shape_lifetime_dropped == 1 &&
           shape_identities[0][0].body_id == 0x1000000);
    assert(!shape_lifetime_observe(1, 0, record, holder) && shape_lifetime_dropped == 1);
    shape_lifetime_dropped = 0;
    shape_lifetime_count = lifetime_count;
    gate_play_mode = 1;
    *(uint32_t *)(xb + 8) = 0x2000000;
    assert(!shape_lifetime_observe(1, 0, record, holder) && shape_lifetime_count == lifetime_count);
    gate_play_mode = 0;
    shape_seeded = shape_initial = 1;
    test_rng = 111;
    test_calls = 0;
    shape_execute(test_shape_original, &ss, 1, 0, &test_rng, &out1, holder, 7.0, 1);
    assert(test_calls == 1 && test_cheap == 1 && test_rng == 111 && shape_inits == 1 && ss.initialized == 1);
    assert(*(double *)(holder + 0x28) == 7.0 - 1.0 / 60.0);
    *(double *)(holder + 0x28) = 21.0;
    test_rng = 222;
    shape_execute(test_shape_original, &ss, 1, 0, &test_rng, &out2, holder, 7.0, 0);
    assert(test_calls == 2 && test_cheap == 0 && test_rng == 222 && out1 == out2 && shape_inits == 1 &&
           ss.initialized == 0);
    shape_execute(test_shape_original, &ss, 1, 1, &test_rng, &out2, holder, 7.0, 0);
    assert(shape_inits == 1 &&
           *(double *)(holder + 0x28) == 21.0); /* Shared main/second holder initializes once. */
    unsigned char replacement[0x30] = {0};
    *(uint64_t *)(replacement + 8) = 200;
    shape_execute(test_shape_original, &ss, 1, 0, &test_rng, &out2, replacement, 7.0, 0);
    assert(shape_inits == 2 && ss.init_total == 2 && ss.last_init == stats.issued);
    shape_seeded = 0;
    shape_execute(test_shape_original, &ss, 1, 0, &test_rng, &out2, NULL, 7.0, 0);
    assert(test_rng == out2);
    shape_seeded = 1;
    shape_sample extra_sample = {0};
    extra_sample.calls = 1;
    unsigned previous_inits = shape_inits;
    shape_execute(test_shape_original, &extra_sample, 13, 3, &test_rng, &out1, holder, 7.0, 1);
    assert(shape_inits == previous_inits + 1 && extra_sample.initialized == 1);
    *(double *)(holder + 0x28) = 21.0;
    test_rng = 333;
    shape_execute(test_shape_original, &extra_sample, 13, 3, &test_rng, &out2, holder, 7.0, 0);
    assert(test_rng == 333 && out1 == out2 && extra_sample.initialized == 0);
    shape_execute(test_shape_original, &extra_sample, 13, 0, &test_rng, &out2, holder, 7.0, 0);
    assert(shape_inits == previous_inits + 1 && *(double *)(holder + 0x28) == 21.0);
    /* Same address, fresh native ID: refresh once, then share the refreshed
     * holder across roles without seeding from its process-local identity. */
    *(uint64_t *)(holder + 8) = 101;
    shape_execute(test_shape_original, &extra_sample, 13, 3, &test_rng, &out2, holder, 7.0, 0);
    assert(extra_sample.initialized && shape_inits == previous_inits + 2 && out1 == out2 && test_rng == 333);
    *(double *)(holder + 0x28) = 21.0;
    shape_execute(test_shape_original, &extra_sample, 13, 0, &test_rng, &out2, holder, 7.0, 0);
    assert(!extra_sample.initialized && shape_inits == previous_inits + 2 &&
           *(double *)(holder + 0x28) == 21.0);
    shape_execute(test_shape_original, &extra_sample, 13, 3, &test_rng, &out2, replacement, 7.0, 0);
    assert(extra_sample.initialized && shape_inits == previous_inits + 3);
    shape_execute(test_shape_original, &extra_sample, 13, 0, &test_rng, &out2, holder, 7.0, 0);
    assert(!extra_sample.initialized && shape_inits == previous_inits + 3 &&
           *(double *)(holder + 0x28) == 21.0);
    life = shape_lifetime_observe(1, 0, record, holder);
    assert(life && life->before.holder_id == 100 && life->after.holder_id == 101 && !life->seen);
    previous_shape_failures = shape_failures;
    unsigned previous_calls = test_calls;
    *(uint64_t *)(holder + 8) = 0;
    shape_execute(test_shape_original, &extra_sample, 13, 0, NULL, &out2, holder, 7.0, 0);
    assert(test_calls == previous_calls + 1 && shape_failures == previous_shape_failures + 1 &&
           *(double *)(holder + 0x28) == 21.0);
    *(uint64_t *)(holder + 8) = 101;
    shape_failures = previous_shape_failures;
    shape_dock_full = 1;
    shape_sample cadence = {0};
    cadence.calls = 1;
    test_calls = 0;
    test_rng = 321;
    shape_execute(test_shape_deadline_original, &cadence, 13, 2, &test_rng, holder, holder, 7.0, 1);
    double native_due, applied_due;
    memcpy(&native_due, &cadence.native_due_after, 8);
    memcpy(&applied_due, &cadence.due_after, 8);
    assert(test_calls == 1 && test_cheap == 1 && test_rng == 321 && test_shape_due_seen == 7.0 - 1.0 / 60.0);
    assert(native_due == 1000.0 && applied_due == 7.0 && cadence.forced && shape_forced_refreshes == 1);
    shape_execute(test_shape_deadline_original, &cadence, 1, 0, &test_rng, holder, holder, 7.0, 0);
    assert(test_calls == 2 && !cadence.forced && shape_forced_refreshes == 1 &&
           *(double *)(holder + 0x28) == 1000.0);
    shape_dock_full = 0;
    shape_execute(test_shape_deadline_original, &cadence, 13, 2, &test_rng, holder, holder, 7.0, 0);
    assert(test_calls == 3 && test_rng == 321 && !cadence.forced && shape_forced_refreshes == 1 &&
           *(double *)(holder + 0x28) == 1000.0);
    for (unsigned i = 0; i < 2; i++) {
        *(void **)(X4P(bullet_entries[i])) = bullet_original(i);
        assert(bullet_swap(i, bullet_original(i), bullet_wrapper(i)));
        assert(!bullet_swap(i, bullet_original(i), NULL));
    }
    bullet_installed = 3;
    assert(bullet_owned());
    *(void **)(X4P(bullet_entries[1])) = NULL;
    assert(!bullet_owned());
    bullet_restore();
    assert(bullet_installed == 2 && !bullet_restored);
    *(void **)(X4P(bullet_entries[1])) = bullet_wrapper(1);
    bullet_restore();
    assert(bullet_restored && !bullet_installed);
    unsigned char projectile[16] = {0};
    *(void **)projectile = X4P(0x2c42ac8);
    *(uint64_t *)(projectile + 8) = 123;
    assert(!bullet_register(projectile, &ws, 0, 1));
    assert(bullet_register(projectile, &ws, 6, 2));
    bullet_identity *bs = bullet_find(projectile, 0);
    assert(bs && bs->actor == 6 && bs->slot == 2 && bs->spawn == 1);
    assert(!bullet_register(projectile, &ws, 6, 2)); /* Duplicate birth must not get a new identity. */
    *(uint64_t *)(projectile + 8) = 124;
    assert(bullet_register(projectile, &ws, 6, 2)); /* Address reuse. */
    assert(bs->id == 124 && bs->spawn == 2 && bullet_created == 2);
    bullet_event be = {0};
    bs->calls = 1;
    bullet_seeded = 1;
    test_calls = 0;
    test_rng = 111;
    bullet_execute(test_ai_original, bs, &be, &test_rng, &out1);
    assert(test_calls == 1 && test_rng == 111);
    test_rng = 222;
    bullet_execute(test_ai_original, bs, &be, &test_rng, &out2);
    assert(test_calls == 2 && test_rng == 222 && out1 == out2 && be.after == out2);
    ++bs->spawn;
    bullet_execute(test_ai_original, bs, &be, &test_rng, &out2);
    assert(out1 != out2 && test_rng == 222);
    bullet_seeded = 0;
    bullet_execute(test_ai_original, bs, &be, &test_rng, &out2);
    assert(test_rng == out2);
    assert(bullet_seed(7, 2, 1, 1, 1) != bullet_seed(7, 3, 0, 1, 1));
    bullet_event_count = BULLET_EVENTS;
    assert(!bullet_record(bs, 0) && !bullet_failures && bullet_dropped == 1);
    /* Play mode: no row, no count, no stop; the key is bullet_execute's and does not need one. */
    bullet_event_count = 0;
    gate_play_mode = 1;
    bullet_dropped = 0;
    assert(!bullet_record(bs, 0) && !bullet_event_count && !bullet_dropped);
    gate_play_mode = 0;
    bullet_event_count = 0;
    *(void **)(X4P(DEATH_ENTRY)) = X4P(DEATH_LISTENER);
    assert(death_swap(X4P(DEATH_LISTENER), (void *)death_listener));
    assert(!death_swap(X4P(DEATH_LISTENER), NULL));
    death_owned_slots = 1;
    death_installed = 1;
    death_restore();
    assert(death_restored && !death_installed);
    *(void **)(X4P(DEATH_XL_ENTRY)) = object;
    assert(!death_install_slots() && !death_installed && !death_owned_slots && death_restored);
    assert(*(void **)(X4P(DEATH_ENTRY)) == X4P(DEATH_LISTENER) && *(void **)(X4P(DEATH_XL_ENTRY)) == object);
    *(void **)(X4P(DEATH_XL_ENTRY)) = X4P(DEATH_LISTENER);
    assert(death_install_slots() && death_owned_slots == 3 && !death_install_slots());
    *(void **)(X4P(DEATH_ENTRY)) = object;
    death_restore();
    assert(!death_restored && death_installed && death_owned_slots == 1 &&
           *(void **)(X4P(DEATH_ENTRY)) == object);
    assert(*(void **)(X4P(DEATH_XL_ENTRY)) == X4P(DEATH_LISTENER));
    *(void **)(X4P(DEATH_ENTRY)) = (void *)death_listener;
    death_restore();
    assert(death_restored && !death_installed && !death_owned_slots);
    death_event de = {.tick = stats.issued, .call = 1, .actor = 8};
    death_seeded = 1;
    test_rng = 111;
    test_calls = 0;
    death_execute(test_death_original, &de, &test_rng, &out1, &out1, 7.0, 6, &test_calls);
    assert(test_calls == 1 && test_rng == 111 && de.after == out1);
    test_rng = 222;
    death_execute(test_death_original, &de, &test_rng, &out2, &out2, 7.0, 6, &test_calls);
    assert(test_calls == 2 && test_rng == 222 && out1 == out2);
    ++de.actor;
    death_execute(test_death_original, &de, &test_rng, &out2, &out2, 7.0, 6, &test_calls);
    assert(out1 != out2 && test_rng == 222);
    death_seeded = 0;
    death_execute(test_death_original, &de, &test_rng, &out2, &out2, 7.0, 6, &test_calls);
    assert(test_rng == out2);
    /* 'all' (determinism/random/death/death_all.h): the M and L slots join after the boot install, the tick check sees all four, restore
     * puts all four back; the seed follows tick, key and reason. */
    *(void **)(X4P(DEATH_ENTRY)) = X4P(DEATH_LISTENER);
    *(void **)(X4P(DEATH_XL_ENTRY)) = X4P(DEATH_LISTENER);
    *(void **)(X4P(DEATH_M_ENTRY)) = X4P(DEATH_LISTENER);
    *(void **)(X4P(DEATH_L_ENTRY)) = X4P(DEATH_LISTENER);
    {
        const uint64_t issued = stats.issued;
        const DWORD keep = ui_thread;
        stats.issued = 0;
        ui_thread = GetCurrentThreadId();
        assert(!death_all_arm()); /* not before the boot install */
        assert(death_install_slots() && death_owned_slots == 3);
        assert(death_all_arm() && death_all && death_owned_slots == 15 && death_all_owned() &&
               death_all_arm());
        assert(*(void **)(X4P(DEATH_M_ENTRY)) == (void *)death_listener &&
               *(void **)(X4P(DEATH_L_ENTRY)) == (void *)death_listener);
        *(void **)(X4P(DEATH_L_ENTRY)) = X4P(DEATH_LISTENER);
        assert(!death_all_owned());
        *(void **)(X4P(DEATH_L_ENTRY)) = (void *)death_listener;
        {
            char status[256];
            assert(death_all_status(status, sizeof(status)) && strstr(status, "all=1 slots=f "));
        }
        death_restore();
        assert(death_restored && !death_installed && !death_owned_slots && !death_all && death_all_owned());
        assert(*(void **)(X4P(DEATH_M_ENTRY)) == X4P(DEATH_LISTENER) &&
               *(void **)(X4P(DEATH_L_ENTRY)) == X4P(DEATH_LISTENER) &&
               *(void **)(X4P(DEATH_ENTRY)) == X4P(DEATH_LISTENER) &&
               *(void **)(X4P(DEATH_XL_ENTRY)) == X4P(DEATH_LISTENER));
        stats.issued = issued;
        ui_thread = keep;
    }
    /* Break-up RNG: in an admitted step on the UI thread an asteroid's break-up draws from a word made of the step
     * and its portable ID, whatever the calling thread's word was (two clients' words differ: the miner desync), and
     * the caller's word is back afterwards; outside admitted steps it runs on the caller's word, as X4. */
    {
        const uint64_t issued = stats.issued;
        const DWORD keep = ui_thread;
        const int keep_active = stats.active, keep_phase = boot_phase;
        unsigned char asteroid[16] = {0}, other[16] = {0};
        const uint64_t runtime = 0x4178b89u, runtime2 = 0x4178b8au;
        memcpy(asteroid + 8, &runtime, 8);
        memcpy(other + 8, &runtime2, 8);
        brk_word_at = test_brk_word_at;
        stats.active = 1;
        boot_phase = 3;
        stats.issued = 10313;
        ui_thread = GetCurrentThreadId();
        test_brk_word_value = 0x1111; /* client A's word */
        assert(brk_run(test_brk_original, asteroid, NULL, 1, 1, 1, 0, 0) == 77);
        const uint64_t a = test_brk_seen;
        assert(a == brk_seed(10313, runtime) && test_brk_word_value == 0x1111);
        test_brk_word_value = 0x2222; /* client B's word */
        brk_run(test_brk_original, asteroid, NULL, 1, 1, 1, 0, 0);
        assert(test_brk_seen == a && test_brk_word_value == 0x2222);
        brk_run(test_brk_original, other, NULL, 1, 1, 1, 0, 0);
        assert(test_brk_seen != a && test_brk_seen == brk_seed(10313, runtime2));
        stats.issued = 10314;
        brk_run(test_brk_original, asteroid, NULL, 1, 1, 1, 0, 0);
        assert(test_brk_seen != a);
        test_brk_portable(asteroid, runtime, other, runtime2);
        const LONG64 keyed = brk_keyed, others = brk_other;
        boot_phase = 2; /* not an admitted step: X4's own word */
        test_brk_word_value = 0x3333;
        brk_run(test_brk_original, asteroid, NULL, 1, 1, 1, 0, 0);
        assert(test_brk_seen == 0x3333 && test_brk_word_value != 0x3333 && brk_other == others + 1 &&
               brk_keyed == keyed);
        boot_phase = 3;
        ui_thread = keep + 1; /* another thread: X4's own word */
        test_brk_word_value = 0x4444;
        brk_run(test_brk_original, asteroid, NULL, 1, 1, 1, 0, 0);
        assert(test_brk_seen == 0x4444);
        ui_thread = GetCurrentThreadId();
        /* Install at the first admitted tick, only over X4's originals; restore puts them back. */
        *(void **)(X4P(BRK_ASTEROID_ENTRY)) = X4P(BRK_ASTEROID_BREAKUP);
        *(void **)(X4P(BRK_MINING_NODE_ENTRY)) = X4P(BRK_MINING_NODE_BREAKUP);
        brk_refused = brk_installed = 0;
        brk_owned = 0;
        brk_tick();
        assert(brk_installed && !brk_refused && brk_owned == 3u &&
               *(void **)(X4P(BRK_ASTEROID_ENTRY)) == (void *)brk_asteroid &&
               *(void **)(X4P(BRK_MINING_NODE_ENTRY)) == (void *)brk_mining_node);
        const uint64_t lost = brk_lost;
        brk_tick();
        assert(brk_lost == lost);
        brk_restore();
        assert(!brk_installed && !brk_owned &&
               *(void **)(X4P(BRK_ASTEROID_ENTRY)) == X4P(BRK_ASTEROID_BREAKUP) &&
               *(void **)(X4P(BRK_MINING_NODE_ENTRY)) == X4P(BRK_MINING_NODE_BREAKUP));
        *(void **)(X4P(BRK_MINING_NODE_ENTRY)) = NULL; /* another build or another hook: refused */
        brk_tick();
        assert(brk_refused && !brk_installed &&
               *(void **)(X4P(BRK_ASTEROID_ENTRY)) == X4P(BRK_ASTEROID_BREAKUP));
        brk_refused = 0;
        *(void **)(X4P(BRK_MINING_NODE_ENTRY)) = X4P(BRK_MINING_NODE_BREAKUP);
        brk_word_at = brk_word;
        stats.issued = issued;
        stats.active = keep_active;
        boot_phase = keep_phase;
        ui_thread = keep;
    }
    assert(death_all_seed(75, 0x9fa51, 3) != death_all_seed(76, 0x9fa51, 3) &&
           death_all_seed(75, 0x9fa51, 3) != death_all_seed(75, 0x9fa52, 3) &&
           death_all_seed(75, 0x9fa51, 3) != death_all_seed(75, 0x9fa51, 4));
    attention_original_word = 0x8b4820ec83485740ULL;
    attention_patched_word = 0x8b489000000000e9ULL;
    memcpy(X4P(ATTENTION_ENTRY), &attention_original_word, 8);
    assert(attention_swap(attention_original_word, attention_patched_word));
    assert(!attention_swap(attention_original_word, 0));
    attention_installed = 1;
    attention_restore();
    assert(attention_restored && !attention_installed &&
           *(uint64_t *)(X4P(ATTENTION_ENTRY)) == attention_original_word);
    unsigned char attention_object[0x2e8] = {0};
    attention_sample ats = {0};
    ats.calls = 1;
    *(double *)(attention_object + 0x2e0) = 99.0;
    *(unsigned *)(attention_object + 0x1ec) = 9;
    attention_seeded = attention_initial = 1;
    test_calls = 0;
    test_rng = 111;
    attention_execute(test_ai_original, &ats, 1, &test_rng, attention_object, 7.0);
    out1 = *(uint64_t *)attention_object;
    assert(test_calls == 1 && test_rng == 111 && ats.initialized == 1 && attention_inits == 1 &&
           ats.level_after == 9);
    assert(*(double *)(attention_object + 0x2e0) == 7.0 - 1.0 / 60.0);
    *(double *)(attention_object + 0x2e0) = 22.0;
    test_rng = 222;
    attention_execute(test_ai_original, &ats, 1, &test_rng, attention_object, 7.0);
    assert(out1 == *(uint64_t *)attention_object && test_rng == 222 && !ats.initialized &&
           attention_inits == 1);
    assert(*(double *)(attention_object + 0x2e0) == 22.0);
    attention_seeded = 0;
    attention_execute(test_ai_original, &ats, 1, &test_rng, attention_object, 7.0);
    assert(test_rng == *(uint64_t *)attention_object);
    unsigned char obstacle_model[0xa8] = {0};
    uint32_t obstacle[0x80 / 4] = {123, 456};
    flight_avoidance_refresh = 1;
    flight_full = 1;
    test_flight_self = obstacle_model;
    *(double *)(obstacle_model + 0x88) = 22.0;
    flight_execute(test_flight_original, &sample, 1, &test_rng, obstacle_model, &out1, 1.0f / 60.0f, 7.0, 1,
                   0);
    assert(*(double *)(obstacle_model + 0x88) == -1.0 && flight_refreshes == 1);
    flight_avoidance_refresh = 0;
    flight_full = 0;
    test_flight_self = NULL;
    unsigned char spline_model[0x4b0] = {0}, spline_agent[0x4e0] = {0}, spline_slot[0x1a0] = {0};
    spline_sample spline_test = {0};
    test_flight_self = spline_model;
    test_calls = 0;
    stats.issued = 77;
    spline_model[0x412] = 42;
    spline_agent[0x340] = 21;
    spline_observe(test_flight_original, &spline_test, spline_model, spline_agent, spline_slot, 1.0f / 60.0f,
                   7.0, 1, 0);
    assert(test_calls == 1 && test_cheap == 1 && spline_calls == 1 && spline_failures == 0);
    assert(spline_test.tick == 77 && spline_test.calls == 1 && spline_test.cheap == 1);
    assert(((unsigned char *)spline_test.model[0])[0x412] == 42 &&
           ((unsigned char *)spline_test.params)[0] == 21);
    assert(!memcmp(spline_test.model[0], spline_test.model[1], sizeof(spline_model)));
    assert(*(uint64_t *)spline_test.slot[1] == test_rng);
    spline_refresh = 1;
    *(double *)(spline_model + 0x108) = 42.0;
    spline_observe(test_flight_original, &spline_test, spline_model, spline_agent, spline_slot, 1.0f / 60.0f,
                   7.0, 1, 0);
    assert(test_calls == 2 && test_cheap == 0 && spline_test.cheap == 1 && spline_test.applied_cheap == 0);
    assert(*(double *)(spline_model + 0x108) == -1.0 && spline_refreshes == 1 && spline_failures == 0);
    void *spline_vtable = X4P(SPLINE_ENTRY) - 0x70;
    void *spline_owner = spline_agent;
    uint32_t spline_values[4];
    memcpy(spline_model, &spline_vtable, 8);
    memcpy(spline_model + 0x10, &spline_owner, 8);
    *(uint32_t *)(spline_model + 0xdc) = 0x3f800000;
    assert(spline_state(spline_model, spline_agent, spline_values) && spline_values[3] == 0x3f800000);
    assert(!spline_state(spline_model, NULL, spline_values));
    *(uint32_t *)(spline_model + 0xdc) = 0x7fc00000;
    assert(!spline_state(spline_model, spline_agent, spline_values));
    unsigned char path_request[0xb0] = {0};
    void *path_block[2] = {NULL, path_request};
    void *path_map[2] = {NULL, path_block};
    uint64_t pending_queue[5] = {0, (uintptr_t)path_map, 2, 3, 1};
    memcpy(spline_model + 0x428, pending_queue, sizeof(pending_queue));
    *(uint32_t *)(path_request + 0xa8) = 1;
    *(uint32_t *)(path_request + 0xac) = 0x01000100;
    InitializeCriticalSection((CRITICAL_SECTION *)(X4P(0x3d74938)));
    assert(spline_pending(&spline_test, spline_model, 0));
    assert(spline_test.pending_count[0] == 1 && spline_test.pending_status[0] == 1 &&
           spline_test.pending_flags[0] == 0x01000100);
    assert(spline_join_pending(&spline_test, spline_model, 1000) && !spline_test.waited && spline_joins == 1);
    unsigned char fake_calculator[0x60] = {0};
    *(void **)fake_calculator = X4P(0x2c68f98);
    fake_calculator[0x58] = 1;
    *(void **)(X4P(0x6cf29c0)) = fake_calculator;
    *(uint32_t *)(path_request + 0xa8) = 0;
    HANDLE publisher = CreateThread(NULL, 0, test_spline_publish, path_request, 0, NULL);
    assert(publisher);
    assert(spline_join_pending(&spline_test, spline_model, 1000));
    assert(WaitForSingleObject(publisher, 1000) == WAIT_OBJECT_0);
    CloseHandle(publisher);
    assert(spline_test.waited && spline_test.pending_status[0] == 1 &&
           spline_test.pending_flags[0] == 0x01000001);
    assert(spline_joins == 2 && spline_waits == 1 && spline_timeouts == 0);
    *(uint32_t *)(path_request + 0xa8) = 0;
    assert(!spline_join_pending(&spline_test, spline_model, 0) && spline_timeouts == 1);
    fake_calculator[0x58] = 0;
    assert(!spline_join_pending(&spline_test, spline_model, 1000));
    pending_queue[2] = 3;
    memcpy(spline_model + 0x428, pending_queue, sizeof(pending_queue));
    assert(!spline_pending(&spline_test, spline_model, 0));
    pending_queue[4] = 0;
    memcpy(spline_model + 0x428, pending_queue, sizeof(pending_queue));
    assert(spline_pending(&spline_test, spline_model, 0) && !spline_test.pending_count[0] &&
           !spline_test.pending_status[0]);
    {
        /* native_gate_spline_join_all (cause B): every spline ship's update (spline_other) waits for its published front request. */
        const uint64_t failures = spline_failures, fixture_joins = spline_joins, fixture_waits = spline_waits,
                       fixture_timeouts = spline_timeouts;
        const float dt = 1.0f / 60.0f;
        test_spline_all_request = path_request;
        test_spline_all_calls = 0;
        spline_all_joins = spline_all_waits = spline_all_timeouts = spline_all_failures = 0;
        pending_queue[2] = 2;
        pending_queue[4] = 1;
        memcpy(spline_model + 0x428, pending_queue, sizeof(pending_queue));
        fake_calculator[0x58] = 1;
        *(uint32_t *)(path_request + 0xa8) = 0;
        /* Off: the update runs at once and finds the route pending (the race: a client whose calculator finished first consumes it now). */
        spline_join_all = 0;
        spline_other(test_spline_all_original, spline_model, spline_slot, dt, 7.0, 0, 0, 1, 1000);
        assert(test_spline_all_calls == 1 && !test_spline_all_seen && !spline_all_joins);
        /* On, in a gated frame: it waits until the calculator publishes; the native update then sees the route. */
        spline_join_all = 1;
        HANDLE publisher = CreateThread(NULL, 0, test_spline_publish, path_request, 0, NULL);
        assert(publisher);
        spline_other(test_spline_all_original, spline_model, spline_slot, dt, 7.0, 0, 0, 1, 1000);
        assert(WaitForSingleObject(publisher, 1000) == WAIT_OBJECT_0);
        CloseHandle(publisher);
        assert(test_spline_all_calls == 2 && test_spline_all_seen == 1 && spline_all_joins == 1 &&
               spline_all_waits == 1 && !spline_all_timeouts && spline_failures == failures);
        /* Published already: no wait. Outside a gated frame: no join. */
        spline_other(test_spline_all_original, spline_model, spline_slot, dt, 7.0, 0, 0, 1, 1000);
        assert(test_spline_all_calls == 3 && spline_all_joins == 2 && spline_all_waits == 1);
        *(uint32_t *)(path_request + 0xa8) = 0;
        spline_other(test_spline_all_original, spline_model, spline_slot, dt, 7.0, 0, 0, 0, 1000);
        assert(test_spline_all_calls == 4 && !test_spline_all_seen && spline_all_joins == 2);
        /* A timeout or a stopped calculator: the update still runs once, and the failure stops the gate (reason 58). */
        spline_other(test_spline_all_original, spline_model, spline_slot, dt, 7.0, 0, 0, 1, 0);
        assert(test_spline_all_calls == 5 && spline_all_joins == 3 && spline_all_waits == 2 &&
               spline_all_timeouts == 1 && spline_all_failures == 1 && spline_failures == failures + 1);
        fake_calculator[0x58] = 0;
        spline_other(test_spline_all_original, spline_model, spline_slot, dt, 7.0, 0, 0, 1, 1000);
        assert(test_spline_all_calls == 6 && spline_all_joins == 4 && spline_all_failures == 2 &&
               spline_failures == failures + 2);
        /* An unknown status fails too; nothing pending is nothing to join. */
        fake_calculator[0x58] = 1;
        *(uint32_t *)(path_request + 0xa8) = 2;
        spline_other(test_spline_all_original, spline_model, spline_slot, dt, 7.0, 0, 0, 1, 1000);
        assert(spline_all_failures == 3 && spline_failures == failures + 3);
        pending_queue[4] = 0;
        memcpy(spline_model + 0x428, pending_queue, sizeof(pending_queue));
        spline_other(test_spline_all_original, spline_model, spline_slot, dt, 7.0, 0, 0, 1, 1000);
        assert(test_spline_all_calls == 8 && spline_all_joins == 5 && spline_all_failures == 3);
        /* The fixture join's counters are its own. */
        assert(spline_joins == fixture_joins && spline_waits == fixture_waits &&
               spline_timeouts == fixture_timeouts);
        /* Arming: the installed hook with the join, an active gate, before the first frame, on the MoveWorker. */
        int kept_installed = spline_installed, kept_join = spline_join;
        uint64_t kept_issued = stats.issued;
        DWORD kept_ui = ui_thread;
        spline_join_all = 0;
        spline_installed = 0;
        spline_join = 1;
        stats.issued = 0;
        ui_thread = GetCurrentThreadId();
        assert(!spline_join_all_arm());
        spline_installed = 1;
        spline_join = 0;
        assert(!spline_join_all_arm());
        spline_join = 1;
        stats.issued = 3;
        assert(!spline_join_all_arm());
        stats.issued = 0;
        if (stats.active) {
            assert(spline_join_all_arm() && spline_join_all);
        }
        spline_join_all = 0;
        spline_installed = kept_installed;
        spline_join = kept_join;
        stats.issued = kept_issued;
        ui_thread = kept_ui;
        spline_failures = failures;
        spline_all_joins = spline_all_waits = spline_all_timeouts = spline_all_failures = 0;
    }
    DeleteCriticalSection((CRITICAL_SECTION *)(X4P(0x3d74938)));
    spline_refresh = 0;
    test_flight_self = NULL;
    unsigned char init_model[0x3a0] = {0}, other_model[0x3a0] = {0};
    flight_sample init_sample = {0};
    test_rng = 12345;
    init_model[0x338] = 0x5a;
    init_model[0x344] = 0xa5;
    flight_init_model(test_flight_random, &init_sample, 1, init_model);
    assert(test_random_calls == 2 && flight_inits == 1 && init_sample.init_generation == 1 &&
           test_rng == 12345);
    assert(init_model[0x338] == 0x5a && init_model[0x344] == 0xa5);
    uint64_t init_angles;
    memcpy(&init_angles, init_model + 0x33c, 8);
    flight_init_model(test_flight_random, &init_sample, 1, init_model);
    assert(test_random_calls == 2 && flight_inits == 1);
    flight_sample same_identity = {0};
    flight_init_model(test_flight_random, &same_identity, 1, other_model);
    assert(!memcmp(init_model + 0x33c, other_model + 0x33c, 8));
    flight_init_model(test_flight_random, &init_sample, 1, other_model);
    assert(test_random_calls == 6 && init_sample.init_generation == 2);
    assert(memcmp(&init_angles, other_model + 0x33c, 8));
    uint64_t second_angles;
    memcpy(&second_angles, other_model + 0x33c, 8);
    flight_init_generation(test_flight_random, &same_identity, 1, other_model);
    assert(same_identity.init_generation == 2 && !memcmp(&second_angles, other_model + 0x33c, 8));
    flight_init_generation(test_flight_random, &init_sample, 1, other_model);
    {
        /* T2293: a model built in the load (any boot phase) starts its wander alike in every process; nothing beside it is touched. */
        unsigned char wander[2][0x3a0];
        const int kept_phase = boot_phase;
        const uint32_t kept_active = stats.active;
        const LONG64 starts = flight_wander_starts;
        memset(wander[0], 0x11, sizeof(wander[0]));
        memset(wander[1], 0x22, sizeof(wander[1]));
        stats.active = 1;
        for (int phase = 0; phase < 4; phase++) {
            boot_phase = phase;
            memset(wander[0] + 0x33c, 0x31, 8);
            memset(wander[1] + 0x33c, 0x47, 8);
            flight_wander_start(wander[0]);
            flight_wander_start(wander[1]);
            assert(!memcmp(wander[0] + 0x33c, wander[1] + 0x33c, 8) && !*(uint64_t *)(wander[0] + 0x33c));
        }
        assert(flight_wander_starts == starts + 8 && wander[0][0x33b] == 0x11 && wander[0][0x344] == 0x11 &&
               wander[1][0x33b] == 0x22 && wander[1][0x344] == 0x22);
        /* No session: X4's own draws stand; a constructor that returned nothing is left alone. */
        stats.active = 0;
        memset(wander[0] + 0x33c, 0x31, 8);
        flight_wander_start(wander[0]);
        assert(wander[0][0x33c] == 0x31 && wander[0][0x343] == 0x31);
        stats.active = 1;
        flight_wander_start(NULL);
        assert(flight_wander_starts == starts + 8);
        stats.active = kept_active;
        boot_phase = kept_phase;
    }
#ifndef X4_RUST_BRIDGE /* the word behind a constructor that draws is the one in front of it */
    test_flight_word = 0x597e;
    assert(flight_make(test_flight_make, init_model, other_model) == init_model);
    assert(test_flight_word == 0x597e && test_flight_words_back == 1);
#endif
    {
        /* reg-big2/3, reason 55 on client 2 only: a new ship's Agent at the address of a dead fixture's. */
        static unsigned char reused_agent[0x1000], old_component[0x20], new_component[0x20], new_model[0x3a0],
                old_model[0x3a0];
        int kept_phase = boot_phase;
        uint32_t kept_active = stats.active;
        uint64_t failures_before = flight_failures, calls_before = flight_ctor_calls;
        void *kept_component = actor_components[6];
        uint64_t kept_id = actor_ids[6];
        flight_sample kept_sample = flight_samples[6];
        stats.active = 1;
        boot_phase = 3;
        flight_fault_reset();
        actor_components[6] = old_component;
        actor_ids[6] = 700;
        *(uint64_t *)(old_component + 8) = 700;
        *(uint64_t *)(new_component + 8) = 900;
        memset(&flight_samples[6], 0, sizeof(flight_samples[6]));
        flight_samples[6].agent = reused_agent;
        flight_samples[6].model = old_model;
        *(void **)(reused_agent + 0xef0) = new_component;
        *(void **)(new_model + 0x10) = reused_agent;
        *(void **)new_model = X4P(FLIGHT_ENTRY) - 0x70;
        flight_construct_observe(test_flight_random, new_model, new_model, reused_agent);
        assert(flight_failures == failures_before && !flight_samples[6].agent && !flight_samples[6].model &&
               flight_fault_counts[FLIGHT_FAULT_STALE_AGENT] == 1);
        assert(!*(uint32_t *)(new_model + 0x33c) && !*(uint32_t *)(new_model + 0x340) &&
               flight_ctor_calls == calls_before); /* no keyed values: it is no fixture */
        char flight_row[256];
        assert(flight_fault_row(0, flight_row, sizeof(flight_row)) > 0 &&
               strstr(flight_row, "site=stale_agent actor=7 other=0000000000000384 fatal=0"));
        assert(!flight_fault_row(1, flight_row, sizeof(flight_row)));
        /* The actor's own Agent, its own component: the keyed values, as always. */
        flight_samples[6].agent = reused_agent;
        *(void **)(reused_agent + 0xef0) = old_component;
        flight_construct_observe(test_flight_random, new_model, new_model, reused_agent);
        assert(flight_failures == failures_before && flight_samples[6].model == new_model &&
               flight_ctor_calls == calls_before + 1 && *(uint32_t *)(new_model + 0x33c));
        /* A live fixture the constructor left wrong: its keyed values are missing, so this one stops, with a row. */
        *(void **)new_model = X4P(1);
        flight_construct_observe(test_flight_random, new_model, new_model, reused_agent);
        assert(flight_failures == failures_before + 1 && flight_fault_counts[FLIGHT_FAULT_CONSTRUCT] == 1 &&
               flight_samples[6].agent == reused_agent);
        assert(flight_fault_row(1, flight_row, sizeof(flight_row)) > 0 &&
               strstr(flight_row, "site=construct actor=7 other=00000000000002bc fatal=1"));
        flight_failures = failures_before;
        *(void **)new_model = X4P(FLIGHT_ENTRY) - 0x70;
        /* The update's match: true while it is the actor's, retired when the address went to another ship. */
        unsigned matched = 0;
        assert(flight_sample_for(new_model, &matched) == &flight_samples[6] && matched == 7);
        *(void **)(reused_agent + 0xef0) = new_component;
        matched = 0;
        assert(!flight_sample_for(new_model, &matched) && !matched && !flight_samples[6].model &&
               !flight_samples[6].agent);
        assert(flight_fault_counts[FLIGHT_FAULT_STALE_MODEL] == 1 && flight_failures == failures_before);
        /* An Agent whose component is not readable is not this actor's either. */
        flight_samples[6].agent = reused_agent;
        flight_samples[6].model = new_model;
        *(void **)(reused_agent + 0xef0) = NULL;
        assert(!flight_sample_for(new_model, &matched) &&
               flight_fault_counts[FLIGHT_FAULT_STALE_MODEL] == 2 && flight_failures == failures_before);
        /* The rows of one site are bounded, its count is not; a diagnostic read never stops. */
        for (unsigned i = 0; i < 20; i++) {
            flight_fault(FLIGHT_FAULT_AVOIDANCE_AFTER, 1, 0, 0);
        }
        assert(flight_fault_counts[FLIGHT_FAULT_AVOIDANCE_AFTER] == 20 &&
               flight_fault_rows == 4 + FLIGHT_FAULT_ROWS_PER_SITE && flight_failures == failures_before);
        char flight_status[512];
        assert(flight_fault_status(flight_status, sizeof(flight_status)) > 0 &&
               strstr(flight_status, "sites=stale_agent:1,stale_model:2,avoidance_after:20,construct:1"));
        flight_fault_reset();
        flight_samples[6] = kept_sample;
        actor_components[6] = kept_component;
        actor_ids[6] = kept_id;
        boot_phase = kept_phase;
        stats.active = kept_active;
    }
    assert(init_sample.init_generation == 3 && memcmp(&second_angles, other_model + 0x33c, 8));
    assert(test_rng == 12345); /* Reused-address initialization still preserves TLS RNG. */
    assert(flight_read_avoidance(&sample, obstacle_model, 0) && sample.avoidance_count[0] == 0);
    *(void **)(obstacle_model + 0x90) = obstacle;
    *(void **)(obstacle_model + 0x98) = obstacle + 0x80 / 4;
    *(void **)(obstacle_model + 0xa0) = obstacle + 0x80 / 4;
    assert(flight_read_avoidance(&sample, obstacle_model, 1) && sample.avoidance_count[1] == 1);
    assert(sample.avoidance[1][0][0] == 123 && sample.avoidance[1][0][1] == 456);
    *(uintptr_t *)(obstacle_model + 0x98) += 1;
    assert(!flight_read_avoidance(&sample, obstacle_model, 1));
    /* Crowded lists are truncated to FLIGHT_OBSTACLES and counted, not refused. */
    static uint32_t crowd[FLIGHT_OBSTACLES + 1][0x80 / 4];
    crowd[0][0] = 7;
    crowd[FLIGHT_OBSTACLES - 1][0] = 9;
    crowd[FLIGHT_OBSTACLES][0] = 11;
    uint64_t truncated = flight_avoidance_truncated;
    *(uintptr_t *)(obstacle_model + 0x90) = (uintptr_t)crowd;
    *(uintptr_t *)(obstacle_model + 0x98) = (uintptr_t)crowd + 0x80 * (FLIGHT_OBSTACLES + 1);
    *(uintptr_t *)(obstacle_model + 0xa0) = *(uintptr_t *)(obstacle_model + 0x98);
    assert(flight_read_avoidance(&sample, obstacle_model, 1) &&
           sample.avoidance_count[1] == FLIGHT_OBSTACLES);
    assert(sample.avoidance[1][0][0] == 7 && sample.avoidance[1][FLIGHT_OBSTACLES - 1][0] == 9 &&
           flight_avoidance_truncated == truncated + 1);
    /* Implausible lengths still refuse. */
    *(uintptr_t *)(obstacle_model + 0x98) = (uintptr_t)crowd + 0x80 * 65537;
    *(uintptr_t *)(obstacle_model + 0xa0) = *(uintptr_t *)(obstacle_model + 0x98);
    assert(!flight_read_avoidance(&sample, obstacle_model, 1));
    test_check_turns();
    test_radar_walk();
    test_script_rng();
    test_mdt_timed();
    test_script_rng_perf();
    test_boot_hold();
    test_md_resume();
    test_cue_path();
    test_find_order();
    test_find_order_space();
    test_region_rng();
    test_gravidar_deadlines();
    test_portable_created();
    test_created_load();
    test_spawn_rng();
    test_actor_all();
    test_ship_ml();
    test_nav_params_created();
    test_status_dump("end");
    VirtualFree(image, 0, MEM_RELEASE);
    test_unwind_summary(); /* every stub entry the tests added, checked against its bytes and X4's frames (x4/tests/test_unwind.h) */
    if (!test_failures) {
        puts("native gate refusal/CAS/restoration tests pass");
    }
    return test_failed_exit();
}
