"""Build a play overlay for people (x4ls play) from the owned snapshot and a gate DLL.

  python tools/build_play_overlay.py --snapshot SAVE --gate-dll DLL --out DIR [--players 2] [--mode coop] [--minutes 40]

1. Base overlay (tools/dev/build_native_gate_overlay.py --mode battle --session-clients): the snapshot boot and
   the session header; the session defaults (tools/dev/native_gate_defaults.lua) arm the whole people stack.
2. Players (tools/dev/native_gate_players.py overlay --source stock --defaults-only): the identity plan for
   --players slots in coop (one shared faction and wallet) or factions mode (a pool faction per player), every
   slot flown through X4's own controls, camera and HUD by its own client, the pilot window --minutes long.
3. tools/dev/check_gate_options.py: the probe's option logic accepts the result.

Then: python tools/x4ls.py play --overlay DIR --snapshot SAVE (docs/PLAYTEST.md).

The plans (--set native_gate_ui_replay_script=...): every canonical op (a fixture, K.CANONICAL) must be in every client's
plan at the same tick with the same arguments, or nothing is built (tools/dev/native_gate_ui_replay_plans.py).

Periodic saves default to 20 minutes. Use --save-every MINUTES to change the interval or 0 to disable them.
Every client saves the world at the same tick boundaries and plays on (native_gate_save_every,
session/periodic_save.h). x4ls play collects the files in RUN/saves so a desync can be reproduced from a recent save.
Mixed-platform sessions disable these saves because the save itself changes the world and only Windows clients would
save. A session with --open has them like any other (27 Dec): a late joiner makes the saves the session makes.

Story milestones (a session with --session): each completed mission chapter of a story the session runs
(tools/dev/native_gate_milestones.py) makes every client save the world at one tick, collected by x4ls play as
RUN/saves/milestones/<story>-M<n>-slot<k>.xml.gz; x4ls continue starts a session from one. By the periodic save's rule:
not with --mixed-platform (logged only). With --open too (since 10 Dec): a joiner's slot is an ordinary slot of every
save made after its handover.

Hot join (--open K[,K...]): slots K start absent and a player can join one of them while the session runs (x4ls play
--open K, x4ls join without --arm-at). The base gets the join stack (--world-identities, --join report|strict,
--join-absent K) and the players the join keys every joiner needs (native_gate_join_precise, _refresh_builds, _ids and
JOIN_DEFAULT_ON, as tools/dev/native_gate_join_overlays.py gives savers). The joiner's overlay is the same recipe with the
join save as --snapshot and the saver's package (--join-package, --join-package-sha); it is checked as
native_gate_join_overlays.py joiner checks one (the world table, every saved ID of the config, the fixture views, the
probe's Lua state). OUT/play-recipe.json records the recipe; x4ls join rebuilds the joiner's overlay from it.
"""
import argparse
import contextlib
import gzip
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
TICK_HZ = 30          # the defaults' native_gate_tick_hz
WINDOW_START = 40     # the people window's first tick (native_gate_players.py)
TICK_MAX = 8388607    # pilot window bound (players/input/pilot_inputs.h PILOT_TICK_MAX)
# X4's options and ship configuration menus pause through the Lua global Pause(); a save pauses too and ends the session on
# that client (x4ls --checkpoint-at). The Lua guard refuses these globals while the session runs (an info line on the first
# refusal); the menus then work unpaused. The pause test (native_gate_pause_test) shows what an unrefused Pause() does.
# SaveGame: held; with a session the probe turns a person's save into a save of the session by every client
# (native_gate_milestones). LoadGame: a load of one client is no part of a session (said once in game).
PLAY_LUA_BLOCK = ('Pause', 'Unpause', 'SaveGame', 'LoadGame')
# Every client waits for the slowest save. Space out those pauses in new Windows sessions without open slots.
SAVE_EVERY_MINUTES = 20   # autosavechoice.DEFAULT
# Play mode keeps the world hash in every digest (desyncs are still found) but writes no per-object world pages: a capture
# is about 120 MB of WORLD_OBJECT rows per client (smoke 8 Nov: 238 of 280 MB after 2 minutes). x4ls triage asks for
# pages of its window again (native_gate_world_pages_window).


_ORIG_SUBPROCESS_RUN = subprocess.run


def _inproc_target(script_path):
    """Return the in-process `main(argv)` callable for known overlay helper scripts, or None."""
    name = Path(script_path).name
    if str(DEV) not in sys.path:
        sys.path.insert(0, str(DEV))
    if name == 'build_native_gate_overlay.py':
        import build_native_gate_overlay
        return build_native_gate_overlay.main
    if name == 'native_gate_players.py':
        import native_gate_players
        return native_gate_players.main
    if name == 'check_gate_options.py':
        import check_gate_options
        return check_gate_options.main
    return None


def step(name, cmd):
    print(f'{name}: {" ".join(map(str, cmd))}', flush=True)
    # Run known dev helper scripts in-process when subprocess.run is unpatched to avoid spawning 3 child Pythons.
    target = _inproc_target(cmd[0]) if (cmd and subprocess.run is _ORIG_SUBPROCESS_RUN) else None
    if target is not None:
        buf_out, buf_err = io.StringIO(), io.StringIO()
        code = 0
        old_cwd = os.getcwd()
        try:
            os.chdir(ROOT)
            with contextlib.redirect_stdout(buf_out), contextlib.redirect_stderr(buf_err):
                rc = target([str(a) for a in cmd[1:]])
                code = int(rc) if isinstance(rc, int) else 0
        except SystemExit as exc:
            if exc.code is None:
                code = 0
            elif isinstance(exc.code, int):
                code = exc.code
            else:
                buf_err.write(str(exc.code) + '\n')
                code = 1
        finally:
            os.chdir(old_cwd)
        if code:
            sys.stdout.write(buf_out.getvalue()[-4000:])
            sys.stderr.write(buf_err.getvalue()[-4000:])
            raise SystemExit(f'{name} failed ({code})')
        return buf_out.getvalue()
    result = subprocess.run([sys.executable, *map(str, cmd)], cwd=ROOT, capture_output=True, text=True, errors='replace')
    if result.returncode:
        sys.stdout.write(result.stdout[-4000:])
        sys.stderr.write(result.stderr[-4000:])
        raise SystemExit(f'{name} failed ({result.returncode})')
    return result.stdout


