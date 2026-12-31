/* Opt-in X4 9.00 Linux pre-FrameTick admission: the core of the Windows gate
 * (../core/gate.c) on the native Linux executable (no Wine). Separate from
 * x4lan_net. Loaded by the probe through package.loadlib like the Windows DLL,
 * it exposes the same `gate` Lua table for the core subset and the same wire:
 * protocol 2 (two 8-hex commands), 3 (N=2..8 opaque blobs) and 4 (lookahead).
 *
 * The main loop has acquired semSimDone (MoveWorker idle) before its FrameTick
 * call; this gate replaces that call's target and waits here for the relay
 * permit, exactly like the Windows gate. Fixed dt (1/60, or 1/hz with
 * native_gate_tick_hz, core/tick.h) uses the natively validated x4mp-agent fixed60
 * patch (two qwords in FrameTick). Default off,
 * fail closed: every refusal leaves the executable untouched, every stop
 * restores what was patched and never overwrites a foreign owner.
 *
 * Shared with Windows unchanged: core/net/wire.h, core/net/lookahead.h,
 * core/seed_core.h, lockstep_gate_{common,timing,exports}.h and the
 * lockstep_gate_lua_{abi,wire,misc,inputs}.h Lua wrappers. Linux-only: this file,
 * gate_platform.h (Win32 spellings + Linux primitives) and gate_sites.h (pins).
 * World identities and the world hash (gate_world.h) give the Windows WORLD_IMPORTED_1/2
 * rows and summaries, so a census compares a Linux with a Windows client.
 * Not ported yet: every fix module (see reports/LOCKSTEP-LINUX-GATE-CORE-20261029.txt);
 * their Lua methods are absent, so a probe configuration that needs one refuses.
 * No original executable bytes or files are changed on disk. */
#define _GNU_SOURCE
#ifdef GATE_LINUX_TEST
#define GATE_TLS_TEST /* test build only: thread "TLS" from a buffer of this module */
#endif
#include "core/sha256.h"
#include "gate_platform.h"
#include "core/net/wire.h"
#define GATE_EXPORT __attribute__((visibility("default")))
#include "gate_sites.h"

/* Engine addresses relative to the verified image (0x400000 in X4, a fake image in tests).
 * Translated through x4/builds_linux.h from base 611726 to the running Linux build. */
#define LX(va) X4P((uintptr_t)(va) - LX_IMAGE_BASE)
#define GAME_RVA (LX_GAME_VA - LX_IMAGE_BASE) /* core/net/lookahead.h reads X4P(GAME_RVA) */
/* Snapshot loads on a Linux host (VPS, lavapipe) are slower than the Windows
 * 120 s; still bounded. Unmeasured: refine after the first native boot. */
#define LX_BOOT_TIMEOUT_MS 600000u
#define LX_PARK_MS 2000u
#define LX_STOP_UNPORTED_OPTION 105u
#define LX_SEED_DOMAIN 0x4e41544956454741ULL /* the Windows path_release seed domain */

typedef struct {
    uint64_t issued, completed, waits, report_tick;
    double game, real, wait_game_delta, max_dt_error;
    uint32_t active, reason, restored, slot;
} gate_stats;
static gate_stats stats;
static unsigned char *image, *thunk;
#include "x4/builds_linux.h"   /* the shared headers' X4P/X4R...: the Linux build's own RVAs, as they are */
static unsigned __int128 call_original, call_patched;
static SOCKET connection = INVALID_SOCKET;
static char secret[33], digest[65];
static char proposal[9] = "00000000", inputs[2][9] = {"00000000", "00000000"};
static unsigned wire_version = 2, wire_clients = 2;
static unsigned wire_lookahead;
static void peer_close(void); /* opt-in peer links (core/net/peer.h): their socket closes with the relay's */
static char blob_proposal[GATE_BLOB_HEX_MAX + 1], blob_staged[GATE_BLOB_HEX_MAX + 1];
static char blob_inputs[GATE_CLIENTS_MAX][GATE_BLOB_HEX_MAX + 1];
static uint64_t blob_staged_tick;
static int blob_staged_set;
static DWORD ui_thread, main_thread;
static unsigned timeout_ms;
static int installed, used;
static double previous_game;
static uint64_t rng_seeds, seed_skips;
static int boot_mode, boot_phase, boot_adopted, dt_installed, dt_restored;
static ULONGLONG boot_started, boot_admitted_ms;
static uint64_t boot_options;
static unsigned remote_port;
static uint32_t relay_address;
#include "core/gate_common.h"
#include "core/tick.h"
#include <sched.h>
#include "core/seed_core.h"
#include "x4/tls.h"
/* World identities (gate_world.h, included below). */
static void world_identity_restore(void);
static int world_identity_owned(void);
static void world_identity_seal(void);
static volatile int64_t world_identity_failures;
static int world_identity_installed;
static void navmesh_post_restore(void);
static int navmesh_post_check(void);
static void navmesh_post_publish(unsigned phase, uint64_t epoch);
static int navmesh_post_installed, navmesh_post_cleanup_uncertain;
#define NAVMESH_POST_STOP_REASON 203u
static void economy_rng_restore(void);
static int economy_rng_check(void);
static int economy_rng_installed, economy_rng_restored;
static int economy_rng_cleanup_uncertain;
#define ECONOMY_RNG_STOP_REASON 201u
#define PATH_TRANSFORM_OBSERVER_STOP_REASON 202u
/* Serial pathing and path determinism (gate_path.h, included below). */
static void path_restore(void);
static int path_owned(void);
static void path_det_restore(void);
static int path_installed, path_det_budget_applied;
/* The pathing budget by count (gate_path_budget.h, included below). */
static void pbud_restore(void);
static int pbud_owned(void);
static int pbud_installed;
/* Hazard region updates (gate_region.h, included below). */
static void region_rng_restore(void);
static int region_rng_owned(void);
static int region_rng_armed, region_rng_restored;
static volatile int64_t region_rng_failures;
/* Weapon shots on keyed streams (gate_weapon_fire.h, included below). */
static void wfire_restore(void);
static int wfire_check(void);
static int wfire_installed, wfire_restored;
/* Engine-parameter refreshes on keyed streams (gate_engine_rng.h, included below). */
static void erng_restore(void);
static int erng_check(void);
static int erng_installed, erng_restored;
/* Shared Container build-event scheduling (gate_build_rng.h, included below). */
static void linux_build_rng_restore(void);
static int linux_build_rng_check(void);
static int linux_build_rng_installed, linux_build_rng_restored;
/* Spline routes joined (gate_spline_join.h, included below). */
static void lsj_restore(void);
static int lsj_check(void);
static int lsj_installed, lsj_restored;
/* Mass traffic and region passes joined (gate_mass_traffic.h, included below). */
static void lmt_restore(void);
static int lmt_check(void);
static int lmt_join(uint64_t tick);
static int lmt_installed, lmt_restored;
/* Per-ship RNG keys for every portable ship (gate_actor_all.h, included below). */
static void laa_restore(void);
static int laa_check(void);
static void actor_all_frame(uint64_t tick);
static int laa_ship_installed, laa_agent_installed, laa_ml_installed;
/* Move RNG for NPC, SignalLeak, and Player (gate_move_rng.h, included below). */
static void lx_mrng_restore(void);
static int lx_mrng_installed;
/* Turret boot RNG guard before step 1 (gate_turret_boot.h, included below). */
static void lx_tboot_sync(void);
static int lx_tboot_check(void);
static void lx_tboot_restore(void);
static int lx_tboot_installed;
/* View events drop on client camera switches (gate_view_events.h, included below). */
static void lx_vev_restore(void);
static int lx_vev_installed;
/* Nav local hold, ship sound RNG, and present RNG (included below after gate_ui_replay.h). */
static volatile LONG lx_rrng_in_slot;
static void *lx_nrw_walk_refresh(void);
static void lx_nrw_restore(void);
static int lx_nrw_check(void);
static int lx_nrw_installed, lx_nlh_step_installed;
static void lx_ss_restore(void);
static int lx_ss_check(void);
static int lx_ss_installed;
static void lx_prng_restore(void);
static int lx_prng_check(void);
static int lx_prng_installed;
/* Multi-sector view points, ship bodies, and gate sweep (included after gate_pilot_lifecycle.h). */
static void *lx_view_points[8];
static unsigned lx_view_count, lx_view_latched;
static uint64_t lx_view_player_sector_rids[8];
static uint64_t lx_view_player_sector_keys[8];
static volatile uint64_t lx_view_satt_would_split;
static void lx_view_restore(void);
static int lx_view_check(void);
static int lx_view_installed;
static void lx_sbody_restore(void);
static int lx_sbody_check(void);
static int lx_sbody_installed;
static void lx_gsw_restore(void);
static int lx_gsw_check(void);
static void lx_gsw_tick(void);
static int lx_gsw_installed;
/* The player's fleet rebuild timer (gate_player_timer.h, included below). */
static void pt_restore(void);
static int pt_check(void);
static int pt_installed, pt_restored;
/* The pathing pass's tempzone order (gate_tempzone_order.h, included below). */
static void tz_restore(void);
static int tz_check(void);
static int tz_installed, tz_restored;
/* Warps on a keyed word and the warp watch (gate_warp_rng.h, included below). */
static void wr_restore(void);
static int wr_check(void);
static int wr_installed, wr_restored;
/* The gate exit sum in the Windows order (gate_warp_exit.h, included below). */
static void wx_restore(void);
static int wx_check(void);
static int wx_installed, wx_restored;
/* The flight limits in the Windows order (gate_flight_limits.h, included below). */
static void fl_restore(void);
static int fl_check(void);
static void lxpt_restore(void); /* the battle fixture's params trace (gate_battle.h) */
/* The second body's mass properties (gate_body_mass.h, included below). */
static void lxbm_restore(void);
/* The fixture bodies around Jolt's step (gate_body_step.h, diagnostic, included below). */
static void lxbs_restore(void);
/* The fixture controllers' SetVelocity calls (gate_velocity.h, boot option 524288, diagnostic). */
static void lxvd_restore(void);
/* The impulses on fixture bodies (gate_impulse.h, diagnostic). */
static void lxai_restore(void);
/* The joints' fixed-step update in the Windows order (gate_ik_step.h). */
static void lxis_restore(void);
/* A joint's wrapped target in the Windows order (gate_ik_wrap.h). */
static void lxiw_restore(void);
/* The steering's roll alignment in the Windows order (gate_steer_roll.h). */
static void lxsr_restore(void);
static void lxav_restore(void); /* the avoidance angles in the Windows order (gate_avoid_angle.h) */
static int lxav_check(void);
static int lxav_installed;
static void lxps_restore(void); /* the pursuit speed factor in the Windows order (gate_pursuit_speed.h) */
static int lxps_check(void);
static int lxps_installed;
static void lxzp_restore(void); /* the frame's pending physics work in every frame (gate_zone_pending.h) */
static int lxzp_check(void);
static int lxzp_installed_count(void);
static void
lxsp_restore(void); /* the route calculator at the frame's phase points only (gate_spline_phase.h) */
static int lxsp_check(void);
static int lxsp_installed;
static void lxwp_restore(void); /* the weave phases in the Windows order (gate_weave_phase.h) */
static int lxwp_check(void);
static int lxwp_installed;
static void lxct_restore(
        void); /* the fixture contacts traced at X4's contact listener (gate_contact.h, boot option 2^43) */
static void lxwl_restore(void); /* the worker layout's Jolt slot back (gate_worker_layout.h) */
static int lxwl_armed;
static int lxct_check(void);
static int lxct_installed;
static void lxio_restore(void); /* the island order's sort call back (gate_island_order.h) */
static int lxio_check(void);
static int lxio_installed;
static void lxsnd_restore(void); /* the sound starts' private draws (gate_sound_rng.h) */
static int lxsnd_check(void);
static int lxsnd_installed;
static void lxco_restore(void); /* contact pairs in the portable order (gate_contact_orient.h) */
static void lxul_restore(void); /* the UI's lazy container updates (gate_ui_lazy.h) */
static volatile LONG lx_uirep_replaying; /* defined in gate_ui_replay.h; read by gate_ui_lazy.h */
static void lxbc_restore(void); /* bullet hit tests every frame (gate_bullet_cadence.h) */
static void lxaj_restore(void);
static int lxaj_installed_count(void);
static int lxaj_check(void); /* area jobs (gate_area_jobs.h) */
static void lxfit_restore(void); /* the Steering flight integration's calls (gate_fit_trace.h, diagnostic) */
static int lxbc_check(void);
static int lxbc_installed;
static int lxul_check(void);
static int lxul_installed;
static int lxco_check(void);
static int lxco_installed;
static void lxd_restore(void); /* a ship's death draws keyed (gate_death_rng.h) */
static int lxd_check(void);
static int lxd_installed;
static int lxsr_check(void);
static int lxsr_installed;
/* Physics shape refresh: the fixture path and shape_refresh (gate_shape.h, included below). */
static void lxsh_restore(void);
static unsigned lxsh_check(void);
static int lxsh_install(int seed, int initial);
static int lxsh_init_totals(char *out, size_t size);
static int lxsh_installed, lxsh_restored;
static uint64_t lxsh_calls, lxsh_inits;
static volatile int64_t lxsh_failures;
static int lxiw_check(void);
static int lxiw_installed;
static int lxis_check(void);
static int lxis_installed;
static int lxai_check(void);
static int lxai_installed;
static int lxvd_owned(void);
static int lxvd_installed, lxvd_restored;
static uint64_t lxvd_calls;
static volatile int64_t lxvd_failures;
static int lxbs_check(void);
static int lxbs_installed;
static int lxbm_check(void);
static int lxbm_installed;
static int fl_installed, fl_restored;
/* The region object search's camera test (gate_mining_camera.h, included below). */
static void lxmc_restore(void);
static int lxmc_check(void);
static int lxmc_installed, lxmc_restored;
/* The battle fixture's steering (gate_flight.h, included below). */
static void lxf_restore(void);
static int lxf_owned(void);
static int lxf_install(int seed, int full, int refresh, int initial);
static int lxf_installed, lxf_ctor_installed;
static uint64_t lxf_failures;
/* The battle fixture (gate_battle.h, included below): bound at the boot admission, prepared at tick 1 (gate_path.h). */
static int lxb_bind(void);
static unsigned lxb_configured;
static volatile int64_t lxb_failures;
/* AI Wait restores (gate_ai_wait.h, included below). */
static void ai_wait_restore(void);
static int ai_wait_owned(void);
static int ai_wait_armed, ai_wait_restored;
static volatile int64_t ai_wait_failures;
/* MD cue delays and the boot hold (gate_md_resume.h, gate_boot_hold.h, included below). */
static void md_resume_restore(void);
static int md_resume_owned(void);
static int md_resume_armed, md_resume_restored;
static volatile int64_t md_resume_failures;
static void boot_hold_restore(void);
static int boot_hold_owned(void);
static int boot_hold_admit(void);
static int boot_hold_armed, boot_hold_restored;
static volatile int64_t boot_hold_failures;
/* Event order (gate_event_order.h, included below). */
static void event_order_restore(void);
static void linux_event_rng_stop(void);
static int linux_event_rng_check(void);
static volatile long linux_event_rng_armed;
static int event_order_owned(void);
static volatile long event_order_armed;
static int event_order_installed;
static volatile int64_t event_order_failures;
/* The Gravidar and its sector round-robin (gate_gravidar.h, included below). */
static void gravidar_restore(void);
static int gravidar_owned(void);
static int gravidar_boot_drain(void);
static int gravidar_installed, gravidar_restored;
static volatile int gravidar_time_sync;
static volatile int64_t gravidar_failures, gravidar_key_failures, gravidar_time_failures;
static int travel_inline_installed;
/* Optional, ordered-job-only path transform observer. */
static int path_transform_observer_installed;
static void path_transform_observer_restore(void);
static int path_transform_observer_owned(void);
static int path_transform_observer_check(void);
static int path_transform_observer_scope_enter(void);
static void path_transform_observer_scope_leave(int entered);
static void lxt_inline_restore(void);
static int lxt_inline_owned(void);
static void tsnap_restore(void);
static int tsnap_owned(void);
static int tsnap_installed;
static volatile int64_t tsnap_failures;
/* The navigation deadlines (gate_nav.h, included below). */
static void nav_cadence_restore(void);
static int nav_cadence_owned(void);
static int nav_cadence_installed;
static volatile int64_t nav_cadence_failures;
static int lxn_install(int seed, int initial_refresh); /* the battle fixture's upkeep (Windows' nav module) */
static void lxn_restore(void);
static int lxn_owned(void);
static int lxn_installed, lxn_restored;
static uint64_t lxn_calls, lxn_inits;
static volatile int64_t lxn_failures;
/* Created identities (gate_world_created.h, included below). */
static void created_stop(void);
static void created_restore(void);
static int created_begin(void);
static int created_frame(uint64_t tick);
static int created_installed;
static volatile LONG created_armed;
static volatile int64_t created_failures;
/* The Gravidar's zone groups (gate_gravidar_wide.h) and ship loadouts (gate_spawn_rng.h), included below. */
static void gwide_restore(void);
static int gwide_check(void);
static int gwide_armed, gwide_restored;
static volatile long gwide_active;
static void spawn_rng_restore(void);
static int spawn_rng_owned(void);
static int spawn_rng_armed, spawn_rng_restored;
static volatile int64_t spawn_rng_failures;
/* find_* candidate lists (gate_find_order.h, included below). */
static void find_order_restore(void);
static int find_order_owned(void);
static int find_order_armed, find_order_restored;
static volatile int64_t find_order_failures;
/* Function coverage (gate_coverage.h, included below). */
static void cov_unmark(void);
/* The Linear step trace (gate_step_trace.h, included below). */
static void st_restore(void);
static unsigned st_installed, st_chain_installed;
/* The flight parameter refresh recomputed next to native (gate_fp_redirect.h, included below). */
static void fr_restore(void);
static int fr_check(void);
static unsigned fr_installed;
/* Objects' attention timer (gate_attention.h, included below). */
static int attention_install(int seed, int initial);
static uint64_t attention_calls, lxa_inits;
static int attention_restored;
static void attention_restore(void);
static int attention_owned(void);
static int attention_installed;
static uint64_t attention_failures;
/* Stations' loadout targets (gate_loadout_order.h, included below). */
static void ll_restore(void);
static int ll_owned(void);
static int ll_check(void);
static int ll_installed;
/* The script RNG (gate_script_rng.h, included below). */
static void md_timed_restore(void);
static int md_timed_owned(void);
static int md_timed_armed, md_timed_restored;
static volatile int64_t md_timed_failures;
static void lxs_restore(void);
static int lxs_owned(void);
static int script_rng_armed, script_rng_restored;
static volatile int64_t script_rng_failures;
static void rid_restore(void);
static void rid_callers_restore(void);
static int rid_owned(void);
static int rid_seal(void);
static int rid_frame(uint64_t tick);
static int rid_installed;
static void gdl_restore(void);
static int gdl_owned(void);
static int gdl_admit(void);
static int gdl_armed, gdl_restored;
static volatile int64_t gdl_failures;
static void ai_sched_restore(void);
static int ai_sched_boot(int phase);
static int ai_sched_release(void);
static int ai_sched_admit(void);
static volatile long ai_sched_armed;
static volatile int64_t ai_sched_failures;
static unsigned path_det_mask;
static volatile LONG64 path_det_failures;
/* Non-blocking save by fork (gate_fork_save.h, included below). */
static void fork_save_frame(uint64_t completed);
static void fork_save_stop(void);
/* Multi-player slots & virtual player state (gate_pilot_slots.h, included below). */
static int lx_pslot_owned(void);
static void lx_pslot_restore(void);
static int lx_pslot_installed, lx_pslot_restored;
static void lx_render_rng_restore(void);
static int lx_rrng_installed;
/* Headless parked host draw-skip (gate_parked.h, included below). */
static void *lx_probe_lua_state;
static int lx_park_step(uint64_t tick);
static int lx_park_check(void);
static int lx_park_restore(void);
/* Jolt job-barrier usleep(0) -> spin/yield fix (gate_jolt_yield.h) &
 * Component::BuildCache child-flags prefetch (gate_cache_prefetch.h, included below). */
