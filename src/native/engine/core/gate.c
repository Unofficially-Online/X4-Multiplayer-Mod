/* Gate: the lockstep gate DLL, one translation unit: it holds each X4 frame until the relay admits the step.
 * The gate redirects X4's FrameTick call, sends this client's report and waits for the relay's permit.
 * The permit carries every client's inputs; the step then runs with dt = 1/hz. Every module is included here.
 * Turn on: the session probe calls gate.boot (snapshot and join sessions) or gate.start.
 * Limits: X4 9.00 and its hotfix only; X4's code changes in memory only, never on disk.
 * History: docs/native/history/gate.md */

/* How it works.
 * X4's main loop calls FrameTick once a frame, after it has joined the MoveWorker thread. The gate rewrites
 * that call to its thunk page, which jumps to gate_tick. gate_tick runs the modules' checks, sends this
 * client's report (tick, clocks, digest, proposal) and waits for the permit of the next step. Only then does
 * X4's FrameTick run, with the fixed dt. A failed check or wait stops the gate: finish() puts X4's bytes back
 * and X4 runs on alone. */

/* Entry points.
 *   luaopen_x4lan_gate(L)       the probe's require: X4's Lua functions resolved, every gate.* method listed
 *   lua_boot(L)                 gate.boot: snapshot sessions; fixed dt, boot phases, the options' modules
 *   lua_start(L)                gate.start: the start without the boot (sessions without a snapshot)
 *   lua_load_requested(L)       gate.load_requested: the boot's save load was asked for (phase 0 to 1)
 *   gate_tick(frame, loading)   called by X4 through the thunk: one main-thread frame, held until its permit
 *   path_release(...)           called by X4 through the thunk: the pathing pass's release, joined serially
 *   finish(reason)              every failed check or wait, gate.stop, X4's quit: the stop
 *   x4gate_*                    the exported C API (core/gate_exports.h): start, wire, report, poll, stop
 *   hash_ok, read_local, sample_read   every module: pins and reads that see X4's original bytes
 *   DllMain                     the process's exit: the crash note's last line */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_tick_hz         30 (core/tick.h; the gate's own default is 60): the dt written into X4
 *   native_gate_fast_reads      default on: read_local by a guarded copy instead of a system call
 *   native_gate_play_mode       on in real games (tools/build_play_overlay.py, not with --full-logs): no
 *                               observer row tables; excluded from the defaults
 *   native_gate_relay_host      session key: the relay's IPv4 address (gate.relay_host); loopback without it
 *   native_gate_check_turns     measurement: the ten heaviest checks at every Nth tick (1..64; 16 without it)
 *   native_gate_overhead_off    measurement: {checks=N} runs all per-tick checks on every Nth tick only
 *   boot options                gate.boot's mask: one bit per keyed module (the probe's native_gate_*_rng,
 *                               _diag and _refresh keys, most on by default); lua_boot checks their needs
 * Stops: 1..99 are the gate core's (docs/LOCKSTEP-REGISTRY.txt section 4): 1 relay stop, 2 not the main
 * thread or loading, 3 a site lost (gate.unowned names it), 4 dt or report tick, 5 clock drift, 6 window
 * closed, 7 relay timeout, 8 socket, 10..21 and 27 start refused, 22..25 serial pathing pass,
 * 26 boot timeout. */

/* ---- System headers, and the modules every later one needs first ---- */

/* the gate's unit: a Rust module's shell takes its C symbols from it (x4/rust_imports.h) */
#define X4_GATE_UNIT 1
#define WIN32_LEAN_AND_MEAN
#include <winsock2.h>
#ifndef SIO_UDP_CONNRESET
#define SIO_UDP_CONNRESET _WSAIOW(IOC_VENDOR, 12)
#endif
#include <windows.h>
#include <bcrypt.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <math.h>
#include "diagnostics/mem_count.h"   /* first: the counting malloc/free/VirtualAlloc wrappers */
#include "x4/code_protect.h" /* then every VirtualProtect: a page that runs code keeps that right */
#include "core/net/wire.h"
#ifdef X4LAN_GATE_TEST /* a test program: what its tests do not reach is dropped before the optimizer */
#define GATE_EXPORT __attribute__((unused)) static
#else
#define GATE_EXPORT __declspec(dllexport)
#endif

#ifndef X4MP_RUST_GATE /* this part's C; Rust: gates_start, memory_read (the thread-local: the shell) */
/* The step watch and process-wide exception handlers outlive the Lua state that loaded this copy. */
static volatile LONG gate_module_pinned;
static int gate_pin_module(void) {
    if (InterlockedCompareExchange(&gate_module_pinned, 0, 0)) {
        return 1;
    }
    HMODULE pin = NULL;
    if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                            (LPCWSTR)(void *)gate_pin_module, &pin) ||
        !pin) {
        return 0;
    }
    InterlockedExchange(&gate_module_pinned, 1);
    return 1;
}

/* A fault in a guarded read belongs to its exception handler. Keep the crash budgets for other faults.
 * The read helpers and either implementation of the vectored handler use the same per-thread depth. */
static _Thread_local unsigned crash_note_guard_depth;
static volatile LONG crash_note_guarded_count;
static int crash_note_guarded(DWORD code) {
    if (crash_note_guard_depth && (code == EXCEPTION_ACCESS_VIOLATION || code == EXCEPTION_GUARD_PAGE)) {
        InterlockedIncrement(&crash_note_guarded_count);
        return 1;
    }
    return 0;
}
#endif

/* ---- The gate's state: the frame call, the counters, the session (core/gate/state.h) ---- */

#include "core/gate/state.h"
#include "core/gate/gate.h" /* the Rust switch of the ported parts (X4MP_RUST_GATE) */
#include "core/gate/split_hold.h" /* a consistency stop in a game known out of sync: held (both builds) */

/* ---- The X4 library (it needs image and thunk) ---- */

#include "x4/builds.h"
#include "x4/x4.h" /* the X4 library: value handles, getters, named X4 functions */
#include "x4/thunk_page.h"
#include "x4/thunk_unwind.h"

/* ---- The wire: peer links, the pair protocol (its state: core/gate/state.h) ---- */

#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static void peer_close(void); /* opt-in peer links (core/net/peer.h): their socket closes with the relay's */
#endif
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (answers_get) */
static int wire_pair(void) {
    return wire_version == 2 && wire_clients == 2;
}
#endif

/* ---- Check turns ---- */

#ifndef X4MP_RUST_GATE /* C's enum; Rust: the shell's #define (#[c_define], core/gate c_api.rs) */
enum {
    CHECK_TURN_SINIT,
    CHECK_TURN_TZ,
    CHECK_TURN_VIEW,
    CHECK_TURN_MT,
    CHECK_TURN_RC,
    CHECK_TURN_XRCP,
    CHECK_TURN_OC,
    CHECK_TURN_SORDER,
    CHECK_TURN_NOCT,
    CHECK_TURN_NMESH,
    CHECK_TURN_COUNT
};
#endif
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (answers_get) */
static int check_turn(unsigned k) {
    return gate_check_turns <= 1 || (gate_check_calls + k) % gate_check_turns == 0;
}
#endif
/* determinism/flight/solver_init.h: its 2,299 sites, its windows 16 a tick as before */
#define SINIT_OWNED_DUE check_turn(CHECK_TURN_SINIT)

/* ---- The serial pathing pass ---- */

#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (answers_get) */
enum {
    PATH_THREAD_NONE,
    PATH_THREAD_MOVEWORKER,
    PATH_THREAD_MAIN,
    PATH_THREAD_PASS,
    PATH_THREAD_OTHER
};
static unsigned path_thread_class(void) {
    DWORD id = GetCurrentThreadId();
    if (id == ui_thread) {
        return PATH_THREAD_MOVEWORKER;
    }
    if (id == main_thread) {
        return PATH_THREAD_MAIN;
    }
    return InterlockedCompareExchange(&path_pass_open, 0, 0) ? PATH_THREAD_PASS : PATH_THREAD_OTHER;
}
static const char *path_thread_name(unsigned c) {
    static const char *const names[] = {"none", "moveworker", "main", "pass", "other"};
    return c < sizeof(names) / sizeof(*names) ? names[c] : "?";
}
#endif
/* ---- Snapshot boot ---- */

#ifndef X4MP_RUST_GATE /* the gate's shell declares them (core/gate/rust.h) */
static ULONGLONG boot_limit_ms(void);
#endif

/* ---- Modules: the gate's own helpers and the step rate ---- */

#include "core/gate_common.h"
#include "diagnostics/status_row.h" /* a status row that does not fit: cut, marked, counted, never nil */
#include "x4/unwind.h"
/* The dynamic step rate's switch (core/tick_rate.h): the presentation modules' hook, below gate_step. */
#ifndef X4MP_RUST_GATE /* the gate's shell declares them (core/gate/rust.h) */
static void gate_rate_switched(unsigned from, unsigned to);
#endif
#define TRATE_SWITCHED(from, to) gate_rate_switched(from, to)
#include "core/tick.h"

/* ---- Forward declarations: the presentation modules the frame calls (included after it) ---- */

