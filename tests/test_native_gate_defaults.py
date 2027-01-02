"""Session defaults (tools/dev/native_gate_defaults.lua and its Python mirror; reports/LOCKSTEP-DEFAULTS-20261101.txt):
the table, the apply rules in Lua and Python alike, the option checker on an empty session config, the overlay builders,
and the probe's loud paths (refusals, skipped defaults, degraded counters, stops) with their info lines."""
import contextlib
import importlib.util
import io
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from lupa.luajit21 import LuaRuntime, LuaError

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT/'tools/dev'
LUA = (DEV/'native_gate_defaults.lua').read_text(encoding='utf-8')
PROBE = (DEV/'native_gate_probe.lua').read_text(encoding='utf-8')
sys.path.insert(0, str(DEV))


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, ROOT/path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


defaults = load('native_gate_defaults_test', 'tools/dev/native_gate_defaults.py')
options = load('check_gate_options_defaults', 'tools/dev/check_gate_options.py')
players = load('native_gate_players_defaults', 'tools/dev/native_gate_players.py')

PLAN = ('{["mode"]="coop",["occupied"]="player",["reputation"]="mirror",["slots"]={{["faction"]="player",["ship"]="00000000000ae79c"},'
        '{["faction"]="player",["ship"]="000000000007a8fe"}},["starts"]={{["object"]="000000000007a8fe",["sector"]="0000000000000729",'
        '["x"]=0,["y"]=100000,["yaw"]=180,["z"]=2000}},["tick"]=20,["version"]=1}')
# The live-test spec: only the session (slot, port, token, clients) and the identity plan.
SESSION = f'''X4LAN_CONFIG.enabled = false
X4LAN_CONFIG.native_gate_test = true
X4LAN_CONFIG.test_profile = "45841"
X4LAN_CONFIG.host = "127.0.0.1"
X4LAN_CONFIG.port = @X4LANE_PORT@
X4LAN_CONFIG.token = "@X4LANE_TOKEN@"
X4LAN_CONFIG.slot = "@X4LANE_SLOT@"
X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@
X4LAN_CONFIG.native_gate_player_identity_plan = {PLAN}
'''
# The people config of 1 November (.local/census/overlay-Play42P/ui/config.lua.append; the watch list shortened).
PLAY42P = '''X4LAN_CONFIG.enabled = false
X4LAN_CONFIG.native_gate_test = true
X4LAN_CONFIG.native_gate_hash = "battle"
X4LAN_CONFIG.native_gate_start_time = 5
X4LAN_CONFIG.test_profile = "45841"
X4LAN_CONFIG.host = "127.0.0.1"
X4LAN_CONFIG.port = @X4LANE_PORT@
X4LAN_CONFIG.token = "@X4LANE_TOKEN@"
X4LAN_CONFIG.slot = "@X4LANE_SLOT@"
X4LAN_CONFIG.native_gate_order_state = true
X4LAN_CONFIG.native_gate_fleet_state = true
X4LAN_CONFIG.native_gate_rng_schema = 2
X4LAN_CONFIG.native_gate_snapshot_sha = "7816351056e6040d92ae9a4619ae2e15a577fa26a19134f11e20746317e61aa8"
X4LAN_CONFIG.native_gate_snapshot_fixture = {'0000000000176a13','0000000000176a74','0000000000176ad5','0000000000176b36','0000000000176b97','0000000000176bf8','0000000000176c59','0000000000176c77','0000000000176c95','0000000000176cb3','0000000000176cd1','0000000000176cef'}
X4LAN_CONFIG.native_gate_serial_pathing = true
X4LAN_CONFIG.native_gate_seed_rng = true
X4LAN_CONFIG.native_gate_interrupt_diag = true
X4LAN_CONFIG.native_gate_nested_actions = true
X4LAN_CONFIG.native_gate_world_identities = true
X4LAN_CONFIG.native_gate_world_hash_schema = 'WORLD_IMPORTED_2'
X4LAN_CONFIG.native_gate_world_timing_fields = true
X4LAN_CONFIG.native_gate_flight_rng = true
X4LAN_CONFIG.native_gate_avoidance_refresh = true
X4LAN_CONFIG.native_gate_steering_init = true
X4LAN_CONFIG.native_gate_steering_schema = 2
X4LAN_CONFIG.native_gate_radar_diag = true
X4LAN_CONFIG.native_gate_radar_serial = true
X4LAN_CONFIG.native_gate_radar_rng = true
X4LAN_CONFIG.native_gate_radar_initial_refresh = true
X4LAN_CONFIG.native_gate_spline_refresh = true
X4LAN_CONFIG.native_gate_spline_state = true
X4LAN_CONFIG.native_gate_spline_join = true
X4LAN_CONFIG.native_gate_agent_rng = true
X4LAN_CONFIG.native_gate_ship_rng = true
X4LAN_CONFIG.native_gate_params_init = true
X4LAN_CONFIG.native_gate_weapon_rng = true
X4LAN_CONFIG.native_gate_nav_rng = true
X4LAN_CONFIG.native_gate_nav_initial_refresh = true
X4LAN_CONFIG.native_gate_strict_state = true
X4LAN_CONFIG.native_gate_shield_refresh = true
X4LAN_CONFIG.native_gate_strict_physics = true
X4LAN_CONFIG.native_gate_attention_rng = true
X4LAN_CONFIG.native_gate_attention_initial_refresh = true
X4LAN_CONFIG.native_gate_death_rng = true
X4LAN_CONFIG.native_gate_bullet_rng = true
X4LAN_CONFIG.native_gate_shape_rng = true
X4LAN_CONFIG.native_gate_shape_initial_refresh = true
X4LAN_CONFIG.native_gate_path_determinism = 3
X4LAN_CONFIG.native_gate_gravidar_key_all = true
X4LAN_CONFIG.native_gate_event_order = true
X4LAN_CONFIG.native_gate_gravidar_time_sync = true
X4LAN_CONFIG.native_gate_script_rng = "key"
X4LAN_CONFIG.native_gate_ai_schedule = true
X4LAN_CONFIG.native_gate_script_rng_mask = 7
X4LAN_CONFIG.native_gate_gravidar_load_pass = true
X4LAN_CONFIG.native_gate_md_timed_rng = true
X4LAN_CONFIG.native_gate_boot_hold = true
X4LAN_CONFIG.native_gate_gravidar_sector_order = true
X4LAN_CONFIG.native_gate_md_resume_rng = true
X4LAN_CONFIG.native_gate_ai_wait_rng = true
X4LAN_CONFIG.native_gate_spline_diag = true
X4LAN_CONFIG.native_gate_agent_full = true
X4LAN_CONFIG.native_gate_flight_full = true
X4LAN_CONFIG.native_gate_ai_diag = true
X4LAN_CONFIG.native_gate_travel_snapshot = true
X4LAN_CONFIG.native_gate_frame_timing = true
X4LAN_CONFIG.native_gate_find_order = 'sort'
X4LAN_CONFIG.native_gate_region_rng = 'key'
X4LAN_CONFIG.native_gate_world_hash_watch = {'0000000000097720'}  -- 64 IDs in Play42P
X4LAN_CONFIG.native_gate_bullet_diag = true
X4LAN_CONFIG.native_gate_hit_claims = 'victim'
X4LAN_CONFIG.native_gate_spawn_rng = 'key'
X4LAN_CONFIG.native_gate_created_identities = true
X4LAN_CONFIG.native_gate_portable_created = true
X4LAN_CONFIG.native_gate_created_load = true
X4LAN_CONFIG.native_gate_script_rng_unmapped = 'key'
X4LAN_CONFIG.native_gate_nav_probe_init = true
X4LAN_CONFIG.native_gate_mass_traffic = 'sync'
X4LAN_CONFIG.native_gate_region_pass = 'sync'
X4LAN_CONFIG.native_gate_speech_game_time = true
X4LAN_CONFIG.native_gate_nav_player = true
X4LAN_CONFIG.native_gate_nav_params_init = true
X4LAN_CONFIG.native_gate_attention_all = true
X4LAN_CONFIG.native_gate_gravidar_deadlines = true
X4LAN_CONFIG.native_gate_weapon_fire_rng = true
X4LAN_CONFIG.native_gate_region_camera = 'view'
X4LAN_CONFIG.native_gate_region_fields = 'view'
X4LAN_CONFIG.native_gate_mass_traffic_camera = 'view'
X4LAN_CONFIG.native_gate_effect_camera = 'view'
X4LAN_CONFIG.native_gate_highway_camera = 'view'
X4LAN_CONFIG.native_gate_engine_refresh_rng = true
X4LAN_CONFIG.native_gate_player_timer = true
X4LAN_CONFIG.native_gate_ship_sound_rng = 'split'
X4LAN_CONFIG.native_gate_view_points_source = 'ship'
X4LAN_CONFIG.native_gate_warp_rng = true
X4LAN_CONFIG.native_gate_physics_scenes = 'viewpoints'
X4LAN_CONFIG.native_gate_status_stride = 60
X4LAN_CONFIG.native_gate_tempzone_order = 'order'
X4LAN_CONFIG.native_gate_lookahead = 1
X4LAN_CONFIG.native_gate_probe_profile = true
X4LAN_CONFIG.native_gate_camera_context = 'view'
X4LAN_CONFIG.native_gate_nav_octree = 'agreed'
X4LAN_CONFIG.native_gate_nav_octree_snapshot = true
X4LAN_CONFIG.native_gate_viewpoint_policy = 'sector'
X4LAN_CONFIG.native_gate_event_rng = 'key'
X4LAN_CONFIG.native_gate_build_rng = true
X4LAN_CONFIG.native_gate_gravidar_wide = 'sort'
X4LAN_CONFIG.native_gate_loadout_order = 'canonical'
X4LAN_CONFIG.native_gate_order_canon = 'canonical'
X4LAN_CONFIG.native_gate_highway_speed = 'key'
X4LAN_CONFIG.native_gate_portable_math = true
X4LAN_CONFIG.native_gate_exact_reciprocal = true
X4LAN_CONFIG.native_gate_decimal = true
X4LAN_CONFIG.native_gate_fp_env = 'default'
X4LAN_CONFIG.native_gate_shape_order = 'sync'
X4LAN_CONFIG.native_gate_pick_order = 'canonical'
X4LAN_CONFIG.native_gate_macro_arena = true
X4LAN_CONFIG.native_gate_address_order = 150
X4LAN_CONFIG.native_gate_runtime_ids = true
X4LAN_CONFIG.native_gate_runtime_ids_barrier = true
X4LAN_CONFIG.native_gate_runtime_ids_local = true
X4LAN_CONFIG.native_gate_shape_refresh = 'view'
X4LAN_CONFIG.native_gate_sound_rng = 'split'
X4LAN_CONFIG.native_gate_tick_hz = 30
X4LAN_CONFIG.native_gate_path_budget = 100
X4LAN_CONFIG.native_gate_pass_stride = 2
X4LAN_CONFIG.native_gate_fast_reads = true
X4LAN_CONFIG.native_gate_runtime_ids_caller_stride = 10
X4LAN_CONFIG.native_gate_build_rows = true
X4LAN_CONFIG.native_gate_economy_load_rng = true
X4LAN_CONFIG.native_gate_field_fill = 'view'
X4LAN_CONFIG.native_gate_mining_camera = 'view'
X4LAN_CONFIG.native_gate_xs_camera = 'view'
X4LAN_CONFIG.native_gate_traffic_views = 'view'
X4LAN_CONFIG.native_gate_cutscene_ready = true
X4LAN_CONFIG.native_gate_speak_timer = true
X4LAN_CONFIG.native_gate_world_hash_shields = 'canonical'
X4LAN_CONFIG.native_gate_view_scenes = true
X4LAN_CONFIG.native_gate_viewpoint_standins = 8
X4LAN_CONFIG.native_gate_view_ui = 'block'
X4LAN_CONFIG.native_gate_view_triggers = 'block'
X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@
X4LAN_CONFIG.native_gate_player_identity = true
X4LAN_CONFIG.native_gate_player_identity_plan = {["mode"]="coop",["occupied"]="player",["reputation"]="mirror",["slots"]={{["faction"]="player",["ship"]="00000000000ae79c"},{["faction"]="player",["ship"]="000000000007a8fe"}},["starts"]={{["object"]="000000000007a8fe",["sector"]="0000000000000729",["x"]=0,["y"]=100000,["yaw"]=180,["z"]=2000}},["tick"]=20,["version"]=1}
X4LAN_CONFIG.native_gate_pilot_inputs = true
X4LAN_CONFIG.native_gate_pilot_slots = {'00000000000ae79c','000000000007a8fe'}
X4LAN_CONFIG.native_gate_pilot_source = 'wire'
X4LAN_CONFIG.native_gate_pilot_delay = 3
X4LAN_CONFIG.native_gate_pilot_window = {40,36000}
X4LAN_CONFIG.native_gate_pilot_suppress_local = true
X4LAN_CONFIG.native_gate_pilot_stock = true
X4LAN_CONFIG.native_gate_pilot_stock_slots = 'all'
X4LAN_CONFIG.native_gate_pilot_capture_source = {'stock','stock'}
X4LAN_CONFIG.native_gate_pilot_device = {false,false}
X4LAN_CONFIG.native_gate_pilot_stock_script = {'demo','demo2'}
X4LAN_CONFIG.native_gate_pilot_present = true
X4LAN_CONFIG.native_gate_pilot_capture = true
X4LAN_CONFIG.native_gate_pilot_ship_state = true
X4LAN_CONFIG.native_gate_pilot_block_orders = true
X4LAN_CONFIG.native_gate_render_rng_split = true
X4LAN_CONFIG.native_gate_bullet_cadence = 'every'
X4LAN_CONFIG.native_gate_nav_cadence = 'far'
X4LAN_CONFIG.native_gate_actor_diag = true
X4LAN_CONFIG.native_gate_weapon_diag = true
X4LAN_CONFIG.native_gate_view_points = 'players'
X4LAN_CONFIG.native_gate_actor_rng_all = true
X4LAN_CONFIG.native_gate_world_hash_stride = 1800
X4LAN_CONFIG.native_gate_trace_stride = 60
X4LAN_CONFIG.native_gate_spline_join_all = true
X4LAN_CONFIG.native_gate_path_transforms = 'sim'
X4LAN_CONFIG.native_gate_ui_replay = {'travel','target','orders','autopilot','dock','weapons','queue','missiles'}
X4LAN_CONFIG.native_gate_guidance_local = true
X4LAN_CONFIG.native_gate_body_pose = 'sim'
X4LAN_CONFIG.native_gate_pilot_fire = 'record'
X4LAN_CONFIG.native_gate_pilot_death = true
X4LAN_CONFIG.native_gate_pilot_death_suit = true
X4LAN_CONFIG.native_gate_pilot_respawn = 300
X4LAN_CONFIG.native_gate_crash_note = true'''