static void lx_jolt_yield_ensure(void);
static void lx_jolt_yield_lower_slack(void);
static int lx_jolt_yield_restore(void);
static void lx_cpref_ensure(void);
static int lx_cpref_restore(void);
/* Fast scope tracking (gate_scope_fast.h, included after gate_ui_replay.h). */
static int lx_scope_fast_enabled(void);
static void lx_scope_fast_ensure(void);
static int lx_scope_fast_restore(void);
static int lx_scope_ui_tracked(void);
static int lx_scope_ui_active(void);
static uint64_t lx_scope_ul_spared, lx_scope_ul_verified;
static uint64_t lx_scope_view_spared, lx_scope_view_verified;
static uint64_t lx_scope_rid_spared, lx_scope_rid_verified;
/* Human ship flight controls (gate_pilot_inputs.h, included below). */
static int lx_pilot_owned(void);
static void lx_pilot_restore(void);
static int lx_pilot_before_release(void);
static int lx_pilot_armed, lx_pilot_installed, lx_pilot_restored;
static unsigned lx_pilot_slot_count, lx_pilot_source, lx_pilot_delay, lx_pilot_suppress;
static unsigned lx_pilot_open_mask, lx_pilot_absent_mask, lx_pilot_rejoin_mask;
static uint64_t lx_pilot_start, lx_pilot_stop;
/* Stock piloting, presentation scope, weapons, and pilot_early (Slices 2D-3A/B/C). */
static void lx_pstk_restore(void);
static int lx_pstk_armed;
static int lx_pres_owned(void);
static void lx_pres_restore(void);
static int lx_pres_restored;
static void lx_pfire_restore(void);
static int lx_pfire_armed;
static int lx_paim_owned(void);
static int lx_paim_any_installed(void);
static void lx_paim_restore(void);
static int lx_pilot_early;
static int (*lx_pilot_quiet_of)(uint64_t);
static unsigned (*lx_pilot_delay_of)(uint64_t);
static int lx_pearly_ready(void);
static int lx_pilot_config_valid(unsigned count, unsigned source, unsigned delay, uint64_t start, uint64_t stop,
                                 unsigned suppress);
static int lx_pilot_delay_covers(unsigned source, unsigned delay, unsigned lookahead);
static void lx_pilot_drop_note(unsigned mask, uint64_t source);
static int lx_pilot_play_pass(void);
/* Slice 2D-4: UI replay/guard/codes/menus & pilot death/join lifecycle. */
static void lx_uirep_ui_enter(void);
static void lx_uirep_ui_leave(void);
static void lx_uicode_probe(int on);
static int lx_uirep_pass(uint64_t tick);
static void lx_uirep_restore(void);
static int lx_uirh_patched;
static int lx_pdeath_is_suited(unsigned slot);
static void lx_pdeath_cause_note(uint64_t tick, uint64_t ship, unsigned method, uint64_t killer);
static int lx_pdeath_pass(uint64_t tick);
static void lx_pdeath_restore(void);
static int lx_pdeath_guard_installed;
static void lx_pjoin_pass(uint64_t tick);
static void lx_join_boundary(uint64_t completed);
static int lx_join_admit(void);
static void lx_join_restore(void);
/* Wire ADAPT_WITH_PILOT into core/net/adaptive.h and core/net/lua/adaptive_lua.h. */
#define ADAPT_WITH_PILOT
#define pilot_early lx_pilot_early
#define pilot_armed lx_pilot_armed
#define pilot_source lx_pilot_source
#define PILOT_SOURCE_WIRE 2u
#define pilot_slot_count lx_pilot_slot_count
#define pilot_delay lx_pilot_delay
#define pilot_start lx_pilot_start
#define pilot_stop lx_pilot_stop
#define pilot_suppress lx_pilot_suppress
#define predict_armed 0
#define pilot_quiet_of lx_pilot_quiet_of
#define pilot_delay_of lx_pilot_delay_of
#define pearly_ready lx_pearly_ready
#define pilot_config_valid lx_pilot_config_valid
#define pilot_delay_covers lx_pilot_delay_covers
static inline void opred_delay_adopted(void) {
}
#define pilot_drop_note lx_pilot_drop_note
/* Dynamic tick rate dt-slot write callback (core/tick_rate.h / core/lua/tick_rate_lua.h). */
static int trate_dt_write(unsigned hz);
/* Protocol 5 adaptive wire: first-permit wait bound and no-op input-timing marks. */
#define FIRST_WAIT_MAX_MS 900000u
static unsigned first_wait_ms;
enum { ITIME_SEND = 0, ITIME_PERMIT = 1 };
static inline void itime_mark(unsigned kind, uint64_t tick) {
    (void)kind;
    (void)tick;
}
/* Deterministic OOS Sector::Move stride, WakeTreeInsert staggering, and AI budget (gate_oos_stride.h). */
static void lx_oos_before_ai_move(void *director);
static void lx_oos_ensure_installed(void);
static int lx_oos_owned(void);
static void lx_oos_restore(void);
static unsigned lx_aib_mode_now(void);
/* Lightweight 200-tick Linux STEP_BREAKDOWN telemetry (mirrors engine/perf/step_breakdown.rs). */
enum { LX_SB_EMIT_EVERY = 200 };
static struct {
    uint64_t win_steps, win_total_us, win_max_us;
    uint64_t win_path_us, win_move_us, win_ui_us, win_wait_us;
    uint64_t step_path_us, step_move_us, step_ui_us;
    uint64_t last_permit_qpc, last_wait_us;
    uint64_t snap_tick, snap_steps, snap_total_us, snap_max_us;
    uint64_t snap_path_us, snap_move_us, snap_ui_us, snap_wait_us, snap_other_us;
} lx_sb;
static void lx_sb_reset(void) {
    memset(&lx_sb, 0, sizeof(lx_sb));
}
static inline void lx_sb_add_path_us(uint64_t us) {
    if (us) {
        __atomic_fetch_add(&lx_sb.step_path_us, us, __ATOMIC_RELAXED);
    }
}
static inline void lx_sb_add_move_us(uint64_t us) {
    if (us) {
        __atomic_fetch_add(&lx_sb.step_move_us, us, __ATOMIC_RELAXED);
    }
}
static inline void lx_sb_add_ui_us(uint64_t us) {
    if (us) {
        __atomic_fetch_add(&lx_sb.step_ui_us, us, __ATOMIC_RELAXED);
    }
}
static void lx_sb_flush(uint64_t tick) {
    uint64_t steps = lx_sb.win_steps;
    if (!steps) {
        return;
    }
    uint64_t total_us = lx_sb.win_total_us / steps;
    uint64_t path_us = lx_sb.win_path_us / steps;
    uint64_t move_us = lx_sb.win_move_us / steps;
    uint64_t ui_us = lx_sb.win_ui_us / steps;
    uint64_t wait_us = lx_sb.win_wait_us / steps;
    uint64_t in_step = path_us + move_us + ui_us;
    lx_sb.snap_tick = tick;
    lx_sb.snap_steps = steps;
    lx_sb.snap_total_us = total_us;
    lx_sb.snap_max_us = lx_sb.win_max_us;
    lx_sb.snap_path_us = path_us;
    lx_sb.snap_move_us = move_us;
    lx_sb.snap_ui_us = ui_us;
    lx_sb.snap_wait_us = wait_us;
    lx_sb.snap_other_us = total_us > in_step ? (total_us - in_step) : 0;
    lx_sb.win_steps = lx_sb.win_total_us = lx_sb.win_max_us = 0;
    lx_sb.win_path_us = lx_sb.win_move_us = lx_sb.win_ui_us = lx_sb.win_wait_us = 0;
}
static void lx_sb_record_step(uint64_t tick, uint64_t total_us, uint64_t wait_us) {
    uint64_t path_us = __atomic_exchange_n(&lx_sb.step_path_us, 0, __ATOMIC_RELAXED);
    uint64_t move_us = __atomic_exchange_n(&lx_sb.step_move_us, 0, __ATOMIC_RELAXED);
    uint64_t ui_us = __atomic_exchange_n(&lx_sb.step_ui_us, 0, __ATOMIC_RELAXED);
    ++lx_sb.win_steps;
    lx_sb.win_total_us += total_us;
    if (total_us > lx_sb.win_max_us) {
        lx_sb.win_max_us = total_us;
    }
    lx_sb.win_path_us += path_us;
    lx_sb.win_move_us += move_us;
    lx_sb.win_ui_us += ui_us;
    lx_sb.win_wait_us += wait_us;
    if (tick && (tick % LX_SB_EMIT_EVERY) == 0) {
        lx_sb_flush(tick);
    }
}
static int lx_sb_format(char *out, size_t cap) {
    if (!lx_sb.snap_steps) {
        return 0;
    }
    int n = snprintf(out, cap,
                     "tick=%llu n=%llu total_us=%llu max_us=%llu bcache_us=0 "
                     "path_us=%llu move_us=%llu render_us=0 ui_us=%llu wait_us=%llu other_us=%llu",
                     (unsigned long long)lx_sb.snap_tick, (unsigned long long)lx_sb.snap_steps,
                     (unsigned long long)lx_sb.snap_total_us, (unsigned long long)lx_sb.snap_max_us,
                     (unsigned long long)lx_sb.snap_path_us, (unsigned long long)lx_sb.snap_move_us,
                     (unsigned long long)lx_sb.snap_ui_us, (unsigned long long)lx_sb.snap_wait_us,
                     (unsigned long long)lx_sb.snap_other_us);
    return n > 0 && (size_t)n < cap ? n : 0;
}
#ifdef X4_RUST_BRIDGE
/* Rust gate + perf_engine + x4 Linux platform bridge (libx4mp_gate.a). */
extern uint32_t x4perf_restore_all(void);
extern int x4perf_format_status(char *out, size_t capacity);
extern uint32_t x4perf_affinity_init_from_host(void);
extern uint32_t x4perf_affinity_pin_sim_thread(void);
extern uint32_t x4perf_affinity_pin_sim_worker_thread(void);
extern uint32_t x4perf_affinity_pin_pres_thread(void);
extern uint32_t x4perf_oos_stride_mode(void);
extern double x4perf_oos_stagger_wake(double orig_wake_s, double step_dt_s, uint64_t sector_key,
                                      uint64_t entity_key, int32_t attention);
extern uint32_t x4perf_oos_should_tick_sector(uint64_t tick, uint64_t sector_key, int32_t attention);
extern uint32_t x4perf_satt_mode(void);
extern void x4perf_satt_update_player(uint32_t slot, uint32_t sector_id, float x, float y, float z,
                                      uint64_t tick);
extern uint32_t x4perf_satt_in_local_bubble(uint32_t local_slot, uint32_t other_slot);
extern uint32_t x4perf_satt_is_split(void);
extern uint32_t x4perf_satt_merges_this_tick(void);
extern int x4gate_lua_split_attention_state(void *L);
extern uint32_t x4perf_m2_sim_store_mode(void);
extern uint32_t x4perf_m2_sim_store_on_step(uint64_t tick, uint32_t dt_us);
extern uint32_t x4perf_m3_any_enabled(void);
extern uint32_t x4perf_m3_on_step(uint64_t tick, uint32_t dt_us);
extern uint32_t x4perf_m56_any_enabled(void);
extern uint32_t x4perf_m56_on_step(uint64_t tick, uint32_t dt_us, uint64_t busy_us);
extern int x4_linux_lua_selftest(void *L);
extern int x4station_lua_host_switch(void *L);
extern int x4gate_lua_steam_rich_presence(void *L);
extern int x4gate_lua_steam_rich_presence_clear(void *L);
static int perf_affinity_pinned;
static int perf_sim_pinned;
static uint32_t lx_perf_session_gen;
#endif

/* Production defaults. Only linux/test_gate_linux.c changes them, to run the same
 * code on a fake image: its file, the /proc/self/maps checks, the module pin. */
static struct {
    const char *exe;
    int file, maps, pin;
} gate_env = {"/proc/self/exe", 1, 1, 1};
static tick_fn gate_frame_tick; /* X4::FrameTick, or the test's stand-in */
static const lx_site *gate_sites = lx_sites;
static unsigned gate_site_count = sizeof(lx_sites) / sizeof(*lx_sites);
static const char *verify_stage = "none";
static unsigned gate_park_ms = LX_PARK_MS;
/* The UI (MoveWorker) thread's TLS base, refreshed by each accepted UI call, and
 * stats.issued at that refresh: the main thread may use it only for the frame the
 * UI just ran, while MoveWorker is parked at semSimStart. */
static unsigned char *ui_tls;
static uint64_t ui_tls_tick = UINT64_MAX;
static int seed_frames;

static int digest_hex(const void *data, size_t length, char out[65]) {
    unsigned char raw[32];
    lockstep_sha256(data, length, raw);
    hex32(raw, out);
    return 1;
}
static int hash_ok(const void *data, size_t length, const char *expected) {
    char hex[65];
    const char *want = expected;
    if (x4_build && image) {
        uintptr_t p = (uintptr_t)data, base = (uintptr_t)image;
        if (p >= base && p - base < x4_linux_current()->image_size) {
            want = x4_pin_sha((size_t)(p - base), (unsigned long)length, expected);
        } else {
            want = x4_pin_sha_copy((unsigned long)length, expected);
        }
    }
    return digest_hex(data, length, hex) && !strcmp(hex, want);
}
static uint16_t rd16(const unsigned char *p) {
    uint16_t v;
    memcpy(&v, p, 2);
    return v;
}
static uint32_t rd32(const unsigned char *p) {
    uint32_t v;
    memcpy(&v, p, 4);
    return v;
}
static uint64_t rd64(const unsigned char *p) {
    uint64_t v;
    memcpy(&v, p, 8);
    return v;
}
static const lx_site *site_named(const char *name) {
    for (unsigned i = 0; i < gate_site_count; i++) {
        if (!strcmp(gate_sites[i].name, name)) {
            return &gate_sites[i];
        }
    }
    return NULL;
}
/* movsd xmm1,[rip+d] retargeted from the 1.0 clamp to a double 1/hz: the 1/60 constant of
 * .rodata, or for another rate a read-only page of this gate within rel32 reach (the
 * image has no 1/30 or 1/40). */
static double *dt_own;
static uint64_t dt_load_original(void) {
    uint64_t orig = LX_DT_LOAD_ORIGINAL, out;
    memcpy(&out, X4EXPECT(LX_DT_LOAD_VA - LX_IMAGE_BASE, &orig, 8), 8);
    return out;
}
static int dt_use_own(void) {
    return trate_armed || gate_tick_hz != GATE_TICK_HZ_DEFAULT;
}
static uint64_t dt_fixed_load(void) {
    int32_t d = dt_use_own()
                        ? (int32_t)((int64_t)(uintptr_t)dt_own - (int64_t)(uintptr_t)(LX(LX_DT_LOAD_VA) + 8))
                        : (int32_t)((int64_t)x4_linux_va(LX_ONE_SIXTIETH_VA) -
                                    (int64_t)(x4_linux_va(LX_DT_LOAD_VA) + 8));
    return (dt_load_original() & 0xffffffffull) | ((uint64_t)(uint32_t)d << 32);
}
#ifndef MAP_FIXED_NOREPLACE
#define MAP_FIXED_NOREPLACE 0x100000
#endif
static int dt_prepare(void) {
    if (!dt_use_own()) {
        return 1;
    }
    if (dt_own) {
        return trate_dt_write(gate_tick_hz);
    }
    uintptr_t at = (uintptr_t)LX(LX_DT_LOAD_VA) & ~(uintptr_t)0xffff;
    for (uintptr_t distance = 0x10000; distance < 0x70000000; distance += 0x10000) {
        for (int sign = -1; sign <= 1; sign += 2) {
            if (sign < 0 && distance >= at) {
                continue;
            }
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            if (candidate < 0x10000) {
                continue;
            }
            void *p = mmap((void *)candidate, 4096, PROT_READ | PROT_WRITE,
                           MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0);
            if (p == MAP_FAILED) {
                continue;
            }
            if (p != (void *)candidate) {
                munmap(p, 4096);
                continue;
            }
            *(double *)p = gate_tick_dt();
            if (mprotect(p, 4096, PROT_READ)) {
                munmap(p, 4096);
                return 0;
            }
            dt_own = p;
            return 1;
        }
    }
    return 0;
}
/* Dynamic tick rate (core/tick_rate.h): overwrite our rel32-reachable dt page in place (no .text write). */
static int trate_dt_write(unsigned hz) {
    if (!dt_own || !gate_tick_hz_valid(hz)) {
        return 0;
    }
    if (mprotect(dt_own, 4096, PROT_READ | PROT_WRITE)) {
        return 0;
    }
    *dt_own = 1.0 / (double)hz;
    if (mprotect(dt_own, 4096, PROT_READ)) {
        return 0;
    }
    return 1;
}
enum {
    DT_FOREIGN = -1,
    DT_ORIGINAL = 0,
    DT_FIXED = 1
};
static int dt_state(void) {
    uint64_t load = __atomic_load_n((uint64_t *)LX(LX_DT_LOAD_VA), __ATOMIC_SEQ_CST);
    uint64_t min = __atomic_load_n((uint64_t *)LX(LX_DT_MIN_VA), __ATOMIC_SEQ_CST);
    if (load == dt_load_original() && min == LX_DT_MIN_ORIGINAL) {
        return DT_ORIGINAL;
    }
    if (load == dt_fixed_load() && min == LX_DT_MIN_PATCHED) {
        return DT_FIXED;
    }
    return DT_FOREIGN;
}
/* A site's bytes against its pin; the dt site is compared in its original form
 * when the fixed60 patch (ours or another owner's) is present. */