/* Render-only frames (presentation/render/render_frames.h): open for one render-only FrameTick. */
#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static BOOL rf_path_release(HANDLE semaphore, LONG count, LPLONG previous);
static void rf_tls_step(void);
static void rf_worker_end(void);
static void rf_slot10_done(int64_t ticks);
static void rf_restore(void);
#endif
enum {
    RMID_PRESENT_STEP,
    RMID_PRESENT_RENDER,
    RMID_PRESENT_MID
};
#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static void rmid_after_join(void);
static void rmid_restore(void);
static void rmid_present_mark(int kind);
/* The map and the fullscreen menus in the extra frames (presentation/ui/ui_frames.h). */
static void uif_step_note(void);
static void uif_restore(void);
static void uhf_restore(void);
static int uhf_owned(void);
static void rmid_step_begin(int64_t at);
#endif
static void rmid_draw_due(
        int force); /* a midstep picture whose step ended before its due time: drawn by the gate's waits (main thread) */
#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static void rdisp_restore(void);
/* The own-ship predictor's clearance test of the camera zone's large objects (render_display.h). */
static int rdisp_clear_of(const unsigned char *zone, const void *self, const double at[3], double lead);
static void rradar_restore(void);
static void rshot_restore(void);
static void rahead_restore(void);
static void rfoot_restore(void);
static void fpred_restore(void); /* players/on_foot/foot_predict.h */
#endif
static void wsm_restore(void);

/* ---- Pins: X4's original bytes, kept passes, hash_ok ---- */

#include "x4/foreign_patches.h"
#include "core/gate/pins.h"
#include "core/gate/check_split.h"

/* ---- Verify X4 ---- */

#include "core/gate/verify.h"

/* ---- The gate's own patch sites: the frame call, the pathing release, the fixed dt ---- */

#include "core/gate/sites.h"

/* ---- Modules, in dependency order (each needs only what is above it) ---- */

/* Shared guarded native identities; pointer reuse alone is never identity. */
#include "determinism/creation/registry.h"
#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static void snapshot_import_capture(void *, uint64_t, uint64_t);
static void portable_import_capture(void *, uint64_t, uint64_t);
/* Hot join (session/join/join.h): the joiner's import maps the save's IDs to the session's portable keys. */
static int join_import_active(void);
#endif
static uint64_t join_tick_base(
        void); /* a joiner's session tick T after its admission, else 0 (the snapshot fixture binds there) */
#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static int join_import(uint64_t saved, uint64_t runtime, uint64_t *portable);
#endif
static void
join_ids_imported(void *object,
                  uint64_t saved); /* session/join/join_ids.h: a saved object's ID against the save's */
#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static int join_unsealed_ok(uint64_t source);
#endif
#define JOIN_UNSEALED_OK(source) join_unsealed_ok(source)
#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static void snapshot_nav_observe(unsigned, const void *);
#endif
#ifndef X4MP_RUST_GATE /* the gate's shell declares them (core/gate/rust.h) */
static int read_local(const void *, void *, size_t);
static int sample_read(const void *, void *, size_t);
static int hex_words(char *, size_t, const uint32_t *, unsigned);
#endif
#include "core/seed.h"
#include "determinism/creation/world_identity.h"
#include "determinism/random/actor_all.h"
#include "determinism/flight/flight.h"
#include "determinism/scripts/ai.h"
#include "determinism/scripts/interrupt.h"
#include "core/timer_resolution.h"
#include "core/cpu_home.h" /* the cores with the large L3 cache (native_gate_cpu_home) */
#include "determinism/scripts/md/script_rng_hooks.h"
#include "determinism/scripts/md/script_rng_md.h"
#include "session/boot_hold.h"
#include "determinism/scripts/md/md_resume_rng.h"
#include "determinism/scripts/find_order.h"
#include "determinism/random/region_rng.h"
#include "determinism/scripts/radar/radar.h"
#include "determinism/scripts/radar/gravidar_wide.h"
#include "determinism/scripts/radar/gravidar_posts.h"
#include "determinism/scripts/radar/gravidar.h"
/* Slots 2..N's PlayerControllers have a private vtable copy (players/slots/pilot_slots.h): readers map it. */
#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static uintptr_t pslot_canonical_vtable(uintptr_t vtable);
static int pslot_vtable_is_copy(uintptr_t vtable);
#endif
#include "determinism/navigation/agent.h"
#include "determinism/flight/spline.h"
#include "determinism/random/ship.h"
#include "determinism/physics/weapon.h"
#include "diagnostics/traces/params_trace.h"
#include "determinism/navigation/nav.h"
#include "determinism/navigation/nav_cadence.h"
#include "determinism/navigation/nav_player.h"
#include "presentation/ui/ship_sound.h"
#include "determinism/random/move_rng.h"
#include "players/player_timer.h"
#include "determinism/scripts/hazard_check.h" /* the hazard check and warning on the tick grid */
#include "determinism/random/warp_rng.h"
#include "determinism/navigation/tempzone_order.h"
#include "determinism/physics/shield_state.h"
#include "determinism/flight/dock.h"
#include "diagnostics/traces/velocity.h"
#include "determinism/physics/body.h"
#include "determinism/physics/body_mass.h"
#include "determinism/physics/shape.h"
#include "determinism/physics/bullet.h"
#include "determinism/physics/bullet_cadence.h"
#include "determinism/scripts/npc/speak_timer.h"
#include "determinism/scripts/npc/speech_language.h"
#include "presentation/ui/speech_clock.h"
#include "determinism/random/breakup_rng.h"
#include "determinism/random/death.h"
#include "determinism/attention/attention.h"
#include "session/world_hash.h"
#include "determinism/creation/world_created.h"
#include "determinism/creation/runtime_ids.h"
#include "determinism/creation/id_maps.h"
#include "determinism/scripts/world_wait.h"
#include "session/snapshot_fixture.h"
#include "diagnostics/traces/request.h"
#include "determinism/random/spawn_rng.h"
#include "determinism/random/creation_trace_forward.h"
#include "core/net/portable_windows.h"
#include "core/net/portable_transport.h"
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (answers_get, prefixes_verify) */
/* The portable wire has its own startup bound. */
static ULONGLONG boot_limit_ms(void) {
    return portable_wire_enabled ? portable_wire_startup_ms : BOOT_LIMIT_MS;
}
/* The world hash's two navigation entries (session/world_hash/items.h): X4's bytes or our thunk's jump. */
static int world_nav_live_prefixes(void) {
    static const unsigned char original[8] = {0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x6c};
    const unsigned sites[2] = {0xea4c00, 0xe85360}, dispatch[2] = {2848, 3360};
    for (unsigned i = 0; i < 2; i++) {
        unsigned char prefix[8];
        int32_t displacement;
        if (!read_local(X4P(sites[i]), prefix, sizeof(prefix))) {
            return 0;
        }
        if (!memcmp(prefix, original, sizeof(prefix))) {
            continue;
        }
        if (!thunk || prefix[0] != 0xe9 || memcmp(prefix + 5, original + 5, 3)) {
            return 0;
        }
        memcpy(&displacement, prefix + 1, 4);
        if ((uintptr_t)(X4P(sites[i]) + 5) + (intptr_t)displacement != (uintptr_t)(thunk + dispatch[i])) {
            return 0;
        }
        if (i) {
            if (!thunk_slot_ready(3328)) {
                return 0;
            }
        } else {
            return 0; /* site 0 had only the removed transition module's hook */
        }
    }
    return 1;
}
#endif

/* ---- Modules: navigation, the players' slots, presentation ---- */