def lua_runtime(config):
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute("logs={};info={};DebugError=function(s) logs[#logs+1]=s end")
    lua.execute("local C={ShowInfoLine=function(text,kind) info[#info+1]=text end,IsStartmenu=function() return menu==true end}\n"
                "local ffi={cdef=function() end,C=C};require=function(name) assert(name=='ffi');return ffi end")
    lua.execute('X4LAN_CONFIG=' + config)
    lua.execute(LUA)
    return lua


def lua_session(extra=''):
    return lua_runtime("{native_gate_test=true,slot='p1',port=1234,token=string.rep('c',32),native_gate_clients=2,native_gate_player_identity_plan="
                       "{mode='coop',occupied='player',reputation='mirror',slots={{faction='player',ship='00000000000ae79c'},"
                       "{faction='player',ship='000000000007a8fe'}},tick=20,version=1}" + extra + '}')


def report(lua):
    return lua.eval('X4LAN_CONFIG._native_gate_defaults')


def items(table):
    return [table[i] for i in range(1, len(table)+1)] if table is not None else []


def notices(lua):
    # NO BANNERS (owner 19 Dec 2026): a notice of ours is a NOTICE_LOG row, never on the screen (info stays empty).
    return [line.split('NOTICE_LOG text=', 1)[1] for line in items(lua.globals().logs) if 'NOTICE_LOG text=' in line]