RECIPE, RECIPE_KIND, RECIPE_VERSION = 'play-recipe.json', 'x4ls-play-recipe', 1
DIGEST_PARTS_SET = 'native_gate_digest_parts={1,90}'   # every play overlay's first 90 ticks name their digest parts
# A session with Windows and Linux PCs (--mixed-platform, on every PC's overlay or bundle): Option B's strict float
# recomputes, so both platforms write the flight parameters, the solver's and the drones' words in one order
# (W36g against lx38a, 8 Nov: Windows with these = Linux with these at tick 14; without them Windows keeps MSVC's
# native bits and a mixed session parts at the first steering update). Not in the defaults until the people stack
# runs on the Linux gate: a Windows-only session does not need them.
# Linux-only, logged no-ops on Windows (x4mods-e7, 9 Nov; lx54a/lx55a equal to W36g ticks 1..30 with them): the skeleton
# joints' wrapped target in MSVC's order (ik_wrap: the tick-15 gun gimbal targets, then the tick-28 bullet hits), a ship's
# second body with Windows' creation-time mass properties (body1_mass), and the joints' sub-step in MSVC's order (ik_step:
# not reached by the battle fixture's fighters, Windows' own arithmetic where turrets reach it).
# Windows' defaults the Linux gate takes only when named (x4mods-14, 9 Nov; lx59a equal to W36p/W36o in every flight parameter
# word, ticks 36..99): the navigation upkeep's draws keyed by actor (nav_rng, NAV_UPDT) and its first refresh (nav_initial_refresh);
# without them the Linux fixture rebuilds a ship's flight parameters at other ticks and its speed limit parts at tick 99.
# Likewise the attention path (attention_rng, attention_initial_refresh: actor_seed('ATTENTIO')) and the shape refresh
# (shape_rng, shape_initial_refresh, shape_refresh 'view': due times aligned at the first call, keyed intervals), 5c3338b8:
# lx63a's shape due times equal W36p/W36n's (0 of 1,728 apart; lx60a without them: all apart, the first refreshes on
# other ticks near 150). And the fixture's radar units (radar_rng, radar_initial_refresh: each unit's three times
# re-based at prepare, actor_seed('RADARUNI'); 3137c09e, lx64a: every fixture's avoidance time equal to W36q's).
# These nine are Windows defaults already, so a Windows overlay leaves them out (it writes what differs from the
# defaults); they are listed for the Linux side, whose bundle takes them as linux_gate_live.py flags (--nav-rng
# --nav-initial-refresh --attention-rng --attention-initial-refresh --shape-rng --shape-initial-refresh --shape-refresh
# view --gravidar --radar-rng --radar-initial-refresh).
MIXED_PLATFORM_SETS = ("native_gate_fp_redirect='redirect'", 'native_gate_fp_redirect_ticks=3',
                       "native_gate_fp_redirect_solver='redirect'", "native_gate_fp_redirect_drones='redirect'",
                       'native_gate_ik_wrap=true', "native_gate_body1_mass='fallback'", 'native_gate_ik_step=true',
                       'native_gate_nav_rng=true', 'native_gate_nav_initial_refresh=true',
                       'native_gate_attention_rng=true', 'native_gate_attention_initial_refresh=true',
                       'native_gate_shape_rng=true', 'native_gate_shape_initial_refresh=true',
                       'native_gate_radar_rng=true', 'native_gate_radar_initial_refresh=true',
                       'native_gate_steer_roll=true',   # Linux-only like ik_wrap (abee54ed: the roll alignment in MSVC's order)
                       'native_gate_avoid_angle=true',  # Linux-only (01133ea9: the avoidance's evasion angles by folded 1/pi, 2/pi)
                       'native_gate_pursuit_speed=true',  # Linux-only (c1c0a23e: the pursuit's speed factor in MSVC's folded form)
                       'native_gate_weave_phase=true',    # Linux-only (91aec2c2: the weaving behaviours' phase, MSVC's folded pi/n)
                       'native_gate_worker_layout=30',    # a Windows default already; the Linux bundle takes it too (linux/gate_worker_layout.h)
                       'native_gate_island_order=true',   # a Windows default already: without the Linux twin (linux/gate_island_order.h) every
                                                          # island of two or more contacts is solved in another order on Linux
                       'native_gate_contact_mass=true',   # Linux-only: contact effective masses in MSVC's sum order (W36s against lx74a, tick 133)
                       'native_gate_path_budget=100',     # a Windows default already: without it the Linux bundle's pathing round robin ran by
                                                          # the clock, and every moving ship's motion parted by tick 30 (W37a against lx78a,
                                                          # 9,988 objects; W39c, Windows without it, equal to lx78a)
                       "native_gate_sound_rng='split'",   # a Windows default already: Linux sound starts drew from the scripts' words
                                                          # (linux/gate_sound_rng.h; W46 against lx85a, the fighters' scopes 9 / 11 draws)
                       "native_gate_death_rng='all'",     # a Windows default already: wreck drift keyed by ship (linux/gate_death_rng.h;
                                                          # W67 against lx94a, 22 Nov: a Kha'ak wreck drifted apart and 12 fighters
                                                          # aiming at it turned 1e-4 apart at tick 77)
                       "native_gate_path_transforms='sim'",  # a Windows default already: pathing jobs compose a wreck's pose at the
                                                          # pass time (linux/gate_path_transform_observe.h); without it Linux read
                                                          # the published view cache, a tick of the wreck's drift behind
                       'native_gate_contact_orient=true',  # a Windows default already: contact pairs in the portable order
                                                          # (linux/gate_contact_orient.h, the five sites of determinism/physics/contact_orient.h)
                       "native_gate_ui_lazy='key'",       # a Windows default already: the UI's lazy container updates skipped
                                                          # and the simulation's keyed (linux/gate_ui_lazy.h; W82 against lx113a,
                                                          # 22 Nov: a ShipMedium re-planned ten ticks later on Linux, apart at 525)
                       'native_gate_area_jobs=true',      # a Windows default already: the area, construction and probe jobs at the
                                                          # tick of their request (linux/gate_area_jobs.h; W98 against lx-1545s, 23 Nov:
                                                          # a salvage ship's resource area found on Windows only, debris 100 ticks apart)
                       "native_gate_bullet_cadence='every'")  # a Windows default already: every bullet hit-tested every frame
                                                          # (linux/gate_bullet_cadence.h; W88 against lx117a, 22 Nov: two fighters'
                                                          # targets 4 cm apart at 609, the camera-paced tests on Linux)