#include "determinism/navigation/path_determinism.h"
#include "determinism/navigation/travel_determinism.h"
#include "determinism/navigation/travel_snapshot.h"
#include "determinism/navigation/path_parallel.h" /* pathing batches in parallel, deterministically */
#include "determinism/random/event_rng.h"
#include "determinism/scripts/event_order.h"
#include "determinism/scripts/radar/gravidar_round_robin.h"
#include "presentation/render/render_rng.h"
#include "diagnostics/census/border_census.h" /* what crosses a sector border between scripts */
#include "players/input/pilot_inputs.h"
#include "players/input/pilot_predict.h"
#include "determinism/physics/hit_native.h"
#include "players/slots/pilot_fire.h"
#include "players/slots/virtual_players.h"
#include "players/slots/pilot_slots.h"
#include "x4/random/word_watch.h" /* frame_word.h: who throws on the step's word so that it stays (a test) */
#include "determinism/random/frame_word.h" /* the step's word at slot boundaries: pilot_present and frame.h */
#include "players/slots/mine_pilot/mine_pilot.h" /* a mine's pilot test sees slots 2..N at the controls */
#include "players/slots/pilot_present.h"
#include "presentation/ui/ship_open.h" /* slot k's hull muffles no sound around its pilot */
#include "presentation/ui/speech_local.h" /* spoken lines per client, none in a join's catch-up */
#include "players/slots/pilot_death.h"
#include "determinism/random/swarm_seed.h" /* swarm missiles in the same formation on every client */
#include "determinism/physics/zone_pending.h" /* the frame's pending physics work on every frame */
#include "x4/physics/shield_settle.h" /* a full shield is written down by the step, not by a menu */
#include "x4/physics/write_back.h" /* pushed bodies first, behind every physics step */
#include "determinism/threads/area_jobs.h" /* a sector's resource area job runs at the tick of its request */
#include "players/on_foot/pilot_foot_body.h" /* slots 2..N in the world tree at their seats */
#include "players/on_foot/pilot_foot_transport.h" /* slots 2..N take X4's transporter */
#include "players/on_foot/foot_figure.h" /* a client does not draw its own stand-in figure */
#include "presentation/ui/replay/ui_holds.h" /* a client's UI holds no temporary component */
#include "determinism/attention/view_events.h" /* a client's view key raises no simulated event */
#include "players/on_foot/pilot_foot_slots.h" /* slots 2..N get up and walk (native_gate_pilot_foot_slots) */
#include "players/slots/pilot_helm.h" /* the ship's NPC pilot at their seats, as at X4's own */
#include "players/on_foot/pilot_foot_doors.h" /* X4's doors open for slots 2..N on foot */
#include "players/on_foot/pilot_foot_agent.h" /* a slot's player keeps its own crowd agent */
#include "players/on_foot/pilot_foot_people.h" /* people clickable by slots 2..N on foot */
#include "players/slots/pilot_teleport.h" /* X4's move of a player on foot to its ship's bridge, slots 2..N */
#include "players/slots/pilot_start.h" /* a continued session's slots where they were saved */
#include "players/slots/pilot_join.h" /* a join save inside the window: bodies off around it, P_k's IDs */
#include "presentation/render/own_predict.h"
#include "determinism/flight/own_solver.h" /* the own ship flown ahead by X4's own solver on a private copy */
#include "diagnostics/crash_note.h"
#include "players/player_gone.h" /* no player flush into X4's gone player at the world's teardown */
#include "session/image_restore.h"
#include "session/again_values.h"
#include "determinism/attention/cutscene_ready.h"
#include "core/net/bulk_lane.h" /* big player data beside the inputs: the build batches take it */
#include "presentation/ui/replay/ui_replay.h"
#include "presentation/ui/replay/ui_codes.h"
#include "players/input/pilot_early.h" /* records and UI events applied in the step their inputs arrive in */
#include "players/input/pilot_fresh.h" /* the steering cursor read again right before its report */
#include "presentation/ui/scan_long.h" /* long-range scan for every slot */
#include "presentation/ui/scan_mode.h" /* scan mode for every slot */
#include "session/seta.h" /* SETA for every player: the speed when everybody asks (native_gate_seta) */
#include "presentation/render/picture_wait.h" /* a step never waits for the desktop to give an image back */
#include "presentation/render/minimize.h"
#include "presentation/render/streamline.h"
#include "session/quit_shapes.h" /* X4 closed behind a game: no collision file any more */
#include "presentation/render/parked.h" /* a parked host draws nothing (native_gate_parked) */
#include "players/slots/pilot_join_modules.h" /* the join inside the window: the per-slot modules at T */
#include "determinism/attention/view_points/view_points.h"
#include "presentation/ui/input_feedback.h" /* X4's input feedback for the player whose input it is */
#include "determinism/navigation/highway_players.h" /* every player's own superhighway */
#include "determinism/flight/dock_store.h" /* a docked ship with any player aboard stays on its pad */
#include "players/slots/pilot_travel.h" /* players 2..N's travel drive tells its player */
#include "determinism/attention/ship_bodies.h" /* ships have physics bodies near every player */
#include "determinism/navigation/gate_sweep.h" /* a ship that passes a gate between two steps goes through */
#include "players/slots/turret_assist.h" /* a player 2..N ship's turrets take that player's target */
#include "determinism/random/turret_boot.h" /* no turret weapon-mode update before the first admitted step */
#include "presentation/ui/hud_weapons.h" /* the HUD's active weapons by X4's group rule for every player */
#include "players/slots/pilot_bomb.h" /* the suit's bomb launcher of every player by its record */
#include "presentation/render/anim_clock.h" /* an animation goes on when its stages ended, on every client */
#include "players/slots/cover_slots.h" /* every player's cover (disguise) and ship stance */
#include "presentation/render/anim_listeners.h" /* animation listeners served by the simulation only */
#include "players/input/ctl_setpoint.h"
#include "determinism/scripts/timed_sweep.h" /* timed influences are swept by the simulation alone */
#include "presentation/ui/map_specs.h" /* a client's map and radar publish no view cache of their own */
#include "presentation/ui/local_audio.h" /* music and the collect sound of this client's own player */
#include "players/slots/pilot_collect.h" /* what a slot's ship picks up (deployables) in its scope */
#include "players/camera/fpc_seat.h"
#include "players/camera/fpc_base.h" /* the canonical player's eye base is its seat on every client */
#include "players/camera/talk_look.h"
#include "presentation/render/head_own.h" /* the cockpit head is this client's own player's */
#include "presentation/ui/undock_screen.h" /* an undock's UI events on the undocking player's screen only */
#include "session/cutscene_keep.h"
#include "determinism/navigation/tempzone_local.h" /* a temporary zone is the simulation's alone */
#include "players/factions/faction_present.h" /* a player's own faction as the player faction on its screen */
#include "players/factions/company_accounts.h" /* a player's own company keeps its ships' income */
#include "presentation/render/escort_present.h" /* a player's escorts drawn in the player's colour */
#include "presentation/ui/menus/order_drag.h" /* an order dragged on the map drawn at its player's mouse */
#include "diagnostics/census/sample_profile.h"
#include "diagnostics/census/attention_census.h" /* what the universe holds at each attention level */
#include "determinism/physics/mass_traffic.h"
#include "determinism/physics/mass_traffic/early.h" /* X4's traffic pass inside the step (perf/traffic_early) */
#include "x4/physics/mining_nodes.h" /* taken off and made anew around a late join */
#include "diagnostics/watches/step_watch.h" /* STEP_HANG lines when X4 holds the main thread 2 s or longer */
#include "x4/scripts/library_quiet.h" /* what a joiner is given is no news to its scripts */
#include "x4/scripts/region_spawn.h" /* the store search's makes in one order: region_camera's mining group */
#include "determinism/attention/region_camera.h"
#include "determinism/physics/weapon_fire.h"
#include "determinism/random/engine_rng.h"
#include "players/slots/pilot_attack.h" /* slot k's attacks are its player's (armed with the fire lease) */
#include "players/factions/faction_notices.h" /* a company notice about player k's ship is player k's */
#include "determinism/random/build_rng.h"
#include "presentation/ui/replay/ui_lazy.h"
#include "presentation/ui/replay/ui_exports.h"
#include "session/userdata.h" /* the profile userdata: one canonical table, the UI's writes local */
#include "determinism/creation/ware_id.h"
#include "determinism/scripts/loadout_order.h"
#include "determinism/scripts/order_canon.h"
#include "determinism/scripts/pick_order.h"
#include "determinism/creation/macro_arena.h"
#include "determinism/random/economy_load.h"
#include "x4/loading/restore.h"
#include "determinism/random/slot_walk.h"
#include "diagnostics/motion_digest.h"
#include "determinism/scripts/engine_event.h" /* engine refresh kept when a ship's controls change hands */

/* ---- Modules: watches, ordering, navigation meshes, floating point ---- */

#include "diagnostics/traces/physics_trace.h"
#include "determinism/physics/shape_order.h"
#include "determinism/physics/island_order.h" /* island contacts solved in portable order */
#include "determinism/scripts/radar/gravidar_shadow.h" /* the Gravidar pass beside the pathing pass */
#include "determinism/flight/solver_init.h" /* every motion solver starts from zero bytes */
#include "determinism/physics/contact_orient.h" /* contact pairs' bodies in portable order */
#include "determinism/navigation/nav_octree.h"
#include "determinism/navigation/nav_octree/live_note.h" /* both languages */
#include "determinism/navigation/nav_mesh.h"
#include "presentation/render/character_play.h"
#include "presentation/render/anim_load.h" /* an animated part's file loaded before the simulation reads it */
#include "determinism/random/present_rng.h" /* a client's own effects draw from a private word */
#include "determinism/scripts/radar/gravidar_digest.h"
#include "determinism/scripts/radar/gravidar_deadlines.h"
#include "determinism/float/portable_math.h"
#include "x4/jump_to.h"
#include "determinism/navigation/nav_local_hold.h"
#include "determinism/navigation/path_pass.h" /* RunPass's walks over every agent on the pass's threads */
#include "determinism/navigation/path_stamp.h" /* the navigation stamps' walk beside the waits */
#include "determinism/scripts/radar/gravidar_players.h" /* every player's sector in every radar pass */
#include "determinism/scripts/radar/gravidar_turn.h" /* the radar's slower turn without a player */
#include "determinism/flight/spline_phase.h"
#include "determinism/navigation/nav_search.h" /* the nav graph search stops after a count of its steps */
#include "determinism/float/exact_reciprocal.h"
#include "determinism/float/fp_env.h"
#include "determinism/flight/near_solver.h" /* a measurement: AI ships flown ahead on our own thread */
#include "determinism/float/decimal.h"
#include "determinism/navigation/path_budget.h"
#include "determinism/threads/worker_layout.h" /* pathing batches and Jolt laid out as for W workers */
#include "determinism/navigation/path_transforms.h"
#include "determinism/physics/body_pose.h"
/* The flight parameter refresh recomputed next to native (determinism/float/fp_redirect.h; default off). */
#include "determinism/float/fp_redirect_win.h"
#include "presentation/ui/map_fresh.h" /* the places every player's map shows, refreshed alike */
#include "determinism/scripts/radar/radar_walk.h" /* the radar scan fetches its next objects ahead */
#include "determinism/float/area_range.h"
#include "presentation/render/texture_find.h" /* the UI finds a texture where it found it last */
#include "presentation/render/cache_prefetch.h" /* prefetch flags in the view cache build */
#include "presentation/render/holo_steponly.h" /* prepare holo maps on step frames */
#include "presentation/render/pose_local.h" /* reduce visits for undrawn characters */
#include "diagnostics/damage_ring.h"
#include "diagnostics/desync_rings.h"
#include "determinism/physics/physics_calls.h" /* X4's physics without two needless system calls */
#include "determinism/threads/traffic_signal.h" /* no signal of a reader lock nobody waits for */
#include "core/scope_flags.h" /* the frame thread's scope flags: fewer stack walks, the same answers */