static int site_ok(const lx_site *s) {
    unsigned char copy[0x200];
    if (!s) {
        return 0;
    }
    if (strcmp(s->name, LX_SITE_DT)) {
        return hash_ok(LX(s->va), s->length, s->sha256);
    }
    if (s->length > sizeof(copy)) {
        return 0;
    }
    memcpy(copy, LX(s->va), s->length);
    if (dt_state() == DT_FIXED) {
        uint64_t load = dt_load_original(), min = LX_DT_MIN_ORIGINAL;
        if (LX_DT_LOAD_VA < s->va || LX_DT_MIN_VA + 8 > s->va + s->length) {
            return 0;
        }
        memcpy(copy + (LX_DT_LOAD_VA - s->va), &load, 8);
        memcpy(copy + (LX_DT_MIN_VA - s->va), &min, 8);
    }
    return hash_ok(copy, s->length, s->sha256);
}
static unsigned char *call_target(void) {
    int32_t rel;
    memcpy(&rel, LX(LX_CALL_VA) + 1, 4);
    return LX(LX_CALL_VA) + 5 + rel;
}
/* The in-memory image: ELF header, the TLS and text segments, every site pin and
 * the FrameTick call. Stage names a refusal for gate.verify_stage(). */
static int verify_image(void) {
    const unsigned char *e = image;
    verify_stage = "elf";
    if (memcmp(e, "\177ELF\2\1\1", 7) || rd16(e + 16) != 2 || rd16(e + 18) != 62 || rd64(e + 32) != 64 ||
        rd16(e + 54) != 56 || rd16(e + 56) != 12) {
        return 0;
    }
    if (!gate_env.file) {
        unsigned saved = x4_build;
        if (!x4_linux_select_image(e)) {
            x4_build = saved;
        }
    } else {
        unsigned file_build = x4_build;
        if (!x4_linux_select_image(e) || x4_build != file_build) {
            x4_build = file_build;
            verify_stage = "build_id";
            return 0;
        }
    }
    const x4_linux_build_info *bi = x4_linux_current();
    int tls = 0, text = 0;
    for (unsigned i = 0; i < 12; i++) {
        const unsigned char *p = e + 64 + 56 * i;
        if (rd32(p) == 7) {
            tls = rd64(p + 16) == bi->tls_vaddr && rd64(p + 40) == bi->tls_memsz &&
                  rd64(p + 48) == bi->tls_align;
        }
        if (rd32(p) == 1 && rd64(p + 16) == bi->text_va) {
            text = rd32(p + 4) == 5;
        }
    }
    verify_stage = "segments";
    if (!tls || !text) {
        return 0;
    }
    for (unsigned i = 0; i < gate_site_count; i++) {
        verify_stage = gate_sites[i].name;
        if (!site_ok(&gate_sites[i])) {
            return 0;
        }
    }
    verify_stage = "call";
    if (*LX(LX_CALL_VA) != 0xe8 || call_target() != LX(LX_TICK_VA)) {
        return 0;
    }
    verify_stage = "ok";
    return 1;
}
/* glibc keeps the TCB self pointer at fs:0 and fs:0x10; the static TLS offsets
 * of x4/tls.h are relative to it. */
static int tls_base_ok(void) {
#ifdef GATE_TLS_TEST
    return 1;
#else
    unsigned char *self;
    __asm__("mov %%fs:0x10,%0" : "=r"(self));
    return self && self == gate_tls_self();
#endif
}
static int verify(void) {
    unsigned char raw[32];
    char hex[65];
    verify_stage = "file";
    if (gate_env.file) {
        int matched = 0;
        for (unsigned i = 0; i < X4_LINUX_BUILDS; i++) {
            if (gate_file_sha256(gate_env.exe, x4_linux_builds[i].size, raw)) {
                hex32(raw, hex);
                if (x4_linux_select_file_sha(x4_linux_builds[i].size, hex)) {
                    matched = 1;
                    break;
                }
            }
        }
        if (!matched) {
            return 0;
        }
    }
    if (!image) {
        image = (unsigned char *)(uintptr_t)LX_IMAGE_BASE;
    }
    verify_stage = "maps";
    if (gate_env.maps && (!gate_maps_exe(LX_IMAGE_BASE, "r--p") ||
                          !gate_maps_exe(x4_linux_va(LX_CALL_WINDOW), "r-xp") ||
                          !gate_maps_exe(x4_linux_va(LX_DT_LOAD_VA), "r-xp"))) {
        return 0;
    }
    verify_stage = "tls";
    if (gate_env.maps && !tls_base_ok()) {
        return 0;
    }
    return verify_image();
}
/* The main thread is outside FrameTick until MoveWorker posts semSimDone. Only
 * other threads may wait for it: the main thread itself never sees it set here. */
static int wait_parked(unsigned ms) {
    ULONGLONG start = GetTickCount64();
    for (;;) {
        if (__atomic_load_n(LX(LX_IN_FLIGHT_VA), __ATOMIC_SEQ_CST) == 1) {
            return 1;
        }
        if (GetTickCount64() - start >= ms) {
            return 0;
        }
        struct timespec pause = {0, 200000};
        nanosleep(&pause, NULL);
    }
}
/* Two qword compare-exchanges: the load first (dt = min(1/hz, dt)), then the
 * minsd (dt = 1/hz). Every intermediate state is a valid dt; restore reverses. */
static int install_dt(void) {
    if (dt_state() != DT_ORIGINAL || *(volatile unsigned char *)LX(LX_MOVIE_FLAG_VA) ||
        !site_ok(site_named("rodata_one_sixtieth"))) {
        return 0;
    }
    if (!dt_prepare() || !wait_parked(gate_park_ms)) {
        return 0;
    }
    if (!gate_code_swap64(LX(LX_DT_LOAD_VA), dt_load_original(), dt_fixed_load())) {
        return 0;
    }
    if (!gate_code_swap64(LX(LX_DT_MIN_VA), LX_DT_MIN_ORIGINAL, LX_DT_MIN_PATCHED)) {
        gate_code_swap64(LX(LX_DT_LOAD_VA), dt_fixed_load(), dt_load_original());
        return 0;
    }
    dt_installed = 1;
    return 1;
}
static void restore_dt(void) {
    if (!dt_installed) {
        return;
    }
    /* A foreign owner must never be overwritten. */
    int min = gate_code_swap64(LX(LX_DT_MIN_VA), LX_DT_MIN_PATCHED, LX_DT_MIN_ORIGINAL);
    int load = min && gate_code_swap64(LX(LX_DT_LOAD_VA), dt_fixed_load(), dt_load_original());
    dt_restored = min && load;
    if (dt_restored) {
        dt_installed = 0;
    }
}
static int call_swap(unsigned __int128 expected, unsigned __int128 value) {
    return gate_code_swap128(LX(LX_CALL_WINDOW), expected, value);
}
/* Same phase rule as core/gate.c. */
static int boot_next(int phase, int loading) {
    if (phase == 1 && loading) {
        return 2;
    }
    if (phase == 2 && !loading) {
        return 3;
    }
    return phase;
}
static int table_loading(void *table) {
    int32_t v;
    memcpy(&v, (unsigned char *)table + LX_VBI_LOADING, 4);
    return v != 0;
}
static int accept_ui(void) {
    DWORD thread = GetCurrentThreadId();
    if (thread == ui_thread) {
        __atomic_store_n(&ui_tls, gate_tls_self(), __ATOMIC_SEQ_CST);
        __atomic_store_n(&ui_tls_tick, stats.issued, __ATOMIC_SEQ_CST);
        return 1;
    }
    if (boot_mode && boot_phase == 3 && !boot_adopted && stats.issued && thread != main_thread) {
        unsigned char *base = gate_tls_self();
        if (gate_tls_worker(base)) {
            ui_thread = thread;
            boot_adopted = 1;
            __atomic_store_n(&ui_tls, base, __ATOMIC_SEQ_CST);
            __atomic_store_n(&ui_tls_tick, stats.issued, __ATOMIC_SEQ_CST);
            return 1;
        }
    }
    return 0;
}
#include "core/ahead.h"
static void close_connection(void) {
    peer_close();
    SOCKET owned = __atomic_exchange_n(&connection, INVALID_SOCKET, __ATOMIC_SEQ_CST);
    if (owned != INVALID_SOCKET) {
        x4_ahead_settle(X4_AHEAD_SENDS); /* it may send with this socket still (core/net/bulk_lane.h) */
        closesocket(owned);
    }
}
static int gate_sites_owned(void) {
    unsigned __int128 window;
    double speed;
    memcpy(&window, LX(LX_CALL_WINDOW), 16);
    memcpy(&speed, LX(LX_SPEED_VA), 8);
    return window == call_patched && dt_state() == DT_FIXED &&
           !*(volatile unsigned char *)LX(LX_MOVIE_FLAG_VA) && speed == 1.0 && world_identity_owned() &&
           path_owned() && pbud_owned() && region_rng_owned() && ai_wait_owned() && md_resume_owned() &&
           boot_hold_owned() && event_order_owned() && gravidar_owned() && gdl_owned() && tsnap_owned() &&
           lxt_inline_owned() && path_transform_observer_owned() && rid_owned() && md_timed_owned() &&
           lxs_owned() && find_order_owned() && ll_owned() && attention_owned() && spawn_rng_owned() &&
           nav_cadence_owned() && lxn_owned() && lx_pslot_owned() && lx_pilot_owned() && lx_pres_owned() &&
           lx_paim_owned() && lx_oos_owned();
}
static void finish(unsigned reason) {
    cov_unmark(); /* first: every coverage mark and page back before any other restore changes a page */
    stats.reason = reason;
    created_stop(); /* No created identity is recorded once STOP has begun. */
    fork_save_stop(); /* never kills a running child: its own watchdog ends it */
    InterlockedExchange(&stats.active, 0);
    if (installed) {
        stats.restored = call_swap(call_patched, call_original);
        if (stats.restored) {
            installed = 0;
        }
    }
    /* From the UI thread, let the main thread leave FrameTick first (best effort). */
    if (dt_installed && main_thread && GetCurrentThreadId() != main_thread) {
        wait_parked(500);
    }
    restore_dt();
    if (dt_installed) {
        stats.restored = 0;
    }
    navmesh_post_restore();
    if (navmesh_post_installed || navmesh_post_cleanup_uncertain) {
        stats.restored = 0;
    }
    economy_rng_restore(); /* Must not outlive its identity hooks. */
    if (economy_rng_installed || economy_rng_cleanup_uncertain) {
        stats.restored = 0;
    }
    linux_build_rng_restore(); /* The scheduler must not outlive its identity hooks. */
    if (linux_build_rng_installed) {
        stats.restored = 0;
    }
    if (!economy_rng_installed && !economy_rng_cleanup_uncertain && !linux_build_rng_installed) {
        world_identity_restore();
    }
    if (world_identity_installed) {
        stats.restored = 0;
    }
    pbud_restore();
    if (pbud_installed) {
        stats.restored = 0;
    }
    path_restore();
    if (path_installed) {
        stats.restored = 0;
    }
    path_det_restore();
    if (path_det_budget_applied) {
        stats.restored = 0;
    }
    region_rng_restore();
    if (region_rng_armed && !region_rng_restored) {
        stats.restored = 0;
    }
    wfire_restore();
    if (wfire_installed) {
        stats.restored = 0;
    }
    erng_restore();
    if (erng_installed) {
        stats.restored = 0;
    }
    lsj_restore();
    if (lsj_installed) {
        stats.restored = 0;
    }
    lmt_restore();
    if (lmt_installed) {
        stats.restored = 0;
    }
    laa_restore();
    if (laa_ship_installed || laa_agent_installed || laa_ml_installed) {
        stats.restored = 0;
    }
    lx_mrng_restore();
    if (lx_mrng_installed) {
        stats.restored = 0;
    }
    lx_tboot_restore();
    if (lx_tboot_installed) {
        stats.restored = 0;
    }
    lx_vev_restore();
    if (lx_vev_installed) {
        stats.restored = 0;
    }
    lx_nrw_restore();
    if (lx_nrw_installed || lx_nlh_step_installed) {
        stats.restored = 0;
    }
    lx_ss_restore();
    if (lx_ss_installed) {
        stats.restored = 0;
    }
    lx_prng_restore();
    if (lx_prng_installed) {
        stats.restored = 0;
    }
    lx_gsw_restore();
    if (lx_gsw_installed) {
        stats.restored = 0;
    }
    lx_sbody_restore();
    if (lx_sbody_installed) {
        stats.restored = 0;
    }
    lx_view_restore();
    if (lx_view_installed) {
        stats.restored = 0;
    }
    pt_restore();
    if (pt_installed) {
        stats.restored = 0;
    }
    tz_restore();
    if (tz_installed) {
        stats.restored = 0;
    }
    wr_restore();
    if (wr_installed) {
        stats.restored = 0;
    }
    wx_restore();
    if (wx_installed) {
        stats.restored = 0;
    }
    fl_restore();
    if (fl_installed) {
        stats.restored = 0;
    }
    lxpt_restore();
    lxbm_restore();
    lxbs_restore();
    lxvd_restore();
    lxai_restore();
    lxis_restore();
    lxiw_restore();
    if (lxiw_installed) {
        stats.restored = 0;
    }
    lxsh_restore();
    if (lxsh_installed) {
        stats.restored = 0;
    }
    lxsr_restore();
    if (lxsr_installed) {
        stats.restored = 0;
    }
    lxav_restore();
    if (lxav_installed) {
        stats.restored = 0;
    }
    lxps_restore();
    if (lxps_installed) {
        stats.restored = 0;
    }
    lxzp_restore();
    if (lxzp_installed_count()) {
        stats.restored = 0;
    }
    lxsp_restore();
    if (lxsp_installed) {
        stats.restored = 0;
    }
    lxwp_restore();
    if (lxwp_installed) {
        stats.restored = 0;
    }
    lxct_restore();
    if (lxct_installed) {
        stats.restored = 0;
    }
    lxwl_restore();
    if (lxwl_armed) {
        stats.restored = 0;
    }
    lxio_restore();
    lxaj_restore();
    if (lxio_installed) {
        stats.restored = 0;
    }
    lxsnd_restore();
    lxco_restore();
    if (lxco_installed) {
        stats.restored = 0;
    }
    lxul_restore();
    if (lxul_installed) {
        stats.restored = 0;
    }
    lxbc_restore();
    if (lxbc_installed) {
        stats.restored = 0;
    }
    lxfit_restore();
    if (lxsnd_installed) {
        stats.restored = 0;
    }
    lxd_restore();
    if (lxd_installed) {
        stats.restored = 0;
    }
    if (lxis_installed) {
        stats.restored = 0;
    }
    if (lxai_installed) {
        stats.restored = 0;
    }
    if (lxvd_installed) {
        stats.restored = 0;
    }
    if (lxbs_installed) {
        stats.restored = 0;
    }
    if (lxbm_installed) {
        stats.restored = 0;
    }
    lxmc_restore();
    if (lxmc_installed) {
        stats.restored = 0;
    }
    lxf_restore();
    if (lxf_installed || lxf_ctor_installed) {
        stats.restored = 0;
    }
    ai_wait_restore();
    if (ai_wait_armed && !ai_wait_restored) {
        stats.restored = 0;
    }
    md_resume_restore();
    if (md_resume_armed && !md_resume_restored) {
        stats.restored = 0;
    }
    boot_hold_restore();
    if (boot_hold_armed && !boot_hold_restored) {
        stats.restored = 0;
    }
    linux_event_rng_stop();
    event_order_restore();
    if (event_order_installed) {
        stats.restored = 0;
    }
    gravidar_restore();
    if (gravidar_installed) {
        stats.restored = 0;
    }
    nav_cadence_restore();
    if (nav_cadence_installed) {
        stats.restored = 0;
    }
    lxn_restore();
    if (lxn_installed) {
        stats.restored = 0;
    }
    gwide_restore();
    if (gwide_armed && !gwide_restored) {
        stats.restored = 0;
    }
    spawn_rng_restore();
    if (spawn_rng_armed && !spawn_rng_restored) {
        stats.restored = 0;
    }
    find_order_restore();
    if (find_order_armed && !find_order_restored) {
        stats.restored = 0;
    }
    ll_restore();
    if (ll_installed) {
        stats.restored = 0;
    }
    attention_restore();
    if (attention_installed) {
        stats.restored = 0;
    }
    path_transform_observer_restore();
    if (path_transform_observer_installed) {
        stats.restored = 0;
    }
    st_restore();
    if (st_installed || st_chain_installed) {
        stats.restored = 0;
    }
    fr_restore();
    if (fr_installed) {
        stats.restored = 0;
    }
    md_timed_restore();
    if (md_timed_armed && !md_timed_restored) {
        stats.restored = 0;
    }
    lxs_restore();
    if (script_rng_armed && !script_rng_restored) {
        stats.restored = 0;
    }
    gdl_restore();
    if (gdl_armed && !gdl_restored) {
        stats.restored = 0;
    }
    lxt_inline_restore();
    if (travel_inline_installed) {
        stats.restored = 0;
    }
    tsnap_restore();
    if (tsnap_installed) {
        stats.restored = 0;
    }
    rid_restore();
    rid_callers_restore();
    if (rid_installed) {
        stats.restored = 0;
    }
    created_restore();
    if (created_installed) {
        stats.restored = 0;
    }
    ai_sched_restore();
    lx_join_restore();
    lx_pdeath_restore();
    if (lx_pdeath_guard_installed) {
        stats.restored = 0;
    }
    lx_uirep_restore();
    if (lx_uirh_patched) {
        stats.restored = 0;
    }
    lx_paim_restore();
    if (lx_paim_any_installed()) {
        stats.restored = 0;
    }
    lx_pfire_restore();
    lx_pres_restore();
    if (!lx_pres_restored) {
        stats.restored = 0;
    }
    lx_pstk_restore();
    lx_pilot_restore();
    if (lx_pilot_installed) {
        stats.restored = 0;
    }
    lx_pslot_restore();
    if (lx_pslot_installed) {
        stats.restored = 0;
    }
    lx_render_rng_restore();
    if (lx_rrng_installed) {
        stats.restored = 0;
    }
    if (!lx_park_restore()) {
        stats.restored = 0;
    }
    if (!lx_jolt_yield_restore()) {
        stats.restored = 0;
    }
    if (!lx_cpref_restore()) {
        stats.restored = 0;
    }
    if (!lx_scope_fast_restore()) {
        stats.restored = 0;
    }
    lx_oos_restore();
    lx_sb_flush(stats.issued);
#ifdef X4_RUST_BRIDGE
    if (!x4perf_restore_all()) {
        stats.restored = 0;
    }
    perf_affinity_pinned = 0;
    perf_sim_pinned = 0;
#endif
    gate_fetch_remove();
    close_connection();
}
static void gate_original_once(void *frame, unsigned char loading) {
    gate_frame_tick(frame, loading);
}
static int closed_window(void) {
    return 0;
} /* no cheap SDL quit check from this thread yet; the timeout bounds the wait */
/* The per-frame reads of the timing rows: every guarded read, also those not through read_local. */
#define read_local_calls gate_read_count
/* Windows-only gate_timing.h counters (core/gate.c & check_split.h); zero on the frozen Linux C gate. */
static int64_t hash_calls, hash_kept_hits, hash_hashed, hash_kept_full;
static unsigned pin_stride;
static int64_t pin_stride_full, pin_stride_skipped, pin_stride_gap;
static struct {
    unsigned setting;
    int mode;
    int64_t full, work, skippable, late;
} check_split;
static struct {
    unsigned mode;
    int64_t full, state, forced, late, full_count;
} owned_turns;
static int lean_mode;
static volatile LONG64 lean_hint_bad;
#include "diagnostics/status_builder.h"
#include "core/gate_timing.h"
#include "core/net/wire_crypto_gate.h"
/* ReadProcessMemory on Windows; module ports call it under this name. */
static __attribute__((unused)) int read_local(const void *source, void *dest, size_t bytes) {
    return gate_read_local(source, dest, bytes);
}
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-const-variable"
#pragma GCC diagnostic ignored "-Wunused-function"
#include "x4/core.h"
#include "x4/generated/facts.h"
#pragma GCC diagnostic pop
/* The step watch's relay-wait marks (diagnostics/watches/step_watch.h, Windows only so far): nothing here. */
static inline void swatch_wait(void) {
}
static inline void swatch_waited(void) {
}
#include "core/net/lookahead.h"
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
#include "core/net/bulk_lane.h"
#include "core/net/adaptive.h"
#pragma GCC diagnostic pop
/* Protocol 2/3 permit wait, as the inline loop of the Windows gate_tick. 0: the
 * permit for completed+1 arrived; otherwise the stop reason. */