class TableTests(unittest.TestCase):
    def test_the_mirror_reads_the_lua_table(self):
        lua = lua_runtime('nil')
        D = lua.globals().X4LAN_NATIVE_GATE_DEFAULTS
        self.assertEqual([D.ON[i][1] for i in range(1, len(D.ON)+1)], defaults.ON_KEYS)
        self.assertEqual([D.DIAGNOSTIC[i][1] for i in range(1, len(D.DIAGNOSTIC)+1)], defaults.DIAGNOSTIC_KEYS)
        self.assertEqual([D.EXCLUDED[i][1] for i in range(1, len(D.EXCLUDED)+1)], defaults.EXCLUDED_KEYS)
        self.assertEqual([D.TUNING[i][1] for i in range(1, len(D.TUNING)+1)], defaults.TUNING_KEYS)
        self.assertEqual(items(D.CLIENT_LOCAL), defaults.CLIENT_LOCAL_KEYS)
        self.assertEqual(items(D.PLATFORM_EQUIV), defaults.PLATFORM_EQUIV_KEYS)
        self.assertTrue(set(defaults.CLIENT_LOCAL_KEYS).issubset(set(defaults.ON_KEYS)))
        self.assertTrue(set(defaults.PLATFORM_EQUIV_KEYS).issubset(set(defaults.ON_KEYS)))
        self.assertFalse(set(defaults.CLIENT_LOCAL_KEYS) & set(defaults.PLATFORM_EQUIV_KEYS))
        self.assertEqual(items(D.FAMILIES), defaults.TABLE['families'])
        for i, (key, value, needs, why) in enumerate(defaults.TABLE['on'], 1):
            self.assertEqual(D.ON[i][3], ' '.join(needs), key)
            if not value.startswith("'@"):
                self.assertEqual(D.canon(D.ON[i][2]), lua.eval('X4LAN_NATIVE_GATE_DEFAULTS.canon(' + value + ')'), key)

    def test_every_key_is_in_one_list_and_prerequisites_come_first(self):
        lists = [defaults.ON_KEYS, defaults.DIAGNOSTIC_KEYS, defaults.EXCLUDED_KEYS, defaults.TUNING_KEYS, defaults.TABLE['session']]
        every = [k for keys in lists for k in keys]
        self.assertEqual(len(every), len(set(every)), [k for k in every if every.count(k) > 1])
        for i, (key, _, needs, _) in enumerate(defaults.TABLE['on']):
            for token in needs:
                name = re.match(r'!?([a-z0-9_]+)', token.lstrip('@'))[1]
                if token.startswith('@') or token.startswith('!'):
                    continue
                if name in defaults.ON_KEYS:
                    self.assertLess(defaults.ON_KEYS.index(name), i, f'{key} needs {name} after it')

    def test_a_calls_opening_is_armed_behind_the_ready_event(self):
        # presentation/ui/call_open.h refuses (state=x4) while cutscene_ready.h is not armed: kit 0298co did nothing in a game
        ready = PROBE.index("gate.cutscene_ready()==1,'cutscene ready refused '")
        armed = PROBE.index("if cfg.native_gate_call_open and gate.call_open then gate.call_open(1) end")
        self.assertLess(ready, armed)
        self.assertLess(armed, PROBE.index("log('CUTSCENE_READY_ARMED')"))
        self.assertNotIn('copen_arm', (ROOT/'src/native/engine/presentation/render/minimize.h').read_text(encoding='utf-8'))

    def test_every_probe_key_is_classified(self):
        files = ('native_gate_crypto', 'native_gate_inputs_core', 'native_gate_relay', 'native_gate_tour', 'native_gate_ui_build_core',
                 'native_gate_ui_replay_core', 'native_gate_join_core', 'native_gate_ffi_relay_core', 'native_gate_ui_inventory_core', 'native_gate_map_fresh_core', 'native_gate_syncview',
                 'native_gate_mod_options_core')   # file names the probe mentions, not keys
        keys = set(re.findall(r'native_gate_[a-z0-9_]+', PROBE)) - set(files)
        known = set(defaults.ON_KEYS) | set(defaults.DIAGNOSTIC_KEYS) | set(defaults.EXCLUDED_KEYS) | set(defaults.TUNING_KEYS) | set(defaults.TABLE['session'])
        self.assertEqual(sorted(keys - known), [])
        # the chat reads the first five (native_gate_chat.lua: the kept colour, the chosen one, say_told, say_left_out, start); Play42P sets
        # the last, nothing reads it
        self.assertEqual(sorted(known - keys), ['native_gate_chat_again', 'native_gate_chat_color', 'native_gate_chat_told', 'native_gate_left_out',
                                                  'native_gate_not_here', 'native_gate_world_timing_fields'])

    def test_waiting_feedback_uses_the_probe_defaults(self):
        for key in ('native_gate_stall_notice', 'native_gate_stall_echo'):
            self.assertIn(key, defaults.TUNING_KEYS)
            self.assertNotIn(key, defaults.ON_KEYS)
            self.assertIn('cfg.' + key + '==true', PROBE)   # NO BANNERS (owner 19 Dec 2026): off unless a test sets it

    def test_diagnostics_stay_off(self):
        for key in ('native_gate_ui_half', 'native_gate_frame_timing', 'native_gate_probe_profile', 'native_gate_sample_profile', 'native_gate_world_hash_watch',
                    'native_gate_bullet_diag', 'native_gate_view_points_mask', 'native_gate_hybrid', 'native_gate_physics_trace', 'native_gate_pilot_capture'):
            self.assertIn(key, defaults.DIAGNOSTIC_KEYS)
        values, rep = defaults.apply(defaults.parse(SESSION))
        self.assertFalse(set(rep['applied']) & set(defaults.DIAGNOSTIC_KEYS))

    def test_the_people_config_is_covered(self):
        """Every key of Play42P is a default with Play42P's value, a diagnostic, a fixture, a tuning key or the session."""
        play = defaults.parse(PLAY42P)
        values, rep = defaults.apply(defaults.parse(SESSION))
        on = dict((k, v) for k, v, _, _ in defaults.TABLE['on'])
        differ = {}
        for key, value in play.items():
            if not key.startswith('native_gate_'):
                continue
            if key in on:
                if not defaults.same(values[key], value):
                    differ[key] = (values[key], value)
            else:
                self.assertTrue(key in defaults.DIAGNOSTIC_KEYS + defaults.EXCLUDED_KEYS + defaults.TUNING_KEYS + defaults.TABLE['session'], key)
        # The stack is Play42P's plus every UI family; the controls stay open 40 minutes (Play42P's run ended at 36000);
        # death draws keyed for every ship ('all', 22 Nov), where Play42P keyed the fixture's actors only (true).
        # Region content per player (4 Dec): the region camera 'sim' and field objects from every view point, where Play42P
        # had 'view' (view point 1's region store only). Path transforms 'all+outside' (17 Dec), where Play42P had 'sim'.
        self.assertEqual(sorted(differ), ['native_gate_death_rng', 'native_gate_field_fill', 'native_gate_pass_stride',
                                          'native_gate_path_transforms', 'native_gate_pilot_window', 'native_gate_region_camera',
                                          'native_gate_ui_replay', 'native_gate_world_hash_stride'])
        self.assertEqual(differ['native_gate_path_transforms'], ("'all+outside'", "'sim'"))
        self.assertEqual((differ['native_gate_region_camera'], differ['native_gate_field_fill']), (("'sim'", "'view'"), ("'views'", "'view'")))
        self.assertEqual(differ['native_gate_death_rng'], ("'all'", 'true'))
        self.assertEqual(set(defaults.modes(play['native_gate_ui_replay'])) - set(defaults.modes(values['native_gate_ui_replay'])), set())
        # What the defaults add to Play42P: the newer features.
        added = sorted(set(rep['applied']) - set(play))
        self.assertEqual(added, sorted(['native_gate_company_ai_frames', 'native_gate_company_known', 'native_gate_company_attacked', 'native_gate_cpu_home', 'native_gate_picture_limit', 'native_gate_framegen_left', 'native_gate_held_sound', 'native_gate_call_open', 'native_gate_scene_bar', 'native_gate_pilot_fire_both', 'native_gate_ctl_setpoint', 'native_gate_foot_figure_pivot', 'native_gate_fpc_seat', 'native_gate_load_keys', 'native_gate_anim_load', 'native_gate_load_steer', 'native_gate_slot_ship_stay_docked', 'native_gate_slot_walk', 'native_gate_research_known', 'native_gate_diplomacy_company', 'native_gate_transfer', 'native_gate_transfer_stations', 'native_gate_mod_answers', 'native_gate_mod_options', 'native_gate_suit_teleport', 'native_gate_teleport_room_entry', 'native_gate_path_keyed', 'native_gate_dock_path_group', 'native_gate_render_ahead', 'native_gate_company_vision', 'native_gate_gravidar_again_zero', 'native_gate_gravidar_first', 'native_gate_gravidar_scanned', 'native_gate_gravidar_turn', 'native_gate_path_pass', 'native_gate_anim_clock_rest', 'native_gate_desync_record', 'native_gate_physics_calls', 'native_gate_traffic_signal', 'native_gate_radar_walk', 'native_gate_radar_warm', 'native_gate_texture_find', 'native_gate_tick_dynamic', 'native_gate_engine_event', 'native_gate_area_jobs_defer', 'native_gate_scope_flags', 'native_gate_path_lean', 'native_gate_path_stamp', 'native_gate_turret_boot', 'native_gate_dock_store', 'native_gate_path_det_fast', 'native_gate_save_level', 'native_gate_save_adapt', 'native_gate_quiet_cells', 'native_gate_field_stores', 'native_gate_gravidar_overlap', 'native_gate_offer_discovery', 'native_gate_offer_monitor', 'native_gate_price_owner', 'native_gate_shape_keep', 'native_gate_shared_chains', 'native_gate_shared_groups', 'native_gate_mod_events', 'native_gate_conversation_ends', 'native_gate_shared_kinds', 'native_gate_faction_notices', 'native_gate_step_watch', 'native_gate_effect_views', 'native_gate_region_pass_start', 'native_gate_nav_walk_stamp', 'native_gate_view_present', 'native_gate_region_reader', 'native_gate_field_scan', 'native_gate_ui_guard', 'native_gate_pilot_foot', 'native_gate_foot_look_sum', 'native_gate_player_settings_per_slot', 'native_gate_render_fps', 'native_gate_cache_prefetch', 'native_gate_holo_steponly', 'native_gate_pose_local',
                                        'native_gate_render_camera', 'native_gate_render_motion', 'native_gate_own_predict',
                                        'native_gate_own_predict_rows', 'native_gate_player_identity', 'native_gate_pilot_foot_bodies', 'native_gate_foot_avatars', 'native_gate_foot_avatar_lift', 'native_gate_foot_avatar_follow', 'native_gate_foot_avatar_room', 'native_gate_join_plot_watch', 'native_gate_ui_holds', 'native_gate_ui_guard_wait', 'native_gate_view_events', 'native_gate_map_specs', 'native_gate_map_fresh', 'native_gate_ui_bulk_orders', 'native_gate_ui_build_long', 'native_gate_ui_codes', 'native_gate_local_audio', 'native_gate_attack_alert', 'native_gate_fpc_base', 'native_gate_talk_look', 'native_gate_head_own', 'native_gate_head_own_teleport', 'native_gate_pilot_death_suit_hatch', 'native_gate_pilot_death_stay', 'native_gate_pilot_scan_own_view', 'native_gate_timed_sweep', 'native_gate_display_clock', 'native_gate_swarm_seed', 'native_gate_anim_listeners', 'native_gate_undock_screen', 'native_gate_tempzone_local', 'native_gate_id_maps', 'native_gate_tempzone_near', 'native_gate_tempzone_record', 'native_gate_spline_phase', 'native_gate_faction_present', 'native_gate_faction_discover', 'native_gate_company_accounts', 'native_gate_faction_ui_owner', 'native_gate_escort_present', 'native_gate_player_colours', 'native_gate_hud_boxes', 'native_gate_move_rng', 'native_gate_body_clock', 'native_gate_body_clock_observe', 'native_gate_body_clock_load', 'native_gate_character_keep', 'native_gate_character_near', 'native_gate_character_near_activation',
                                        'native_gate_pilot_foot_slots', 'native_gate_nav_mesh', 'native_gate_nav_local_hold', 'native_gate_character_play', 'native_gate_speech_clock',
                                        'native_gate_cover_slots', 'native_gate_guilds_per_player', 'native_gate_waits_end', 'native_gate_script_draws', 'native_gate_split_sides', 'native_gate_pilot_keys_closed', 'native_gate_pilot_present_hud_zone', 'native_gate_pilot_present_transit', 'native_gate_highway_players', 'native_gate_pilot_travel', 'native_gate_autopilot_handover', 'native_gate_ship_bodies', 'native_gate_gate_sweep', 'native_gate_turret_assist', 'native_gate_hud_weapons', 'native_gate_anim_clock', 'native_gate_anim_clock_present', 'native_gate_actor_rng_ml', 'native_gate_present_rng', 'native_gate_full_speed', 'native_gate_pilot_present_seat_camera', 'native_gate_pilot_slots_room_attention', 'native_gate_room_attention_player1', 'native_gate_pilot_slots_player_attention', 'native_gate_world_record', 'native_gate_pilot_present_walk_camera', 'native_gate_pilot_teleport', 'native_gate_world_hash_spread', 'native_gate_runtime_ids_caller_rows', 'native_gate_view_cameras_animated', 'native_gate_pilot_present_sound', 'native_gate_sound_source', 'native_gate_sound_play_scope', 'native_gate_ship_sound_context', 'native_gate_ship_sound_open', 'native_gate_computer_forward', 'native_gate_ui_plan_events', 'native_gate_ui_lazy', 'native_gate_missions_per_player', 'native_gate_own_ties', 'native_gate_shield_settle', 'native_gate_research_per_faction', 'native_gate_missions_per_player_ai_frames', 'native_gate_notices_per_player', 'native_gate_mission_waypoint', 'native_gate_conversation_slots', 'native_gate_pilot_present_walk_hud', 'native_gate_pilot_slots_post', 'native_gate_pilot_seat_vector', 'native_gate_pilot_seat_settle', 'native_gate_ui_reload_hold', 'native_gate_ui_menu_catchup', 'native_gate_ui_compslot', 'native_gate_ui_compslot_parts', 'native_gate_view_cameras', 'native_gate_md_media', 'native_gate_speech_line_picture', 'native_gate_md_fullscreen', 'native_gate_shared_listeners', 'native_gate_area_jobs', 'native_gate_zone_pending', 'native_gate_write_back_order', 'native_gate_player_groups', 'native_gate_scan_long', 'native_gate_scan_mode', 'native_gate_scan_mode_hud', 'native_gate_seta', 'native_gate_own_predict_hud', 'native_gate_own_throttle', 'native_gate_hud_ship_refresh', 'native_gate_missions_per_player_offers', 'native_gate_help_per_player', 'native_gate_damage_ring', 'native_gate_desync_rings', 'native_gate_runtime_ids_ui_elements', 'native_gate_speech_language', 'native_gate_motion_digest', 'native_gate_traffic_keep', 'native_gate_runtime_ids_recycle', 'native_gate_pilot_aim', 'native_gate_pilot_aim_assist', 'native_gate_pilot_aim_present', 'native_gate_pilot_aim_source', 'native_gate_pilot_aim_own_options', 'native_gate_join_start_money', 'native_gate_speech_local', 'native_gate_travel_determinism', 'native_gate_island_order', 'native_gate_worker_layout', 'native_gate_contact_orient', 'native_gate_pilot_chair', 'native_gate_pilot_helm', 'native_gate_pfslot_seed', 'native_gate_pfslot_settle', 'native_gate_pfslot_owner', 'native_gate_chat', 'native_gate_save_notice', 'native_gate_sync_view', 'native_gate_status_phase', 'native_gate_render_midstep', 'native_gate_ui_frames', 'native_gate_nav_search', 'native_gate_hazard_check', 'native_gate_solver_init', 'native_gate_nav_mesh_pose', 'native_gate_nav_mesh_release', 'native_gate_path_parallel', 'native_gate_view_scenes_anchor', 'native_gate_foot_predict', 'native_gate_walk_smooth', 'native_gate_join_forced_ref', 'native_gate_join_anit', 'native_gate_join_fence_ticks', 'native_gate_join_storage_ticks', 'native_gate_body_pose_refs']) if 'native_gate_player_identity' not in play else
                         sorted(['native_gate_company_ai_frames', 'native_gate_company_known', 'native_gate_company_attacked', 'native_gate_cpu_home', 'native_gate_picture_limit', 'native_gate_framegen_left', 'native_gate_held_sound', 'native_gate_call_open', 'native_gate_scene_bar', 'native_gate_pilot_fire_both', 'native_gate_ctl_setpoint', 'native_gate_foot_figure_pivot', 'native_gate_fpc_seat', 'native_gate_load_keys', 'native_gate_anim_load', 'native_gate_load_steer', 'native_gate_slot_ship_stay_docked', 'native_gate_slot_walk', 'native_gate_research_known', 'native_gate_diplomacy_company', 'native_gate_transfer', 'native_gate_transfer_stations', 'native_gate_mod_answers', 'native_gate_mod_options', 'native_gate_suit_teleport', 'native_gate_teleport_room_entry', 'native_gate_path_keyed', 'native_gate_dock_path_group', 'native_gate_render_ahead', 'native_gate_company_vision', 'native_gate_gravidar_again_zero', 'native_gate_gravidar_first', 'native_gate_gravidar_scanned', 'native_gate_gravidar_turn', 'native_gate_path_pass', 'native_gate_anim_clock_rest', 'native_gate_desync_record', 'native_gate_physics_calls', 'native_gate_traffic_signal', 'native_gate_radar_walk', 'native_gate_radar_warm', 'native_gate_texture_find', 'native_gate_tick_dynamic', 'native_gate_engine_event', 'native_gate_area_jobs_defer', 'native_gate_pilot_bomb', 'native_gate_timelines', 'native_gate_userdata_view', 'native_gate_scope_flags', 'native_gate_path_lean', 'native_gate_path_stamp', 'native_gate_turret_boot', 'native_gate_dock_store', 'native_gate_path_det_fast', 'native_gate_save_level', 'native_gate_save_adapt', 'native_gate_quiet_cells', 'native_gate_field_stores', 'native_gate_gravidar_overlap', 'native_gate_offer_discovery', 'native_gate_offer_monitor', 'native_gate_price_owner', 'native_gate_shape_keep', 'native_gate_shared_chains', 'native_gate_shared_groups', 'native_gate_mod_events', 'native_gate_conversation_ends', 'native_gate_shared_kinds', 'native_gate_faction_notices', 'native_gate_step_watch', 'native_gate_effect_views', 'native_gate_region_pass_start', 'native_gate_nav_walk_stamp', 'native_gate_view_present', 'native_gate_region_reader', 'native_gate_field_scan', 'native_gate_render_radar', 'native_gate_render_radar_bars', 'native_gate_render_shots', 'native_gate_render_foot', 'native_gate_ui_guard', 'native_gate_pilot_foot', 'native_gate_foot_look_sum', 'native_gate_player_settings_per_slot', 'native_gate_render_fps', 'native_gate_cache_prefetch', 'native_gate_holo_steponly', 'native_gate_pose_local',
                                 'native_gate_render_camera', 'native_gate_render_motion', 'native_gate_own_predict', 'native_gate_own_predict_rows',
                                 'native_gate_pilot_foot_bodies', 'native_gate_foot_avatars', 'native_gate_foot_avatar_lift', 'native_gate_foot_avatar_follow', 'native_gate_foot_avatar_room', 'native_gate_join_plot_watch', 'native_gate_ui_holds', 'native_gate_ui_guard_wait', 'native_gate_view_events', 'native_gate_map_specs', 'native_gate_map_fresh', 'native_gate_ui_bulk_orders', 'native_gate_ui_build_long', 'native_gate_ui_codes', 'native_gate_local_audio', 'native_gate_attack_alert', 'native_gate_fpc_base', 'native_gate_talk_look', 'native_gate_head_own', 'native_gate_head_own_teleport', 'native_gate_pilot_death_suit_hatch', 'native_gate_pilot_death_stay', 'native_gate_pilot_scan_own_view', 'native_gate_timed_sweep', 'native_gate_display_clock', 'native_gate_swarm_seed', 'native_gate_anim_listeners', 'native_gate_undock_screen', 'native_gate_tempzone_local', 'native_gate_id_maps', 'native_gate_tempzone_near', 'native_gate_tempzone_record', 'native_gate_spline_phase', 'native_gate_faction_present', 'native_gate_faction_discover', 'native_gate_company_accounts', 'native_gate_faction_ui_owner', 'native_gate_escort_present', 'native_gate_player_colours', 'native_gate_hud_boxes', 'native_gate_move_rng', 'native_gate_body_clock', 'native_gate_body_clock_observe', 'native_gate_body_clock_load', 'native_gate_character_keep', 'native_gate_character_near', 'native_gate_character_near_activation', 'native_gate_pilot_foot_slots', 'native_gate_nav_mesh', 'native_gate_nav_local_hold', 'native_gate_character_play', 'native_gate_speech_clock',
                                 'native_gate_hud_weapons', 'native_gate_anim_clock', 'native_gate_anim_clock_present', 'native_gate_actor_rng_ml', 'native_gate_present_rng', 'native_gate_full_speed', 'native_gate_cover_slots', 'native_gate_guilds_per_player', 'native_gate_waits_end', 'native_gate_script_draws', 'native_gate_split_sides', 'native_gate_pilot_keys_closed', 'native_gate_pilot_present_hud_zone', 'native_gate_pilot_present_transit', 'native_gate_highway_players', 'native_gate_pilot_travel', 'native_gate_autopilot_handover', 'native_gate_ship_bodies', 'native_gate_gate_sweep', 'native_gate_turret_assist', 'native_gate_pilot_present_seat_camera', 'native_gate_pilot_slots_room_attention', 'native_gate_room_attention_player1', 'native_gate_pilot_slots_player_attention', 'native_gate_world_record', 'native_gate_pilot_present_walk_camera', 'native_gate_pilot_teleport', 'native_gate_world_hash_spread', 'native_gate_runtime_ids_caller_rows', 'native_gate_view_cameras_animated', 'native_gate_pilot_present_sound', 'native_gate_sound_source', 'native_gate_sound_play_scope', 'native_gate_ship_sound_context', 'native_gate_ship_sound_open', 'native_gate_computer_forward', 'native_gate_ui_plan_events', 'native_gate_ui_lazy', 'native_gate_missions_per_player', 'native_gate_own_ties', 'native_gate_shield_settle', 'native_gate_research_per_faction', 'native_gate_missions_per_player_ai_frames', 'native_gate_notices_per_player', 'native_gate_mission_waypoint', 'native_gate_conversation_slots', 'native_gate_pilot_present_walk_hud', 'native_gate_pilot_slots_post', 'native_gate_pilot_seat_vector', 'native_gate_pilot_seat_settle', 'native_gate_ui_reload_hold', 'native_gate_ui_menu_catchup', 'native_gate_ui_compslot', 'native_gate_ui_compslot_parts', 'native_gate_view_cameras', 'native_gate_md_media', 'native_gate_speech_line_picture', 'native_gate_md_fullscreen', 'native_gate_shared_listeners', 'native_gate_area_jobs', 'native_gate_zone_pending', 'native_gate_write_back_order', 'native_gate_player_groups', 'native_gate_scan_long', 'native_gate_scan_mode', 'native_gate_scan_mode_hud', 'native_gate_seta', 'native_gate_own_predict_hud', 'native_gate_own_throttle', 'native_gate_hud_ship_refresh', 'native_gate_missions_per_player_offers', 'native_gate_help_per_player', 'native_gate_damage_ring', 'native_gate_desync_rings', 'native_gate_runtime_ids_ui_elements', 'native_gate_speech_language', 'native_gate_motion_digest', 'native_gate_traffic_keep', 'native_gate_runtime_ids_recycle', 'native_gate_pilot_aim', 'native_gate_pilot_aim_assist', 'native_gate_pilot_aim_present', 'native_gate_pilot_aim_source', 'native_gate_pilot_aim_own_options', 'native_gate_join_start_money', 'native_gate_speech_local', 'native_gate_travel_determinism', 'native_gate_island_order', 'native_gate_worker_layout', 'native_gate_contact_orient', 'native_gate_pilot_chair', 'native_gate_pilot_helm', 'native_gate_pfslot_seed', 'native_gate_pfslot_settle', 'native_gate_pfslot_owner', 'native_gate_chat', 'native_gate_save_notice', 'native_gate_sync_view', 'native_gate_status_phase', 'native_gate_render_midstep', 'native_gate_ui_frames', 'native_gate_nav_search', 'native_gate_hazard_check', 'native_gate_solver_init', 'native_gate_nav_mesh_pose', 'native_gate_nav_mesh_release', 'native_gate_path_parallel', 'native_gate_view_scenes_anchor', 'native_gate_foot_predict', 'native_gate_walk_smooth', 'native_gate_join_forced_ref', 'native_gate_join_anit', 'native_gate_join_fence_ticks', 'native_gate_join_storage_ticks', 'native_gate_body_pose_refs']))