/* ---- The original-byte view: every module's code patch, undone in a copy ---- */

#include "core/gate/view.h"

/* ---- The relay link's end, and the sites the gate owns ---- */

#include "core/gate/owned.h"
#include "core/gate/owned_turns.h"

/* ---- The stop ---- */

#ifndef X4MP_ALL_RUST_DLL /* their modules' Rust shells declare them in the all-Rust DLL */
static void join_jobinit_restore(void); /* session/join/join.h: a version 13 joiner's JobEngine::Init call */
static void join_bootev_restore(void); /* session/join/join.h: a version 13 joiner's boot event passes */
static void
join_pcf_restore(void); /* session/join/join.h: the keep-stamps hold's PropagateCacheFlags sites */
#endif
static void join_load_release(void); /* session/join/join.h: what a joiner's load leaves out */
static void join_crowd_restore(void); /* session/join/join/crowd_hold.h: X4's lookup of a room's helper */
static void join_fmt_restore(void); /* session/join/join_precise.h: the full-precision join save */
static void join_fmt_stand(void);
static void join_parse_restore(void);
static void join_sref_restore(void); /* session/join/join_sref.h: the <ref> writers' and readers' calls */
static void join_ids_restore(void); /* session/join/join_ids.h */
static int join_saves_after(uint64_t step); /* session/join/join_world/avoidance.h */
#include "session/leave.h" /* X4 ends the game: the gate stops first, the relay hears it */
#include "core/gate/split_hold_pilot.h" /* the pilot family's refusal of a stop held out of sync */
#include "core/gate/finish.h"

/* ---- The frame: X4's FrameTick and the pathing pass's release ---- */

#include "core/gate/frame.h"

/* ---- Closing the window while the gate waits ---- */

/* A close waiting in the queue while the gate holds the main thread: the waits stop (6), X4 closes as ever.
 * WM_QUIT, WM_CLOSE, the taskbar's Close, a click on the close button, Alt+F4; peeked, never removed. */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (closes_find) */
static int closed_window(void) {
    MSG m;
    if (PeekMessageW(&m, NULL, WM_QUIT, WM_QUIT, PM_NOREMOVE) ||
        PeekMessageW(&m, NULL, WM_CLOSE, WM_CLOSE, PM_NOREMOVE)) {
        return 1;
    }
    if (PeekMessageW(&m, NULL, WM_SYSCOMMAND, WM_SYSCOMMAND, PM_NOREMOVE) &&
        (m.wParam & 0xfff0u) == SC_CLOSE) {
        return 1;
    }
    if (PeekMessageW(&m, NULL, WM_NCLBUTTONUP, WM_NCLBUTTONUP, PM_NOREMOVE) && m.wParam == HTCLOSE &&
        PeekMessageW(&m, NULL, WM_NCLBUTTONDOWN, WM_NCLBUTTONDOWN, PM_NOREMOVE) && m.wParam == HTCLOSE) {
        return 1;
    }
    for (UINT key = WM_SYSKEYDOWN; key <= WM_SYSKEYUP; key++) {
        if (PeekMessageW(&m, NULL, key, key, PM_NOREMOVE) && m.wParam == VK_F4 && (m.lParam & (1 << 29))) {
            return 1;
        }
    }
    return 0;
}
#endif

/* ---- Modules: frame timing, the wire's protocol 4, the presentation's frames ---- */

#include "core/gate_timing.h"
#include "core/net/wire_crypto_gate.h"
#define LOOKAHEAD_WITH_PILOT 1 /* protocol 4 drops reach the pilot modules (pilot_drop_note) */
#include "core/net/lookahead.h"
#include "presentation/ui/stall_ui.h" /* the waiting HUD while a permit is late (C only) */
#include "presentation/render/render_frames.h"
#include "presentation/render/walk_smooth_clock.h"
#include "presentation/render/render_display.h"
#include "presentation/render/render_radar.h"
#include "presentation/render/render_ahead.h" /* the ships around the own one drawn ahead as it is */
#include "presentation/render/render_shots.h"
#include "presentation/render/render_foot.h"
#include "players/on_foot/foot_predict.h" /* the own walk answers its keys and the mouse at once */
#include "presentation/render/walk_smooth.h"
#include "presentation/render/render_midstep.h"
#include "presentation/render/render_smooth.h" /* what moves on screen frame by frame */
#include "presentation/ui/ui_frames.h" /* the map and the fullscreen menus in every drawn frame */
#include "presentation/ui/ui_half.h"

/* ---- The dynamic step rate's hooks (core/tick_rate.h) ---- */

/* The rate switched (trate_step, main thread, before FrameTick): the display clock's means scale by the
 * periods' ratio and the prediction models take the new step. Nothing of the simulation changes here. */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (rates_compute) */
static void gate_rate_switched(unsigned from, unsigned to) {
    if (!from || !to) {
        return;
    }
    for (int i = 0; i < 3; i++) {
        volatile LONG64 *v = i == 0 ? &rmid_period : i == 1 ? &rmid_unit : &rmid_unit_gap;
        const int64_t was = InterlockedCompareExchange64(v, 0, 0);
        if (was > 0) {
            InterlockedExchange64(v, was * (int64_t)from / (int64_t)to);
        }
    }
    for (unsigned i = 0; i < RMID_PHASES; i++) {
        rmid_period_ph[i] = rmid_period_ph[i] * (int64_t)from / (int64_t)to;
        rmid_unit_ph[i] = rmid_unit_ph[i] * (int64_t)from / (int64_t)to;
    }
    {
        const int64_t cur = InterlockedCompareExchange64(&rmid_period_cur, 0, 0);
        if (cur > 0) {
            InterlockedExchange64(&rmid_period_cur, cur * (int64_t)from / (int64_t)to);
        }
    }
    opred_rate_switched(from, to);
    predict_rate_switched(from, to);
}
/* The rate's load: what one more drawn frame takes here (us): a render-only or a midstep frame. */
static uint64_t gate_rate_frame_us(void) {
    if (!rf_fps || park_armed || !InterlockedCompareExchange(&rf_ready_flag, 0, 0)) {
        return 0;
    }
    const uint64_t gap = rf_frames && rf_estimate > 0 ? rf_us(rf_estimate) + RF_MARGIN_US : 0,
                   mid = rmid_estimate > 0 ? rf_us(rmid_estimate) : 0;
    return gap > mid ? gap : mid ? mid : RMID_COST_US;
}
#endif

/* ---- Modules: the display clock and its watches ---- */

#include "presentation/render/display_clock.h" /* the display clock for named draws */

/* ---- The step ---- */

#include "core/gate/step.h"

/* ---- Modules: protocol 5, hot join, periodic saves ---- */

/* Protocol 5 (opt-in): the relay chooses the window; the plan's pilot delay is adopted before tick 1. */
#define ADAPT_WITH_PILOT 1
#include "core/net/adaptive.h"
#include "core/sha256.h" /* join packages need the digest even when NAT has its own */
#include "session/join/join.h" /* hot join: join save, side table and gate state */
#include "determinism/scripts/npc/speak_order.h" /* by the join's reading of X4's running lines */
#include "determinism/random/load_steer.h"
#include "determinism/random/load_keys.h"
#include "session/periodic_save.h" /* every client saves at the same tick boundaries */
#include "players/factions/research_owner.h" /* research per faction: a finished module credits its owner */
#include "players/factions/price_owner.h" /* a player's price modifiers count for its own company */
#include "session/join/join_passes.h" /* hot join: the joiner's pass of T at its admission */
#include "session/join/join_pctl.h" /* hot join: X4's own PlayerController's values at T */

/* ---- Hot join's answers for earlier modules ---- */

#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (answers_get) */
/* players/input/pilot_inputs.h: a joiner before its handover (no handover yet, or this tick before it). */
static int join_catching_up(void) {
    return join_rx.based && (join_rx.handover == UINT64_MAX || stats.issued < join_rx.handover);
}
/* players/slots/pilot_join.h: the IDs the last join_ids_replay handed out, for its failure row. */
static uint64_t pjoin_replay_got(unsigned i) {
    return i < JOIN_IDS_REPLAY_MAX ? join_ids_replay_got[i] : 0;
}
/* players/slots/pilot_join.h: on a joiner, the value of a line "name=value" of its package's LUA section.
 * NUL-terminated into out; 0 when there is none or it does not fit. */