static unsigned gate_wait_permit(const char *packet, int length, char *reply, size_t capacity) {
    ULONGLONG start = GetTickCount64(), last = 0;
    for (;;) {
        ULONGLONG now = GetTickCount64();
        double game;
        memcpy(&game, image + GAME_RVA, 8);
        double drift = fabs(game - stats.game);
        if (drift > stats.wait_game_delta) {
            stats.wait_game_delta = drift;
        }
        if (drift > 0) {
            return 5;
        }
        if (closed_window()) {
            return 6;
        }
        if (now - start > timeout_ms) {
            return 7;
        }
        if (!last || now - last >= 100) {
            gate_wire_send(packet, (size_t)length);
            last = now;
            ++stats.waits;
        }
        int count = gate_wire_recv(reply, (int)capacity - 1);
        if (count < 0) {
            int error = WSAGetLastError();
            if (error != WSAETIMEDOUT && error != WSAEWOULDBLOCK) {
                return 8;
            }
            continue;
        }
        if (wcg.stop) {
            return wcg.stop;
        }
        reply[count] = 0;
        if ((size_t)count != strlen(reply)) {
            continue;
        }
        char permit[128], stop[128];
        snprintf(permit, sizeof(permit), "NGGO|%u|%s|%u|%llu", wire_version, secret, stats.slot,
                 (unsigned long long)(stats.completed + 1));
        snprintf(stop, sizeof(stop), "NGSTOP|%u|%s|%u|%llu", wire_version, secret, stats.slot,
                 (unsigned long long)stats.completed);
        if (!strcmp(reply, stop)) {
            return 1;
        }
        int accepted = wire_version == 3 ? gate_permit_blobs(reply, (size_t)count, permit, stats.slot,
                                                             wire_clients, blob_proposal, blob_inputs)
                                         : gate_permit_inputs(reply, permit, stats.slot, proposal, inputs[0],
                                                              inputs[1]);
        if (accepted < 0) {
            return 56;
        }
        if (accepted) {
            return 0;
        }
    }
}
/* Opt-in per-frame MoveWorker stream (boot/start option 2, test-only like the
 * Windows option): Windows seeds after the MoveWorker's pathing release, Linux at
 * admission, before FrameTick starts the frame. Only through the TLS base the UI
 * thread refreshed during the frame just completed. */
static void seed_frame(void) {
    unsigned char *base = __atomic_load_n(&ui_tls, __ATOMIC_SEQ_CST);
    uint64_t tick = __atomic_load_n(&ui_tls_tick, __ATOMIC_SEQ_CST);
    if (!base || !stats.completed || tick != stats.completed || !gate_tls_worker(base)) {
        ++seed_skips;
        return;
    }
    *gate_tls_rng(base) = lockstep_seed(LX_SEED_DOMAIN, stats.issued, 0, 0, 0, 0);
    ++rng_seeds;
}
static void gate_tick(void *frame, unsigned char loading) {
    if (!stats.active) {
        gate_original_once(frame, loading);
        return;
    }
    LARGE_INTEGER ft_entry;
    QueryPerformanceCounter(&ft_entry);
    DWORD thread = GetCurrentThreadId();
    if (!main_thread) {
        main_thread = thread;
#ifdef X4_RUST_BRIDGE
        if (!perf_affinity_pinned) {
            (void)x4perf_affinity_init_from_host();
            (void)x4perf_affinity_pin_pres_thread();
            perf_affinity_pinned = 1;
        }
#endif
    }
    gate_fetch_check();
    void *table;
    memcpy(&table, LX(LX_VBI_TABLE_VA), 8);
    if (world_identity_installed && world_identity_failures) {
        finish(72);
        gate_original_once(frame, loading);
        return;
    }
    if (navmesh_post_installed && !navmesh_post_check()) {
        finish(NAVMESH_POST_STOP_REASON);
        gate_original_once(frame, loading);
        return;
    }
    if (path_transform_observer_installed && !path_transform_observer_check()) {
        finish(PATH_TRANSFORM_OBSERVER_STOP_REASON);
        gate_original_once(frame, loading);
        return;
    }
    if (path_det_mask && path_det_failures) {
        finish(79);
        gate_original_once(frame, loading);
        return;
    }
    if (region_rng_armed && region_rng_failures) {
        finish(93);
        gate_original_once(frame, loading);
        return;
    }
    if (wfire_installed && !wfire_check()) {
        finish(132);
        gate_original_once(frame, loading);
        return;
    } /* WFIRE_STOP_REASON */
    if (erng_installed && !erng_check()) {
        finish(136);
        gate_original_once(frame, loading);
        return;
    } /* ERNG_STOP_REASON */
    if (economy_rng_installed && !economy_rng_check()) {
        finish(ECONOMY_RNG_STOP_REASON);
        gate_original_once(frame, loading);
        return;
    }
    if (linux_build_rng_installed && !linux_build_rng_check()) {
        finish(152);
        gate_original_once(frame, loading);
        return;
    }
    if (lsj_installed && !lsj_check()) {
        finish(58);
        gate_original_once(frame, loading);
        return;
    } /* LSJ_STOP_REASON */
    if (lmt_installed && !lmt_check()) {
        finish(100);
        gate_original_once(frame, loading);
        return;
    } /* LMT_STOP_REASON */
    if ((laa_ship_installed || laa_agent_installed || laa_ml_installed) && !laa_check()) {
        finish(161);
        gate_original_once(frame, loading);
        return;
    }
    if (lx_tboot_installed && !lx_tboot_check()) {
        finish(257);
        gate_original_once(frame, loading);
        return;
    }
    if ((lx_nrw_installed || lx_nlh_step_installed) && !lx_nrw_check()) {
        finish(198);
        gate_original_once(frame, loading);
        return;
    }
    if (lx_ss_installed && !lx_ss_check()) {
        finish(140);
        gate_original_once(frame, loading);
        return;
    }
    if (lx_prng_installed && !lx_prng_check()) {
        finish(251);
        gate_original_once(frame, loading);
        return;
    }
    if (lx_view_installed && !lx_view_check()) {
        finish(97);
        gate_original_once(frame, loading);
        return;
    }
    if (lx_sbody_installed && !lx_sbody_check()) {
        finish(228);
        gate_original_once(frame, loading);
        return;
    }
    if (lx_gsw_installed && !lx_gsw_check()) {
        finish(229);
        gate_original_once(frame, loading);
        return;
    }
    if (pt_installed && !pt_check()) {
        finish(142);
        gate_original_once(frame, loading);
        return;
    } /* PT_STOP_REASON */
    if (tz_installed && !tz_check()) {
        finish(144);
        gate_original_once(frame, loading);
        return;
    } /* TZ_STOP_REASON */
    if (wr_installed && !wr_check()) {
        finish(143);
        gate_original_once(frame, loading);
        return;
    } /* WR_STOP_REASON */
    if (wx_installed && !wx_check()) {
        finish(146);
        gate_original_once(frame, loading);
        return;
    } /* WX_STOP_REASON */
    if (fl_installed && !fl_check()) {
        finish(189);
        gate_original_once(frame, loading);
        return;
    } /* FL_STOP_REASON */
    if (lxbm_installed && !lxbm_check()) {
        finish(204);
        gate_original_once(frame, loading);
        return;
    } /* LXBM_STOP_REASON */
    if (lxbs_installed && !lxbs_check()) {
        finish(205);
        gate_original_once(frame, loading);
        return;
    } /* LXBS_STOP_REASON */
    if (lxvd_installed && (!lxvd_owned() || lxvd_failures)) {
        finish(44);
        gate_original_once(frame, loading);
        return;
    } /* Windows: 44 */
    if (lxai_installed && !lxai_check()) {
        finish(206);
        gate_original_once(frame, loading);
        return;
    } /* LXAI_STOP_REASON */
    if (lxis_installed && !lxis_check()) {
        finish(208);
        gate_original_once(frame, loading);
        return;
    } /* LXIS_STOP_REASON */
    if (lxiw_installed && !lxiw_check()) {
        finish(209);
        gate_original_once(frame, loading);
        return;
    } /* LXIW_STOP_REASON */
    if (lxsh_installed) {
        const unsigned why = lxsh_check();
        if (why) {
            finish(why);
            gate_original_once(frame, loading);
            return;
        }
    } /* 211, 165, 46 */
    if (lxsr_installed && !lxsr_check()) {
        finish(210);
        gate_original_once(frame, loading);
        return;
    } /* LXSR_STOP_REASON */
    if (lxav_installed && !lxav_check()) {
        finish(212);
        gate_original_once(frame, loading);
        return;
    } /* LXAV_STOP_REASON */
    if (lxps_installed && !lxps_check()) {
        finish(213);
        gate_original_once(frame, loading);
        return;
    } /* LXPS_STOP_REASON */
    if (lxzp_installed_count() && !lxzp_check()) {
        finish(214);
        gate_original_once(frame, loading);
        return;
    } /* LXZP_STOP_REASON */
    if (lxsp_installed && !lxsp_check()) {
        finish(199);
        gate_original_once(frame, loading);
        return;
    } /* LXSP_STOP_REASON */
    if (lxwp_installed && !lxwp_check()) {
        finish(216);
        gate_original_once(frame, loading);
        return;
    } /* LXWP_STOP_REASON */
    if (lxct_installed && !lxct_check()) {
        finish(70);
        gate_original_once(frame, loading);
        return;
    } /* the contact diag, as Windows */
    if (lxio_installed && !lxio_check()) {
        finish(215);
        gate_original_once(frame, loading);
        return;
    } /* LXIO_STOP_REASON, as Windows */
    if (lxaj_installed_count() && !lxaj_check()) {
        finish(220);
        gate_original_once(frame, loading);
        return;
    } /* LXAJ_STOP_REASON */
    if (lxsnd_installed && !lxsnd_check()) {
        finish(217);
        gate_original_once(frame, loading);
        return;
    } /* LXSND_STOP_REASON */
    if (lxco_installed && !lxco_check()) {
        finish(219);
        gate_original_once(frame, loading);
        return;
    } /* LXCO_STOP_REASON */
    if (lxul_installed && !lxul_check()) {
        finish(170);
        gate_original_once(frame, loading);
        return;
    } /* LXUL_STOP_REASON */
    if (lxbc_installed && !lxbc_check()) {
        finish(94);
        gate_original_once(frame, loading);
        return;
    } /* LXBC_STOP_REASON */
    if (lxd_installed && !lxd_check()) {
        finish(218);
        gate_original_once(frame, loading);
        return;
    } /* LXD_STOP_REASON */
    if (lxmc_installed && !lxmc_check()) {
        finish(166);
        gate_original_once(frame, loading);
        return;
    } /* LXMC_STOP_REASON */
    if ((lxf_installed || lxf_ctor_installed) && (!lxf_owned() || lxf_failures)) {
        finish(55);
        gate_original_once(frame, loading);
        return;
    } /* flight, as Windows */
    if (ai_wait_armed && ai_wait_failures) {
        finish(88);
        gate_original_once(frame, loading);
        return;
    }
    if (boot_hold_armed && boot_hold_failures) {
        finish(86);
        gate_original_once(frame, loading);
        return;
    }
    if (md_resume_armed && md_resume_failures) {
        finish(87);
        gate_original_once(frame, loading);
        return;
    }
    if (event_order_armed && event_order_failures) {
        finish(80);
        gate_original_once(frame, loading);
        return;
    }
    if (linux_event_rng_armed && !linux_event_rng_check()) {
        finish(151);
        gate_original_once(frame, loading);
        return;
    }
    if (gravidar_installed && gravidar_failures) {
        finish(62);
        gate_original_once(frame, loading);
        return;
    }
    if (gravidar_key_failures || gravidar_time_failures) {
        finish(83);
        gate_original_once(frame, loading);
        return;
    }
    if (ai_sched_armed && ai_sched_failures) {
        finish(84);
        gate_original_once(frame, loading);
        return;
    }
    if (gdl_armed && gdl_failures) {
        finish(121);
        gate_original_once(frame, loading);
        return;
    }
    if (tsnap_installed && tsnap_failures) {
        finish(89);
        gate_original_once(frame, loading);
        return;
    }
    if (script_rng_armed && script_rng_failures) {
        finish(82);
        gate_original_once(frame, loading);
        return;
    }
    if (md_timed_armed && md_timed_failures) {
        finish(86);
        gate_original_once(frame, loading);
        return;
    }
    if (find_order_armed && find_order_failures) {
        finish(92);
        gate_original_once(frame, loading);
        return;
    }
    if (ll_installed && !ll_check()) {
        finish(172);
        gate_original_once(frame, loading);
        return;
    } /* LL_STOP_REASON */
    if (fr_installed && !fr_check()) {
        finish(179);
        gate_original_once(frame, loading);
        return;
    } /* FR_STOP_REASON */
    if (attention_installed && attention_failures) {
        finish(54);
        gate_original_once(frame, loading);
        return;
    }
    if (created_armed && created_failures) {
        finish(96);
        gate_original_once(frame, loading);
        return;
    }
    if (nav_cadence_installed && nav_cadence_failures) {
        finish(95);
        gate_original_once(frame, loading);
        return;
    }
    if (lxn_installed && lxn_failures) {
        finish(42);
        gate_original_once(frame, loading);
        return;
    } /* LXN_STOP_REASON, Windows: 42 */
    if (gwide_active && !gwide_check()) {
        finish(150);
        gate_original_once(frame, loading);
        return;
    }
    if (spawn_rng_armed && spawn_rng_failures) {
        finish(110);
        gate_original_once(frame, loading);
        return;
    }
    if (boot_mode && boot_phase < 3) {
        if (thread != main_thread || GetTickCount64() - boot_started > LX_BOOT_TIMEOUT_MS) {
            finish(26);
            gate_original_once(frame, loading);
            return;
        }
        boot_phase = boot_next(boot_phase, loading || (table && table_loading(table)));
        navmesh_post_publish((unsigned)boot_phase, stats.issued);
        if (boot_phase < 3) {
            /* Zero the idle Gravidar round-robin cursor before the load pass. */
            if (ai_sched_armed && !ai_sched_boot(boot_phase)) {
                InterlockedIncrement64(&ai_sched_failures);
                finish(84);
            }
            gate_original_once(frame, loading);
            return;
        }
        boot_admitted_ms = GetTickCount64() - boot_started;
        if (ai_sched_armed && !ai_sched_release()) {
            InterlockedIncrement64(&ai_sched_failures);
            finish(84);
            gate_original_once(frame, loading);
            return;
        }
        world_identity_seal(); /* Imports are over (Windows seals here too). */
        /* Later creations get created identities; with native_gate_created_load the load-created ones too, here. */
        if (!created_begin()) {
            finish(96);
            gate_original_once(frame, loading);
            return;
        }
        if (!rid_seal()) {
            finish(130);
            gate_original_once(frame, loading);
            return;
        }
        if (world_identity_installed && world_identity_failures) {
            finish(72);
            gate_original_once(frame, loading);
            return;
        }
        if (gravidar_time_sync && !gravidar_boot_drain()) {
            InterlockedIncrement64(&gravidar_time_failures);
            finish(83);
            gate_original_once(frame, loading);
            return;
        }
        if (ai_sched_armed && !ai_sched_admit()) {
            InterlockedIncrement64(&ai_sched_failures);
            finish(84);
            gate_original_once(frame, loading);
            return;
        }
        if (boot_hold_armed && !boot_hold_admit()) {
            InterlockedIncrement64(&boot_hold_failures);
            finish(86);
            gate_original_once(frame, loading);
            return;
        }
        if (gdl_armed && !gdl_admit()) {
            InterlockedIncrement64(&gdl_failures);
            finish(121);
            gate_original_once(frame, loading);
            return;
        }
        /* The battle fixture's twelve, all or none (Windows snapshot_bind, stop 74). */
        if (lxb_configured && !lxb_bind()) {
            __atomic_add_fetch(&lxb_failures, 1, __ATOMIC_SEQ_CST);
            finish(74);
            gate_original_once(frame, loading);
            return;
        }
        if (!lx_join_admit()) {
            finish(200);
            gate_original_once(frame, loading);
            return;
        }
    }
    if (thread != main_thread || loading || !table || table_loading(table)) {
        finish(2);
        gate_original_once(frame, loading);
        return;
    }
    if (!gate_sites_owned()) {
        finish(3);
        gate_original_once(frame, loading);
        return;
    }
    memcpy(&stats.game, LX(LX_GAME_VA), 8);
    memcpy(&stats.real, LX(LX_REAL_VA), 8);
    if (stats.issued) {
        double error = fabs((stats.game - previous_game) - gate_tick_dt());
        if (error > stats.max_dt_error) {
            stats.max_dt_error = error;
        }
        if (error > 1e-8 || stats.report_tick != stats.issued) {
            finish(4);
            gate_original_once(frame, loading);
            return;
        }
    }
    stats.completed = stats.issued;
    /* The frame just run is complete and its MoveWorker joined: resolve its creations. */
    if (!created_frame(stats.completed)) {
        finish(96);
        gate_original_once(frame, loading);
        return;
    }
    if (!rid_frame(stats.completed)) {
        finish(130);
        gate_original_once(frame, loading);
        return;
    }
    if (lmt_installed && !lmt_join(stats.completed)) {
        finish(100);
        gate_original_once(frame, loading);
        return;
    } /* the passes kicked at its end */
    actor_all_frame(stats.completed); /* fold the frame's all-ship actor RNG tallies (default off) */
    fork_save_frame(stats.completed); /* default off; never stops the session */
    lx_join_boundary(stats.completed);
    static char packet[GATE_STATE_MAX], reply[GATE_PERMIT_MAX];
    uint64_t gamebits, realbits;
    memcpy(&gamebits, &stats.game, 8);
    memcpy(&realbits, &stats.real, 8);
    int length =
            wire_adaptive
                    ? snprintf(packet, sizeof(packet), "NGSTATE|5|%s|%u|%llu|%016llx|%016llx|%s|%u|%u|%s",
                               secret, stats.slot, (unsigned long long)stats.completed,
                               (unsigned long long)gamebits, (unsigned long long)realbits, digest,
                               wire_clients, adapt_epoch, blob_proposal)
            : wire_lookahead
                    ? snprintf(packet, sizeof(packet), "NGSTATE|4|%s|%u|%llu|%016llx|%016llx|%s|%u|%u|%s",
                               secret, stats.slot, (unsigned long long)stats.completed,
                               (unsigned long long)gamebits, (unsigned long long)realbits, digest,
                               wire_clients, wire_lookahead, blob_proposal)
            : wire_version == 3
                    ? snprintf(packet, sizeof(packet), "NGSTATE|3|%s|%u|%llu|%016llx|%016llx|%s|%u|%s",
                               secret, stats.slot, (unsigned long long)stats.completed,
                               (unsigned long long)gamebits, (unsigned long long)realbits, digest,
                               wire_clients, blob_proposal)
                    : snprintf(packet, sizeof(packet), "NGSTATE|2|%s|%u|%llu|%016llx|%016llx|%s|%s", secret,
                               stats.slot, (unsigned long long)stats.completed, (unsigned long long)gamebits,
                               (unsigned long long)realbits, digest, proposal);
    /* gate.wire_crypto: the first frame runs the handshake; every report then carries its signed input record. */
    if (wcg.armed && length >= 0 && (size_t)length < sizeof(packet)) {
        unsigned crypto_reason = wcg_prepare(packet, &length, sizeof(packet));
        if (crypto_reason) {
            finish(crypto_reason);
            gate_original_once(frame, loading);
            return;
        }
    }
    LARGE_INTEGER ft_begin, ft_permit, ft_end;
    QueryPerformanceCounter(&ft_begin);
    if (ft_last_end) {
        LARGE_INTEGER prior;
        prior.QuadPart = (LONGLONG)ft_last_end;
        ft_outside = ft_us(prior, ft_begin);
        ft_sum_outside += ft_outside;
    }
    if (stats.active && stats.completed && boot_phase == 3 && lx_sb.last_permit_qpc) {
        LARGE_INTEGER prev_p;
        prev_p.QuadPart = (LONGLONG)lx_sb.last_permit_qpc;
        lx_sb_record_step(stats.completed, ft_us(prev_p, ft_begin), lx_sb.last_wait_us);
    }
    ft_pre = ft_us(ft_entry, ft_begin);
    ft_sum_pre += ft_pre;
    {
        uint64_t reads = read_local_calls;
        ft_reads = reads - ft_reads_last;
        ft_reads_last = reads;
    }
    unsigned reason;
    if (length < 0 || (size_t)length >= sizeof(packet)) {
        reason = 56;
    } else if (wire_adaptive) {
        reason = adapt_frame(packet, (size_t)length, reply, sizeof(reply)); /* protocol 5 */
    } else if (wire_lookahead) {
        reason = lookahead_frame(packet, (size_t)length, reply, sizeof(reply)); /* protocol 4 */
    } else {
        reason = gate_wait_permit(packet, length, reply, sizeof(reply));
    }
    if (reason) {
        finish(reason);
    } else {
        previous_game = stats.game;
        ++stats.issued;
        lx_tboot_sync();
        navmesh_post_publish((unsigned)boot_phase, stats.issued);
        if (seed_frames && !path_installed) {
            seed_frame(); /* else after the release, as on Windows (gate_path.h) */
        }
    }
    QueryPerformanceCounter(&ft_permit);
    ft_wait = ft_us(ft_begin, ft_permit);
    if (stats.active) {
        gate_pace_debt_note(stats.issued);
        gate_pace_wait(); /* native_gate_tick_hz: real time, after the report left */
    }
    if (stats.active && trate_armed) {
        LARGE_INTEGER f;
        QueryPerformanceFrequency(&f);
        unsigned r = trate_step(stats.issued, f.QuadPart);
        if (r) {
            finish(r);
            gate_original_once(frame, loading);
            return;
        }
        trate_count();
        if (trate_test_due(stats.issued)) {
            LARGE_INTEGER a, b;
            QueryPerformanceCounter(&a);
            do {
                YieldProcessor();
                QueryPerformanceCounter(&b);
            } while ((b.QuadPart - a.QuadPart) * 1000 < (int64_t)trate_test_ms * f.QuadPart);
            ++trate_test_steps;
        }
    }
    QueryPerformanceCounter(&ft_permit);
    if (stats.active && stats.issued && boot_phase == 3) {
        lx_sb.last_permit_qpc = (uint64_t)ft_permit.QuadPart;
        lx_sb.last_wait_us = ft_wait + gate_pace_us;
    }
    if (stats.active && trate_armed) {
        LARGE_INTEGER f;
        QueryPerformanceFrequency(&f);
        trate_load_note(ft_permit.QuadPart, f.QuadPart, gate_pace_us + ft_wait);
        char load[176];
        int n = trate_load_report(load, sizeof(load), ft_permit.QuadPart, f.QuadPart, secret, stats.slot,
                                  stats.issued, ft_frame);
        if (n > 0) {
            gate_wire_send(load, (size_t)n);
        }
    }
    if (!lx_park_check()) {
        finish(245);
        gate_original_once(frame, loading);
        return;
    }
    if (stats.active && (lx_pilot_armed || lx_pstk_armed || lx_pfire_armed) && !path_installed &&
        !lx_pilot_play_pass()) {
        finish(lx_pstk_armed ? 155u : lx_pfire_armed ? 112u : 91u);
        gate_original_once(frame, loading);
        return;
    }
    if (stats.active && !lx_park_step(stats.issued)) {
        finish(245);
        gate_original_once(frame, loading);
        return;
    }
    if (stats.active && lx_gsw_installed) {
        lx_gsw_tick();
    }
    if (stats.active && boot_phase == 3) {
        lx_jolt_yield_ensure();
        lx_cpref_ensure();
        lx_scope_fast_ensure();
        lx_oos_ensure_installed();
    }
    gate_original_once(frame, loading);
    QueryPerformanceCounter(&ft_end);
    ft_frame = ft_us(ft_permit, ft_end);
#ifdef X4_RUST_BRIDGE
    if (stats.active && stats.issued) {
        const uint32_t dt_us = (uint32_t)(gate_tick_dt() * 1000000.0 + 0.5);
        if (x4perf_m2_sim_store_mode()) {
            (void)x4perf_m2_sim_store_on_step(stats.issued, dt_us);
        }
        if (x4perf_m3_any_enabled()) {
            (void)x4perf_m3_on_step(stats.issued, dt_us);
        }
        if (x4perf_m56_any_enabled()) {
            (void)x4perf_m56_on_step(stats.issued, dt_us, ft_frame);
        }
    }
#endif
    ft_sum_wait += ft_wait;
    ft_sum_frame += ft_frame;
    ++ft_frames;
    ft_last_end = (uint64_t)ft_end.QuadPart;
}
/* The permanent thunk page within rel32 reach of the call: jmp [rip+0] to
 * gate_tick. A jump keeps the caller's return address, so no frame or unwind
 * entry of its own exists. Written before it is executable, then r-x for good. */