class ApplyTests(unittest.TestCase):
    def test_radar_session_defaults_and_explicit_modes(self):
        for extra, walk, warm in (('', 'lean', True),
                                  (',native_gate_radar_walk=false,native_gate_radar_warm=false', False, False),
                                  (',native_gate_radar_walk=true', True, True),
                                  (",native_gate_radar_walk='lean_check',native_gate_radar_warm=false", 'lean_check', False)):
            lua = lua_session(extra)
            cfg = lua.globals().X4LAN_CONFIG
            values, _ = defaults.apply(defaults.parse(SESSION + extra.replace(',', '\nX4LAN_CONFIG.') + '\n'))
            for key, mode in (('native_gate_radar_walk', walk), ('native_gate_radar_warm', warm)):
                if mode is False:
                    self.assertIn(key, items(report(lua).offlist))
                    self.assertIsNone(cfg[key])
                    self.assertNotIn(key, values)
                else:
                    self.assertEqual(cfg[key], mode)
                    self.assertEqual(values[key], repr(mode) if isinstance(mode, str) else 'true')

    def test_inert_without_a_session(self):
        lua = lua_runtime('{enabled=false,slot="p1",token=""}')
        self.assertIsNone(report(lua))
        self.assertEqual(items(lua.globals().logs), [])
        self.assertEqual(defaults.apply(defaults.parse('X4LAN_CONFIG.enabled = false\n'))[1], None)
        # The config every client starts from stays inert: x4ls writes it (src/lockstep/launcher/extension.py) as this
        # line, then the overlay's session keys.
        launcher = (ROOT/'src/lockstep/launcher/extension.py').read_text(encoding='utf-8')
        source = re.search(r"'(X4LAN_CONFIG = \{enabled = false\})\\n'", launcher)[1] + '\n'   # extension.py's config text
        lua = lua_runtime('nil')
        lua.execute(source)
        self.assertIsNone(lua.eval('X4LAN_NATIVE_GATE_DEFAULTS.apply(X4LAN_CONFIG)'))
        self.assertIsNone(lua.eval('X4LAN_CONFIG.native_gate_world_identities'))

    def test_native_gate_test_without_a_session_is_refused(self):
        lua = lua_runtime('{native_gate_test=true,slot="p1",port=1,token=""}')
        self.assertEqual(len(report(lua).errors), 1)
        with self.assertRaisesRegex(LuaError, 'without a lockstep session'):
            lua.execute('X4LAN_NATIVE_GATE_DEFAULTS.announce(X4LAN_CONFIG._native_gate_defaults)')
        self.assertTrue(any('ERROR DEFAULTS_REFUSED' in line for line in items(lua.globals().logs)))
        self.assertTrue(any('did not start' in line for line in notices(lua)))
        self.assertEqual(items(lua.globals().info), [])

    def test_the_bare_gate(self):
        lua = lua_runtime("{native_gate_test=true,native_gate_defaults=false,slot='p1',port=1234,token=string.rep('c',32)}")
        self.assertTrue(report(lua).bare)
        self.assertIsNone(lua.eval('X4LAN_CONFIG.native_gate_world_identities'))
        lua.execute('X4LAN_NATIVE_GATE_DEFAULTS.announce(X4LAN_CONFIG._native_gate_defaults)')
        self.assertTrue(any('DEFAULTS_OFF native_gate_defaults=false' in line for line in items(lua.globals().logs)))

    def test_a_session_gets_the_whole_stack_once(self):
        lua = lua_session()
        R = report(lua)
        self.assertEqual(len(R.applied), len(defaults.ON_KEYS) - 6)
        self.assertEqual(sorted(s[1] for s in items(R.skipped)), sorted(['native_gate_lookahead_max', 'native_gate_wire_crypto', 'native_gate_peer_window',
                                                                          'native_gate_peer_rendezvous_port', 'native_gate_adaptive_forward',
                                                                          'native_gate_p2p']))
        cfg = lua.globals().X4LAN_CONFIG
        self.assertEqual(items(cfg.native_gate_pilot_slots), ['00000000000ae79c', '000000000007a8fe'])
        self.assertEqual(items(cfg.native_gate_pilot_capture_source), ['stock', 'stock'])
        self.assertEqual(items(cfg.native_gate_pilot_device), [False, False])
        self.assertEqual(items(cfg.native_gate_pilot_window), [40, 72000])
        self.assertEqual(items(cfg.native_gate_ui_replay), defaults.TABLE['families'])
        self.assertEqual((cfg.native_gate_lookahead, cfg.native_gate_pilot_delay, cfg.native_gate_render_fps, cfg.native_gate_own_predict),
                         (1, 3, 240, 'present'))
        # Death and on foot arm together (deathfoot merged): death, bodies and slots are all on.
        self.assertTrue(cfg.native_gate_pilot_death)
        self.assertTrue(cfg.native_gate_pilot_foot_bodies)
        self.assertTrue(cfg.native_gate_pilot_foot_slots)
        # The loading file applied it; the probe applies it again and gets the same report.
        self.assertEqual(lua.eval('X4LAN_NATIVE_GATE_DEFAULTS.apply(X4LAN_CONFIG)==X4LAN_CONFIG._native_gate_defaults'), True)
        lua.execute('X4LAN_NATIVE_GATE_DEFAULTS.announce(X4LAN_CONFIG._native_gate_defaults)')
        logs = items(lua.globals().logs)
        self.assertEqual(sum('ERROR DEFAULT_SKIPPED' in line for line in logs), 6)
        # The info line leaves out the opt-in nobody configured (the peer window) and the key that only follows it:
        # every one-PC or relay session has those two, and players saw them as a warning at every start. So too what
        # every player's game leaves off by design (29 Nov: every hosted game of the rk22 kit showed "2 default
        # features are off - lookahead_max, wire_crypto"): wire crypto without a credential, the adaptive window's
        # bound under the fixed window. The log keeps all four DEFAULT_SKIPPED rows (above).
        info = items(lua.globals().info)
        self.assertEqual([line for line in info if 'default feature' in line], [])

    def test_one_players_log_may_be_thinner_than_anothers(self):
        """native_gate_log_rows is this PC's own (session.log_rows_line): the start's digest is the same with it."""
        plain = report(lua_session()).stack
        for value in ('hosted', 'full'):
            lua = lua_session(f",native_gate_log_rows='{value}'")
            self.assertEqual((report(lua).stack, lua.globals().X4LAN_CONFIG.native_gate_log_rows), (plain, value))

    def test_cross_os_defaults_stack_parity_and_platform_equiv_scoping(self):
        """Bucket 1 client-local keys never change R.stack; platform-equiv keys stay checked on Windows-to-Windows
        but are excluded in mixed-platform sessions so Native Linux hosts and Windows/Proton joiners agree at tick 0."""
        plain = report(lua_session()).stack
        local_off = lua_session(',native_gate_own_predict=false,native_gate_cpu_home=false,native_gate_radar_walk=false,native_gate_script_draws=false,native_gate_split_sides=\'hear\'')
        self.assertEqual(report(local_off).stack, plain)
        # Same-platform Windows-to-Windows: turning off portable_math MUST still differ in R.stack.
        win_bad = lua_session(',native_gate_portable_math=false')
        self.assertNotEqual(report(win_bad).stack, plain)
        # Mixed-platform: Native Linux host and Windows --mixed-platform joiner produce byte-for-byte equal R.stack.
        bpo = load('build_play_overlay_defaults_parity', 'tools/build_play_overlay.py')

        def combine(*groups):
            out, named = [], set()
            for g in groups:
                for item in g:
                    k = item.replace(' ', '').split('=', 1)[0]
                    if k not in named:
                        named.add(k)
                        out.append(item)
            return out

        win_sets = combine(bpo.MIXED_PLATFORM_SETS, bpo.MIXED_PLATFORM_WINDOWS_SETS)
        lin_sets = combine(bpo.MIXED_PLATFORM_SETS, bpo.MIXED_PLATFORM_WINDOWS_SETS, bpo.LINUX_NATIVE_SETS)
        win_lua = lua_session(',native_gate_render_fps=false,native_gate_render_motion=false,' + ','.join(win_sets))
        lin_lua = lua_session(',native_gate_render_fps=false,native_gate_render_motion=false,' + ','.join(lin_sets))
        self.assertEqual(report(win_lua).stack, report(lin_lua).stack)
        # Windows keeps Bucket 1 UX/portable-math ON; Linux keeps Bucket 2 re-enabled features ON.
        self.assertTrue(win_lua.globals().X4LAN_CONFIG.native_gate_portable_math)
        self.assertEqual(win_lua.globals().X4LAN_CONFIG.native_gate_own_predict, 'present')
        self.assertEqual(lin_lua.globals().X4LAN_CONFIG.native_gate_tick_dynamic, '20:120')
        self.assertTrue(lin_lua.globals().X4LAN_CONFIG.native_gate_ui_bulk_orders)
        self.assertTrue(lin_lua.globals().X4LAN_CONFIG.native_gate_ui_build_long)
        # Both configs pass check_gate_options with zero failures.
        base_cfg = SESSION + 'X4LAN_CONFIG.native_gate_render_fps = false\nX4LAN_CONFIG.native_gate_render_motion = false\n'
        for label, sets in (('win-mixed', win_sets), ('linux-native', lin_sets)):
            with self.subTest(side=label):
                _, fails = options.check(base_cfg + '\n'.join('X4LAN_CONFIG.' + s for s in sets) + '\n')
                self.assertEqual(fails, [], f'{label}: {fails}')

    def test_one_player_may_write_the_step_time_rows_alone(self):
        """native_gate_phase_summary is this PC's own (session.phase_rows_line): the start's digest is the same with it."""
        lua = lua_session(',native_gate_phase_summary=true')
        self.assertEqual((report(lua).stack, lua.globals().X4LAN_CONFIG.native_gate_phase_summary), (report(lua_session()).stack, True))

    def test_a_parked_host_keeps_the_stack_and_drops_the_extra_frames(self):
        plain = lua_session()
        for extra, every in ((',native_gate_parked=true', True), (',native_gate_parked=0', 0), (',native_gate_parked={slot=1,every=45}', 45),
                             (',native_gate_parked={slot=1}', True)):
            with self.subTest(extra=extra):
                lua = lua_session(extra)
                R, cfg = report(lua), lua.globals().X4LAN_CONFIG
                self.assertEqual(R.stack, report(plain).stack)   # the boot digest's stack: the same session
                self.assertEqual(items(R.applied), items(report(plain).applied))
                self.assertEqual(cfg.native_gate_parked, every)
                gone = ['native_gate_render_fps', 'native_gate_display_clock', 'native_gate_render_midstep', 'native_gate_ui_frames', 'native_gate_render_camera',
                        'native_gate_render_motion', 'native_gate_render_shots', 'native_gate_render_foot', 'native_gate_foot_predict', 'native_gate_walk_smooth', 'native_gate_foot_figure_pivot', 'native_gate_render_ahead']
                self.assertEqual(items(R.parked), gone)
                for key in gone:
                    self.assertIsNone(cfg[key], key)
                # the simulation's keys stay, also the render RNG split the camera's walk needs
                for key in ('native_gate_render_rng_split', 'native_gate_render_radar', 'native_gate_present_rng', 'native_gate_tick_hz'):
                    self.assertIsNotNone(cfg[key], key)
        # the launcher's line names a slot: every other client is as without it
        other = lua_session(',native_gate_parked={slot=2,every=0}')
        self.assertIsNone(other.globals().X4LAN_CONFIG.native_gate_parked)
        self.assertIsNone(report(other).parked)
        self.assertEqual(other.globals().X4LAN_CONFIG.native_gate_render_fps, 240)
        self.assertEqual(report(other).stack, report(plain).stack)
        bad = lua_session(",native_gate_parked={every=3}")
        self.assertIn('native_gate_parked must be', items(report(bad).errors)[0])

    def test_no_default_features_line_at_a_game_start(self):
        # the owner, 9 Dec: no default-features banner at a game's start, whatever was skipped and why; the log keeps it
        lua = lua_session(',native_gate_render_fps=false')
        lua.execute('X4LAN_NATIVE_GATE_DEFAULTS.announce(X4LAN_CONFIG._native_gate_defaults)')
        self.assertEqual([line for line in items(lua.globals().info) if 'default feature' in line], [])
        self.assertEqual([line for line in items(lua.globals().info) if 'DEFAULT_SKIPPED' in line or 'skipped' in line.lower()], [])
        logs = items(lua.globals().logs)
        self.assertTrue(any('DEFAULT_SKIPPED' in line and 'render_camera' in line for line in logs), logs)

    def test_explicit_values_win(self):
        lua = lua_session(",native_gate_render_fps=false,native_gate_pilot_death='off',native_gate_status_stride=1,native_gate_ui_guard=false")
        cfg, R = lua.globals().X4LAN_CONFIG, report(lua)
        self.assertIsNone(cfg.native_gate_render_fps)
        self.assertIsNone(cfg.native_gate_render_camera)   # needs render_fps
        self.assertIsNone(cfg.native_gate_pilot_death)
        self.assertIsNone(cfg.native_gate_pilot_respawn)
        self.assertEqual(cfg.native_gate_status_stride, 1)
        self.assertEqual(sorted(items(R.offlist)), ['native_gate_pilot_death', 'native_gate_render_fps', 'native_gate_ui_guard'])
        self.assertIn('native_gate_status_stride', items(R.explicit))
        # Without the guard its families and the foot (and with it the bodies and slots) are dropped loudly.
        self.assertNotIn('build', items(cfg.native_gate_ui_replay))
        skipped = {s[1]: s[2] for s in items(R.skipped)}
        self.assertEqual(skipped['native_gate_pilot_foot_slots'], 'needs native_gate_pilot_foot (off)')
        self.assertEqual(skipped['native_gate_ui_replay:build'], 'needs native_gate_ui_guard (off)')
        self.assertEqual(skipped['native_gate_pilot_foot'], 'needs native_gate_ui_guard (off)')
        self.assertEqual(skipped['native_gate_player_settings_per_slot'], 'needs native_gate_ui_replay with faction')

    def test_the_teleport_view_fix_can_be_switched_off(self):
        """native_gate_head_own_teleport=false: the defaults clear the key (absent = off), so the probe's arming of
        head_own must read absent as off (mode + 4): a '== false' test never saw it (0.27.1's off switch)."""
        probe = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        line = next(x for x in probe.splitlines() if 'gate.head_own((' in x)
        arg = re.search(r"\+\((cfg\.native_gate_head_own_teleport[^)]*)\)", line).group(1)
        for sets, mode in (('', 0), (',native_gate_head_own_teleport=false', 4)):
            lua = lua_session(sets)
            cfg = lua.globals().X4LAN_CONFIG
            self.assertEqual(lua.eval('function(cfg) return ' + arg + ' end')(cfg), mode, (sets, arg))
        self.assertNotIn('native_gate_head_own_teleport==false', probe)

    def test_load_clock_is_on_and_the_pace_debt_takes_a_window(self):
        cfg = lua_session().globals().X4LAN_CONFIG
        self.assertIs(cfg.native_gate_body_clock_load, True)
        self.assertIsNone(cfg.native_gate_pace_debt)
        lua = lua_session(",native_gate_body_clock_load=false,native_gate_pace_debt={10,20,'p2'}")
        cfg = lua.globals().X4LAN_CONFIG
        self.assertIsNone(cfg.native_gate_body_clock_load)
        self.assertIn('native_gate_body_clock_load', items(report(lua).offlist))
        self.assertEqual(items(cfg.native_gate_pace_debt), [10, 20, 'p2'])

    def test_scene_anchors_are_independent_of_local_foot_look(self):
        for extra, expected in ((',native_gate_foot_look_sum=false', 'latch'),
                                (',native_gate_foot_look_sum=true', 'latch'),
                                (',native_gate_foot_look_sum=true,native_gate_foot_look_spread=true', 'latch'),
                                (",native_gate_view_scenes_anchor='native'", 'native')):
            with self.subTest(extra=extra):
                cfg = lua_session(extra).globals().X4LAN_CONFIG
                self.assertTrue(cfg.native_gate_view_scenes)
                self.assertEqual(cfg.native_gate_view_scenes_anchor, expected)

    def test_death_and_foot_arm_together(self):
        lua = lua_session(',native_gate_pilot_foot_bodies=true')
        cfg, R = lua.globals().X4LAN_CONFIG, report(lua)
        skipped = {s[1]: s[2] for s in items(R.skipped)}
        for key in ('native_gate_pilot_death', 'native_gate_pilot_respawn', 'native_gate_pilot_foot_slots'):
            self.assertNotIn(key, skipped)
        self.assertTrue(cfg.native_gate_pilot_death and cfg.native_gate_pilot_respawn and cfg.native_gate_pilot_foot_slots)

    def test_a_game_with_open_drop_in_slots_keeps_the_spread_census(self):
        # native_gate_world_hash_join is set in every play session with an open slot (build_play_overlay); the 0.23 public game
        # read its census in one step (a ~1 s stall every 1800 ticks) because the spread was skipped beside it.
        lua = lua_session(',native_gate_join=true,native_gate_world_hash_join=true')
        cfg, R = lua.globals().X4LAN_CONFIG, report(lua)
        skipped = {s[1]: s[2] for s in items(R.skipped)}
        self.assertNotIn('native_gate_world_hash_spread', skipped)
        self.assertEqual((cfg.native_gate_world_hash_spread, cfg.native_gate_world_hash_join), (1800, True))

    def test_adaptive_and_its_exclusions(self):
        lua = lua_session(",native_gate_lookahead='adaptive'")
        cfg, R = lua.globals().X4LAN_CONFIG, report(lua)
        # Render frames run under protocol 5 as well (their gap over the adaptive permits): on, with camera and motion.
        self.assertEqual((cfg.native_gate_lookahead_max, cfg.native_gate_pilot_delay, cfg.native_gate_render_fps, cfg.native_gate_render_camera),
                         (4, None, 240, 'extrapolate'))
        skipped = {s[1]: s[2] for s in items(R.skipped)}
        self.assertNotIn('native_gate_render_fps', skipped)
        for key in ('native_gate_pilot_delay', 'native_gate_wire_crypto', 'native_gate_peer_window'):
            self.assertIn('protocol 5', skipped[key], key)
        self.assertEqual(items(R.errors), [])

    def test_refused_explicit_combinations(self):
        for extra, why in ((",native_gate_lookahead='adaptive',native_gate_wire_crypto='x4c1:a:b'", 'protocol 5'),
                           (",native_gate_wire_crypto='x4c1:a:b',native_gate_peer_window=1", 'refuses --peer-window with --wire-crypto')):
            lua = lua_session(extra)
            self.assertIn(why, items(report(lua).errors)[0])
            with self.assertRaises(LuaError):
                lua.execute('X4LAN_NATIVE_GATE_DEFAULTS.announce(X4LAN_CONFIG._native_gate_defaults)')

    def test_without_the_protocol_3_wire_or_the_plan_the_players_stack_is_skipped_loudly(self):
        lua = lua_runtime("{native_gate_test=true,slot='p1',port=1234,token=string.rep('c',32)}")
        skipped = {s[1]: s[2] for s in items(report(lua).skipped)}
        self.assertEqual(skipped['native_gate_player_identity'], 'needs native_gate_player_identity_plan')
        self.assertEqual(skipped['native_gate_lookahead'], 'needs the protocol 3 input wire (native_gate_clients)')
        self.assertIn('native_gate_ui_replay', skipped)
        self.assertTrue(lua.eval('X4LAN_CONFIG.native_gate_world_identities'))

    def test_python_applies_what_lua_applies(self):
        for extra_lua, extra_text in (('', ''), (",native_gate_lookahead='adaptive'", "X4LAN_CONFIG.native_gate_lookahead = 'adaptive'\n"),
                                      (',native_gate_pilot_fire=false,native_gate_ui_guard={"flight","missions"}',
                                       "X4LAN_CONFIG.native_gate_pilot_fire = false\nX4LAN_CONFIG.native_gate_ui_guard = {'flight','missions'}\n"),
                                      (',native_gate_pilot_foot_slots=true', 'X4LAN_CONFIG.native_gate_pilot_foot_slots = true\n')):
            with self.subTest(extra=extra_text):
                lua = lua_session(extra_lua)
                values, rep = defaults.apply(defaults.parse(SESSION.replace('@X4LANE_CLIENTS@', '2') + extra_text))
                self.assertEqual(items(report(lua).applied), rep['applied'])
                self.assertEqual([s[1] for s in items(report(lua).skipped)], [s[0] for s in rep['skipped']])
                D = lua.globals().X4LAN_NATIVE_GATE_DEFAULTS
                for key in rep['applied']:
                    self.assertEqual(D.canon(lua.globals().X4LAN_CONFIG[key]), lua.eval('X4LAN_NATIVE_GATE_DEFAULTS.canon(' + values[key] + ')'), key)