__attribute__((unused)) static int join_package_line(const char *name, char *out, size_t capacity) {
    const size_t len = strlen(name);
    if (!join_rx.based || !join_rx.t.lua || !len || !capacity) {
        return 0;
    }
    const char *p = join_rx.t.lua, *end = join_rx.t.lua + join_rx.t.lua_len;
    while (p < end) {
        const char *eol = memchr(p, '\n', (size_t)(end - p));
        if (!eol) {
            eol = end;
        }
        if ((size_t)(eol - p) > len && !memcmp(p, name, len) && p[len] == '=') {
            const size_t n = (size_t)(eol - p) - len - 1;
            if (n + 1 > capacity) {
                return 0;
            }
            memcpy(out, p + len + 1, n);
            out[n] = 0;
            return 1;
        }
        p = eol + 1;
    }
    return 0;
}
#endif

/* ---- The frame hook ---- */

#include "core/gate/tick_body.h"

/* ---- The thunk page ---- */

#include "x4/thunk_emit.h"
#include "core/gate/thunk_start.h"

/* ---- The C API, the Lua ABI, gate.start and gate.boot ---- */

#include "core/gate_exports.h"

#include "core/gate_lua_abi.h"
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (gates_start) */
/* gate.start(slot, port, token, timeout, digest, path options 0..3). */
static int lua_start(lua_State *L) {
    int result = x4gate_start((unsigned)p_lua_tonumber(L, 1), (unsigned)p_lua_tonumber(L, 2),
                              p_lua_tolstring(L, 3, NULL), (unsigned)p_lua_tonumber(L, 4),
                              p_lua_tolstring(L, 5, NULL));
    double options = p_lua_tonumber(L, 6);
    if (!result && options != 0 &&
        (options < 1 || options > 3 || floor(options) != options ||
         !enable_path_experiment((unsigned)options))) {
        finish(21);
        result = 21;
    }
    p_lua_pushnumber(L, result);
    return 1;
}
#endif
#include "core/gate_lua_wire.h"
#include "core/net/lua/adaptive_lua.h"
#include "core/net/lua/bulk_lane_lua.h" /* gate.bulk_lane */
#include "core/tick_rate/c_shared_pace.h"
#include "core/lua/tick_rate_lua.h" /* gate.tick_dynamic, tick_test_load, tick_dynamic_status, tick_now */
#include "core/gate/boot.h"

/* ---- Lua methods: the gate's own, between the modules' lua/ files ---- */

#include "determinism/scripts/radar/gravidar_wide/gravidar_wide_lua.h"
#include "determinism/scripts/radar/lua/gravidar_posts_lua.h"
/* A Lua argument that is a whole number in 0..2^53: an index (unused when all its users are Rust). */
__attribute__((unused)) static int lua_index_arg(lua_State *L, int at, uint64_t *index) {
    double value = p_lua_tonumber(L, at);
    if (!isfinite(value) || value < 0 || value >= 9007199254740992.0 || floor(value) != value) {
        return 0;
    }
    *index = (uint64_t)value;
    return 1;
}
#include "core/gate_lua_misc.h"
#include "diagnostics/lua/mem_count_lua.h"
#include "presentation/ui/replay/ui_keys.h"
#include "presentation/render/render_frames/render_frames_lua.h"
#include "presentation/render/render_midstep/render_midstep_lua.h"
#include "presentation/ui/lua/ui_frames_lua.h"
#include "presentation/ui/lua/ui_half_lua.h"
#include "presentation/ui/lua/stall_ui_lua.h"
#include "presentation/render/lua/display_clock_lua.h"
#include "presentation/render/lua/render_display_lua.h"
#include "players/on_foot/foot_predict/foot_predict_lua.h"
#include "presentation/render/lua/walk_smooth_lua.h"
#include "players/input/lua/foot_look_lua.h"
#include "core/lua/cpu_home_lua.h"
#include "core/lua/timer_resolution_lua.h"
#include "determinism/scripts/radar/lua/gravidar_round_robin_lua.h"
#include "determinism/navigation/lua/path_determinism_lua.h"
#include "presentation/render/lua/render_rng_lua.h"
#include "determinism/physics/lua/bullet_cadence_lua.h"
#include "presentation/ui/lua/speech_clock_lua.h"
#include "determinism/scripts/npc/lua/speak_timer_lua.h"
#include "determinism/scripts/npc/lua/speech_language_lua.h"
#include "presentation/ui/speech_local/speech_local_lua.h"
#include "determinism/flight/lua/solver_init_lua.h"
#include "determinism/physics/lua/island_order_lua.h"
#include "x4/lua/code_protect_lua.h"
#include "x4/lua/unwind_lua.h"
#include "x4/lua/library_quiet_lua.h"
#include "determinism/physics/lua/contact_orient_lua.h"
#include "determinism/navigation/lua/tempzone_order_lua.h"
#include "determinism/random/warp_rng/warp_rng_lua.h"
#include "determinism/scripts/lua/hazard_check_lua.h"
#include "players/lua/player_timer_lua.h"
#include "presentation/ui/lua/ship_sound_lua.h"
#include "players/on_foot/lua/foot_figure_lua.h"
#include "players/input/lua/ctl_setpoint_lua.h"
#include "determinism/scripts/lua/timed_sweep_lua.h"
#include "presentation/render/lua/head_own_lua.h"
#include "players/camera/lua/fpc_base_lua.h"
#include "players/camera/lua/talk_look_lua.h"
#include "presentation/ui/lua/local_audio_lua.h"
#include "presentation/ui/lua/map_specs_lua.h"
#include "presentation/ui/lua/map_fresh_lua.h"
#include "determinism/attention/lua/view_events_lua.h"
#include "presentation/ui/replay/lua/ui_holds_lua.h"
#include "determinism/random/move_rng/move_rng_lua.h"
#include "determinism/navigation/lua/nav_player_lua.h"
#include "determinism/navigation/lua/nav_cadence_lua.h"
#include "presentation/ui/lua/scan_long_lua.h"
#include "presentation/render/lua/parked_lua.h"
#include "session/lua/seta_lua.h"
#include "presentation/ui/replay/ui_replay/ui_replay_scan_lua.h"
#include "presentation/ui/lua/scan_mode_lua.h"
#include "determinism/attention/lua/view_cameras_lua.h"
#include "diagnostics/watches/step_watch/step_watch_lua.h"
#include "diagnostics/census/lua/attention_census_lua.h"
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (methods_answer) */
/* gate.check_stride(N), measurement only (native_gate_overhead_off.checks): the checks on every Nth tick.
 * 0 never, 1 (the gate's own) every tick. A lost site or a failure is then seen up to N ticks late. */