static void lxw_thunk_write(unsigned char *page);
static void lxp_thunk_write(unsigned char *page);
static void lxm_thunk_write(unsigned char *page);
static void lxb_thunk_write(unsigned char *page);
static void lxe_thunk_write(unsigned char *page);
static void lxg_thunk_write(unsigned char *page);
static void lxt_thunk_write(unsigned char *page);
static void lxt_inline_thunk_write(unsigned char *page);
static void lxi_thunk_write(unsigned char *page);
static void lxs_thunk_write(unsigned char *page);
static void lxo_thunk_write(unsigned char *page);
static void lxn_thunk_write(unsigned char *page);
static void lxl_thunk_write(unsigned char *page);
static void lxa_thunk_write(unsigned char *page);
static void lxf_thunk_write(unsigned char *page);
static void lxc_thunk_write(unsigned char *page);
static unsigned char *make_thunk(void) {
    unsigned char *p = gate_near_page(LX(LX_CALL_VA));
    if (!p) {
        return NULL;
    }
    void *target = (void *)gate_tick;
    memset(p, 0xcc, GATE_PAGE);
    p[0] = 0xff;
    p[1] = 0x25;
    memset(p + 2, 0, 4);
    memcpy(p + 6, &target, 8);
    lxw_thunk_write(p); /* world identity hook and trampoline (gate_world.h), used only when installed */
    lxp_thunk_write(p); /* the pathing release (gate_path.h), likewise */
    lxm_thunk_write(p); /* the MD delay call (gate_md_resume.h), likewise */
    lxb_thunk_write(p); /* AIDirector::Move (gate_boot_hold.h), likewise */
    lxe_thunk_write(p); /* the event delivery call (gate_event_order.h), likewise */
    lxg_thunk_write(p); /* the MoveWorker's Gravidar publish (gate_gravidar.h), likewise */
    lxt_inline_thunk_write(p);
    lxt_thunk_write(p); /* the batch job (gate_travel_snapshot.h), likewise */
    lxi_thunk_write(p); /* the ID map's Remove (gate_runtime_ids.h), likewise */
    lxs_thunk_write(p); /* the script entries (gate_script_rng.h), likewise */
    lxo_thunk_write(p); /* the result store call (gate_find_order.h), likewise */
    lxn_thunk_write(p); /* the ship generator (gate_spawn_rng.h), likewise */
    lxl_thunk_write(p); /* the loadout calls and rests (gate_loadout_order.h), likewise */
    lxa_thunk_write(p); /* the attention timer (gate_attention.h), likewise */
    lxf_thunk_write(p); /* the flight parameter refresh (gate_fp_redirect.h), likewise */
    lxc_thunk_write(p); /* FR8's three calls in the Linear step (gate_step_trace.h), likewise */
    if (mprotect(p, GATE_PAGE, PROT_READ | PROT_EXEC)) {
        munmap(p, GATE_PAGE);
        return NULL;
    }
    return p;
}
/* Keep this module loaded for the process: the thunk jumps into it. */
static int start_gate(unsigned slot, unsigned port, const char *token, unsigned timeout,
                      const char *initial_digest, int boot);