class LoudTests(unittest.TestCase):
    def test_a_growing_degraded_counter_is_an_error_row_in_the_log_only(self):
        lua = lua_runtime('nil')
        lua.execute('W=X4LAN_NATIVE_GATE_DEFAULTS.watcher()')
        line = lua.globals().W.line
        self.assertEqual(len(line('ENGINE_RNG', 60, 'installed=1 keyed=5 unmapped=0 fallback=0 failures=0')), 0)
        self.assertEqual(len(line('ENGINE_RNG', 120, 'installed=1 keyed=9 unmapped=2 fallback=0 failures=0')), 1)
        self.assertEqual(len(line('ENGINE_RNG', 180, 'installed=1 keyed=9 unmapped=2 fallback=0 failures=0')), 0)   # no growth
        self.assertEqual(len(line('ENGINE_RNG', 240, 'installed=1 keyed=9 unmapped=3 fallback=1 rid_failures=1')), 3)
        logs = items(lua.globals().logs)
        self.assertTrue(any('ERROR DEGRADED status=ENGINE_RNG unmapped=2 (+2) tick=120' in l for l in logs))
        self.assertTrue(any('rid_failures=1' in l for l in logs))
        self.assertEqual(items(lua.globals().info), [])   # no in-game line (user, 3 Nov): the rows are in the log
        # The UI families' composite and the guard (which shows its own info line).
        line('UI_TRADE_STATUS', 120, 'ui_trade=armed refused=0 lua=4/3/1/0 view=x')
        line('UI_GUARD_STATUS', 120, 'ui_guard=armed refused=2 lost=0')
        logs = items(lua.globals().logs)
        self.assertTrue(any('UI_TRADE_STATUS lua_skipped=1' in l for l in logs))
        self.assertTrue(any('UI_GUARD_STATUS refused=2' in l for l in logs))
        self.assertFalse(any('ui guard' in i for i in items(lua.globals().info)))

    def test_the_radar_lists_unnamed_zones_are_a_level_not_a_degraded_counter(self):
        # 4 Dec, the user's 60 Hz game: one ERROR DEGRADED row a second (+6,600) once the player was in a field. Synthetic (rows by hand).
        lua = lua_runtime('nil')
        lua.execute('W=X4LAN_NATIVE_GATE_DEFAULTS.watcher()')
        line = lua.globals().W.line
        new = 'mode=sort armed=1 sorts=%d settles=%d sectors=9 moved=7 unnamed=%d order=00aa permuted=0 stage=armed failures=0 unnamed_now=110 sort_us=%d/412'
        old = 'mode=sort armed=1 sorts=%d settles=%d sectors=9 moved=7 unmapped=%d order=00aa permuted=0 stage=armed failures=0'
        for tick in (60, 120, 180):
            self.assertEqual(len(line('GRAVIDAR_WIDE', tick, new % (tick, tick, tick * 110, tick * 300))), 0)
            self.assertEqual(len(line('GRAVIDAR_WIDE', tick, old % (tick, tick, tick * 110))), 0)   # an older gate's row
        self.assertFalse(any('DEGRADED' in l for l in items(lua.globals().logs)))
        # Its faults stay loud, and so does 'unmapped' in every other row.
        self.assertEqual(len(line('GRAVIDAR_WIDE', 240, new.replace('failures=0', 'failures=1') % (240, 240, 26400, 72000))), 1)
        self.assertEqual(len(line('FIND_ORDER', 240, 'armed=1 calls=9 unmapped=1')), 1)
        self.assertTrue(any('ERROR DEGRADED status=GRAVIDAR_WIDE failures=1 (+1) tick=240' in l for l in items(lua.globals().logs)))

    def test_a_shape_the_octree_store_did_not_take_is_no_warning(self):
        lua = lua_runtime('nil')
        lua.execute('W=X4LAN_NATIVE_GATE_DEFAULTS.watcher()')
        line = lua.globals().W.line
        for row in ('PERF_ENGINE', 'PERF_REST', 'PERF_MODULES'):
            self.assertEqual(len(line(row, 60, 'octs=2 octs_offered=291 octs_apart=0 octs_refused=2')), 0)
        self.assertEqual(len(line('PERF_ENGINE', 120, 'octs=2 octs_refused=2 par_refused=1')), 1)   # every other one is
        self.assertEqual(len(line('PERF_ENGINE', 180, 'pe=on sown_nw_refused=1 pe_left_out=3')), 1)

    def test_a_skipped_load_set_is_an_error_row(self):
        # More objects at load than the gate notes: no load-created object gets an identity (16 Nov: parted from tick 23).
        lua = lua_runtime('nil')
        lua.execute('W=X4LAN_NATIVE_GATE_DEFAULTS.watcher()')
        line = lua.globals().W.line
        self.assertEqual(len(line('CREATED_IDENTITIES', 1, 'armed=1 load_assigned=365 load_skipped=0')), 0)
        self.assertEqual(len(line('CREATED_IDENTITIES', 2, 'armed=1 load_assigned=0 load_skipped=1')), 1)
        self.assertTrue(any('ERROR DEGRADED status=CREATED_IDENTITIES load_skipped=1 (+1) tick=2' in l for l in items(lua.globals().logs)))

    def test_a_stop_names_its_reason(self):
        lua = lua_runtime('nil')
        lua.execute("X4LAN_NATIVE_GATE_DEFAULTS.stop_notice(163,'slot=2 ship_lost')")
        self.assertTrue(any('ERROR SESSION_STOPPED reason=163 (pilot death) why=slot=2 ship_lost' in l for l in items(lua.globals().logs)))
        self.assertIn('pilot death', notices(lua)[0])
        self.assertEqual(items(lua.globals().info), [])
        lua.execute('X4LAN_NATIVE_GATE_DEFAULTS.stop_notice(1)')
        self.assertFalse(any('reason=1 (' in l and 'ERROR' in l for l in items(lua.globals().logs)))

    def test_the_stop_reasons_are_the_registrys(self):
        registry = (ROOT/'docs/LOCKSTEP-REGISTRY.txt').read_text(encoding='utf-8')
        codes = {int(c) for c in re.findall(r'^  (1\d\d) [A-Z_]+', registry, re.M)}
        lua = lua_runtime('nil')
        named = {int(k) for k in lua.globals().X4LAN_NATIVE_GATE_DEFAULTS.STOP_REASONS.keys()}
        self.assertEqual(sorted(codes - named), [])

    def test_notices_are_log_rows_never_on_the_screen(self):
        # NO BANNERS (owner 19 Dec 2026 12:10): at the start menu and in game a notice is a NOTICE_LOG row; nothing waits.
        lua = lua_runtime('nil')
        lua.execute("menu=true;X4LAN_NATIVE_GATE_DEFAULTS.notice('first')")
        lua.execute('X4LAN_NATIVE_GATE_DEFAULTS.flush_notices(false);X4LAN_NATIVE_GATE_DEFAULTS.flush_notices(true)')
        lua.execute("menu=false;X4LAN_NATIVE_GATE_DEFAULTS.notice('second')")
        self.assertEqual(items(lua.globals().info), [])
        self.assertEqual(notices(lua), ['first', 'second'])
        self.assertEqual(lua.eval('#X4LAN_NATIVE_GATE_DEFAULTS.pending'), 0)