# The Windows/shared part of --mixed-platform: Windows defaults whose Linux ELF64 twin is not yet armed, off on both sides
# so that Windows/Proton clients and Native Linux hosts run the exact same simulation stack and produce an identical
# tick-0 DEFAULTS_STACK digest (Bucket 1 client-local/platform-equivalent keys stay ON on Windows and are excluded from
# DEFAULTS_STACK via D.CLIENT_LOCAL / D.PLATFORM_EQUIV in tools/dev/native_gate_defaults.lua).
MIXED_PLATFORM_WINDOWS_SETS = (
    # ---- Bucket 3: Digest / Census / Scheduler Alignment ----
    'native_gate_world_hash_spread=false',
    'native_gate_motion_digest=false',
    'native_gate_seta=false',
    'native_gate_gravidar_overlap=false',
    'native_gate_gravidar_players=false',
    'native_gate_gravidar_first=false',
    'native_gate_gravidar_turn=false',
    'native_gate_path_parallel=false',
    'native_gate_path_keyed=false',
    'native_gate_dock_path_group=false',
    'native_gate_area_jobs_defer=false',
    # ---- Bucket 3: Optional Gameplay / QoL ----
    'native_gate_hit_claims=false',
    'native_gate_cover_slots=false',
    'native_gate_pilot_bomb=false',
    'native_gate_pilot_travel=false',
    'native_gate_autopilot_handover=false',
    'native_gate_turret_assist=false',
    'native_gate_dock_store=false',
    'native_gate_engine_event=false',
    'native_gate_player_settings_per_slot=false',
    'native_gate_ui_plan_events=false',
    # ---- Bucket 3: On-Foot / Interior Walking Stack ----
    'native_gate_pilot_foot=false',
    'native_gate_pilot_foot_bodies=false',
    'native_gate_pilot_chair=false',
    'native_gate_pilot_helm=false',
    'native_gate_pilot_teleport=false',
    'native_gate_pfslot_seed=false',
    'native_gate_pfslot_settle=false',
    'native_gate_ui_compslot=false',
    'native_gate_fpc_seat=false',
    'native_gate_talk_look=false',
    # ---- Bucket 3: Multi-Player Missions / Offers / Own-Companies Stack ----
    'native_gate_missions_per_player=false',
    'native_gate_offer_discovery=false',
    'native_gate_offer_monitor=false',
    'native_gate_mission_waypoint=false',
    'native_gate_shared_listeners=false',
    'native_gate_shared_chains=false',
    'native_gate_shared_groups=false',
    'native_gate_mod_events=false',
    'native_gate_company_ai_frames=false',
    'native_gate_shared_kinds=false',
    'native_gate_conversation_ends=false',
    'native_gate_faction_discover=false',
    'native_gate_faction_notices=false',
    'native_gate_company_vision=false',
    # ---- Bucket 3: Map Refresh / Resync / Hot-Join Side Tables / Long-Session RID Recycle ----
    'native_gate_map_fresh=false',
    'native_gate_id_maps=false',
    'native_gate_join_forced_ref=false',
    'native_gate_join_anit=false',
    'native_gate_runtime_ids_recycle=false',
    # ---- Bucket 4 (Tier 4A, temporary until each ELF64 hook lands in src/native/engine/linux/) ----
    'native_gate_solver_init=false',
    'native_gate_load_steer=false',
    'native_gate_load_keys=false',
    'native_gate_view_cameras=false',
    'native_gate_region_camera=false',
    'native_gate_region_fields=false',
    'native_gate_mass_traffic_camera=false',
    'native_gate_effect_camera=false',
    'native_gate_highway_camera=false',
    'native_gate_highway_speed=false',
    'native_gate_highway_players=false',
    'native_gate_physics_scenes=false',
    'native_gate_camera_context=false',
    'native_gate_xs_camera=false',
    'native_gate_traffic_views=false',
    'native_gate_body_pose=false',
    'native_gate_body_pose_refs=false',
    'native_gate_map_specs=false',
    'native_gate_tempzone_local=false',
    'native_gate_tempzone_record=false',
    'native_gate_region_pass_start=false',
    'native_gate_timed_sweep=false',
    'native_gate_fpc_base=false',
    'native_gate_ctl_setpoint=false',
    'native_gate_guidance_local=false',
    'native_gate_runtime_ids_ui_elements=false',
    'native_gate_ui_holds=false',
    # ---- Bucket 4 (Tier 4B, temporary until each ELF64 hook lands in src/native/engine/linux/) ----
    'native_gate_nav_search=false',
    'native_gate_nav_player=false',
    'native_gate_nav_octree=false',
    'native_gate_anim_clock=false',
    'native_gate_anim_clock_present=false',
    'native_gate_anim_clock_rest=false',
    'native_gate_anim_load=false',
    'native_gate_anim_listeners=false',
    'native_gate_shape_order=false',
    'native_gate_character_play=false',
    'native_gate_slot_walk=false',
    'native_gate_macro_arena=false',
    'native_gate_pick_order=false',
    'native_gate_order_canon=false',
    'native_gate_speech_game_time=false',
    'native_gate_speak_timer=false',
    'native_gate_speech_clock=false',
    'native_gate_cutscene_ready=false',
    'native_gate_hazard_check=false',
    'native_gate_pilot_slots_player_attention=false',
    'native_gate_pilot_slots_room_attention=false',
)
# Native Linux (ELF64 libx4lan_gate_64.so) play overlay overrides: disables Windows-only client-local / platform-equivalent
# hooks (Bucket 1) plus any remaining unported simulation keys (shared with MIXED_PLATFORM_WINDOWS_SETS) while keeping the
# full ported Native Linux gameplay stack armed (world_identities, serial_pathing, radar_serial/gravidar, script_rng,
# render_rng_split, bullet_cadence, tick_dynamic, pilot_slots, pilot_stock, pilot_present, pilot_fire, pilot_aim,
# pilot_death, ui_guard, ui_replay, ui_bulk_orders, ui_build_long, ui_codes, ui_reload_hold, runtime_ids + local,
# lookahead, play_mode, fast_reads).
LINUX_NATIVE_SETS = (
    "native_gate_script_rng='key'",
    "native_gate_path_transforms='sim'",
    'native_gate_nested_actions=false',
    'native_gate_tempzone_local=false',
    'native_gate_crash_note=false',
    'native_gate_step_watch=false',
    'native_gate_world_record=false',
    'native_gate_map_fresh=false',
    'native_gate_world_hash_spread=false',
    'native_gate_render_radar=false',
    'native_gate_portable_math=false',        # provided by LD_PRELOAD=libx4mp_portable_math.so on Linux
    'native_gate_exact_reciprocal=false',     # provided by LD_PRELOAD=libx4mp_portable_math.so on Linux
    'native_gate_decimal=false',              # provided by LD_PRELOAD=libx4mp_portable_math.so on Linux
    'native_gate_fp_env=false',
    'native_gate_nav_search=false',
    'native_gate_path_det_fast=false',
    'native_gate_path_parallel=false',
    'native_gate_path_lean=false',
    'native_gate_path_stamp=false',
    'native_gate_path_pass=false',
    'native_gate_path_keyed=false',
    'native_gate_dock_path_group=false',
    'native_gate_gravidar_overlap=false',
    'native_gate_gravidar_first=false',
    'native_gate_gravidar_scanned=false',
    'native_gate_gravidar_turn=false',
    'native_gate_body_pose=false',
    'native_gate_body_pose_refs=false',
    'native_gate_player_settings_per_slot=false',
    'native_gate_nav_player=false',
    'native_gate_hazard_check=false',
    'native_gate_solver_init=false',
    'native_gate_tempzone_record=false',
    'native_gate_region_pass_start=false',
    'native_gate_view_cameras=false',
    'native_gate_region_camera=false',
    'native_gate_region_fields=false',
    'native_gate_mass_traffic_camera=false',
    'native_gate_effect_camera=false',
    'native_gate_highway_camera=false',
    'native_gate_highway_speed=false',
    'native_gate_highway_players=false',
    'native_gate_physics_scenes=false',
    'native_gate_camera_context=false',
    'native_gate_xs_camera=false',
    'native_gate_traffic_views=false',
    'native_gate_local_audio=false',
    'native_gate_field_scan=false',
    'native_gate_quiet_cells=false',
    'native_gate_engine_event=false',
    'native_gate_dock_store=false',
    'native_gate_anim_clock=false',
    'native_gate_anim_load=false',
    'native_gate_anim_listeners=false',
    'native_gate_macro_arena=false',
    'native_gate_pick_order=false',
    'native_gate_order_canon=false',
    'native_gate_speech_game_time=false',
    'native_gate_cutscene_ready=false',
    'native_gate_speak_timer=false',
    'native_gate_speech_clock=false',
    'native_gate_shape_order=false',
    'native_gate_character_play=false',
    'native_gate_scope_flags=false',
    'native_gate_physics_calls=false',
    'native_gate_damage_ring=false',
    'native_gate_desync_rings=false',
    'native_gate_script_draws=false',
    'native_gate_split_sides=false',
    'native_gate_traffic_signal=false',
    'native_gate_radar_walk=false',
    'native_gate_radar_warm=false',
    'native_gate_texture_find=false',
    'native_gate_cache_prefetch=false',
    'native_gate_holo_steponly=false',
    'native_gate_pose_local=false',
    'native_gate_cpu_home=false',
    'native_gate_full_speed=false',
    'native_gate_motion_digest=false',
    'native_gate_seta=false',
    'native_gate_cover_slots=false',
    'native_gate_load_steer=false',
    'native_gate_load_keys=false',
    'native_gate_area_jobs_defer=false',
    'native_gate_faction_discover=false',
    'native_gate_faction_notices=false',
    'native_gate_company_vision=false',
    'native_gate_offer_discovery=false',
    'native_gate_offer_monitor=false',
    'native_gate_mission_waypoint=false',
    'native_gate_shared_chains=false',
    'native_gate_shared_groups=false',
    'native_gate_mod_events=false',
    'native_gate_company_ai_frames=false',
    'native_gate_shared_kinds=false',
    'native_gate_conversation_ends=false',
    'native_gate_nav_octree=false',
    'native_gate_slot_walk=false',
    'native_gate_pilot_slots_player_attention=false',
    'native_gate_pilot_slots_room_attention=false',
    'native_gate_map_specs=false',
    'native_gate_fpc_base=false',
    'native_gate_fpc_seat=false',
    'native_gate_talk_look=false',
    'native_gate_timed_sweep=false',
    'native_gate_ctl_setpoint=false',
    'native_gate_head_own=false',
    'native_gate_pilot_present_walk_camera=false',
    'native_gate_pilot_present_seat_camera=false',
    'native_gate_pilot_present_hud_zone=false',
    'native_gate_pilot_present_transit=false',
    'native_gate_guidance_local=false',
    'native_gate_pilot_foot=false',
    'native_gate_pilot_foot_bodies=false',
    'native_gate_pilot_aim_present=false',
    'native_gate_pilot_bomb=false',
    'native_gate_missions_per_player=false',
    'native_gate_ui_compslot=false',
    'native_gate_ui_holds=false',
    'native_gate_ui_plan_events=false',
    'native_gate_shared_listeners=false',
    'native_gate_hit_claims=false',
    'native_gate_pilot_travel=false',
    'native_gate_autopilot_handover=false',
    'native_gate_hud_weapons=false',
    'native_gate_turret_assist=false',
    'native_gate_pilot_chair=false',
    'native_gate_pilot_helm=false',
    'native_gate_pilot_teleport=false',
    'native_gate_pfslot_seed=false',
    'native_gate_pfslot_settle=false',
    'native_gate_own_predict=false',
    'native_gate_own_predict_hud=false',
    'native_gate_own_throttle=false',
    'native_gate_join_forced_ref=false',
    'native_gate_join_anit=false',
    'native_gate_runtime_ids_recycle=false',
    'native_gate_runtime_ids_ui_elements=false',
    'native_gate_id_maps=false',
)
NL = chr(10)