static int pin_module(void) {
    Dl_info info;
    if (!dladdr((void *)start_gate, &info) || !info.dli_fname) {
        return 0;
    }
    return dlopen(info.dli_fname, RTLD_NOW | RTLD_NOLOAD | RTLD_NODELETE) != NULL;
}
static int start_gate(unsigned slot, unsigned port, const char *token, unsigned timeout,
                      const char *initial_digest, int boot) {
    if (used || slot < 1 || slot > wire_clients || (wire_lookahead && wire_version != 3) ||
        (wire_adaptive && (wire_version != 3 || wcg.armed || peer_on())) ||
        (trate_armed && (wcg.armed || peer_on())) || (wcg.armed && wire_version != 3) || !peer_config_ok() ||
        port < 1024 || port > 65535 || timeout < 1000 || timeout > 300000 || !valid_hex(token, 32) ||
        !valid_hex(initial_digest, 64)) {
        return 10;
    }
    if (!verify()) {
        return 11;
    }
    if (*(volatile unsigned char *)LX(LX_MOVIE_FLAG_VA)) {
        return boot ? 27 : 12;
    }
    /* start: another owner fixed dt (the x4mp-agent fixed60 pattern); boot: the
     * original FrameTick, which the gate fixes itself. */
    if (!boot && dt_state() != DT_FIXED) {
        return 12;
    }
    if (boot && dt_state() != DT_ORIGINAL) {
        return 27;
    }
    void *table;
    memcpy(&table, LX(LX_VBI_TABLE_VA), 8);
    if (!table || (!boot && table_loading(table))) {
        return 13;
    }
    if (gate_env.pin && !pin_module()) {
        return 15;
    }
    if (boot && !install_dt()) {
        return 27;
    }
    connection = socket(AF_INET, SOCK_DGRAM | SOCK_CLOEXEC, IPPROTO_UDP);
    if (connection == INVALID_SOCKET) {
        restore_dt();
        return 17;
    }
    struct sockaddr_in remote;
    memset(&remote, 0, sizeof(remote));
    remote.sin_family = AF_INET;
    remote.sin_port = htons((uint16_t)port);
    remote.sin_addr.s_addr = relay_address ? relay_address : htonl(INADDR_LOOPBACK);
    struct timeval receive_timeout = {0, 25000};
    if (setsockopt(connection, SOL_SOCKET, SO_RCVTIMEO, &receive_timeout, sizeof(receive_timeout))) {
        finish(77);
        return 77;
    }
    if (connect(connection, (struct sockaddr *)&remote, sizeof(remote))) {
        finish(18);
        return 18;
    }
    if (!gate_frame_tick) {
        gate_frame_tick = (tick_fn)(void *)LX(LX_TICK_VA);
    }
    thunk = make_thunk();
    if (!thunk) {
        finish(19);
        return 19;
    }
    intptr_t distance = (intptr_t)thunk - (intptr_t)(LX(LX_CALL_VA) + 5);
    if (distance < INT32_MIN || distance > INT32_MAX) {
        finish(19);
        return 19;
    }
    memcpy(&call_original, LX(LX_CALL_WINDOW), 16);
    call_patched = call_original;
    int32_t rel = (int32_t)distance;
    memcpy((unsigned char *)&call_patched + (LX_CALL_VA + 1 - LX_CALL_WINDOW), &rel, 4);
    memset(&stats, 0, sizeof(stats));
    lx_sb_reset();
#ifdef X4_RUST_BRIDGE
    __atomic_add_fetch(&lx_perf_session_gen, 1u, __ATOMIC_RELAXED);
#endif
    stats.slot = slot;
    strcpy(secret, token);
    strcpy(digest, initial_digest);
    lookahead_reset();
    adapt_reset();
    strcpy(initial_state_digest, initial_digest);
    remote_port = port;
    ui_thread = GetCurrentThreadId();
    __atomic_store_n(&ui_tls, gate_tls_self(), __ATOMIC_SEQ_CST);
    gate_fetch_install();
    timeout_ms = timeout;
    stats.active = 1;
    used = 1;
    boot_mode = boot;
    boot_started = GetTickCount64();
    if (!call_swap(call_original, call_patched)) {
        finish(20);
        return 20;
    }
    installed = 1;
    return 0;
}
#include "core/gate_exports.h"
#include "core/gate_lua_abi.h"
static int lua_start(lua_State *L) {
    int result = x4gate_start((unsigned)p_lua_tonumber(L, 1), (unsigned)p_lua_tonumber(L, 2),
                              p_lua_tolstring(L, 3, NULL), (unsigned)p_lua_tonumber(L, 4),
                              p_lua_tolstring(L, 5, NULL));
    double options = p_lua_tonumber(L, 6);
    /* Option 2 (frame seed) only; 1 and 3 need the serial pathing hook, not ported. */
    if (!result && options == 2) {
        seed_frames = 1;
    } else if (!result && options != 0) {
        finish(21);
        result = 21;
    }
    p_lua_pushnumber(L, result);
    return 1;
}
#include "core/gate_lua_wire.h"
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
#include "core/net/lua/adaptive_lua.h"
#include "core/net/lua/bulk_lane_lua.h"
#include "core/tick_rate/c_shared_pace.h"
#include "core/lua/tick_rate_lua.h"
#pragma GCC diagnostic pop
#include "gate_world.h"
#include "gate_world_created.h"
#include "gate_world_motion_watch.h"
#include "gate_navmesh_post_observe.h"
#include "gate_economy_watch.h"
#include "gate_path.h"
#include "gate_pilot_slots.h"
#include "gate_pilot_inputs.h"
#include "gate_pilot_stock.h"
#include "gate_pilot_present.h"
#include "gate_pilot_weapons.h"
#include "gate_path_budget.h"
#include "gate_script_rng.h"
#include "gate_find_order.h"
#include "gate_spawn_rng.h"
#include "gate_loadout_order.h"
#include "gate_attention.h"
#include "gate_step_trace.h"
#include "gate_fp_redirect.h"
#include "gate_coverage.h"
#include "gate_nav.h"
#include "gate_region.h"
#include "gate_ai_wait.h"
#include "gate_md_resume.h"
#include "gate_boot_hold.h"
#include "gate_event_rng.h"
#include "gate_event_order.h"
#include "gate_gravidar.h"
#include "gate_gravidar_deadlines.h"
#include "gate_oos_stride.h"
#include "gate_travel_snapshot.h"
#include "gate_travel_determinism.h"
#include "gate_path_transform_observe.h"
#include "gate_runtime_ids.h"
#include "gate_fork_save.h"
#include "gate_weapon_fire.h"
#include "gate_engine_rng.h"
#include "gate_build_rng.h"
#include "gate_economy_rng.h"
#include "gate_spline_join.h"
#include "gate_mass_traffic.h"
#include "gate_parked.h"
#include "gate_jolt_yield.h"
#include "gate_cache_prefetch.h"
#include "gate_actor_all.h"
#include "gate_move_rng.h"
#include "gate_turret_boot.h"
#include "gate_view_events.h"
#include "gate_player_timer.h"
#include "gate_tempzone_order.h"
#include "gate_warp_rng.h"
#include "gate_warp_exit.h"
#include "gate_flight_limits.h"
#include "determinism/physics/body_mass.h" /* the read-only census, shared with Windows */
#include "gate_body_mass.h"
#include "gate_sound_rng.h"
#include "determinism/random/death/death_all.h"
#include "gate_death_rng.h"
#include "gate_mining_camera.h"
#include "gate_flight.h"
#include "gate_battle.h"
#include "gate_body_step.h"
#include "gate_velocity.h"
#include "gate_impulse.h"
#include "gate_contact.h"
#include "gate_island_order.h"
#include "gate_contact_orient.h"
#include "gate_ui_lazy.h"
#include "gate_bullet_cadence.h"
#include "diagnostics/traces/fit_rows.h"
#include "gate_fit_trace.h"
#include "gate_area_jobs.h" /* the area, construction and probe jobs at the tick of their request (native_gate_area_jobs) */
#include "gate_worker_layout.h"
#include "gate_ik_diag.h"
#include "gate_ik_step.h"
#include "gate_ik_wrap.h"
#include "gate_shape.h"
#include "gate_steer_roll.h"
#include "gate_avoid_angle.h"
#include "gate_pursuit_speed.h"
#include "gate_zone_pending.h"
#include "gate_spline_phase.h"
#include "gate_weave_phase.h"
#include "gate_ui_replay.h"
#include "gate_scope_fast.h"
#include "gate_nav_local_hold.h"
#include "gate_ship_sound_rng.h"
#include "gate_present_rng.h"
#include "gate_pilot_lifecycle.h"
#include "gate_view_points.h"
#include "gate_ship_bodies.h"
#include "gate_gate_sweep.h"
#include "gate_join.h"
static int lua_flight_faults(lua_State *L) {
    char out[512];
    int n = accept_ui() ? lxf_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* native_gate_flight_diag's trace rows (logged, not hashed): the fixture sample's keyed calls (gate.flight), the model's
 * current avoidance time and obstacle count (gate.avoidance; Windows keeps copies before and after each update). */
static int lua_flight(lua_State *L) {
    double actor = p_lua_tonumber(L, 1);
    static char out[8192];
    if (!accept_ui() || !isfinite(actor) || actor < 1 || actor > LXF_ACTORS || floor(actor) != actor) {
        p_lua_pushnil(L);
        return 1;
    }
    const lxf_sample *s = &lxf_samples[(unsigned)actor - 1];
    /* Windows' FLIGHT row order (core/gate.c lua_flight); the model block is Linux's 0x3b0 bytes (fields 0x10 lower). */
    int n = snprintf(
            out, sizeof(out),
            "tick=%llu calls=%llu cheap=%llu applied_cheap=%llu dt=%08x rng_before=%016llx rng_after=%016llx before=",
            (unsigned long long)s->tick, (unsigned long long)s->calls, (unsigned long long)s->cheap,
            (unsigned long long)s->applied_cheap, s->dt, (unsigned long long)s->rng_before,
            (unsigned long long)s->rng_after);
#define WORDS(a, count)                                                            \
    do {                                                                           \
        for (unsigned w = 0; w < (count) && n > 0 && (size_t)n < sizeof(out); w++) \
            n += snprintf(out + n, sizeof(out) - (size_t)n, "%08x", (a)[w]);       \
    } while (0)
    WORDS(s->before, 24u);
    n += snprintf(out + n, sizeof(out) - (size_t)n, " after=");
    WORDS(s->after, 24u);
    n += snprintf(out + n, sizeof(out) - (size_t)n, " behaviour=0 model=");
    WORDS(s->model_before, LXF_MODEL_BYTES / 4u);
    n += snprintf(out + n, sizeof(out) - (size_t)n, " limits=");
    WORDS(s->agent_limits, 0x60u / 4u);
    n += snprintf(out + n, sizeof(out) - (size_t)n, " input=");
    WORDS(s->slot_before, 0x1a0u / 4u);
    n += snprintf(out + n, sizeof(out) - (size_t)n, " params=");
    WORDS(s->params_before, 0x1a0u / 4u);
#undef WORDS
    n += snprintf(out + n, sizeof(out) - (size_t)n,
                  " time=%016llx tls_time=%016llx flags=%u/%u kind=%s init_generation=%llu",
                  (unsigned long long)s->time_bits, (unsigned long long)s->tls_time, s->last_cheap,
                  s->last_player, s->model ? "steering" : "none", (unsigned long long)s->init_generation);
    if (n <= 0 || (size_t)n >= sizeof(out)) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}
/* native_gate_agent_diag / ship_diag trace rows (logged, not hashed): the fixture paths' keyed calls this tick. */
static int lua_agent(lua_State *L) {
    double actor = p_lua_tonumber(L, 1);
    char out[160];
    if (!accept_ui() || !isfinite(actor) || actor < 1 || actor > 12 || floor(actor) != actor) {
        p_lua_pushnil(L);
        return 1;
    }
    const unsigned i = (unsigned)actor - 1;
    int n = snprintf(out, sizeof(out), "tick=%llu calls=%llu seeded=%d full=%d",
                     (unsigned long long)laa_fixture_agent_tick[i],
                     (unsigned long long)laa_fixture_agent_calls[i], laa_agent_seeded, laa_agent_full);
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}
static int lua_ship(lua_State *L) {
    double actor = p_lua_tonumber(L, 1);
    char out[160];
    if (!accept_ui() || !isfinite(actor) || actor < 1 || actor > 12 || floor(actor) != actor) {
        p_lua_pushnil(L);
        return 1;
    }
    const unsigned i = (unsigned)actor - 1;
    int n = snprintf(out, sizeof(out), "tick=%llu calls=%llu seeded=%d",
                     (unsigned long long)laa_fixture_ship_tick[i],
                     (unsigned long long)laa_fixture_ship_calls[i], laa_ship_seeded);
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}
static int lua_avoidance(lua_State *L) {
    double actor = p_lua_tonumber(L, 1), phase = p_lua_tonumber(L, 2);
    static char out[32 * 0x100 + 160];
    if (!accept_ui() || !isfinite(actor) || actor < 1 || actor > LXF_ACTORS || floor(actor) != actor ||
        !(phase == 0 || phase == 1)) {
        p_lua_pushnil(L);
        return 1;
    }
    const unsigned char *model = lxf_samples[(unsigned)actor - 1].model;
    uint64_t time = 0;
    uintptr_t span[2] = {0, 0};
    int n;
    if (!model || !gate_read_local(model + LXF_MODEL_AVOIDANCE_TIME, &time, 8) ||
        !gate_read_local(model + LXF_MODEL_AVOIDANCE_TIME + 8, span, 16) || span[1] < span[0]) {
        n = snprintf(out, sizeof(out), "phase=%u model=%s", (unsigned)phase, model ? "unreadable" : "none");
    } else {
        /* The contact list as it stands at the call (after the tick's update: Windows' phase 1), its entries as Windows
         * prints them (0x80 bytes each: the contact's runtime ID, its relative position at +0x10, ...), at most 32. */
        static uint32_t words[32][0x80 / 4];
        const unsigned count = (unsigned)((span[1] - span[0]) / 0x80), shown = count > 32 ? 32 : count;
        n = snprintf(out, sizeof(out), "phase=%u time=%016llx count=%u now=1", (unsigned)phase,
                     (unsigned long long)time, count);
        if (shown && gate_read_local((const void *)span[0], words, (size_t)shown * 0x80)) {
            n += snprintf(out + n, sizeof(out) - (size_t)n, " entries=");
            for (unsigned j = 0; j < shown; j++) {
                for (unsigned k = 0; k < 0x80 / 4; k++) {
                    n += snprintf(out + n, sizeof(out) - (size_t)n, "%08x", words[j][k]);
                }
            }
        }
    }
    p_lua_pushlstring(L, out, (size_t)n);
    return 1;
}
static int lua_read_cost(lua_State *L) {
    char out[256];
    int n = accept_ui()
                    ? snprintf(
                              out, sizeof(out),
                              "fast=%d installed=%d reads=%llu faults=%llu lost=%llu slow_ns=%llu fast_ns=%llu.%llu gettid_ns=%llu",
                              gate_fetch_on, gate_fetch_installed, (unsigned long long)gate_read_total(),
                              (unsigned long long)gate_fetch_faults, (unsigned long long)gate_fetch_lost,
                              (unsigned long long)gate_fetch_cost_slow_ns,
                              (unsigned long long)(gate_fetch_cost_fast_dns / 10),
                              (unsigned long long)(gate_fetch_cost_fast_dns % 10),
                              (unsigned long long)gate_fetch_cost_tid_ns)
                    : 0;
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* Ported boot options; every other bit names a module the Linux gate lacks.
 * 1: serial pathing; 2: per-frame MoveWorker seed; 2^37: the gated Gravidar pass (native_gate_radar_serial,
 * needs 1); 2^35: the spline update hook for the route join (native_gate_spline_join, needs 1; gate_spline_join.h);
 * 256: the agent update hook (native_gate_agent_rng) and 2048: the ship Move hook (native_gate_ship_rng), both for
 * actor_rng_all (gate_actor_all.h); 2^46: world identities (native_gate_world_identities). */
#define LX_BOOT_AGENT_RNG 256ull
/* the battle fixture's Agents get full updates (gate_actor_all.h's fixture path) */
#define LX_BOOT_AGENT_FULL 512ull
/* the agent hook without keying (Windows agent_diag; its rows are not ported) */
#define LX_BOOT_AGENT_DIAG 128ull
#define LX_BOOT_SHIP_DIAG 1024ull /* the ship Move hook without keying (Windows ship_diag) */
#define LX_BOOT_SHIP_RNG 2048ull
/* the battle fixture's flight parameters built once at the first sample (gate_battle.h) */
#define LX_BOOT_PARAMS_INIT 4096ull
/* the builder's calls on fixture controllers traced (gate_battle.h, Windows params_diag) */
#define LX_BOOT_PARAMS_DIAG 32768ull
/* the fixture controllers' SetVelocity calls traced (gate_velocity.h, Windows velocity_diag) */
#define LX_BOOT_VELOCITY_DIAG 524288ull
/* The battle fixture's navigation upkeep (gate_nav.h, Windows' nav module): 65536 nav_diag, 131072 nav_rng (keyed),
 * 262144 nav_initial_refresh (Windows: options&458752). */
#define LX_BOOT_NAV_DIAG 65536ull
#define LX_BOOT_NAV_RNG 131072ull
#define LX_BOOT_NAV_INITIAL 262144ull
#define LX_BOOT_NAV (LX_BOOT_NAV_DIAG | LX_BOOT_NAV_RNG | LX_BOOT_NAV_INITIAL)
/* The battle fixture's physics shape refresh (gate_shape.h, Windows determinism/physics/shape.h): 1048576 shape_diag, 2097152 shape_rng,
 * 4194304 shape_initial_refresh (Windows: options&7340032). */
#define LX_BOOT_SHAPE_RNG 2097152ull
#define LX_BOOT_SHAPE_INITIAL 4194304ull
#define LX_BOOT_SHAPE (1048576ull | LX_BOOT_SHAPE_RNG | LX_BOOT_SHAPE_INITIAL)
#define LX_BOOT_SPLINE_JOIN 34359738368ull
/* the spline hook's battle-fixture path and spline_state (gate_spline_join.h) */
#define LX_BOOT_SPLINE_DIAG 8589934592ull
#define LX_BOOT_SPLINE_REFRESH 17179869184ull /* its fixture refresh (needs diag and agent_full) */
#define LX_BOOT_GRAVIDAR 137438953472ull
/* the fixture's radar units on their own words (gate_gravidar.h; needs the Gravidar) */
#define LX_BOOT_RADAR_RNG 274877906944ull
/* their times re-based at the prepare (needs the RNG one, as on Windows) */
#define LX_BOOT_RADAR_INITIAL 549755813888ull
#define LX_BOOT_WORLD_IDENTITIES 70368744177664ull
/* the fixture contacts' manifolds and settings traced (gate_contact.h, Windows contact_diag) */
#define LX_BOOT_CONTACT_DIAG 8796093022208ull
/* The attention hook (gate_attention.h): 2^28 attention_diag, 2^29 attention_rng, 2^30 its initial refresh, as on Windows
 * (the battle fixture's path, its rows and 'all', which needs the hook). */
#define LX_BOOT_ATTENTION (268435456ull | 536870912ull | 1073741824ull)
/* The battle fixture's steering (gate_flight.h): 4 flight_diag, 8 flight_rng, 16 flight_full install it (Windows: options&28);
 * 2^31 avoidance_refresh and 2^32 steering_init are its settings. */
#define LX_BOOT_FLIGHT (4ull | 8ull | 16ull | 2147483648ull | 4294967296ull)
#define LX_BOOT_OPTIONS                                                                                    \
    (1ull | 2ull | LX_BOOT_PARAMS_INIT | LX_BOOT_PARAMS_DIAG | LX_BOOT_VELOCITY_DIAG | LX_BOOT_NAV |       \
     LX_BOOT_SHAPE | LX_BOOT_AGENT_RNG | LX_BOOT_AGENT_FULL | LX_BOOT_AGENT_DIAG | LX_BOOT_SHIP_DIAG |     \
     LX_BOOT_SHIP_RNG | LX_BOOT_ATTENTION | LX_BOOT_GRAVIDAR | LX_BOOT_RADAR_RNG | LX_BOOT_RADAR_INITIAL | \
     LX_BOOT_SPLINE_JOIN | LX_BOOT_SPLINE_DIAG | LX_BOOT_SPLINE_REFRESH | LX_BOOT_WORLD_IDENTITIES |       \
     LX_BOOT_FLIGHT | LX_BOOT_CONTACT_DIAG)
static int boot_gate(unsigned slot, unsigned port, const char *token, unsigned timeout, const char *hash,
                     double options) {
    if (!isfinite(options) || options < 0 || options > 9007199254740991.0 || floor(options) != options) {
        return 10;
    }
    if ((uint64_t)options & ~LX_BOOT_OPTIONS) {
        return LX_STOP_UNPORTED_OPTION;
    }
    /* UI reloads are allowed only for this same process-owned session. Unlike the
     * Windows lua_boot, also after it stopped (nothing is re-armed): a relay stop
     * during the first admitted frame lands before the reloaded probe re-arms, and
     * the probe then reports the stop reason instead of REFUSED code=10. */
    if (boot_mode && used && slot == stats.slot && port == remote_port && (uint64_t)options == boot_options &&
        valid_hex(token, 32) && !strcmp(secret, token) && valid_hex(hash, 64) &&
        !strcmp(hash, initial_state_digest)) {
        return 0;
    }
    if (used) {
        return 10;
    }
    int result = start_gate(slot, port, token, timeout, hash, 1);
    if (!result) {
        boot_options = (uint64_t)options;
        seed_frames = (boot_options & 2) != 0;
        if ((boot_options & LX_BOOT_WORLD_IDENTITIES) && !world_identity_install()) {
            finish(71);
            result = 71;
        }
        if (!result && (boot_options & 1) && !path_install((unsigned)(boot_options & 3))) {
            finish(21);
            result = 21;
        }
        if (!result && (boot_options & LX_BOOT_GRAVIDAR) && !gravidar_install()) {
            finish(61);
            result = 61;
        }
        if (!result && (boot_options & (LX_BOOT_RADAR_RNG | LX_BOOT_RADAR_INITIAL)) &&
            (!(boot_options & LX_BOOT_GRAVIDAR) ||
             ((boot_options & LX_BOOT_RADAR_INITIAL) && !(boot_options & LX_BOOT_RADAR_RNG)))) {
            finish(61);
            result = 61;
        } /* Windows' refusals */
        lxg_seeded = (boot_options & LX_BOOT_RADAR_RNG) != 0;
        lxg_initial = (boot_options & LX_BOOT_RADAR_INITIAL) != 0;
        if (!result && (boot_options & LX_BOOT_ATTENTION) &&
            !attention_install((boot_options & 536870912ull) != 0, (boot_options & 1073741824ull) != 0)) {
            finish(53);
            result = 53;
        }
        if (!result && (boot_options & (LX_BOOT_SPLINE_JOIN | LX_BOOT_SPLINE_DIAG)) && !lsj_install()) {
            result = (boot_options & LX_BOOT_SPLINE_DIAG) ? 57 : 58;
            finish((unsigned)result); /* Windows: spline_install 57, the join 58 */
        }
        if (!result && (boot_options & (LX_BOOT_SHIP_RNG | LX_BOOT_SHIP_DIAG)) && !laa_ship_install()) {
            finish(161);
            result = 161;
        }
        if (!result && (boot_options & (LX_BOOT_AGENT_RNG | LX_BOOT_AGENT_DIAG)) && !laa_agent_install()) {
            finish(161);
            result = 161;
        }
        laa_ship_seeded = (boot_options & LX_BOOT_SHIP_RNG) != 0;
        laa_agent_seeded = (boot_options & LX_BOOT_AGENT_RNG) != 0;
        laa_agent_full = (boot_options & LX_BOOT_AGENT_FULL) != 0;
        if (!result && (boot_options & LX_BOOT_PARAMS_INIT)) {
            if (!lxb_params_pinned()) {
                finish(35);
                result = 35;
            } else {
                lxb_params_enabled = 1;
            }
        } /* Windows: 35, the pin */
        if (!result && (boot_options & LX_BOOT_PARAMS_DIAG) && !lxpt_install()) {
            finish(39);
            result = 39;
        } /* Windows: 39 */
        if (!result && (boot_options & LX_BOOT_VELOCITY_DIAG) && !lxvd_install()) {
            finish(43);
            result = 43;
        } /* Windows: 43 */
        if (!result && (boot_options & LX_BOOT_CONTACT_DIAG) && !lxct_install()) {
            finish(69);
            result = 69;
        } /* Windows: 69 */
        if (!result && (boot_options & LX_BOOT_SHAPE) &&
            !lxsh_install((boot_options & LX_BOOT_SHAPE_RNG) != 0,
                          (boot_options & LX_BOOT_SHAPE_INITIAL) != 0)) {
            finish(45);
            result = 45;
        } /* Windows: 45 */
        if (!result && (boot_options & LX_BOOT_NAV) &&
            !lxn_install((boot_options & LX_BOOT_NAV_RNG) != 0, (boot_options & LX_BOOT_NAV_INITIAL) != 0)) {
            finish(41);
            result = 41;
        } /* Windows: 41 */
        if (!result && (boot_options & 28) &&
            !lxf_install((boot_options & 8) != 0, (boot_options & 16) != 0,
                         (boot_options & 2147483648ull) != 0, (boot_options & 4294967296ull) != 0)) {
            finish(28);
            result = 28;
        }
    }
    return result;
}
static int lua_boot(lua_State *L) {
    p_lua_pushnumber(L, boot_gate((unsigned)p_lua_tonumber(L, 1), (unsigned)p_lua_tonumber(L, 2),
                                  p_lua_tolstring(L, 3, NULL), (unsigned)p_lua_tonumber(L, 4),
                                  p_lua_tolstring(L, 5, NULL), p_lua_tonumber(L, 6)));
    return 1;
}
static int load_requested(void) {
    int ok = boot_mode && stats.active && boot_phase == 0 && GetCurrentThreadId() == ui_thread;
    if (ok) {
        boot_phase = 1;
        navmesh_post_publish(1, stats.issued);
    }
    return ok;
}
static int lua_load_requested(lua_State *L) {
    p_lua_pushnumber(L, load_requested());
    return 1;
}
#include "core/gate_lua_misc.h"
#include "core/gate_lua_inputs.h"
static int lua_poll(lua_State *L) {
    gate_stats s;
    if (!x4gate_poll(&s)) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_createtable(L, 0, 32);
    push_inputs(L);
#define FIELD(name)                      \
    p_lua_pushnumber(L, (double)s.name); \
    p_lua_setfield(L, -2, #name)
    FIELD(issued);
    FIELD(completed);
    FIELD(waits);
    FIELD(report_tick);
    FIELD(game);
    FIELD(real);
    FIELD(wait_game_delta);
    FIELD(max_dt_error);
    FIELD(active);
    FIELD(reason);
    FIELD(restored);
    FIELD(slot);
#undef FIELD
#define NUMBER(name, value)               \
    p_lua_pushnumber(L, (double)(value)); \
    p_lua_setfield(L, -2, name)
    NUMBER("gravidar_frames", gravidar_frames);
    NUMBER("gravidar_waits", gravidar_waits);
    NUMBER("gravidar_timeouts", gravidar_timeouts);
    NUMBER("gravidar_calls", 0);
    NUMBER("gravidar_restored", gravidar_restored);
    NUMBER("gravidar_failures", gravidar_failures);
    NUMBER("gravidar_inits", 0);
    NUMBER("path_joins", path_joins);
    NUMBER("path_restored", path_restored);
    NUMBER("rng_seeds", rng_seeds);
    NUMBER("seed_skips", seed_skips);
    NUMBER("boot_phase", boot_phase);
    NUMBER("boot_admitted_ms", boot_admitted_ms);
    NUMBER("dt_restored", dt_restored);
    NUMBER("rng_schema", LOCKSTEP_RNG_SCHEMA);
    NUMBER("registry_count", 0);
    NUMBER("world_identity_calls", world_identity_calls);
    NUMBER("world_identity_count", world_identity_count);
    NUMBER("world_identity_late", world_identity_late);
    NUMBER("world_identity_failures", world_identity_failures);
    NUMBER("world_identity_restored", world_identity_restored);
    NUMBER("world_hash_scans", world_hash_scans);
    NUMBER("world_hash_failures", world_hash_failures);
    NUMBER("params_calls", lxb_params_calls);
    NUMBER("params_trace_calls", lxpt_calls);
    NUMBER("params_restored", lxpt_restored);
    NUMBER("params_trace_failures", lxpt_failures);
    NUMBER("velocity_calls", lxvd_calls);
    NUMBER("velocity_restored", lxvd_restored);
    NUMBER("velocity_failures", lxvd_failures);
    NUMBER("contact_calls", lxct_calls);
    NUMBER("contact_restored", lxct_restored);
    NUMBER("contact_failures", lxct_failures);
    NUMBER("attention_calls", attention_calls);
    NUMBER("attention_restored", attention_restored);
    NUMBER("attention_failures", attention_failures);
    NUMBER("attention_inits", lxa_inits);
    NUMBER("shape_calls", lxsh_calls);
    NUMBER("shape_restored", lxsh_restored);
    NUMBER("shape_failures", lxsh_failures);
    NUMBER("shape_inits", lxsh_inits);
    {
        char totals[1024];
        const int n = lxsh_init_totals(totals, sizeof(totals));
        p_lua_pushlstring(L, totals, (size_t)n);
        p_lua_setfield(L, -2, "shape_init_totals");
    }
    NUMBER("nav_calls", lxn_calls);
    NUMBER("nav_restored", lxn_restored);
    NUMBER("nav_failures", lxn_failures);
    NUMBER("nav_inits", lxn_inits);
    /* The probe's stop lines for the battle fixture (Windows' poll fields, from the Linux modules). */
    NUMBER("snapshot_bound", lxb_bound);
    NUMBER("snapshot_prepared", lxb_prepared);
    NUMBER("snapshot_enrolled", lxb_enrolled);
    NUMBER("snapshot_failures", lxb_failures);
    NUMBER("flight_calls", lxf_calls);
    NUMBER("flight_restored", lxf_restored);
    NUMBER("flight_failures", lxf_failures);
    NUMBER("flight_refreshes", lxf_refreshes);
    NUMBER("flight_inits", lxf_inits);
    NUMBER("flight_ctor_calls", lxf_ctor_calls);
    NUMBER("flight_ctor_restored", lxf_restored && !lxf_ctor_installed);
    NUMBER("flight_registration_inits", lxf_registration_inits);
    NUMBER("shield_refresh_calls", lxb_shield_refresh_calls);
    NUMBER("shield_refresh_failures", lxb_shield_refresh_failures);
    NUMBER("spline_calls", lsj_fixture_calls);
    NUMBER("spline_failures", lsj_failures);
    NUMBER("spline_restored", lsj_restored);
    NUMBER("spline_refreshes", lsj_refreshes);
    NUMBER("spline_joins", lsj_joins);
    NUMBER("spline_waits", lsj_waits);
    NUMBER("spline_timeouts", lsj_timeouts);
    NUMBER("agent_calls", laa_fixture_agents);
    NUMBER("agent_restored", laa_restored);
    NUMBER("agent_failures", laa_failures);
    NUMBER("ship_calls", laa_fixture_ships);
    NUMBER("ship_restored", laa_restored);
    NUMBER("ship_failures", laa_failures);
#undef NUMBER
    {
        char text[256];
        int n = snprintf(text, sizeof(text), "stage=%s actor=%u bound_tick=%llu prepared_tick=%llu",
                         lxb_stage, lxb_stage_actor, (unsigned long long)lxb_bound_tick,
                         (unsigned long long)lxb_prepared_tick);
        if (n > 0 && (size_t)n < sizeof(text)) {
            p_lua_pushlstring(L, text, (size_t)n);
            p_lua_setfield(L, -2, "snapshot_boundary");
        }
        n = 0;
        text[0] = 0;
        for (unsigned i = 0; i < LXB_ACTORS && n >= 0 && (size_t)n < sizeof(text); i++) {
            n += snprintf(text + n, sizeof(text) - (size_t)n, "%s%u/%llu", i ? "," : "", i + 1,
                          (unsigned long long)lxf_samples[i].init_generation);
        }
        if (n >= 0 && (size_t)n < sizeof(text)) {
            p_lua_pushlstring(L, text, (size_t)n);
            p_lua_setfield(L, -2, "flight_init_totals");
        }
    }
    p_lua_pushlstring(L, "linux", 5);
    p_lua_setfield(L, -2, "platform");
    /* Observation only: the calling UI thread's own RNG word (MoveWorker). */
    uint64_t *rng = gate_tls_rng(gate_tls_self());
    if (rng) {
        char value[17];
        snprintf(value, sizeof(value), "%016llx", (unsigned long long)*rng);
        p_lua_pushlstring(L, value, 16);
        p_lua_setfield(L, -2, "rng");
    }
    return 1;
}
static int lua_stop(lua_State *L) {
    p_lua_pushnumber(L, x4gate_stop());
    return 1;
}
static int gate_play_mode, read_local_fast;
static int lua_play_mode(lua_State *L) {
    gate_play_mode = 1;
    p_lua_pushnumber(L, 1);
    return 1;
}
static int lua_fast_reads(lua_State *L) {
    read_local_fast = 1;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* Render RNG split (presentation/render/render_rng.h twin): wraps GameRender::Move (VBI slot 10,
 * 0xfb0180 at vtable slot 0x3ab1280) so rendering draws from a private RNG word instead of the
 * simulation's TLS RNG word. Uses the existing rid_ui_game_render_move site pin in gate_sites.h. */
#define LX_RENDER_RNG_MOVE_VA  0xfb0180u
#define LX_RENDER_RNG_ENTRY_VA 0x3ab1280u
#define LX_RENDER_RNG_DOMAIN   0x52454e444552524eULL
typedef void (*lx_render_rng_fn)(void *self);
static volatile LONG lx_rrng_active;
static int lx_rrng_mode, lx_rrng_installed, lx_rrng_restored;
static uint64_t lx_rrng_state, lx_rrng_calls;
static const char *lx_rrng_stage = "idle";
static int lx_render_rng_pins(void) {
    if (!image) {
        return 0;
    }
    uintptr_t entry = 0;
    if (!gate_read_local(LX(LX_RENDER_RNG_ENTRY_VA), &entry, 8) ||
        entry != (uintptr_t)x4_linux_va(LX_RENDER_RNG_MOVE_VA)) {
        return 0;
    }
    return hash_ok(LX(LX_RENDER_RNG_MOVE_VA), 0x70u,
                   "fa4b6b5d88d285cb39eb2160f8382cb54b1b2b4e2578a5d9613c8fc0a4c9b59b");
}
static int lx_render_rng_swap(void *expected, void *value) {
    unsigned char *slot = LX(LX_RENDER_RNG_ENTRY_VA);
    uintptr_t page = (uintptr_t)slot & ~(uintptr_t)(GATE_PAGE - 1u);
    if (mprotect((void *)page, GATE_PAGE, PROT_READ | PROT_WRITE)) {
        return 0;
    }
    void *cur = expected;
    int ok = __atomic_compare_exchange_n((void *volatile *)slot, &cur, value, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
    mprotect((void *)page, GATE_PAGE, PROT_READ);
    return ok;
}
static void lx_render_rng_move(void *self) {
    lx_render_rng_fn orig = (lx_render_rng_fn)(void *)LX(LX_RENDER_RNG_MOVE_VA);
    uint64_t *word = gate_tls_rng(gate_tls_self());
    uint64_t saved = word ? *word : 0;
    int split = lx_rrng_mode == 1 && word != NULL;
    ++lx_rrng_calls;
    if (split) {
        *word = lx_rrng_state;
    }
    InterlockedExchange(&lx_rrng_in_slot, 1);
    orig(self);
    InterlockedExchange(&lx_rrng_in_slot, 0);
    if (split) {
        lx_rrng_state = *word;
        *word = saved;
    }
}
static int lx_render_rng_arm(int mode) {
    if (lx_rrng_installed) {
        return stats.active && mode == lx_rrng_mode;
    }
    if ((mode != 1 && mode != 2) || !stats.active || (boot_mode && boot_phase) || stats.issued || !accept_ui() ||
        !lx_render_rng_pins()) {
        lx_rrng_stage = "pins";
        return 0;
    }
    lx_rrng_state = lockstep_seed(LX_RENDER_RNG_DOMAIN, 0, 0, 0, 0, 0);
    lx_rrng_mode = mode;
    lx_rrng_calls = 0;
    if (!lx_render_rng_swap((void *)LX(LX_RENDER_RNG_MOVE_VA), (void *)lx_render_rng_move)) {
        lx_rrng_stage = "entry";
        return 0;
    }
    lx_rrng_installed = 1;
    lx_rrng_restored = 0;
    lx_rrng_stage = "armed";
    InterlockedExchange(&lx_rrng_active, 1);
    return 1;
}
static void lx_render_rng_restore(void) {
    InterlockedExchange(&lx_rrng_active, 0);
    if (!lx_rrng_installed) {
        lx_rrng_restored = 1;
        return;
    }
    lx_rrng_restored = lx_render_rng_swap((void *)lx_render_rng_move, (void *)LX(LX_RENDER_RNG_MOVE_VA));
    if (lx_rrng_restored) {
        lx_rrng_installed = 0;
    }
}
static int lua_render_rng_split(lua_State *L) {
    size_t length = 0;
    const char *mode = p_lua_tolstring(L, 1, &length);
    int m = mode && length == 5 && !memcmp(mode, "split", 5)     ? 1
            : mode && length == 7 && !memcmp(mode, "observe", 7) ? 2
                                                                 : 0;
    p_lua_pushnumber(L, m && lx_render_rng_arm(m) ? 1 : 0);
    return 1;
}
static int lua_render_rng_split_status(lua_State *L) {
    char out[256];
    int n = snprintf(out, sizeof(out),
                     "mode=%s stage=%s installed=%d restored=%d calls=%llu",
                     lx_rrng_mode == 1 ? "split" : lx_rrng_mode == 2 ? "observe" : "off",
                     lx_rrng_stage, lx_rrng_installed, lx_rrng_restored,
                     (unsigned long long)lx_rrng_calls);
    p_lua_pushlstring(L, out, n > 0 && (size_t)n < sizeof(out) ? (size_t)n : 0u);
    return 1;
}
static int lua_platform(lua_State *L) {
    p_lua_pushlstring(L, "linux", 5);
    return 1;
}
static int lua_x4_build(lua_State *L) {
    const x4_linux_build_info *b = x4_linux_current();
    p_lua_pushnumber(L, (double)b->number);
    p_lua_pushlstring(L, b->name, strlen(b->name));
    p_lua_pushnumber(L, (double)x4_unmapped);
    p_lua_pushnumber(L, (double)x4_unmapped_first);
    p_lua_pushnumber(L, (double)x4_unmapped_back);
    p_lua_pushnumber(L, (double)x4_unmapped_back_first);
    p_lua_pushnumber(L, 0.0);
    p_lua_pushlstring(L, "", 0);
    return 8;
}
#ifdef X4_RUST_BRIDGE
static int lua_perf_status(lua_State *L) {
    char text[1400];
    text[0] = 0;
    int n = x4perf_format_status(text, sizeof(text));
    if (n > 0) {
        size_t len = (size_t)n < sizeof(text) ? (size_t)n : sizeof(text) - 1u;
        p_lua_pushlstring(L, text, len);
    } else {
        p_lua_pushlstring(L, "", 0);
    }
    return 1;
}
#endif
/* Unified telemetry accessor matching Windows gate.path_parallel_status('perf'|'step'|'background'):
 * emits PERF_ENGINE ('pe=on ...') and STEP_BREAKDOWN ('tick=...') rows for native_gate_probe.lua. */
static int lua_path_parallel_status(lua_State *L) {
    size_t kind_len = 0;
    const char *kind = p_lua_tolstring(L, 1, &kind_len);
    if (kind && kind_len == 4u && memcmp(kind, "step", 4u) == 0) {
        char out[320];
        int n = lx_sb_format(out, sizeof(out));
        if (n > 0) {
            p_lua_pushlstring(L, out, (size_t)n);
        } else {
            p_lua_pushnil(L);
        }
        return 1;
    }
    if (kind && kind_len == 4u && memcmp(kind, "perf", 4u) == 0) {
        char out[2048];
        int pos = snprintf(out, sizeof(out), "pe=on");
#ifdef X4_RUST_BRIDGE
        char rust_row[1400];
        rust_row[0] = 0;
        int rn = x4perf_format_status(rust_row, sizeof(rust_row));
        if (rn > 0 && pos > 0 && (size_t)pos + 2u < sizeof(out)) {
            size_t rlen = (size_t)rn < sizeof(rust_row) ? (size_t)rn : sizeof(rust_row) - 1u;
            int add = snprintf(out + pos, sizeof(out) - (size_t)pos, " %.*s", (int)rlen, rust_row);
            if (add > 0 && (size_t)(pos + add) < sizeof(out)) {
                pos += add;
            }
        }
#endif
        lx_aib_read_env();
        if (pos > 0 && (size_t)pos + 160u < sizeof(out)) {
            int add = snprintf(
                    out + pos, sizeof(out) - (size_t)pos,
                    " lx_oos_hooks=%d/%d/%d lx_oos_ref=%u aib_mode=%u aib_bgt=%u aib_due=%llu aib_def=%llu "
                    "aib_peak=%llu fc=%d/%llu/%llu/%llu satt_ws=%llu",
                    lx_oos_sector_installed, lx_oos_wake_installed, lx_oos_aimove_installed, lx_oos_refused,
                    lx_aib_mode, lx_aib_budget, (unsigned long long)lx_aib_due_total,
                    (unsigned long long)lx_aib_defer_total, (unsigned long long)lx_aib_peak_due,
                    lxt_fc_env_enabled(), (unsigned long long)lxt_fc_solo_hits,
                    (unsigned long long)lxt_fc_form_hits, (unsigned long long)lxt_fc_fallbacks,
                    (unsigned long long)__atomic_load_n(&lx_view_satt_would_split, __ATOMIC_RELAXED));
            if (add > 0 && (size_t)(pos + add) < sizeof(out)) {
                pos += add;
            }
        }
        p_lua_pushlstring(L, out, pos > 0 ? (size_t)pos : 0u);
        return 1;
    }
    if (kind && kind_len == 10u && memcmp(kind, "background", 10u) == 0) {
        p_lua_pushnil(L);
        return 1;
    }
    char out[256];
    int n = snprintf(out, sizeof(out), "mode=%s helpers=%u passes=%llu fallbacks=%llu groups=%llu us=%llu/%llu",
                     lxt_ppar_wait_installed ? "parallel" : "inline", lxt_ppar_helpers,
                     (unsigned long long)lxt_ppar_passes, (unsigned long long)lxt_ppar_inline_fallbacks,
                     (unsigned long long)lxt_ppar_last_groups, (unsigned long long)lxt_ppar_last_us,
                     (unsigned long long)lxt_ppar_sum_us);
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* Why the last start/boot refused (code 11): file, maps, tls, elf, segments, a site name, call. */
static int lua_verify_stage(lua_State *L) {
    p_lua_pushlstring(L, verify_stage, strlen(verify_stage));
    return 1;
}
/* X4 removes ffi.load. Lua 5.1 module ABI resolved from X4's own LuaJIT
 * (libluajit-5.1.so.2, linked by the executable, so in the global scope). */
GATE_EXPORT int luaopen_x4lan_gate(lua_State *L) {
    lx_probe_lua_state = (void *)L;
#define RESOLVE(name)                              \
    p_##name = (void *)dlsym(RTLD_DEFAULT, #name); \
    if (!p_##name)                                 \
    return 0
    RESOLVE(lua_tonumber);
    RESOLVE(lua_tolstring);
    RESOLVE(lua_pushnumber);
    RESOLVE(lua_pushnil);
    RESOLVE(lua_pushlstring);
    RESOLVE(lua_createtable);
    RESOLVE(lua_setfield);
    RESOLVE(lua_pushcclosure);
#undef RESOLVE
    p_lua_rawseti = (void *)dlsym(RTLD_DEFAULT, "lua_rawseti");
    p_lua_touserdata = (void *)dlsym(RTLD_DEFAULT, "lua_touserdata");
    p_lua_createtable(L, 0, 16);
#define METHOD(name)                      \
    p_lua_pushcclosure(L, lua_##name, 0); \
    p_lua_setfield(L, -2, #name)
    METHOD(sha256);
    METHOD(start);
    METHOD(boot);
    METHOD(load_requested);
    METHOD(report);
    METHOD(poll);
    METHOD(stop);
    METHOD(frame_timing);
    METHOD(qpc_us);
    METHOD(tick_rate);
    METHOD(wire);
    METHOD(propose);
    METHOD(relay_host);
    METHOD(lookahead);
    METHOD(lookahead_status);
    METHOD(first_wait);
    METHOD(lookahead_adaptive);
    METHOD(adaptive_forward);
    METHOD(adaptive_status);
    METHOD(adaptive_plan);
    METHOD(bulk_lane);
    METHOD(tick_dynamic);
    METHOD(tick_test_load);
    METHOD(tick_dynamic_status);
    METHOD(tick_now);
    METHOD(pace_debt);
    METHOD(pace_status);
    METHOD(virtual_players_status);
    METHOD(pilot_slots_max);
    METHOD(pilot_slots_status);
    METHOD(pilot_slots_pins);
    METHOD(pilot_slots_post);
    METHOD(pilot_first_stores);
    METHOD(pilot_seat_vector);
    METHOD(pilot_seat_settle);
    METHOD(pilot_seat_live_pose);
    METHOD(pilot_slots_registry);
    METHOD(pilot_inputs);
    METHOD(pilot_capture);
    METHOD(pilot_apply);
    METHOD(pilot_absent);
    METHOD(pilot_inputs_status);
    METHOD(pilot_inputs_frame);
    METHOD(pilot_pending);
    METHOD(pilot_stock);
    METHOD(pilot_stock_pins);
    METHOD(pilot_stock_capture);
    METHOD(pilot_stock_apply);
    METHOD(pilot_stock_frame);
    METHOD(pilot_stock_status);
    METHOD(pilot_stock_cursor);
    METHOD(pilot_stock_inject);
    METHOD(pilot_stock_local);
    METHOD(pilot_input_bank);
    METHOD(pilot_why);
    METHOD(pilot_present);
    METHOD(pilot_present_status);
    METHOD(pilot_present_pause);
    METHOD(pilot_present_resume);
    METHOD(pilot_present_walk_hud);
    METHOD(pilot_present_sound);
    METHOD(player_sound_status);
    METHOD(pilot_fire);
    METHOD(pilot_fire_stock);
    METHOD(pilot_fire_frame);
    METHOD(pilot_fire_guns);
    METHOD(pilot_fire_status);
    METHOD(pilot_aim);
    METHOD(pilot_aim_script);
    METHOD(pilot_aim_status);
    METHOD(pilot_early);
    METHOD(pilot_early_status);
    /* Slice 2D-4: UI replay, guard, codes, reload hold, trade, build, missions, faction, inventory. */
    METHOD(ui_replay_pins);
    METHOD(ui_replay);
    METHOD(ui_replay_take);
    METHOD(ui_replay_stage);
    METHOD(ui_replay_push);
    METHOD(ui_replay_lua);
    METHOD(ui_replay_local);
    METHOD(ui_replay_bypass);
    METHOD(ui_replay_result);
    METHOD(ui_replay_fail);
    METHOD(ui_replay_split);
    METHOD(stop_held);
    METHOD(ui_replay_ref);
    METHOD(ui_replay_resolve);
    METHOD(ui_replay_saved);
    METHOD(ui_replay_queue_run);
    METHOD(ui_replay_queue_seen);
    METHOD(ui_replay_queue_index);
    METHOD(ui_replay_ship_refused);
    METHOD(ui_replay_frame);
    METHOD(ui_replay_status);
    METHOD(ui_replay_refusals);
    METHOD(ui_replay_missile_hold);
    METHOD(ui_guard_pins);
    METHOD(ui_guard);
    METHOD(ui_guard_status);
    METHOD(ui_guard_refusals);
    METHOD(ui_compslot);
    METHOD(ui_compslot_talk);
    METHOD(ui_compslot_seat_hint);
    METHOD(ui_compslot_picker);
    METHOD(pilot_suited);
    METHOD(ui_reload_hold);
    METHOD(ui_reload_leave);
    METHOD(ended_note);
    METHOD(ui_bulk);
    METHOD(ui_bulk_hold);
    METHOD(ui_bulk_count);
    METHOD(ui_bulk_take);
    METHOD(ui_bulk_commit);
    METHOD(ui_bulk_release);
    METHOD(ui_bulk_part);
    METHOD(ui_bulk_event_ok);
    METHOD(ui_bulk_sweep);
    METHOD(ui_bulk_status);
    METHOD(ui_plan_events);
    METHOD(ui_codes);
    METHOD(ui_codes_status);
    METHOD(ui_trade_pins);
    METHOD(ui_trade_subject);
    METHOD(ui_trade_run);
    METHOD(ui_trade_scope);
    METHOD(ui_trade_scope_end);
    METHOD(ui_trade_money);
    METHOD(ui_trade_account);
    METHOD(ui_trade_frame);
    METHOD(ui_trade_status);
    METHOD(ui_build_long);
    METHOD(ui_build);
    METHOD(ui_build_add);
    METHOD(ui_build_flush);
    METHOD(ui_build_part);
    METHOD(ui_build_step);
    METHOD(ui_build_lua_done);
    METHOD(ui_build_plan);
    METHOD(ui_build_planned);
    METHOD(ui_build_plot);
    METHOD(ui_build_frame);
    METHOD(ui_build_status);
    METHOD(ui_build_refusals);
    METHOD(ui_build_sweep);
    METHOD(ui_build_sent);
    METHOD(ui_build_transfer);
    METHOD(ui_missions);
    METHOD(ui_missions_push);
    METHOD(ui_missions_run);
    METHOD(ui_missions_cue_ref);
    METHOD(ui_missions_cue_resolve);
    METHOD(ui_missions_frame);
    METHOD(ui_missions_state);
    METHOD(ui_missions_status);
    METHOD(ui_missions_rows);
    METHOD(ui_faction_pins);
    METHOD(ui_faction);
    METHOD(ui_faction_part);
    METHOD(ui_faction_run);
    METHOD(ui_faction_frame);
    METHOD(ui_faction_state);
    METHOD(ui_faction_status);
    METHOD(ui_faction_refusals);
    METHOD(ui_faction_view);
    METHOD(player_settings);
    METHOD(ui_inventory);
    METHOD(ui_inventory_scope);
    METHOD(ui_inventory_player);
    METHOD(ui_inventory_kinds);
    METHOD(ui_inventory_status);
    /* Slice 2D-4: pilot_death, pilot_join, and hot-join session handover. */
    METHOD(pilot_death);
    METHOD(pilot_death_frame);
    METHOD(pilot_death_cause);
    METHOD(pilot_death_ship);
    METHOD(pilot_death_suit);
    METHOD(pilot_death_home);
    METHOD(pilot_death_range);
    METHOD(pilot_death_out);
    METHOD(pilot_death_status);
    METHOD(pilot_suit_wares);
    METHOD(pilot_slot_made);
    METHOD(pilot_ship);
    METHOD(shared_listeners);
    METHOD(shared_chains);
    METHOD(shared_kinds);
    METHOD(autopilot_handover);
    METHOD(computer_forward);
    METHOD(pilot_handover);
    METHOD(pilot_abort);
    METHOD(pilot_absent_state);
    METHOD(pilot_absent_restore);
    METHOD(pilot_join_park_at);
    METHOD(pilot_players_state);
    METHOD(pilot_join_state);
    METHOD(pilot_join_in_window);
    METHOD(pilot_join_slotk_quats);
    METHOD(pilot_join_slotk_words);
    METHOD(pilot_dump);
    METHOD(pilot_join_status);
    METHOD(join_arm);
    METHOD(join_result);
    METHOD(join_load);
    METHOD(join_handover);
    METHOD(join_base);
    METHOD(join_lua);
    METHOD(join_lua_state);
    METHOD(join_status);
    METHOD(join_unpaired);
    METHOD(join_t1_row);
    METHOD(join_shape_at);
    METHOD(join_avdc_at);
    METHOD(traffic_active_state);
    METHOD(traffic_active_restore);
    METHOD(traffic_quiet_at);
    METHOD(traffic_pass_status);
    METHOD(sync_view);
    METHOD(peer_links);
    METHOD(peer_status);
    METHOD(wire_crypto);
    METHOD(wire_crypto_status);
    METHOD(play_mode);
    METHOD(fast_reads);
    METHOD(render_rng_split);
    METHOD(render_rng_split_status);
    METHOD(parked);
    METHOD(parked_status);
    METHOD(platform);
    METHOD(x4_build);
    METHOD(verify_stage);
    METHOD(world_motion_config);
    METHOD(world_motion_capture);
    METHOD(world_motion_row);
    METHOD(world_motion_status);
    METHOD(economy_load_rng);
    METHOD(economy_load_rng_status);
    METHOD(economy_load_rng_row);
    METHOD(navmesh_post_observe);
    METHOD(navmesh_post_observe_status);
    METHOD(navmesh_post_observe_row);
    METHOD(economy_watch_config);
    METHOD(economy_watch_capture);
    METHOD(economy_watch_status);
    METHOD(world_watch);
    METHOD(world_capture);
    METHOD(world_capture_nav_v2);
    METHOD(world_capture_rolling);
    METHOD(world_page);
    METHOD(world_detail);
    METHOD(world_health);
    METHOD(world_controller);
    METHOD(world_hash_shields);
    METHOD(world_hash_shields_status);
    METHOD(flight_faults);
    METHOD(flight);
    METHOD(avoidance);
    METHOD(agent);
    METHOD(ship);
    METHOD(spline);
    METHOD(body);
    METHOD(actor);
    METHOD(params);
    METHOD(snapshot_fixture);
    METHOD(snapshot_actor);
    METHOD(snapshot_enroll);
    METHOD(snapshot_status);
    METHOD(world_banks);
    METHOD(saved_identity);
    METHOD(path_determinism);
    METHOD(path_determinism_status);
    METHOD(path_determinism_restamp);
    METHOD(path_budget);
    METHOD(path_budget_status);
    METHOD(region_rng);
    METHOD(region_rng_status);
    METHOD(region_rng_row);
    METHOD(weapon_fire_rng);
    METHOD(weapon_fire_rng_status);
    METHOD(engine_refresh_rng);
    METHOD(engine_refresh_rng_status);
    METHOD(spline_join_all);
    METHOD(spline_join_all_status);
    METHOD(mass_traffic);
    METHOD(mass_traffic_status);
    METHOD(region_pass);
    METHOD(region_pass_status);
    METHOD(pass_stride);
    METHOD(actor_rng_all);
    METHOD(actor_rng_all_status);
    METHOD(actor_rng_ml);
    METHOD(actor_rng_ml_status);
    METHOD(actor_rng_rows);
    METHOD(actor_rng_row);
    METHOD(move_rng);
    METHOD(move_rng_status);
    METHOD(move_rng_rows);
    METHOD(move_rng_row);
    METHOD(turret_boot);
    METHOD(turret_boot_status);
    METHOD(view_events);
    METHOD(view_events_status);
    METHOD(nav_local_hold);
    METHOD(nav_local_hold_status);
    METHOD(nav_local_hold_rows);
    METHOD(ship_sound_rng);
    METHOD(ship_sound_rng_status);
    METHOD(present_rng);
    METHOD(present_rng_status);
    METHOD(present_rng_row);
    METHOD(present_rng_trace);
    METHOD(view_points);
    METHOD(view_points_frame);
    METHOD(view_points_status);
    METHOD(view_points_rows);
    METHOD(view_points_row);
    METHOD(view_points_triggers);
    METHOD(view_points_ui);
    METHOD(view_points_source);
    METHOD(view_points_mask);
    METHOD(view_present);
    METHOD(view_points_max);
    METHOD(ship_bodies);
    METHOD(ship_bodies_status);
    METHOD(gate_sweep);
    METHOD(gate_sweep_status);
    METHOD(player_timer);
    METHOD(player_timer_status);
    METHOD(tempzone_order);
    METHOD(tempzone_near);
    METHOD(tempzone_order_status);
    METHOD(tempzone_order_row);
    METHOD(warp_rng);
    METHOD(warp_rng_status);
    METHOD(warp_rng_row);
    METHOD(warp_exit);
    METHOD(warp_exit_status);
    METHOD(flight_limits);
    METHOD(flight_limits_status);
    METHOD(body1_mass);
    METHOD(body1_mass_status);
    METHOD(body1_mass_census);
    METHOD(body_step_diag);
    METHOD(body_step_status);
    METHOD(body_step);
    METHOD(velocity);
    METHOD(velocity_status);
    METHOD(impulse_diag);
    METHOD(impulse_status);
    METHOD(impulse);
    METHOD(ik_joints);
    METHOD(ik_status);
    METHOD(ik_step);
    METHOD(ik_step_status);
    METHOD(nav_probes);
    METHOD(steer_roll);
    METHOD(steer_roll_status);
    METHOD(avoid_angle);
    METHOD(avoid_angle_status);
    METHOD(pursuit_speed);
    METHOD(pursuit_speed_status);
    METHOD(weave_phase);
    METHOD(weave_phase_status);
    METHOD(ik_wrap);
    METHOD(ik_wrap_status);
    METHOD(region_camera);
    METHOD(region_camera_frame);
    METHOD(region_camera_status);
    METHOD(build_rng);
    METHOD(build_rng_status);
    METHOD(build_rng_row);
    METHOD(contact);
    METHOD(contact_clear);
    METHOD(contact_status);
    METHOD(worker_layout);
    METHOD(worker_layout_status);
    METHOD(island_order);
    METHOD(island_order_status);
    METHOD(contact_orient);
    METHOD(contact_orient_status);
    METHOD(ui_lazy);
    METHOD(ui_lazy_status);
    METHOD(ui_lazy_row);
    METHOD(ui_lazy_callers);
    METHOD(bullet_cadence);
    METHOD(bullet_cadence_status);
    METHOD(fit_rows);
    METHOD(fit_row);
    METHOD(fit_status);
    METHOD(constraint_diag);
    METHOD(constraint);
    METHOD(constraint_clear);
    METHOD(constraint_status);
    METHOD(contact_mass);
    METHOD(contact_mass_status);
    METHOD(ai_wait_rng);
    METHOD(ai_wait_rng_status);
    METHOD(ai_wait_rng_row);
    METHOD(area_jobs);
    METHOD(area_jobs_status);
    METHOD(md_resume_rng);
    METHOD(md_resume_rng_status);
    METHOD(md_resume_rng_row);
    METHOD(boot_hold);
    METHOD(boot_hold_status);
    METHOD(zone_pending);
    METHOD(zone_pending_status);
    METHOD(spline_phase);
    METHOD(spline_calc_delay);
    METHOD(spline_calc_watch_status);
    METHOD(event_order);
    METHOD(event_order_status);
    METHOD(event_rows);
    METHOD(event_order_row);
    METHOD(event_rng);
    METHOD(event_rng_status);
    METHOD(event_rng_row);
    METHOD(gravidar_key);
    METHOD(gravidar_time);
    METHOD(gravidar_key_status);
    METHOD(gravidar_overlap);
    METHOD(gravidar_overlap_status);
    METHOD(radar_walk);
    METHOD(radar_walk_status);
    METHOD(radar_warm);
    METHOD(radar_warm_status);
    METHOD(oos_stride_status);
    METHOD(gravidar);
    METHOD(ai_schedule);
    METHOD(ai_schedule_status);
    METHOD(ai_schedule_fallbacks);
    METHOD(gravidar_deadlines);
    METHOD(gravidar_deadlines_status);
    METHOD(travel_snapshot);
    METHOD(travel_snapshot_status);
    METHOD(travel_determinism);
    METHOD(travel_determinism_status);
    METHOD(path_pass_status);
    METHOD(path_parallel_status);
    METHOD(scope_fast_status);
    METHOD(runtime_ids);
    METHOD(runtime_ids_status);
    METHOD(runtime_ids_word);
    METHOD(runtime_ids_map_row);
    METHOD(runtime_ids_caller_row);
    METHOD(runtime_ids_callers);
    METHOD(runtime_ids_removes);
    METHOD(runtime_ids_remove_row);
    METHOD(death_all);
    METHOD(death_all_status);
    METHOD(death_all_row);
    METHOD(wreck_clock);
    METHOD(wreck_clock_row);
    METHOD(view_slots);
    METHOD(runtime_ids_local);
    METHOD(runtime_ids_probe);
    METHOD(script_rng);
    METHOD(script_rng_status);
    METHOD(script_rng_row);
    METHOD(script_rng_own_entries);
    METHOD(md_timed_rng);
    METHOD(md_timed_rng_status);
    METHOD(find_order);
    METHOD(find_order_status);
    METHOD(find_order_row);
    METHOD(loadout_order);
    METHOD(loadout_order_status);
    METHOD(loadout_order_row);
    METHOD(nav_key);
    METHOD(nav);
    METHOD(attention);
    METHOD(shape);
    METHOD(attention_all);
    METHOD(attention_all_status);
    METHOD(path_transform_observe);
    METHOD(path_transform_observe_status);
    METHOD(path_transform_observe_row);
    METHOD(path_transforms);
    METHOD(path_transforms_status);
    METHOD(path_transforms_row);
    METHOD(step_trace);
    METHOD(step_trace_arm);
    METHOD(step_trace_status);
    METHOD(step_trace_row);
    METHOD(step_chain);
    METHOD(fp_redirect);
    METHOD(fp_redirect_watch);
    METHOD(fp_redirect_status);
    METHOD(fp_redirect_row);
    METHOD(fp_redirect_solver);
    METHOD(coverage);
    METHOD(coverage_frame);
    METHOD(coverage_status);
    METHOD(coverage_row);
    METHOD(nav_cadence);
    METHOD(nav_cadence_status);
    METHOD(nav_cadence_row);
    METHOD(nav_cadence_watch);
    METHOD(nav_probe_init);
    METHOD(nav_params_init);
    METHOD(created_identities);
    METHOD(portable_created);
    METHOD(created_load);
    METHOD(created_identities_status);
    METHOD(created_row);
    METHOD(created_identity);
    METHOD(created_runtime);
    METHOD(gravidar_wide);
    METHOD(gravidar_wide_status);
    METHOD(spawn_rng);
    METHOD(spawn_rng_status);
    METHOD(spawn_rng_row);
    METHOD(read_cost);
    METHOD(fork_save);
    METHOD(fork_save_status);
    METHOD(fp_redirect_drones);
    METHOD(fp_attack);
    METHOD(fp_attack_watch);
    METHOD(fp_attack_status);
    METHOD(fp_attack_row);
#ifdef X4_RUST_BRIDGE
    METHOD(perf_status);
    p_lua_pushcclosure(L, (lua_CFunction)x4gate_lua_split_attention_state, 0);
    p_lua_setfield(L, -2, "split_attention_state");
    p_lua_pushcclosure(L, (lua_CFunction)x4station_lua_host_switch, 0);
    p_lua_setfield(L, -2, "host_switch");
    p_lua_pushcclosure(L, (lua_CFunction)x4_linux_lua_selftest, 0);
    p_lua_setfield(L, -2, "selftest");
    p_lua_pushcclosure(L, (lua_CFunction)x4gate_lua_steam_rich_presence, 0);
    p_lua_setfield(L, -2, "steam_rich_presence");
    p_lua_pushcclosure(L, (lua_CFunction)x4gate_lua_steam_rich_presence_clear, 0);
    p_lua_setfield(L, -2, "steam_rich_presence_clear");
#endif
#undef METHOD
    return 1;
}
#ifdef X4_RUST_BRIDGE
#include "rust_bridge_linux.h"
#endif
#ifdef GATE_LINUX_TEST
/* Test build only (x4lan_gate_test.so from tools/dev/check_lockstep_gate_linux.py,
 * never packaged): the same gate on a caller-owned fake image. exe NULL skips the
 * file pin (synthetic image); sites NULL keeps the real pins (image from the ELF). */
GATE_EXPORT int x4gate_test_setup(unsigned char *fake, const char *exe, tick_fn frame_tick,
                                  const lx_site *sites, unsigned count, unsigned park_ms) {
    if (used || !fake || !frame_tick) {
        return 0;
    }
    image = fake;
    gate_env.exe = exe;
    gate_env.file = exe != NULL;
    gate_env.maps = 0;
    gate_env.pin = 0;
    gate_frame_tick = frame_tick;
    gate_park_ms = park_ms;
    if (sites) {
        gate_sites = sites;
        gate_site_count = count;
    }
    return 1;
}
/* The world hash on a fake image: the engine's find and its registry pointer. */
GATE_EXPORT int x4gate_test_world(void *find, void **map_slot) {
    if (used || !find || !map_slot) {
        return 0;
    }
    world_find = (lxw_find_fn)find;
    world_component_map = map_slot;
    return 1;
}
static __thread unsigned char gate_test_tls[0x2800] __attribute__((aligned(16)));
static unsigned char *gate_tls_test_base(void) {
    return gate_test_tls + sizeof(gate_test_tls);
}
GATE_EXPORT unsigned char *x4gate_test_tls(void) {
    return gate_tls_test_base();
}
#endif