# The probe on a gate mock that grants every arming (function()return 1 end) and refuses the boot (code 10), with the
# session config of the live-test spec and the overlay's UI files in their order.
PROBE_HARNESS = '''
  hashed={};logs={};info={};boots=0;is_menu=true
  state={active=1,boot_phase=0,issued=0,report_tick=0,rng='0'}
  X4LAN_SHA256={digest=function(data) hashed[#hashed+1]=data;return string.rep('b',64) end}
  gate=setmetatable({boot=function() boots=boots+1;return BOOT or 10 end,poll=function() return state end,sha256=false,
    step_driver=function() return 0 end,   -- the UI move is not split (X4MP_PIPE_HUD off): the probe steps itself
    stop=function() state.active=0;return 1 end,load_requested=function() state.boot_phase=1;return 1 end,
    world_capture_nav_v2=function(tick) return 'tick='..tick..' state=WORLD_IMPORTED_2:'..tick end},
    {__index=function(t,k) return function() return 1,'ok' end end})
  package.loadlib=function(path) assert(not path:find('fixedtick'));return function() return gate end end
  local ffi={cdef=function() end,typeof=function() return true end,string=function(s) return s end,new=function() return {} end,
    C={GetSaveFolderPath=function() return 'fake/45841/save' end,GetCurrentGameTime=function() return 7 end,
      IsStartmenu=function() return is_menu end,ReloadSaveList=function() end,IsSaveListLoadingComplete=function() return true end,
      ShowInfoLine=function(text) info[#info+1]=text end}}
  require=function(name) assert(name=='ffi');return ffi end
  DebugError=function(s) logs[#logs+1]=s end
  RegisterEvent=function() end
  SetScript=function(name,fn) update=fn end
  GetSaveList=function() return {{filename='save_009'}} end
  LoadGame=function() end
'''
SESSION_LUA = ("{native_gate_test=true,test_profile='45841',slot='p1',port=12345,token=string.rep('c',32),native_gate_clients=2,"
               "native_gate_player_identity_plan={mode='coop',occupied='player',reputation='mirror',slots={{faction='player',ship='00000000000ae79c'},"
               "{faction='player',ship='000000000007a8fe'}},tick=20,version=1}%s}")