def save_dlcs(snapshot):
    """{DLC id: version} the save was made with (lockstep.launcher.game.save_dlcs), None when it names none or is no X4 save
    (an early hot joiner's stand-in file)."""
    if str(ROOT / 'src') not in sys.path:
        sys.path.insert(0, str(ROOT / 'src'))
    from lockstep.launcher import game
    return game.save_dlcs(snapshot)


def game_mods():
    """The game's mod list (lockstep.launcher.mods: the mods the launcher that runs this hosts or joins, X4LS_GAME_MODS),
    [] without: a recipe of a game without mods has no 'mods' key, as before."""
    if str(ROOT / 'src') not in sys.path:
        sys.path.insert(0, str(ROOT / 'src'))
    from lockstep.launcher import mods
    return mods.active_record()


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


def open_slots(text, players):
    """--open K[,K...]: sorted slots 2..players, leaving slot 1 and at least one more to play from the start."""
    parts = [v.strip() for v in text.split(',') if v.strip()]
    if not all(v.isdigit() for v in parts):
        raise SystemExit('--open takes slot numbers K[,K...]')
    opened = sorted({int(v) for v in parts})
    if opened and (min(opened) < 2 or max(opened) > players or len(opened) > players - 1):
        raise SystemExit(f'--open: slots 2..{players} (slot 1 plays from the start)')
    return opened


def rejoin_slots(text, players, opened=()):
    """--rejoin K[,K...]: sorted slots 2..players played from the start that may drop and be joined again (none of the
    open ones; a slot is a slot, hotjoin-1)."""
    parts = [v.strip() for v in text.split(',') if v.strip()]
    if not all(v.isdigit() for v in parts):
        raise SystemExit('--rejoin takes slot numbers K[,K...]')
    again = sorted({int(v) for v in parts})
    if again and (min(again) < 2 or max(again) > players or set(again) & set(opened)):
        raise SystemExit(f'--rejoin: slots 2..{players}, none of --open (slot 1 plays from the start)')
    return again


def read_recipe(overlay):
    """The recipe a play overlay was built with (OUT/play-recipe.json), checked field by field; None for an older overlay."""
    path = Path(overlay) / RECIPE
    if not path.is_file():
        return None
    data = json.loads(path.read_text(encoding='utf-8'))
    ok = (isinstance(data, dict) and data.get('kind') == RECIPE_KIND and data.get('version') == RECIPE_VERSION and
          type(data.get('players')) is int and 2 <= data['players'] <= 8 and data.get('mode') in ('coop', 'factions') and
          isinstance(data.get('minutes'), (int, float)) and isinstance(data.get('set'), list) and
          all(isinstance(s, str) for s in data['set']) and isinstance(data.get('open'), list) and
          all(type(k) is int and 2 <= k <= data['players'] for k in data['open']) and data.get('join_mode') in ('report', 'strict')
          and isinstance(data.get('lua_block'), str) and isinstance(data.get('full_logs'), bool) and
          isinstance(data.get('gate_dll_sha'), str) and data.get('seta', 'all') in SETA_RULES and
          (data.get('relations') is None or (data['mode'] == 'factions' and data['relations'] in RELATION_RULES)) and
          (data.get('companies') is None or (data['mode'] == 'factions' and
                                             companies_rule(data['companies'], data['players']) == data['companies'])))
    if not ok:
        raise SystemExit(f'{path}: not a play recipe')
    return data


def save_every_ticks(minutes, mixed_platform):
    """--save-every as native_gate_save_every ticks (0: no periodic saves). minutes None: the default for this session,
    with open slots too. They had none from 16 Nov (never run with a join) to 27 Dec: a joiner that did not know of the
    session's saves parted at the first one behind its join; since 24 Dec its package carries the interval, a retry and
    the saves made, and a save due at the join's own save is made 32 steps behind it on every PC (native_gate_probe.lua
    ticklog.periodic_save, join_due)."""
    if minutes is None:
        minutes = 0 if mixed_platform else SAVE_EVERY_MINUTES
    if minutes < 0:
        raise SystemExit('--save-every: minutes, 0 for none')
    if minutes and mixed_platform:
        raise SystemExit('--save-every with --mixed-platform: the Linux gate has no periodic save, only the Windows clients would save')
    ticks = round(minutes * 60 * TICK_HZ)
    if minutes and ticks < 300:
        raise SystemExit('--save-every: at least 10 seconds (300 ticks)')
    return ticks


SETA_RULES = ('all', 'majority', 'host', 'off')   # --seta: who has to vote (session/seta.h, docs/SETA.md)


def seta_rule(rule, mixed_platform, sets):
    """--seta as the session's rule: the host's choice, 'all' by default ('off' in a session with Linux PCs, whose gate has
    no SETA). A --set of native_gate_seta beside --seta is refused (one source for the rule)."""
    if any(item.replace(' ', '').startswith('native_gate_seta=') for item in sets):
        if rule is not None:
            raise SystemExit('--seta and --set native_gate_seta=...: give the rule once')
        return None
    if rule is None:
        return 'off' if mixed_platform else 'all'
    if rule not in SETA_RULES:
        raise SystemExit(f"--seta: one of {', '.join(SETA_RULES)}")
    if mixed_platform and rule != 'off':
        raise SystemExit('--seta with --mixed-platform: the Linux gate has no SETA (off only)')
    return rule


RELATION_RULES = ('allied', 'neutral', 'hostile')   # --relations: between the players' companies (factions mode)
RELATIONS_DEFAULT = 'allied'   # split companies D1 (15 Dec): the companies are friendly to each other unless the host chose
RELATIONS_OLD = 'neutral'      # what a factions recipe without the field was built with (before 15 Dec): kept on rebuilds