static int lua_check_stride(lua_State *L) {
    double n = p_lua_tonumber(L, 1);
    int ok = !used && isfinite(n) && floor(n) == n && n >= 0 && n <= 1000000;
    if (ok) {
        gate_check_stride = (unsigned)n;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.check_turns(N), 1..64 (native_gate_check_turns; 16 without a call): heavy checks every Nth tick. */
static int lua_check_turns(lua_State *L) {
    double n = p_lua_tonumber(L, 1);
    int ok = isfinite(n) && floor(n) == n && n >= 1 && n <= 64 &&
             (!used || n == gate_check_turns); /* the same again after a UI reload */
    if (ok) {
        gate_check_turns = (unsigned)n;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.fast_reads(): native_gate_fast_reads, see read_local. */
static int lua_fast_reads(lua_State *L) {
    (void)L;
    read_local_fast = 1;
    p_lua_pushnumber(L, 1);
    return 1;
}
#endif
#include "diagnostics/lua/status_row_lua.h"
#include "presentation/render/lua/picture_wait_lua.h"
#include "presentation/render/lua/framegen_left_lua.h"
#include "presentation/ui/lua/held_sound_lua.h"
#include "presentation/ui/lua/call_open_lua.h"
#include "determinism/threads/lua/worker_layout_lua.h"
#include "core/lua/scope_flags_lua.h"
#include "determinism/navigation/lua/path_budget_lua.h"
#include "determinism/attention/view_scenes/view_scenes_lua.h"
#include "determinism/navigation/path_transforms/path_transforms_lua.h"
#include "determinism/physics/body_pose/body_pose_lua.h"
#include "presentation/render/lua/texture_find_lua.h"
#include "presentation/render/lua/cache_prefetch_lua.h"
#include "presentation/render/lua/holo_steponly_lua.h"
#include "presentation/render/lua/pose_local_lua.h"
#include "determinism/scripts/radar/lua/radar_walk_lua.h"
#include "diagnostics/lua/damage_ring_lua.h"
#include "diagnostics/desync_timers.h"
#include "diagnostics/lua/desync_rings_lua.h"
#include "determinism/physics/lua/physics_calls_lua.h"
#include "determinism/threads/lua/traffic_signal_lua.h"
#include "determinism/attention/view_points/view_points_lua.h"
#include "determinism/threads/lua/area_jobs_lua.h"
#include "presentation/render/lua/anim_listeners_lua.h"
#include "presentation/ui/lua/undock_screen_lua.h"
#include "determinism/physics/lua/zone_pending_lua.h"
#include "determinism/physics/lua/shield_settle_lua.h"
#include "determinism/physics/lua/write_back_lua.h"
#include "players/factions/faction_present/faction_present_lua.h"
#include "players/factions/lua/company_accounts_lua.h"
#include "players/factions/lua/price_owner_lua.h"
#include "presentation/render/lua/escort_present_lua.h"
#include "presentation/ui/menus/lua/order_drag_lua.h"
#include "determinism/random/lua/swarm_seed_lua.h"
#include "players/camera/lua/fpc_seat_lua.h"
#include "presentation/ui/replay/lua/ui_plan_events_lua.h"
#include "presentation/ui/replay/lua/ui_codes_lua.h"
#include "players/factions/lua/faction_notices_lua.h"
#include "presentation/ui/menus/md_fullscreen/md_fullscreen_lua.h"
#include "presentation/ui/menus/md_media/md_media_lua.h"
#include "presentation/ui/menus/lua/md_presentation_lua.h"
#include "players/missions/lua/mission_waypoint_lua.h"
#include "players/missions/lua/offer_discovery_lua.h"
#include "players/missions/mission_owners/mission_owners_lua.h"
#include "presentation/ui/replay/lua/conversation_owner_lua.h"
#include "presentation/ui/replay/conversation_gone.h"
#include "presentation/ui/replay/lua/conversation_gone_lua.h"
#include "determinism/physics/lua/weapon_fire_lua.h"
#include "determinism/scripts/lua/engine_event_lua.h"
#include "determinism/float/lua/portable_math_lua.h"
#include "determinism/navigation/nav_local_hold/lua.h"
#include "determinism/navigation/lua/nav_search_lua.h"
#include "determinism/flight/spline_phase/lua.h"
#include "determinism/float/lua/exact_reciprocal_lua.h"
#include "determinism/float/lua/fp_env_lua.h"
#include "determinism/float/lua/decimal_lua.h"
#include "determinism/navigation/lua/highway_players_lua.h"
#include "determinism/flight/lua/dock_store_lua.h"
#include "players/slots/pilot_travel/pilot_travel_lua.h"
#include "determinism/navigation/lua/gate_sweep_lua.h"
#include "determinism/attention/lua/ship_bodies_lua.h"
#include "players/slots/lua/turret_assist_lua.h"
#include "determinism/random/lua/turret_boot_lua.h"
#include "players/slots/lua/pilot_bomb_lua.h"
#include "presentation/render/anim_clock/anim_clock_lua.h"
#include "presentation/ui/lua/hud_weapons_lua.h"
#include "players/slots/cover_slots/cover_slots_lua.h"
#include "determinism/scripts/lua/loadout_order_lua.h"
/* the status with Windows' own fields (FR26, determinism/float/fp_redirect_win.h) */
#define fr_status fr_status_win
#include "determinism/float/lua/fp_redirect_lua.h"
#undef fr_status
#include "determinism/creation/lua/macro_arena_lua.h"
#include "determinism/scripts/lua/pick_order_lua.h"
#include "determinism/scripts/lua/order_canon_lua.h"
#include "determinism/creation/lua/world_identity_lua.h"
#include "session/lua/userdata_lua.h"
#include "presentation/ui/replay/lua/ui_exports_lua.h"
#include "presentation/ui/replay/ui_lazy/ui_lazy_lua.h"
#include "determinism/random/lua/build_rng_lua.h"
#include "determinism/random/lua/engine_rng_lua.h"
#include "diagnostics/traces/physics_trace/physics_trace_lua.h"
#include "determinism/physics/shape_order/shape_order_lua.h"
#include "presentation/render/character_play/character_play_lua.h"
#include "presentation/render/lua/anim_load_lua.h"
#include "determinism/random/lua/present_rng_lua.h"
#include "determinism/navigation/nav_octree/nav_octree_lua.h"
#include "determinism/navigation/nav_mesh/nav_mesh_lua.h"
#include "determinism/attention/lua/quiet_cells_lua.h"
#include "determinism/attention/field_scan/field_scan_lua.h"
#include "determinism/attention/lua/region_camera_kept_lua.h"
#include "determinism/attention/lua/traffic_keep_lua.h"
#include "determinism/scripts/radar/lua/gravidar_deadlines_lua.h"
#include "determinism/scripts/radar/lua/gravidar_digest_lua.h"
#include "diagnostics/census/sample_profile/sample_profile_lua.h"
#include "determinism/physics/mass_traffic/mass_traffic_lua.h"
#include "diagnostics/census/lua/border_census_lua.h"
#include "determinism/navigation/lua/travel_snapshot_lua.h"
#include "determinism/navigation/path_parallel/path_parallel_lua.h"
#include "determinism/navigation/path_parallel/dock_lua.h"
#include "determinism/navigation/lua/path_pass_lua.h"
#include "determinism/navigation/lua/path_stamp_lua.h"
#include "determinism/scripts/radar/lua/gravidar_turn_lua.h"
#include "determinism/scripts/radar/gravidar_players/gravidar_players_lua.h"
#include "determinism/navigation/lua/travel_determinism_lua.h"
#include "determinism/random/lua/event_rng_lua.h"
#include "determinism/scripts/lua/event_order_lua.h"
#include "determinism/scripts/md/script_rng/script_rng_lua.h"
#include "determinism/scripts/md/lua/script_rng_md_lua.h"
#include "session/lua/boot_hold_lua.h"
#include "determinism/scripts/md/lua/md_resume_rng_lua.h"
#include "determinism/scripts/lua/find_order_lua.h"
#include "determinism/random/lua/region_rng_lua.h"
#include "determinism/random/lua/spawn_rng_lua.h"
#include "determinism/scripts/lua/ai_wait_rng_lua.h"
#include "session/lua/snapshot_fixture_lua.h"
/* s.inputs[slot]: the admitted input of the current tick in slot order, the same on every client. */
#include "core/gate_lua_inputs.h"
#include "core/gate/poll.h"
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (methods_answer) */
/* gate.stop: finish(1); 1 when X4's code came back. */
static int lua_stop(lua_State *L) {
    p_lua_pushnumber(L, x4gate_stop());
    return 1;
}
#endif

/* ---- Reads of X4 memory ---- */

#include "core/gate/reads.h"

/* ---- gate.actor: one sampled ship's state (diagnostic) ---- */

#include "core/gate/actor.h"
#include "determinism/flight/lua/spline_lua.h"
#include "determinism/scripts/lua/ai_lua.h"
#include "determinism/navigation/lua/agent_lua.h"
#include "determinism/physics/lua/weapon_lua.h"
#include "diagnostics/traces/lua/params_trace_lua.h"
#include "determinism/navigation/lua/nav_lua.h"
#include "diagnostics/traces/lua/velocity_lua.h"
#include "determinism/physics/body_look.h"
#include "determinism/physics/body_parts.h"
#include "determinism/physics/lua/body_lua.h"
#include "determinism/physics/lua/body_mass_lua.h"
#include "determinism/physics/lua/shape_lua.h"
#include "determinism/physics/lua/bullet_lua.h"
#include "determinism/random/lua/death_lua.h"

/* ---- Lua methods: play mode, unowned sites, the observer's losses ---- */

#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (methods_answer) */
/* gate.play_mode(): native_gate_play_mode, before the boot. */
static int lua_play_mode(lua_State *L) {
    gate_play_mode = 1;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.unowned(): the first gate_sites_owned term that failed at a stop with reason 3, else nil. */
static int lua_unowned(lua_State *L) {
    if (gate_unowned_detail) {
        p_lua_pushlstring(L, gate_unowned_detail, strlen(gate_unowned_detail));
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#endif
#include "determinism/scripts/lua/interrupt_faults_lua.h"
#include "determinism/random/lua/economy_load_lua.h"
#include "determinism/random/lua/load_steer_lua.h"
#include "determinism/random/lua/load_keys_lua.h"
#include "determinism/random/lua/slot_walk_lua.h"
#include "determinism/random/lua/frame_word_lua.h"
#include "determinism/flight/lua/flight_lua.h"
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (methods_answer) */
/* What the row tables lost, from any module: never a reason to stop, always worth seeing. */
static int lua_observer_status(lua_State *L) {
    char out[384];
    int n = snprintf(
            out, sizeof(out),
            "play_mode=%d interrupt=%llu step=%llu nested=%llu npc=%llu radar=%llu radar_unreadable=%llu bullet=%llu death=%llu shape=%llu contacts_truncated=%llu",
            gate_play_mode, (unsigned long long)interrupt_dropped, (unsigned long long)interrupt_step_dropped,
            (unsigned long long)nested_action_dropped, (unsigned long long)npc_action_dropped,
            (unsigned long long)radar_dropped, (unsigned long long)radar_unreadable,
            (unsigned long long)bullet_dropped, (unsigned long long)death_dropped,
            (unsigned long long)shape_lifetime_dropped, (unsigned long long)gravidar_contacts_truncated);
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#endif
#include "determinism/scripts/lua/interrupt_lua.h"
#include "players/input/pilot_inputs/pilot_inputs_lua.h"
#include "diagnostics/lua/motion_digest_lua.h"
#include "players/slots/pilot_slots/pilot_slots_lua.h"
#include "players/slots/lua/pilot_room_attention_lua.h"
#include "players/slots/pilot_join/pilot_join_lua.h"
#include "players/input/pilot_native/pilot_native_lua.h"
#include "players/input/pilot_stock/c_kept_lua.h"
#include "players/slots/pilot_present/pilot_present_lua.h"
#include "presentation/ui/lua/ship_open_lua.h"
#include "players/slots/pilot_death/pilot_death_lua.h"
#include "players/on_foot/pilot_foot/pilot_foot_lua.h"
#include "players/on_foot/pilot_foot_body/pilot_foot_body_lua.h"
#include "players/on_foot/pilot_foot_slots/pilot_foot_slots_lua.h"
#include "players/slots/lua/pilot_helm_lua.h"
#include "players/slots/pilot_teleport/pilot_teleport_lua.h"
#include "players/on_foot/lua/pilot_foot_transport_lua.h"
#include "players/slots/lua/pilot_start_lua.h"
#include "players/slots/lua/pilot_seat_home_lua.h" /* gate.pilot_seat_home: the second /unstuck */
#include "players/input/lua/pilot_early_lua.h"
#include "players/input/lua/pilot_fresh_lua.h"
#include "players/input/lua/input_times_lua.h"
#include "determinism/attention/lua/cutscene_ready_lua.h"
#include "diagnostics/lua/crash_note_lua.h"
#include "players/camera/lua/pilot_hud_zone_lua.h" /* gate.pilot_present_hud_zone */
#include "players/slots/lua/pilot_transit_lua.h" /* gate.pilot_present_transit (players/slots/pilot_transit.h) */
#include "presentation/ui/replay/ui_replay/ui_replay_kept_lua.h"
#include "presentation/ui/replay/ui_guard/ui_guard_lua.h"
#include "presentation/ui/menus/ui_build/ui_build_lua.h"
#include "presentation/ui/menus/ui_build/c_kept_long.h"
#include "presentation/ui/menus/lua/ui_bulk_lua.h" /* gate.ui_bulk*: a selection's order as one batch */
#include "players/missions/ui_missions/ui_missions_lua.h"
#include "presentation/ui/menus/ui_trade/ui_trade_lua.h"
#include "players/factions/ui_faction/ui_faction_lua.h"
#include "players/inventory/lua/ui_inventory_lua.h"
#include "presentation/ui/menus/player_settings/player_settings_lua.h" /* native_gate_player_settings_per_slot */
#include "players/input/pilot_predict/pilot_predict_lua.h"
#include "presentation/ui/own_predict_hud.h"
#include "presentation/render/own_throttle.h" /* the own ship's throttle, boost and travel drive at once */
#include "diagnostics/census/render_stats.h" /* gate.render_stats: X4's render and effect counters */
#include "diagnostics/census/sound_census.h" /* gate.sound_census: X4's playing voices and their gains */
#include "players/player_colours.h" /* every other player in its own colour: HUD brackets, radar, map */
#include "presentation/ui/mode_tint.h" /* a player 2..N's own mode tint on its own screen (gate.mode_tint) */
#include "presentation/ui/lua/mode_tint_lua.h"
#include "presentation/ui/hud_events.h" /* X4's HUD scripts set up again for a player 2..N */
#include "presentation/ui/lua/hud_events_lua.h"
#include "presentation/ui/hud_boxes.h" /* the HUD's boxes moved to every drawn frame's projections */
#include "players/input/pilot_aim.h" /* gun aim per player: each slot's manual aim on its leased guns */
#include "presentation/render/pilot_aim_present.h" /* this client's own guns drawn at its latest aim */
#include "presentation/render/own_predict/own_predict_lua.h"
#include "determinism/flight/own_solver/own_solver_lua.h"
#include "presentation/render/own_throttle/own_throttle_lua.h"
#include "players/slots/virtual_players/virtual_players_lua.h"
#include "determinism/physics/hit_native/hit_native_lua.h"
#include "session/join/lua/join_kept_lua.h" /* hot join (session/join/join.h) */
#include "determinism/scripts/npc/lua/speak_order_lua.h"
#include "session/own_snap/own_snap.h" /* a sector's state from its owner's PC (X4MP_SECTOR_OWNER) */
#include "session/lua/periodic_save_lua.h"
#include "players/factions/lua/research_owner_lua.h"
#include "session/join/lua/join_passes_lua.h"
#include "session/join/lua/join_pctl_lua.h"
#include "determinism/physics/lua/shield_state_lua.h"
#include "session/world_hash/world_hash_lua.h"
#include "determinism/random/lua/ship_lua.h"
#include "determinism/random/lua/actor_all_lua.h"
#include "determinism/navigation/lua/tempzone_local_lua.h"
#include "determinism/creation/lua/guidance_local_lua.h"
#include "presentation/ui/menus/ui_construct/ui_construct_lua.h"
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (methods_answer) */
/* gate.view_slots(): the view cache's 'current' and 'published' slot indexes, as GetWorldTransform chooses
 * them (diagnostic, read-only). */
static int lua_view_slots(lua_State *L) {
    char out[64];
    uint32_t cur = 0, pub = 0;
    int n = 0;
    if (accept_ui() && read_local(X4P(0x38f4ee0u), &cur, 4) && read_local(X4P(0x38f4eb4u), &pub, 4)) {
        n = snprintf(out, sizeof(out), "cur=%u pub=%u", cur, pub);
    }
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#endif
#include "determinism/random/lua/death_all_lua.h"
#include "determinism/creation/runtime_ids/runtime_ids_lua.h"
#include "determinism/creation/runtime_ids/recycle_lua.h"
#include "determinism/creation/id_maps/id_maps_lua.h"
#include "determinism/creation/world_created/world_created_lua.h"
#include "determinism/scripts/lua/interrupt_step_lua.h"
#include "determinism/scripts/npc/lua/nested_action_lua.h"
#include "determinism/scripts/npc/lua/npc_action_lua.h"
#include "determinism/scripts/npc/lua/npc_trigger_lua.h"
#include "determinism/scripts/npc/lua/npc_provenance_lua.h"
#include "determinism/scripts/npc/lua/npc_pilot_lua.h"
#include "determinism/scripts/npc/lua/npc_rng_lua.h"
#include "determinism/scripts/npc/lua/npc_enqueue_lua.h"
#include "determinism/scripts/npc/lua/npc_finish_lua.h"
#include "determinism/scripts/npc/lua/npc_ready_lua.h"
#include "determinism/scripts/npc/lua/npc_deadline_lua.h"
#include "determinism/scripts/npc/lua/npc_speak_lua.h" /* last: the switch's shell checks see all five */
#include "determinism/scripts/radar/gravidar/gravidar_lua.h"
#include "determinism/scripts/radar/lua/radar_lua.h"
#include "determinism/attention/lua/attention_lua.h"
#include "core/net/lua/portable_windows_lua.h"
/* A stopped copy may re-arm the graphics guard only after the menu restore succeeds. */
static int imr_unhook_session(int used_now, int active_now, int menu) {
    const int left = imr_unhook(used_now, active_now, menu);
    if (left >= 0) {
        crash_note_disarm();
        sl_setup_after_unhook();
        quit_shapes_stand();
    }
    return left;
}

#ifndef X4MP_RUST_GATE
/* Pass 2 to opt in to eviction before setting the next registry; 4 (6 with eviction): a foreign universe. */
static int lua_runtime_ids_again(lua_State *L) {
    const int ok = !rid_mode || rid_again_on;
    if (ok) {
        const double n = p_lua_tonumber(L, 1);
        rid_again_on = 1;
        rid_again_evict = n == 2 || n == 6;
        rid_again_foreign = n == 4 || n == 6;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* Report whether this copy is unused, finished or playing. */
static int lua_spent(lua_State *L) {
    p_lua_pushnumber(L, used ? stats.active ? 2 : 1 : 0);
    return 1;
}

/* Snapshot before patching. Only a finished session at the start menu may restore the image. */
static int lua_image_take(lua_State *L) {
    p_lua_pushnumber(L, imr_take((unsigned char *)GetModuleHandleW(NULL)));
    return 1;
}
static int lua_unhook(lua_State *L) {
    p_lua_pushnumber(L, imr_unhook_session(used != 0, stats.active != 0,
                                           used && !stats.active ? imr_at_start_menu() : 0));
    return 1;
}
static int lua_image_status(lua_State *L) {
    char s[1400];
    const int n = imr_status(s, sizeof(s));
    p_lua_pushlstring(L, s, (size_t)n);
    return 1;
}

/* Include the copy state and boot phase when the probe searches for the next session. */
static int lua_again_state(lua_State *L) {
    char s[160];
    const int n = snprintf(s, sizeof(s), "used=%d active=%d reason=%u issued=%llu boot=%d/%d", used,
                           (int)stats.active, (unsigned)stats.reason, (unsigned long long)stats.issued,
                           boot_mode, boot_phase);
    p_lua_pushlstring(L, s, n > 0 ? (size_t)n : 0u);
    return 1;
}

/* Before this copy's start its image base is not set yet (verify()): the running X4's, for this call only.
 * Argument 1 (native_gate_gravidar_again_zero): 1 also zeroes the radar thread's clock kept from the finished
 * session (gravidar_again_zero) and clamps it until the first gated frame. */
static int lua_again_clock_reset(lua_State *L) {
    unsigned char *const was = image;
    const int zero = p_lua_tonumber(L, 1) == 1;
    if (!image) {
        image = (unsigned char *)GetModuleHandleW(NULL);
    }
    const double r = GetCurrentThreadId() == ui_thread || !used ? sclock_again_reset(used) : -1;
    if (r >= 0) {
        gravidar_again_reused = 1;
        gravidar_again_zero(zero);
    }
    image = was;
    p_lua_pushnumber(L, r);
    return 1;
}
/* After world teardown the previous copy may release its own player references. */
static int lua_players_drop(lua_State *L) {
    p_lua_pushnumber(L, used && !stats.active && imr_at_start_menu() == 1 ? pslot_drop_players() : -2);
    return 1;
}

#endif

#include "core/gate/give_back.h" /* what X4 keeps for this copy, handed back with its buffers (both builds) */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (session_reuse) */
/* At the menu, release the buffers of a finished copy only after the image is clean and all workers
 * have stopped. Keep the DLL loaded. A repeated call reports the first release without touching the
 * buffers again. */
typedef struct {
    int done;
    unsigned char pad[4]; /* the paddings, named as in the Rust record (core/gate types.rs) */
    LONG64 bytes;
    unsigned buffers;
    unsigned char tail[4];
} gate_released; /* Rust: the shell's typedef (#[c_typedef], core/gate c_api.rs) */
static gate_released released_session;
/* Use the same C formatting for the allocator report and the thread count in either build. */
static int gate_release_refused(char *out, size_t capacity, const char *why, int alive) {
    if (alive > 0) {
        return snprintf(out, capacity, "release=refused why=threads:%d", alive);
    }
    return snprintf(out, capacity, "release=refused why=%s", why);
}
static int gate_release_report(char *out, size_t capacity, int repeated) {
    char kept[600], given[120];
    LONG64 held = 0;
    memc_sites_text(kept, sizeof(kept), 8, &held);
    give_back_text(given, sizeof(given));
    return snprintf(
            out, capacity,
            "release=%s freed_mb=%.1f buffers=%u threads=0 virtual_mb=%.1f sites_mb=%.1f lost=%u given=%s kept=%s",
            repeated ? "done" : "1", (double)released_session.bytes / 1048576.0, released_session.buffers,
            (double)memc_virtual_live / 1048576.0, (double)held / 1048576.0, memc_session.lost, given,
            kept[0] ? kept : "-");
}
static int gate_release(int used_now, int active_now, int menu, int image_clean, char *out, size_t capacity) {
    const char *why = NULL;
    int alive = 0;
    if (released_session.done) {
        why = "done";
    } else if (!used_now || active_now) {
        why = "active";
    } else if (menu != 1) {
        why = "menu";
    } else if (!image_clean) {
        why = "image";
    }
    if (!why) {
        swatch_stop(); /* the watch of this copy's session: the next copy arms its own */
        alive = memc_threads_alive();
        if (alive < 0) {
            why = "threads:unknown";
        } else if (alive) {
            why = "threads";
        }
    }
    if (why && strcmp(why, "done")) {
        return gate_release_refused(out, capacity, why, alive);
    }
    if (!why) {
        give_back_all(); /* reads shape_order's table: before the buffers */
        released_session.bytes = memc_session_free(&released_session.buffers);
        released_session.done = 1;
    }
    return gate_release_report(out, capacity, why != NULL);
}
static int lua_release(lua_State *L) {
    char s[900];
    const int n = gate_release(used != 0, stats.active != 0, used && !stats.active ? imr_at_start_menu() : 0,
                               imr.done && !imr.after.ranges, s, sizeof(s));
    p_lua_pushlstring(L, s, n <= 0 ? 0u : (size_t)n < sizeof(s) ? (size_t)n : sizeof(s) - 1u);
    return 1;
}
#endif

#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (methods_answer) */
/* gate.radar_warm(): native_gate_radar_warm, radar_walk/c_kept_warm.h; gate.radar_warm_status(). */
static int lua_radar_warm(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && rwarm_arm());
    return 1;
}
static int lua_radar_warm_status(lua_State *L) {
    char out[512];
    out[0] = 0;
    int n = srow_done("radar_warm_status", out, sizeof(out), rwarm_status(out, sizeof(out)));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#endif

/* Release fixes of the candidate (C in both builds). */
/* Keep the cutscene video lengths across a load when the session opts in. */
static int lua_cutscene_keep(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && ckeep_arm());
    return 1;
}
static int lua_cutscene_keep_status(lua_State *L) {
    char out[128];
    out[0] = 0;
    int n = srow_done("cutscene_keep_status", out, sizeof(out), ckeep_status(out, sizeof(out)));
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* Only the completed gate copy at the start menu may detach groups. */
static int lua_again_values(lua_State *L) {
    if (!(used && !stats.active && imr_at_start_menu() == 1)) {
        p_lua_pushnumber(L, -2);
        return 1;
    }
    char s[1200];
    const int n = agv_take(s, sizeof(s));
    p_lua_pushlstring(L, s, n <= 0 ? 0u : (size_t)n < sizeof(s) ? (size_t)n : sizeof(s) - 1u);
    return 1;
}

#include "core/lua/gate_lua.h" /* last: the gate's ported parts (shell checks see every part) */

/* ---- luaopen_x4lan_gate: X4's Lua functions and the method list ---- */

#include "core/gate/methods.h" /* GATE_METHOD_COUNT (METHOD is not defined here) */

#ifdef X4MP_RUST_GATE
int x4gate_luaopen_x4lan_gate(lua_State *L, LPVOID callbacks, size_t count);
int x4gate_dll_main(uint32_t reason, LPVOID reserved);
#endif
#include "core/virtual_desktop.h"

GATE_EXPORT int luaopen_x4lan_gate(lua_State *L) {
    gate_pin_module();
#ifndef X4MP_RUST_GATE
    HMODULE runtime = GetModuleHandleW(L"lua51_64.dll");
    if (!runtime) {
        return 0;
    }
    x4_select_running();
#define RESOLVE(name)                                  \
    p_##name = (void *)GetProcAddress(runtime, #name); \
    if (!p_##name)                                     \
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
    p_lua_rawseti = (void *)GetProcAddress(runtime, "lua_rawseti");
    p_lua_touserdata = (void *)GetProcAddress(runtime, "lua_touserdata");
    p_lua_createtable(L, 0, 4);
#define METHOD(name)                      \
    p_lua_pushcclosure(L, lua_##name, 0); \
    p_lua_setfield(L, -2, #name)
#else
    /* Only this unit sees every static lua_NAME. Rust pairs each callback with its name in list order. */
    lua_CFunction callbacks[GATE_METHOD_COUNT];
    size_t method_count = 0;
#define METHOD(name)                                                    \
    do {                                                                \
        if (method_count == sizeof(callbacks) / sizeof(callbacks[0])) { \
            return 0;                                                   \
        }                                                               \
        callbacks[method_count++] = lua_##name;                         \
    } while (0)
#endif
#include "core/gate/methods.h" /* the list (generated from the Rust probe's NAMES) */
#undef METHOD
#ifdef X4MP_RUST_GATE
    if (x4gate_luaopen_x4lan_gate(L, callbacks, method_count) != 1) {
        return 0;
    }
    /* Presentation-only Steam Rich Presence (gate/src/steam_presence.rs): fails silent without steam_api64.dll. */
    extern int x4gate_lua_steam_rich_presence(lua_State *L);
    extern int x4gate_lua_steam_rich_presence_clear(lua_State *L);
    p_lua_pushcclosure(L, x4gate_lua_steam_rich_presence, 0);
    p_lua_setfield(L, -2, "steam_rich_presence");
    p_lua_pushcclosure(L, x4gate_lua_steam_rich_presence_clear, 0);
    p_lua_setfield(L, -2, "steam_rich_presence_clear");
#endif
#ifdef X4_RUST_BRIDGE
    extern int x4gate_lua_split_attention_state(lua_State *L);
    p_lua_pushcclosure(L, x4gate_lua_split_attention_state, 0);
    p_lua_setfield(L, -2, "split_attention_state");
    /* The step driver is Rust's; the C and the Rust UI replay both make its calls (uirep_ui_move). */
    extern int x4step_lua_step_driver(lua_State * L);
    p_lua_pushcclosure(L, x4step_lua_step_driver, 0);
    p_lua_setfield(L, -2, "step_driver");
    /* The host's switches for an X4 that runs already (perf/stations.rs; the probe calls it first). */
    extern int x4station_lua_host_switch(lua_State * L);
    p_lua_pushcclosure(L, x4station_lua_host_switch, 0);
    p_lua_setfield(L, -2, "host_switch");
#endif
#ifdef _WIN32
    x4mp_virtual_desktop_maybe_start();
#endif
    return 1;
}

/* ---- The DLL's load and the process's exit ---- */

#ifdef X4_RUST_BRIDGE
extern void x4station_values(void); /* perf/stations.rs: a combined build's switches, for the keys nobody set */
#endif
/* The load: the stations' values, before anything reads a switch. The process's end (ExitProcess: reserved is set; not
 * a FreeLibrary): the crash note's EXIT_NOTE only. */
BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, LPVOID reserved) {
    (void)instance;
#ifdef X4_RUST_BRIDGE
    if (reason == DLL_PROCESS_ATTACH) {
        x4station_values();
    }
#endif
#ifndef X4MP_RUST_GATE
    if (reason == DLL_PROCESS_DETACH && reserved) {
        crash_note_process_exit();
    }
    return TRUE;
#else
    return x4gate_dll_main(reason, reserved);
#endif
}
#ifdef X4_RUST_BRIDGE
#include "x4/rust_bridge.h" /* what the Rust core calls (docs/NATIVE-RUST.md) */
#include "x4/rust_imports.h" /* what the Rust modules call, after every module (tools/dev/rust_shell.py) */
#endif