# The default stack's UI files as the overlays load them (native_gate_defaults.UI_FILES): the mission bot's module and
# rule files after the UI replay core.
UI_FILES = (('native_gate_defaults.lua', 'native_gate_inputs_core.lua', 'native_gate_map_fresh_core.lua', 'native_gate_player_identity_core.lua', 'native_gate_player_identity.lua',
             'native_gate_ui_replay_core.lua', 'native_gate_mission_bot.lua') +
            tuple(path.name for path in sorted(DEV.glob('native_gate_bot_*.lua'))) +
            ('native_gate_ui_build_core.lua', 'native_gate_ui_inventory_core.lua', 'native_gate_chat_core.lua',
              'native_gate_chat.lua'))


class ProbeTests(unittest.TestCase):
    def probe(self, extra='', files=UI_FILES):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('X4LAN_CONFIG=' + SESSION_LUA % extra)
        lua.execute(PROBE_HARNESS)
        for name in files:
            lua.execute((DEV/name).read_text(encoding='utf-8'))
        return lua

    def test_the_live_spec_session_arms_the_whole_stack_up_to_the_boot(self):
        lua = self.probe()
        lua.execute(PROBE)
        lua.execute('update()')
        logs = items(lua.globals().logs)
        self.assertFalse(any('CONFIG_REFUSED' in l for l in logs), logs[-3:])
        self.assertEqual([l[l.index('DEFAULTS version='):] for l in logs if 'DEFAULTS version=' in l], ['DEFAULTS version=1 applied=416 explicit=0 off=0 skipped=6'])
        for row in ('STEP_WATCH_ARMED threshold_ms=2000', 'RENDER_FRAMES_ARMED fps=240', 'RENDER_CAMERA_ARMED mode=extrapolate', 'TICK_RATE_ARMED hz=30', 'PLAYER_IDENTITY BOUND slot=p1 mode=coop slots=2'):
            self.assertTrue(any(row in l for l in logs), row)
        # The stack joins the boot digest; the refused boot is loud: an ERROR row and an info line with the reason.
        boot = [h for h in items(lua.globals().hashed) if h.startswith('SNAPSHOT_BYTES_1|')]
        self.assertEqual(len(boot), 1)
        self.assertIn('|DEFAULTS_1|' + 'b'*64, boot[0])
        self.assertTrue(logs[-2].endswith('ERROR REFUSED code=10 stage=1'), logs[-2:])   # then its NOTICE_LOG row
        self.assertTrue(any('refused code=10 stage=1 (start refused)' in i for i in notices(lua)))
        self.assertEqual(items(lua.globals().info), [])

    def test_the_start_seat_settle_is_on_by_default_and_can_be_turned_off(self):
        # Synthetic: the probe's arming of gate.pilot_seat_settle on the gate mock; no X4. Armed by default, not armed (the
        # gate's own default: off) when the session sets it false or 'off', and no notice line about it either way.
        for extra, expected in (('', [1]), (',native_gate_pilot_seat_settle=false', []), (",native_gate_pilot_seat_settle='off'", [])):
            with self.subTest(extra=extra):
                lua = self.probe(extra)
                lua.execute('settle={};gate.pilot_seat_settle=function(on) settle[#settle+1]=on;return 1 end')
                lua.execute(PROBE)
                lua.execute('update()')
                logs = items(lua.globals().logs)
                self.assertFalse(any('CONFIG_REFUSED' in l for l in logs), [l for l in logs if 'CONFIG_REFUSED' in l][:1])
                self.assertEqual(items(lua.globals().settle), expected)
                self.assertFalse(any('settle' in i.lower() for i in items(lua.globals().info)))

    def test_a_parked_host_arms_without_the_extra_frames(self):
        # Synthetic: the probe's own option logic on a gate mock that grants every arming; no X4.
        for extra, every in ((',native_gate_parked={slot=1}', 30), (',native_gate_parked={slot=1,every=0}', 0), (',native_gate_parked=true', 30)):
            with self.subTest(extra=extra):
                lua = self.probe(extra)
                lua.execute(PROBE)
                lua.execute('update()')
                logs = items(lua.globals().logs)
                self.assertFalse(any('CONFIG_REFUSED' in l for l in logs), [l for l in logs if 'CONFIG_REFUSED' in l][:1])
                self.assertEqual([l[l.index('DEFAULTS version='):] for l in logs if 'DEFAULTS version=' in l], ['DEFAULTS version=1 applied=416 explicit=0 off=0 skipped=6'])
                self.assertTrue(any('DEFAULTS_PARKED off=12 keys=native_gate_render_fps,native_gate_display_clock,native_gate_render_midstep,native_gate_ui_frames,'
                                    'native_gate_render_camera,native_gate_render_motion,native_gate_render_shots,native_gate_render_foot,native_gate_foot_predict,native_gate_walk_smooth,native_gate_foot_figure_pivot,native_gate_render_ahead' in l
                                    for l in logs))
                self.assertTrue(any(l.endswith('PARKED_ARMED every=%d' % every) for l in logs))
                for row in ('RENDER_FRAMES_ARMED', 'RENDER_MIDSTEP_ARMED', 'UI_FRAMES_ARMED', 'RENDER_CAMERA_ARMED'):
                    self.assertFalse(any(row in l for l in logs), row)
                self.assertTrue(any('TICK_RATE_ARMED hz=30' in l for l in logs))
                # the same boot data as every other client: the stack's digest is taken before the keys leave
                boot = [h for h in items(lua.globals().hashed) if h.startswith('SNAPSHOT_BYTES_1|')]
                plain = self.probe()
                plain.execute(PROBE)
                plain.execute('update()')
                self.assertEqual(boot, [h for h in items(plain.globals().hashed) if h.startswith('SNAPSHOT_BYTES_1|')])
        # another client of the same session: as without the line
        lua = self.probe(',native_gate_parked={slot=2}')
        lua.execute(PROBE)
        lua.execute('update()')
        logs = items(lua.globals().logs)
        self.assertTrue(any('RENDER_FRAMES_ARMED fps=240' in l for l in logs))
        self.assertFalse(any('PARKED' in l for l in logs))

    def test_without_the_defaults_module_the_probe_refuses(self):
        lua = self.probe(files=())
        with self.assertRaisesRegex(LuaError, 'native gate defaults missing'):
            lua.execute(PROBE)
        self.assertEqual(lua.globals().boots, 0)
        self.assertTrue(any('ERROR DEFAULTS_MISSING' in l for l in items(lua.globals().logs)))
        self.assertEqual(items(lua.globals().info), [])   # the ERROR row only (NO BANNERS)
        # The bare gate says so and runs without the module: nothing is defaulted (here not even the hash scope).
        lua = self.probe(',native_gate_defaults=false', files=())
        with self.assertRaisesRegex(LuaError, 'invalid gate hash scope'):
            lua.execute(PROBE)
        self.assertTrue(any('DEFAULTS_OFF native_gate_defaults=false' in l for l in items(lua.globals().logs)))

    def test_a_config_the_probe_refuses_is_a_log_row(self):
        lua = self.probe(",native_gate_hash='other'")
        with self.assertRaisesRegex(LuaError, 'invalid gate hash scope'):
            lua.execute(PROBE)
        self.assertTrue(any('ERROR CONFIG_REFUSED' in l and 'invalid gate hash scope' in l for l in items(lua.globals().logs)))
        self.assertTrue(any('did not start - invalid gate hash scope' in i for i in notices(lua)))
        self.assertEqual(items(lua.globals().info), [])

    def test_refused_defaults_never_boot(self):
        lua = self.probe(",native_gate_lookahead='adaptive',native_gate_wire_crypto='x4c1:a:b'")
        with self.assertRaisesRegex(LuaError, 'defaults refused'):
            lua.execute(PROBE)
        self.assertEqual(lua.globals().boots, 0)

    def test_a_frame_error_stops_with_a_log_row(self):
        # The bare gate (a minimal mock): a schema the gate does not report fails the first admitted frame.
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute("X4LAN_CONFIG={native_gate_defaults=false,native_gate_test=true,test_profile='45841',slot='p1',native_gate_hash='clock',"
                    "native_gate_snapshot_sha=string.rep('a',64),port=12345,token=string.rep('c',32),native_gate_rng_schema=2}")
        lua.execute(PROBE_HARNESS.replace("{__index=function(t,k) return function() return 1,'ok' end end}", '{}'))
        lua.execute((DEV/'native_gate_defaults.lua').read_text(encoding='utf-8'))
        lua.execute(PROBE)
        lua.execute('BOOT=0;update();state.boot_phase=3;state.issued=1;is_menu=false;update()')
        logs = items(lua.globals().logs)
        self.assertTrue(any('ERROR' in l and 'native RNG schema mismatch' in l for l in logs), logs[-4:])
        # the player reads the session's end in plain words (mp_menu's session end); the technical reason is the log's
        self.assertEqual(items(lua.globals().info), [])
        info = notices(lua)
        self.assertTrue(any('The multiplayer session has ended - This game ran into something' in i for i in info), info)
        self.assertFalse(any('native RNG schema mismatch' in i for i in info), info)
        self.assertTrue(any('SESSION_ENDED slot=p1 cause=error reason=0 ' in l for l in logs), logs[-6:])