def relations_rule(relations, mode):
    """--relations as the session's rule: in factions mode the host's choice, allied by default; coop has one company
    and takes none."""
    if mode != 'factions':
        if relations is not None:
            raise SystemExit('--relations: factions mode only (coop has one company)')
        return None
    if relations is None:
        return RELATIONS_DEFAULT
    if relations not in RELATION_RULES:
        raise SystemExit(f"--relations: one of {', '.join(RELATION_RULES)}")
    return relations


def companies_rule(text, players):
    """--companies K=J[,K=J...] (factions mode): slot K plays in the company of the earlier slot J (a group of players in
    one company); the canonical text (sorted by K), '' for every slot its own company."""
    joins = {}
    for item in filter(None, (text or '').split(',')):
        m = re.fullmatch(r'(\d+)=(\d+)', item)
        if not m or not 1 <= int(m[2]) < int(m[1]) <= players or int(m[1]) in joins:
            raise SystemExit(f'--companies: {item!r} is not K=J with 1 <= J < K <= {players}, each K once')
        joins[int(m[1])] = int(m[2])
    return ','.join(f'{k}={joins[k]}' for k in sorted(joins))


def recipe_relations(recipe):
    """The --relations arguments that rebuild a recipe's overlay: its own rule, an older factions recipe's neutral."""
    if recipe.get('mode') != 'factions':
        return []
    return ['--relations', recipe.get('relations') or RELATIONS_OLD]


def seta_set(rule):
    """The config line of a rule (None: none; 'all' is the default and needs none)."""
    if rule in (None, 'all'):
        return []
    return ['native_gate_seta=false' if rule == 'off' else f"native_gate_seta='{rule}'"]


def milestone_saves(mixed_platform, opened):
    """'on' when a session's clients save at its story milestones (tools/dev/native_gate_milestones.py), a person's Save
    game and the resync's save: every session but one with a Linux client (it would not save, and a save has effects on
    the world that made it). A session with open slots saves too (10 Dec: off there, its host's Resync had no save to
    restart from and was refused; periodic saves there since 27 Dec): a joiner loads a world saved after the saves before
    its join and makes every save after its handover, its slot an ordinary one of that save."""
    return 'off' if mixed_platform else 'on'


def joiner_command(recipe, snapshot, gate_dll, out, package, package_sha, session=None):
    """The build_play_overlay.py arguments of a joiner's overlay: the session's recipe with the join save and package
    (session: the recipe's session.json written on the joiner's PC, when the session has one). package None: an early
    joiner's overlay (--join-early; snapshot is a stand-in file)."""
    joined = ['--join-early'] if package is None else ['--join-package', str(package), '--join-package-sha', package_sha]
    cmd = ['--snapshot', str(snapshot), '--gate-dll', str(gate_dll), '--out', str(out), '--players', str(recipe['players']),
           '--mode', recipe['mode'], '--minutes', repr(recipe['minutes']), '--lua-block', recipe['lua_block'],
           '--open', ','.join(map(str, recipe['open'])), '--rejoin', ','.join(map(str, recipe.get('rejoin', []))),
           '--join-mode', recipe['join_mode'], *joined,
           '--save-every', repr(recipe.get('save_every', 0))]   # the session's own (an older recipe: none)
    if recipe['full_logs']:
        cmd.append('--full-logs')
    if recipe.get('mixed_platform'):
        cmd.append('--mixed-platform')
    if recipe.get('seta'):
        cmd += ['--seta', recipe['seta']]   # the session's SETA rule (an older recipe: its sets or the default)
    cmd += recipe_relations(recipe)   # the companies' relations (factions; an older recipe: neutral)
    if recipe.get('companies'):
        cmd += ['--companies', recipe['companies']]   # the groups of players in one company
    if session:
        cmd += ['--session', str(session)]
    for item in recipe['set']:
        cmd += ['--set', item]
    return cmd


_GAME_START_RE = re.compile(rb'<game\b[^>]*?\bstart="([^"]+)"')
_HEX16_RE = re.compile(r'[0-9a-f]{16}')


def _fast_save_start(snapshot):
    """Read <game start="..."/> from the first 8 KB of an X4 save (.xml.gz or .xml) in <1 ms, or None."""
    try:
        with gzip.open(snapshot, 'rb') as f:
            head = f.read(8192)
    except OSError:
        try:
            with open(snapshot, 'rb') as f:
                head = f.read(8192)
        except OSError:
            return None
    m = _GAME_START_RE.search(head)
    return m.group(1).decode('ascii', errors='replace') if m else None


def bind_session_save(base, snapshot, session_data, snapshot_sha=None, write_manifest=True, fallback_sha=None):
    """--session: the base overlay bound to the session save itself, its checksum, its fixture (the twelve ships the capture
    spawned) and the census watch list (native_gate_session_start.py rebase). The battle base binds snapshot 005's fixture by
    default, so a session from another start stopped at its first frame (ns1, 8 Nov: stop 74, SNAPSHOT_BOUNDARY bind_actor).
    A session without a fixture (fixture_form 'none', x4ls new-session since 24 Nov) names none: the gate binds none."""
    sys.path.insert(0, str(DEV))
    import native_gate_scenarios as scenarios
    import native_gate_session_start as session_start
    none = session_data.get('fixture_form') == 'none'
    ship = session_data.get('player_ship')
    fast_start = _fast_save_start(snapshot) if (none and isinstance(ship, str) and _HEX16_RE.fullmatch(ship)) else None
    if fast_start is not None:
        if fast_start != session_data.get('base_start'):
            raise SystemExit(f"--session: the save's start {fast_start} is not the session's {session_data.get('base_start')}")
        if session_data.get('fixture'):
            raise SystemExit("--session: a session without a fixture (fixture_form 'none') names fixture ships")
        eff_sha = snapshot_sha or fallback_sha or sha256(snapshot)
        watch = [] if (session_data.get('shipless') or session_start.is_late_hull(ship)) else [ship]
        lines = [
            f'X4LAN_CONFIG.native_gate_snapshot_sha = "{eff_sha}"',
            'X4LAN_CONFIG.native_gate_snapshot_fixture = false',
            'X4LAN_CONFIG.native_gate_snapshot_no_fixture = true',
            'X4LAN_CONFIG.native_gate_world_hash_watch = {' + ','.join(repr(s) for s in watch) + '}',
        ]
    else:
        lines, header = scenarios.snapshot_lines(snapshot, fixture=not none)
        if snapshot_sha:
            lines = [f'X4LAN_CONFIG.native_gate_snapshot_sha = "{snapshot_sha}"'
                     if line.startswith('X4LAN_CONFIG.native_gate_snapshot_sha ') else line for line in lines]
        if header['start'] != session_data.get('base_start'):
            raise SystemExit(f"--session: the save's start {header['start']} is not the session's {session_data.get('base_start')}")
        if none and session_data.get('fixture'):
            raise SystemExit("--session: a session without a fixture (fixture_form 'none') names fixture ships")
        fixture = re.findall(r"'([0-9a-f]{16})'", next(line for line in lines if '.native_gate_snapshot_fixture ' in line))
        if fixture != session_data.get('fixture'):
            raise SystemExit("--session: the save's fixture is not the registered one (session.json fixture)")
    config = base / 'ui/config.lua.append'
    keys = tuple(f'X4LAN_CONFIG.{key} ' for key in scenarios.SNAPSHOT_KEYS)
    kept = [line for line in config.read_text(encoding='utf-8').splitlines() if not line.startswith(keys)]
    config.write_text(NL.join(kept + lines) + NL, encoding='utf-8')
    if write_manifest:
        scenarios.write_manifest(base)


def bind_session_joiner(base, session_data, write_manifest=True):
    """--session with --join-package: the joiner's base keeps the join save's checksum, but its fixture and watch list are
    the session's own (session.json: the twelve ships of the session's capture and the session's player ship). The battle base
    names snapshot 005's fixture, which no session from another capture has (hjs1, 10 Nov: the joiner overlay was refused,
    native_gate_snapshot_fixture is no saved identity of the package). A session without a fixture (fixture_form 'none')
    names none."""
    sys.path.insert(0, str(DEV))
    import native_gate_scenarios as scenarios
    import native_gate_session_start as session_start
    fixture = session_data.get('fixture')
    ship = session_data.get('player_ship')
    hexid = re.compile(r'[0-9a-f]{16}')
    none = session_data.get('fixture_form') == 'none'
    if (not isinstance(fixture, list) or (not fixture) != none or not all(isinstance(s, str) and hexid.fullmatch(s) for s in fixture)
            or not isinstance(ship, str) or not hexid.fullmatch(ship)):
        raise SystemExit('--session: session.json names no fixture and player ship')
    watch = fixture + ([ship] if ship not in fixture and not session_data.get('shipless') and not session_start.is_late_hull(ship) else [])   # shipless / late_slot1: a placeholder
    lines = ['X4LAN_CONFIG.native_gate_snapshot_fixture = ' + ('{' + ','.join(repr(s) for s in fixture) + '}' if fixture else 'false'),
             'X4LAN_CONFIG.native_gate_world_hash_watch = {' + ','.join(repr(s) for s in watch) + '}']
    if not fixture:   # the defaults table makes the false above absent: this key tells the probe
        lines.append('X4LAN_CONFIG.native_gate_snapshot_no_fixture = true')
    config = base / 'ui/config.lua.append'
    keys = tuple(f'X4LAN_CONFIG.{key} ' for key in ('native_gate_snapshot_fixture', 'native_gate_snapshot_no_fixture',
                                                     'native_gate_world_hash_watch'))
    kept = [line for line in config.read_text(encoding='utf-8').splitlines() if not line.startswith(keys)]
    config.write_text(NL.join(kept + lines) + NL, encoding='utf-8')
    if write_manifest:
        scenarios.write_manifest(base)


def check_joiner(out, package, sha, save, players, join_mode):
    """A joiner's overlay as native_gate_join_overlays.py joiner checks it: the package against its announced hash and the save,
    the session's slots, the world table, every saved ID of the config, the fixture views and the probe's Lua state."""
    sys.path.insert(0, str(DEV))
    import native_gate_join as join
    import native_gate_join_overlays as join_overlays
    try:
        loaded = join.read_package(Path(package).read_bytes())
    except join.JoinError as error:
        raise SystemExit(f'join package refused: {error}') from None
    if loaded['sha'] != sha:
        raise SystemExit('join package refused: package_sha_announced')
    if sha256(save) != loaded['header']['save_sha']:
        raise SystemExit('join package refused: save_sha (the save is not the one the package names)')
    if loaded['sections']['gate']['clients'] != players:
        raise SystemExit(f"join package refused: the session has {loaded['sections']['gate']['clients']} slots, not {players}")
    if loaded['header']['flags'] & join.FLAG_DIAGNOSTIC and join_mode == 'strict':
        raise SystemExit('a diagnostic package refuses a strict joiner (--join-mode report)')
    text = (Path(out) / 'ui/config.lua.append').read_text(encoding='utf-8')
    try:
        world = join_overlays.check_world_table(loaded, join_mode)
        ids = join_overlays.check_saved_ids(text, loaded)
        views = join_overlays.check_fixture_views(text, loaded)
        providers = join_overlays.check_lua_state(text, loaded)
    except ValueError as error:
        Path(out).rename(Path(out).with_name(Path(out).name + '.refused'))
        raise SystemExit(f'joiner overlay refused: {error}') from None
    print(f'joiner: T={loaded["sections"]["gate"]["tick"]} saver={loaded["header"]["slot"]} world={world} '
          f'saved_ids={sum(ids.values())} fixture_views={views or "-"} lua_state={providers or "-"}')