class CheckerTests(unittest.TestCase):
    def test_an_empty_session_config_validates_to_the_full_stack(self):
        options_bits, failures, rep = options.check_report(SESSION)
        self.assertEqual(failures, [])
        self.assertEqual(len(rep['applied']), len(defaults.ON_KEYS) - 6)
        text, _ = defaults.effective(SESSION)
        for key in rep['applied']:
            self.assertRegex(text, r'X4LAN_CONFIG\.' + key + r' = ')
        self.assertGreater(options_bits, 0)

    def test_explicit_off_keys_still_validate(self):
        for key in ('native_gate_world_identities', 'native_gate_pilot_stock', 'native_gate_ui_guard', 'native_gate_render_rng_split',
                    'native_gate_view_points', 'native_gate_serial_pathing'):
            with self.subTest(key=key):
                self.assertEqual(options.check(SESSION + f'X4LAN_CONFIG.{key} = false\n')[1], [])
        failures = options.check(SESSION + "X4LAN_CONFIG.native_gate_lookahead = 'adaptive'\nX4LAN_CONFIG.native_gate_wire_crypto = 'x4c1:a:b'\n")[1]
        self.assertTrue(any(f['rule'].startswith('defaults: ') for f in failures))
        # Bodies and the death module both set explicitly: compatible since the deathfoot merge.
        self.assertEqual(options.check(SESSION + 'X4LAN_CONFIG.native_gate_pilot_foot_bodies = true' + chr(10) + 'X4LAN_CONFIG.native_gate_pilot_death = true' + chr(10))[1], [])
        self.assertEqual(options.check(SESSION + 'X4LAN_CONFIG.native_gate_pilot_foot_bodies = true' + chr(10))[1], [])

    def test_a_bare_or_non_session_config_is_checked_as_written(self):
        bare = SESSION + 'X4LAN_CONFIG.native_gate_defaults = false\n'
        self.assertEqual(defaults.effective(bare)[0], bare)
        self.assertEqual(options.check(bare)[0], 0)
        fragment = 'X4LAN_CONFIG.native_gate_world_identities = true\n'
        self.assertEqual(defaults.effective(fragment)[0], fragment)


class BuilderTests(unittest.TestCase):
    BASE = '''X4LAN_CONFIG.enabled = false
X4LAN_CONFIG.native_gate_test = true
X4LAN_CONFIG.native_gate_hash = "battle"
X4LAN_CONFIG.test_profile = "45841"
X4LAN_CONFIG.host = "127.0.0.1"
X4LAN_CONFIG.port = @X4LANE_PORT@
X4LAN_CONFIG.token = "@X4LANE_TOKEN@"
X4LAN_CONFIG.slot = "@X4LANE_SLOT@"
X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@
'''

    def overlay(self, root, name, *extra):
        base = root/'base'
        if not base.exists():
            for d in ('ui', 'native', 'md'):
                (base/d).mkdir(parents=True)
            (base/'ui/config.lua.append').write_text(self.BASE)
            (base/'ui/native_gate_probe.lua').write_text('-- probe\n')
            (base/'native/x4lan_gate_64.dll').write_bytes(b'dll')
            (base/'ui.xml.files').write_text('ui/native_gate_probe.lua\n')
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            players.main(['overlay', '--base', str(base), '--out', str(root/name), '--probe', str(DEV/'native_gate_probe.lua'),
                          '--players', '2', '--mode', 'coop', '--source', 'stock', *extra])
        return root/name, out.getvalue()

    def test_defaults_only_writes_the_session_and_the_plan(self):
        with tempfile.TemporaryDirectory() as d:
            out, notes = self.overlay(Path(d), 'a', '--defaults-only')
            text = (out/'ui/config.lua.append').read_text()
            own = [line for line in text.splitlines() if line.startswith('X4LAN_CONFIG.') and line not in self.BASE.splitlines()]
            self.assertEqual([line.split(' = ')[0] for line in own], ['X4LAN_CONFIG.native_gate_player_identity_plan'])
            files = (out/'ui.xml.files').read_text().split()
            self.assertEqual(files[0], 'ui/native_gate_defaults.lua')
            self.assertEqual(files[-1], 'ui/native_gate_probe.lua')
            for name in defaults.UI_FILES + defaults.MD_FILES + tuple(defaults.MD_PATCHES):
                self.assertTrue((out/name).is_file(), name)
            self.assertIn('<diff>', (out/'md/playerreputation.xml').read_text(encoding='utf-8'))
            self.assertEqual(options.check(text)[1], [])
            self.assertIn('SESSION DEFAULTS: 3 lines written', notes)
            # The flags the defaults set are refused with --defaults-only.
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
                self.overlay(Path(d), 'b', '--defaults-only', '--death')

    def test_a_built_run_writes_its_overrides_and_turns_off_what_it_leaves_out(self):
        with tempfile.TemporaryDirectory() as d:
            out, notes = self.overlay(Path(d), 'c', '--present', '--ui-replay', '--ui-guard', '--fire', 'record', '--death')
            text = (out/'ui/config.lua.append').read_text()
            values = defaults.parse(text)
            for key in ('native_gate_pilot_stock', 'native_gate_pilot_slots', 'native_gate_pilot_present', 'native_gate_pilot_fire', 'native_gate_actor_diag'):
                self.assertNotIn(key, values, key)    # equal to the defaults: left out
            self.assertEqual(values['native_gate_ui_replay'], 'true')
            self.assertEqual(values['native_gate_world_hash_stride'], '18000')
            for key in ('native_gate_pilot_foot', 'native_gate_pilot_respawn', 'native_gate_hit_claims', 'native_gate_own_predict'):
                self.assertEqual(values[key], 'false', key)
            self.assertEqual(options.check(text)[1], [])
            self.assertIn('off in this run: ', notes)

    def test_the_base_builder_ships_the_module_and_says_when_it_is_bare(self):
        builder = load('build_native_gate_overlay_defaults', 'tools/dev/build_native_gate_overlay.py')
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            dll = root/'gate.dll'
            dll.write_bytes(b'dll')
            fixed = root/'fixed.dll'
            fixed.write_bytes(b'dll')
            out = root/'clock'
            argv = ['build', '--gate-dll', str(dll), '--fixedtick-dll', str(fixed), '--mode', 'clock', '--out', str(out)]
            with mock.patch('sys.argv', argv), contextlib.redirect_stdout(io.StringIO()) as printed:
                builder.main()
            self.assertIn('DEFAULTS_OFF', printed.getvalue())
            self.assertEqual((out/'ui.xml.files').read_text().split()[0], 'ui/native_gate_defaults.lua')
            self.assertTrue((out/'ui/config.lua.append').read_text().startswith('X4LAN_CONFIG.native_gate_defaults = false  -- a fixed-tick boot'))


if __name__ == '__main__':
    unittest.main()