def window_end(minutes):
    end = WINDOW_START + round(minutes * 60 * TICK_HZ)
    if not WINDOW_START < end <= TICK_MAX:
        raise SystemExit(f'--minutes gives a window end of {end}; the bound is {TICK_MAX} ticks')
    return end


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('--snapshot', type=Path, required=True, help='the owned snapshot 005 save (save_009.xml.gz)')
    p.add_argument('--snapshot-sha', help='canonical session snapshot SHA-256 (when repacked locally with another zlib)')
    p.add_argument('--gate-dll', type=Path, help='gate library: x4lan_gate_64.dll (Windows/Proton) or libx4lan_gate_64.so (native Linux)')
    p.add_argument('--gate-so', type=Path, help='native Linux ELF64 libx4lan_gate_64.so (standalone or staged alongside --gate-dll)')
    p.add_argument('--out', type=Path, required=True, help='new overlay directory (its base goes to OUT.base)')
    p.add_argument('--players', type=int, default=2, help='2..8')
    p.add_argument('--mode', choices=('coop', 'factions'), default='coop')
    p.add_argument('--ships', metavar='ID[,ID...]',
                   help="the slots' ships as saved IDs, slot 1 first (tools/dev/native_gate_players.py --ships: slot 1 keeps "
                        "the save's player ship; default: the player scout and the fixture's ships). Test sessions that "
                        'want players in other saved ships, e.g. bigger hulls; not with --open or --session')
    p.add_argument('--minutes', type=float, default=40, help='length of the pilot window (default 40)')
    p.add_argument('--coverage', type=int, metavar='TICKS', help='diagnostic: the listed functions that run in ticks 1..TICKS')
    p.add_argument('--coverage-list', type=Path, help='with --coverage: X4.exe image RVAs, one per line')
    p.add_argument('--coverage-from', type=int, metavar='TICK', help='with --coverage: mark at tick TICK instead of tick 1')
    p.add_argument('--full-logs', action='store_true', help='keep the per-object world pages (no play mode; ~120 MB per capture)')
    p.add_argument('--save-every', type=float, metavar='MINUTES',
                   help=f'every client saves the world every MINUTES and plays on; x4ls play collects the saves in RUN/saves '
                        f'(default {SAVE_EVERY_MINUTES}; 0: none; default none with --mixed-platform)')
    p.add_argument('--save-keep', type=int, default=3, metavar='N',
                   help='periodic saves a client keeps in its own profile (x4ls play moves its clients\' saves to RUN/saves)')
    p.add_argument('--lua-block', default=','.join(PLAY_LUA_BLOCK), metavar='NAMES',
                   help='Lua globals the Lua guard refuses during the session (default: %(default)s; empty: none)')
    p.add_argument('--set', action='append', default=[], metavar='native_gate_KEY=LUA_VALUE',
                   help='extra config key (repeatable), e.g. native_gate_own_predict=false')
    p.add_argument('--open', default='', metavar='K[,K...]',
                   help='hot join: these slots start absent; a player joins one while the session runs (x4ls play --open)')
    p.add_argument('--rejoin', default='', metavar='K[,K...]',
                   help="a slot is a slot (hotjoin-1, 11 Dec): these slots play from the start, may drop and be joined again "
                        "while the session runs (native_gate_join.rejoin; the relay's --rejoin; one nobody plays at the start "
                        "is dropped from tick 0: relay --gone-at-start); never 1, none of --open")
    p.add_argument('--join-mode', choices=('report', 'strict'), default='report',
                   help="with --open: the join's mode (report: what the live join tests run; strict refuses diagnostic packages)")
    p.add_argument('--join-package', type=Path, help="the joiner's overlay: the saver's j<T>.x4join (--snapshot is the join save)")
    p.add_argument('--join-package-sha', help='the package SHA-256 the relay announced (NGJOINSTATE)')
    p.add_argument('--join-early', action='store_true',
                   help="the joiner's overlay before its join files exist (x4ls join: X4 starts while the session saves): "
                        '--snapshot is a stand-in, the probe waits in the start menu for the staged save and package '
                        '(hotjoin.stage_early checks them against this overlay as --join-package does)')
    p.add_argument('--seta', choices=SETA_RULES,
                   help="SETA by vote, the host's rule: all players (default), a majority, the host alone (slot 1), or off "
                        '(default off with --mixed-platform); every client and joiner gets it from the recipe')
    p.add_argument('--relations', choices=RELATION_RULES,
                   help="factions mode: the relation between every two players' companies (default allied: friendly); "
                        'every client and joiner gets it from the recipe')
    p.add_argument('--companies', default='',
                   help="factions mode: K=J[,K=J...]: slot K plays in the company of the earlier slot J (a group of "
                        'players in one company; default every player its own); every client and joiner gets it from the recipe')
    p.add_argument('--mixed-platform', action='store_true',
                   help='a session with Windows and Linux PCs: the strict float recomputes of Option B on every client '
                        '(native_gate_fp_redirect, _solver, _drones); give it to every PC of the session')
    p.add_argument('--session', type=Path,
                   help='session.json (x4ls new-session; native_gate_session_start.py register): a session from any usable stock '
                        'start with per-player starts; --snapshot is its session save (a joiner: the join save)')
    args = p.parse_args(argv)
    if args.gate_dll is None and args.gate_so is None:
        p.error('one of --gate-dll or --gate-so is required')
    primary_gate = (args.gate_dll or args.gate_so).resolve()
    is_native_so = (args.gate_dll is None) or (primary_gate.suffix.lower() == '.so')
    extra_gate_so = args.gate_so.resolve() if (args.gate_dll is not None and args.gate_so is not None) else None
    if extra_gate_so is None and not is_native_so and os.environ.get('X4ONLINE_PLATFORM', '').strip().lower() == 'linux-native':
        env_so = os.environ.get('X4ONLINE_NATIVE_GATE_SO', '').strip()
        if env_so and Path(env_so).is_file():
            extra_gate_so = Path(env_so).resolve()
    session_data = None
    snap_sha = args.snapshot_sha or sha256(args.snapshot)
    if args.session:
        session_data = json.loads(args.session.read_text(encoding='utf-8'))
        if session_data.get('players') != args.players or session_data.get('mode') != args.mode:
            raise SystemExit(f"--session: {session_data.get('players')} players in {session_data.get('mode')} mode, not "
                             f'{args.players} in {args.mode}')
        if not args.join_package and not args.join_early and snap_sha != session_data.get('snapshot', {}).get('sha256'):
            raise SystemExit('--session: --snapshot is not its session save')
    opened = open_slots(args.open, args.players)
    rejoined = rejoin_slots(args.rejoin, args.players, opened)
    joinable = opened or rejoined   # the join path's settings: open slots, rejoin slots or both
    if bool(args.join_package) != bool(args.join_package_sha) or (args.join_package and not joinable):
        raise SystemExit('--join-package needs --join-package-sha and --open or --rejoin')
    if args.join_early and (args.join_package or not joinable or not session_data):
        raise SystemExit('--join-early needs --open or --rejoin and --session, and no --join-package')
    joiner = bool(args.join_package or args.join_early)
    out = args.out.resolve()
    base = out.with_name(out.name + '.base')
    for path in (out, base):
        if path.exists():
            raise SystemExit(f'exists: {path} (overlays are frozen; pick a new --out)')
    end = window_end(args.minutes)
    native_linux_mode = is_native_so or os.environ.get('X4ONLINE_PLATFORM', '').strip().lower() == 'linux-native'
    mixed_platform = args.mixed_platform or native_linux_mode
    save_ticks = save_every_ticks(args.save_every, mixed_platform)
    if args.save_keep < 1:
        raise SystemExit('--save-keep: at least 1')
    coverage = ['--coverage', str(args.coverage), '--coverage-list', args.coverage_list.resolve()] if args.coverage else []
    if args.coverage and args.coverage_from:
        coverage += ['--coverage-from', str(args.coverage_from)]
    join_base, sets = [], list(args.set)
    rule = seta_rule(args.seta, mixed_platform, sets)
    sets += seta_set(rule)
    relations = relations_rule(args.relations, args.mode)
    if args.companies and args.mode != 'factions':
        raise SystemExit('--companies: factions mode only (coop is one company)')
    companies = companies_rule(args.companies, args.players)
    # every client's plan holds every canonical op (a fixture) at the same tick with the same arguments, or nothing is
    # built (tools/dev/native_gate_ui_replay_plans.py)
    sys.path.insert(0, str(DEV))
    import native_gate_ui_replay_plans as replay_plans
    try:
        replay_plans.check_sets(sets)
    except replay_plans.PlanError as e:
        raise SystemExit(str(e))
    if mixed_platform:
        named = {t.replace(' ', '').split('=', 1)[0] for t in sets}
        sets += [t for t in MIXED_PLATFORM_SETS + MIXED_PLATFORM_WINDOWS_SETS if t.split('=', 1)[0] not in named]
    if native_linux_mode:
        named = {t.replace(' ', '').split('=', 1)[0] for t in sets}
        sets += [t for t in LINUX_NATIVE_SETS if t.split('=', 1)[0] not in named]
    if joinable:
        sys.path.insert(0, str(DEV))
        import native_gate_join_overlays as join_overlays
        join_base = ['--world-identities'] + (['--join-absent', ','.join(map(str, opened))] if opened else [])
        join_base += ['--join-rejoin', ','.join(map(str, rejoined))] if rejoined else []
        join_base += (['--join-package', args.join_package.resolve(), '--join-package-sha', args.join_package_sha.lower(),
                       '--join-mode', args.join_mode] if args.join_package else
                      ['--join-early', '--join-mode', args.join_mode] if args.join_early else ['--join', args.join_mode])
        # Every join of a play session is inside the pilot window (it starts at WINDOW_START): the savers' package must carry
        # the window's Lua state and the joiner must resume into it (reports/LOCKSTEP-JOIN-IN-WINDOW-20261104.txt; hj1:
        # lua_state:pilot_window:late without it).
        if not any(t.replace(' ', '').startswith('native_gate_join_in_window=') for t in sets):
            sets = sets + ['native_gate_join_in_window=true']
        # One world capture at T+1 on the session and the joiner (native_gate_world_hash_join): the joiner's census table takes
        # the session's created rows at its first capture (the IDS pad), and the per-tick digest needs that before the next
        # stride capture (hj1: digest apart at 1289, hj3 at T+3 with the default stride 1800; hj2 with it: equal to the end).
        if not any(t.replace(' ', '').startswith('native_gate_world_hash_join=') for t in sets):
            sets = sets + ['native_gate_world_hash_join=true']
        # Every slot's first store from the take, carried to a joiner (native_gate_pilot_first_stores, x4mods-28): an absent
        # slot seated late took the joiner's own canonical flight state, so its ship went down the other authority branch from
        # the handover (hj21..hj26: apart from H-1); hj27 with it: equal through the handover and 2,080 ticks after, 0 desyncs.
        if not any(t.replace(' ', '').startswith('native_gate_pilot_first_stores=') for t in sets):
            sets = sets + ['native_gate_pilot_first_stores=true']
        # SHOOT also writes the session's last shot time where the joiner's load reset it (native_gate_join_shoot_far,
        # x4mods-28): the weapon load delivers an AmmoChangedEvent that sets an engaging gun's last shot to the load clock, so
        # the joiner's gun held fire (hj24, T=681: apart from 686); ca1 with it at T=677: equal to the end, 0 desyncs.
        if not mixed_platform:
            if not any(t.replace(' ', '').startswith('native_gate_join_shoot_far=') for t in sets):
                sets = sets + ['native_gate_join_shoot_far=true']
            sets = join_overlays.default_sets(join_overlays.ids_sets(join_overlays.refresh_sets(join_overlays.precise_sets(sets))))
    snap_sha_arg = ['--snapshot-sha', snap_sha]
    stage_so_arg = ['--stage-gate-so', extra_gate_so] if extra_gate_so else []
    step('base', [DEV / 'build_native_gate_overlay.py', '--mode', 'battle', '--gate-dll', primary_gate,
                  *stage_so_arg, '--snapshot', args.snapshot.resolve(), *snap_sha_arg, '--session-clients', *join_base, '--no-manifest',
                  '--out', base, *coverage])
    if session_data and not joiner:   # a joiner's base boots the join save (its package carries the session's state)
        bind_session_save(base, args.snapshot, session_data, snapshot_sha=args.snapshot_sha,
                          fallback_sha=snap_sha)
    elif session_data:                           # ...with the session's own fixture and watch list
        bind_session_joiner(base, session_data)
    cmd = [DEV / 'native_gate_players.py', 'overlay', '--base', base, '--out', out, '--gate-dll', primary_gate,
           '--probe', DEV / 'native_gate_probe.lua', '--players', str(args.players), '--mode', args.mode, '--source', 'stock',
           '--defaults-only', '--no-manifest', '--set', f'native_gate_pilot_window={{{WINDOW_START},{end}}}']   # --defaults-only takes no --window
    if relations:
        cmd += ['--relations', relations]
    for item in filter(None, companies.split(',')):
        cmd += ['--company', item]
    if args.ships:
        if args.open or args.session:
            raise SystemExit('--ships: not with --open (a joiner rebuilds the overlay from the recipe) or --session (its '
                             "slots' ships are the session's)")
        cmd += ['--ships', args.ships]
    if not args.full_logs:
        cmd += ['--set', 'native_gate_play_mode=true']
    # Extra frames off by default going forward: eliminates turning-camera out-of-order ghosting and
    # removes 4-12 ms/tick of midstep/render-only drag (pass --set native_gate_render_fps=240 to opt in).
    render_fps_set = [item.replace(' ', '') for item in sets if item.replace(' ', '').startswith('native_gate_render_fps=')]
    if not render_fps_set:
        cmd += ['--set', 'native_gate_render_fps=false']
        extra_frames_on = False
    else:
        extra_frames_on = not render_fps_set[-1].endswith(('=false', '=0', '=off', '=nil'))
    if not any(item.replace(' ', '').startswith('native_gate_render_motion=') for item in sets):
        cmd += ['--set', "native_gate_render_motion='interpolate'" if extra_frames_on else 'native_gate_render_motion=false']
    # Each client logs which part of its per-tick digest is what over the first three seconds (DIGEST_PARTS rows, about
    # 200 bytes a tick): two players' logs then name the part of a split at the first step. The relay keeps only the whole
    # digests, so a game apart from tick 1 (live 1 Dec 2026, two PCs) could not be placed from one side.
    if not any(item.replace(' ', '').startswith('native_gate_digest_parts=') for item in sets):
        cmd += ['--set', DIGEST_PARTS_SET]
    block = [name for name in args.lua_block.split(',') if name.strip()]
    if block:
        cmd += ['--set', "native_gate_ui_lua='block'",
                '--set', 'native_gate_ui_lua_names={' + ','.join(f"'{name.strip()}'" for name in block) + '}']
    if save_ticks and not any(item.replace(' ', '').startswith('native_gate_save_every=') for item in sets):
        cmd += ['--set', f'native_gate_save_every={save_ticks}', '--set', f'native_gate_save_keep={args.save_keep}']
    if args.session:
        cmd += ['--session', args.session.resolve()] + (['--session-joiner'] if joiner else [])
        # Story milestones, a person's save and the resync's save: Windows clients only (milestone_saves; a save has
        # effects on the world that made it, a Linux client would not make it). Logged either way.
        if milestone_saves(mixed_platform, opened) == 'off':
            cmd += ['--milestone-saves', 'off']
    for item in sets:
        cmd += ['--set', item]
    step('players', cmd)
    if extra_gate_so is not None and not (out / 'native/libx4lan_gate_64.so').is_file():
        (out / 'native').mkdir(parents=True, exist_ok=True)
        shutil.copy2(extra_gate_so, out / 'native/libx4lan_gate_64.so')
    if is_native_so and not (out / 'native/libx4lan_gate_64.so').is_file() and primary_gate.is_file():
        (out / 'native').mkdir(parents=True, exist_ok=True)
        shutil.copy2(primary_gate, out / 'native/libx4lan_gate_64.so')
    print(step('check', [DEV / 'check_gate_options.py', out / 'ui/config.lua.append']).strip()[-600:])
    if args.join_package:
        check_joiner(out, args.join_package, args.join_package_sha.lower(), args.snapshot, args.players, args.join_mode)
    primary_out = (out / 'native/libx4lan_gate_64.so') if is_native_so else (out / 'native/x4lan_gate_64.dll')
    recipe = {'kind': RECIPE_KIND, 'version': RECIPE_VERSION, 'role': 'joiner' if joiner else 'session',
              'players': args.players, 'mode': args.mode, 'minutes': args.minutes, 'full_logs': args.full_logs,
              'lua_block': args.lua_block, 'set': list(args.set), 'open': opened, 'rejoin': rejoined, 'join_mode': args.join_mode,
              'window': [WINDOW_START, end], 'gate_dll_sha': sha256(primary_out),
              'snapshot_sha': snap_sha, 'session': session_data, 'mixed_platform': mixed_platform,
              'save_every': save_ticks / (60 * TICK_HZ),
              'save_every_known': True}   # autosavechoice.MARK: these minutes are this game's own, no older release's default
    if (out / 'native/libx4lan_gate_64.so').is_file():
        recipe['gate_so_sha'] = sha256(out / 'native/libx4lan_gate_64.so')
    if rule:
        recipe['seta'] = rule
    if relations:
        recipe['relations'] = relations
    if companies:
        recipe['companies'] = companies
    if args.ships:
        recipe['ships'] = args.ships
    dlcs = save_dlcs(args.snapshot)
    if dlcs is not None:   # the official DLCs the session's world was made with: an early hot joiner's view (session.join)
        recipe['dlcs'] = dlcs
    used_mods = game_mods()
    if used_mods:   # the game's mods (every player runs exactly these; a joiner compares them before X4 starts)
        recipe['mods'] = used_mods
    (out / RECIPE).write_text(json.dumps(recipe, indent=1, sort_keys=True) + NL, encoding='utf-8')
    sys.path.insert(0, str(DEV))
    import native_gate_scenarios
    native_gate_scenarios.write_manifest(out)   # the recipe is part of the overlay: x4ls verifies every file against the manifest
    print(f'play overlay: {out}\n  window {WINDOW_START}..{end} ({args.minutes:g} min at {TICK_HZ} Hz), {args.players} players, '
          f'{args.mode}' + (f', a save every {save_ticks} ticks ({save_ticks / (60 * TICK_HZ):g} min)' if save_ticks else ', no periodic saves') +
          f'\n  run: python tools/x4ls.py play --overlay "{out}" --snapshot "{args.snapshot.resolve()}"')
    return 0


if __name__ == '__main__':
    sys.path.insert(0, str(ROOT / 'src'))
    from lockstep.launcher import console
    console.guard()   # it prints folders: x4ls new-session runs it as a process of its own
    sys.exit(main())
