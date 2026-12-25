"""Automated Native Linux probe coverage, nil-safety, and 634655 build-table audit tests.

Verifies:
1. tools/build_play_overlay.py's LINUX_NATIVE_SETS + tools/dev/native_gate_defaults.lua
   pass tools/dev/check_gate_options.py cleanly for both 2P coop and 2P factions configs.
2. Every gate.<method> called during a full 2P coop and 2P factions lifecycle (start-menu
   boot, identity setup/fold at ticks 20..30, pilot window open at tick 40, status/slow/census
   strides through tick 3600, and STOP teardown) exists in the live exported method set of
   libx4lan_gate_64.so (verified directly via LuaJIT when the .so is present) or is cleanly
   guarded against nil — with ZERO Lua runtime errors and all Slice 2D-1..2D-4 gameplay
   modules actually armed.
3. Every VA macro added across Slices 2D-1..2D-4 maps cleanly through LX()/X4P() into
   src/native/engine/x4/build_table_linux.h's x4lb1_forward segments (0 unmapped).
"""
import importlib.util
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
GATE_C = ROOT / 'src/native/engine/linux/gate_linux.c'
GATE_SO = ROOT / '.local/native-lockstep/linux/libx4lan_gate_64.so'
BUILD_TABLE_H = ROOT / 'src/native/engine/x4/build_table_linux.h'

SLICE_2D_HEADERS = (
    ROOT / 'src/native/engine/linux/gate_pilot_slots.h',
    ROOT / 'src/native/engine/linux/gate_pilot_inputs.h',
    ROOT / 'src/native/engine/linux/gate_pilot_stock.h',
    ROOT / 'src/native/engine/linux/gate_pilot_present.h',
    ROOT / 'src/native/engine/linux/gate_pilot_weapons.h',
    ROOT / 'src/native/engine/linux/gate_ui_replay.h',
    ROOT / 'src/native/engine/linux/gate_pilot_lifecycle.h',
    ROOT / 'src/native/engine/linux/gate_join.h',
    ROOT / 'src/native/engine/linux/gate_parked.h',
    ROOT / 'src/native/engine/linux/gate_move_rng.h',
    ROOT / 'src/native/engine/linux/gate_turret_boot.h',
    ROOT / 'src/native/engine/linux/gate_view_events.h',
    ROOT / 'src/native/engine/linux/gate_nav_local_hold.h',
    ROOT / 'src/native/engine/linux/gate_ship_sound_rng.h',
    ROOT / 'src/native/engine/linux/gate_present_rng.h',
    ROOT / 'src/native/engine/linux/gate_view_points.h',
    ROOT / 'src/native/engine/linux/gate_ship_bodies.h',
    ROOT / 'src/native/engine/linux/gate_gate_sweep.h',
)

RUST_BRIDGE_METHODS = {
    'host_switch',
    'perf_status',
    'selftest',
    'steam_rich_presence',
    'steam_rich_presence_clear',
}


def _load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _gate_c_exports():
    src = GATE_C.read_text(encoding='utf-8')
    c_methods = set(re.findall(r'METHOD(?:_AS)?\(\s*([a-zA-Z0-9_]+)', src))
    c_methods.discard('name')
    c_methods |= set(re.findall(r'"([a-zA-Z0-9_]+)"\s*,\s*lua_[a-zA-Z0-9_]+', src))
    return c_methods | RUST_BRIDGE_METHODS


def _gate_c_boot_mask():
    src = re.sub(r'/\*.*?\*/', '', GATE_C.read_text(encoding='utf-8'), flags=re.S)
    defs = {}
    for m in re.finditer(r'#define\s+(LX_BOOT_[A-Z0-9_]+)\s+((?:[^\n\\]|\\\r?\n)+)', src):
        defs[m.group(1)] = m.group(2).replace('\\\r\n', ' ').replace('\\\n', ' ')
    expr = defs['LX_BOOT_OPTIONS']
    for _ in range(8):
        for k, v in defs.items():
            expr = re.sub(r'\b' + k + r'\b', f'({v})', expr)
        expr = re.sub(r'(\d+)ull\b', r'\1', expr, flags=re.I)
    return int(eval(expr, {'__builtins__': {}}, {}))


def _gate_c_poll_fields():
    src = GATE_C.read_text(encoding='utf-8')
    start = src.index('static int lua_poll(')
    end = src.index('\nstatic int ', start + 10)
    body = src[start:end]
    fields = set(re.findall(r'FIELD\(([a-zA-Z0-9_]+)\)', body))
    fields |= set(re.findall(r'NUMBER\("([a-zA-Z0-9_]+)"', body))
    fields |= set(re.findall(r'p_lua_setfield\(L,\s*-2,\s*"([a-zA-Z0-9_]+)"', body))
    fields |= {'inputs', 'inputs_tick'}
    return fields


def _query_live_so_methods():
    """Load the built ELF64 libx4lan_gate_64.so in LuaJIT (natively on Linux, or via WSL Ubuntu-24.04 on Windows)."""
    if not GATE_SO.is_file():
        return None
    lua_snippet = (
        'local fn = assert(package.loadlib(arg[1], "luaopen_x4lan_gate")) '
        'local g = fn() '
        'for k, v in pairs(g) do if type(v) == "function" then print(k) end end'
    )
    if os.name == 'posix' and shutil.which('luajit'):
        r = subprocess.run(['luajit', '-e', lua_snippet, str(GATE_SO)], capture_output=True, text=True, timeout=20)
        if r.returncode == 0:
            return {line.strip() for line in r.stdout.splitlines() if line.strip()}
    elif os.name == 'nt' and shutil.which('wsl'):
        wsl_path = '/mnt/' + GATE_SO.drive[0].lower() + GATE_SO.as_posix()[2:]
        lua_code = (
            f'local fn = assert(package.loadlib("{wsl_path}", "luaopen_x4lan_gate")) '
            'local g = fn() '
            'for k, v in pairs(g) do if type(v) == "function" then print(k) end end'
        )
        cmd = ['wsl', '-d', 'Ubuntu-24.04', '-e', 'luajit', '-e', lua_code]
        try:
            r = subprocess.run(cmd, capture_output=True, text=True, timeout=25)
            if r.returncode == 0:
                got = {line.strip() for line in r.stdout.splitlines() if line.strip()}
                if got:
                    return got
        except (OSError, subprocess.SubprocessError):
            return None
    return None


class NativeLinuxProbeCoverageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.ngd = _load_module('ngd_linux_cov', DEV / 'native_gate_defaults.py')
        cls.play_overlay = _load_module('build_play_overlay_cov', ROOT / 'tools/build_play_overlay.py')
        cls.expected_methods = _gate_c_exports()
        cls.live_so_methods = _query_live_so_methods()
        cls.active_methods = cls.live_so_methods if cls.live_so_methods is not None else cls.expected_methods
        cls.boot_mask = _gate_c_boot_mask()
        cls.poll_fields = _gate_c_poll_fields()
        cls.ui_sources = [
            (rel.split('/', 1)[1], (DEV / rel.split('/', 1)[1]).read_text(encoding='utf-8'))
            for rel in cls.ngd.UI_FILES
        ]
        cls.probe_lua = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')

    def test_live_so_exports_match_gate_linux_c(self):
        if self.live_so_methods is None:
            self.skipTest('built libx4lan_gate_64.so or luajit not available in this environment')
        missing_in_so = sorted(self.expected_methods - self.live_so_methods)
        self.assertEqual(missing_in_so, [], f'gate_linux.c methods missing from live .so: {missing_in_so}')
        self.assertGreaterEqual(len(self.live_so_methods), 474)
        self.assertIn('parked', self.live_so_methods)
        self.assertIn('parked_status', self.live_so_methods)

    def test_check_gate_options_accepts_linux_native_play_config(self):
        for mode, f2, rel_lua in (
            ('coop', 'player', ''),
            ('factions', 'x4lan_player2', ',["relations"]={{["a"]=1,["b"]=2,["relation"]="allied"}}'),
        ):
            with self.subTest(mode=mode):
                plan = (
                    f'{{["mode"]="{mode}",["occupied"]="player",["reputation"]="mirror"{rel_lua},'
                    f'["slots"]={{{{["faction"]="player",["ship"]="0000000000176a13"}},'
                    f'{{["faction"]="{f2}",["ship"]="0000000000176a74"}}}},["tick"]=20,["version"]=1}}'
                )
                lines = [
                    'X4LAN_CONFIG.enabled = false',
                    'X4LAN_CONFIG.native_gate_test = true',
                    'X4LAN_CONFIG.test_profile = "45841"',
                    'X4LAN_CONFIG.port = @X4LANE_PORT@',
                    'X4LAN_CONFIG.token = "@X4LANE_TOKEN@"',
                    'X4LAN_CONFIG.slot = "@X4LANE_SLOT@"',
                    'X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@',
                    'X4LAN_CONFIG.native_gate_play_mode = true',
                    'X4LAN_CONFIG.native_gate_render_fps = false',
                    'X4LAN_CONFIG.native_gate_render_motion = false',
                    'X4LAN_CONFIG.native_gate_pilot_window = {40, 72000}',
                    f'X4LAN_CONFIG.native_gate_player_identity_plan = {plan}',
                ] + [f'X4LAN_CONFIG.{entry}' for entry in self.play_overlay.LINUX_NATIVE_SETS]
                with tempfile.TemporaryDirectory() as td:
                    cfg_path = Path(td) / 'config.lua.append'
                    cfg_path.write_text('\n'.join(lines) + '\n', encoding='utf-8')
                    res = subprocess.run(
                        [sys.executable, str(DEV / 'check_gate_options.py'), str(cfg_path)],
                        cwd=ROOT,
                        capture_output=True,
                        text=True,
                        timeout=30,
                    )
                    self.assertEqual(
                        res.returncode, 0,
                        f'check_gate_options failed for linux-native {mode}:\n{res.stdout}\n{res.stderr}',
                    )

    def _run_linux_session(self, mode):
        f2 = 'player' if mode == 'coop' else 'x4lan_player2'
        rels = 'nil' if mode == 'coop' else "{{a=1, b=2, relation='allied'}}"
        lua = LuaRuntime(unpack_returned_tuples=True)
        methods_lua = '{' + ','.join(f'["{m}"]=true' for m in sorted(self.active_methods)) + '}'
        poll_lua = '{' + ','.join(f'["{f}"]=0' for f in sorted(self.poll_fields)) + '}'
        overrides_lua = '\n'.join(f'X4LAN_CONFIG.{entry}' for entry in self.play_overlay.LINUX_NATIVE_SETS)

        lua.execute(f'''
          local ALLOWED = {methods_lua}
          local LX_BOOT_MASK = {self.boot_mask}
          events_cb = {{}}; md_seq = 0; armed_events = {{}}; boot_err = nil
          X4LAN_CONFIG = {{
            native_gate_test = true,
            native_gate_snapshot_no_fixture = true,
            test_profile = '45841',
            slot = 'p1',
            port = 12345,
            token = string.rep('c', 32),
            native_gate_clients = 2,
            native_gate_play_mode = true,
            native_gate_render_fps = false,
            native_gate_render_motion = false,
            native_gate_digest_parts = {{1, 90}},
            native_gate_ui_lua = 'block',
            native_gate_ui_lua_names = {{'Pause','Unpause','SaveGame','LoadGame'}},
            native_gate_pilot_window = {{40, 72000}},
            native_gate_player_identity_plan = {{
              mode = '{mode}',
              tick = 20,
              occupied = 'player',
              reputation = 'mirror',
              relations = {rels},
              version = 1,
              slots = {{
                {{faction='player', ship='0000000000176a13'}},
                {{faction='{f2}', ship='0000000000176a74'}},
              }}
            }}
          }}
          {overrides_lua}
          X4LAN_SHA256 = {{digest = function(s) return string.rep('b', 64) end}}
          logs = {{}}; errors = {{}}; booted = false; reports = 0
          state = {poll_lua}
          state.active = 1; state.boot_phase = 0; state.issued = 0; state.report_tick = 0
          state.rng = '0'; state.rng_schema = 2; state.wire_version = 3; state.clients = 2
          state.inputs = {{'', ''}}; state.inputs_tick = nil; state.lookahead = 1; state.lookahead_max = 1
          state.completed = 0; state.restored = 1; state.wait_game_delta = 0; state.max_dt_error = 0
          state.path_joins = 0; state.path_restored = 1; state.rng_seeds = 0; state.dt_restored = 1
          state.world_identity_count = 12; state.world_identity_digest = '0000000000000000'
          state.world_identity_sealed = 1; state.runtime_ids_digest = '0000000000000000'
          state.snapshot_boundary = 'none'; state.reason = 1
          state.shape_init_totals = '0'; state.flight_init_totals = '0'

          local raw_gate = {{}}
          for name in pairs(ALLOWED) do
            raw_gate[name] = function(...)
              if name == 'platform' then return 'linux'
              elseif name == 'x4_build' then return 611726, '9.00', 0, 0, 0, 0, 0, ''
              elseif name == 'sha256' then return string.rep('b', 64)
              elseif name == 'poll' then return state
              elseif name == 'boot' then
                local slot, port, tok, to, hash, opts = ...
                local o = opts or 0; local m = LX_BOOT_MASK
                for b = 0, 52 do
                  local p = 2^b
                  if (math.floor(o / p) % 2) == 1 and (math.floor(m / p) % 2) == 0 then
                    boot_err = 'UNPORTED_BOOT_BIT_' .. b
                    return 105
                  end
                end
                booted = true; return 0
              elseif name == 'load_requested' then state.boot_phase = 1; return 1
              elseif name == 'report' then reports = reports + 1; state.report_tick = select(1, ...) or 0; return 1
              elseif name == 'stop' then state.active = 0; return 1
              elseif name == 'pilot_slots_max' then return 8
              elseif name == 'pilot_inputs_status' then return 'armed=1'
              elseif name == 'ui_codes_status' then return 'armed=1'
              elseif name == 'saved_identity' then
                local r = tostring(select(1, ...))
                if r == '1001' then return '0000000000176a13' elseif r == '1002' then return '0000000000176a74' end
                return nil
              elseif name == 'world_capture' or name == 'world_capture_nav_v2' then
                return 'tick='..(state.issued or 0)..' state=WORLD_IMPORTED_2:'..(state.issued or 0)
              elseif name == 'world_page' or name == 'world_detail' or name == 'ui_replay_local' then return 0
              elseif name == 'gravidar' then return 'tick='..(state.issued or 0)..' calls=0'
              elseif name == 'actor' then return 'id=1;hull=100;shield=100'
              elseif name == 'runtime_ids_map_row' then return 'base=0x1000000'
              elseif name == 'runtime_ids_digest' or name == 'runtime_ids_word' or name == 'runtime_ids_barrier' then
                return '0000000000000000'
              elseif name == 'ui_replay_frame' then return 'tick='..(state.issued or 0)..'|1:none:0,2:none:0'
              elseif name == 'view_events' or name == 'view_points_frame' or name == 'region_camera_frame' then return 1
              elseif name == 'view_points_max' then return 8
              elseif name == 'pilot_death_frame' or name == 'ui_replay_lua'
                  or name:match('_refusals$') or name:match('_captures$') or name:match('_notices$')
                  or name:match('_events$') or name:match('_row$') or name:match('_rows$') then return nil
              elseif name == 'pilot_stock_capture' then return '05000000'
              elseif name == 'pilot_aim_capture' or name == 'pilot_fire_capture' or name == 'ui_replay_capture'
                  or name == 'runtime_ids_recycle_capture' or name == 'pilot_stock_take' or name == 'pilot_aim_take'
                  or name == 'pilot_fire_take' or name == 'pilot_death_take' or name == 'ui_replay_take'
                  or name == 'runtime_ids_recycle_take' or name:match('_frame$') then return ''
              elseif name:match('_status$') or name:match('_state$') or name:match('_why$') then return 'ok'
              else return 1 end
            end
          end
          local gate = setmetatable({{}}, {{__index = function(_, k) return raw_gate[k] end}})
          package.config = '/\\n;\\n?\\n!\\n-\\n'
          package.loadlib = function() return function() return gate end end
          local ffi_c = setmetatable({{
            GetSaveFolderPath = function() return 'fake/45841/save' end,
            GetCurrentGameTime = function() return 7 end,
            IsStartmenu = function() return is_menu end,
            ReloadSaveList = function() end,
            IsSaveListLoadingComplete = function() return true end,
            GetPlayerID = function() return 100 end,
            GetPlayerOccupiedShipID = function() return 200 end,
            GetNumOrderIDs = function() return 0 end,
            GetNumAllSubordinates = function() return 0 end,
            GetNumAllFactions = function() return 1 end,
            GetAllFactions = function(buf) buf[0] = 'player'; return 1 end,
            GetNumAllFactionShips = function() return 2 end,
            GetAllFactionShips = function(buf) buf[0] = 1001; buf[1] = 1002; return 2 end,
            GetObjectPositionInSector = function() return {{x=0, y=0, z=0, yaw=0, pitch=0, roll=0}} end,
            GetContextByClass = function() return 500 end,
          }}, {{__index = function() return function() return false end end}})
          local real_require = require
          local real_ffi = real_require('ffi')
          pcall(real_ffi.cdef, 'typedef uint64_t UniverseID;')
          local ffi = setmetatable({{
            cdef = function() end,
            new = function(ct, ...) local ok, v = pcall(real_ffi.new, ct, ...); if ok then return v end return {{}} end,
            string = function(s, n) if type(s) == 'string' then return s end return real_ffi.string(s, n) end,
            C = ffi_c,
          }}, {{__index = real_ffi}})
          is_menu = true
          require = function(mod)
            if mod == 'ffi' then return ffi end
            return real_require(mod)
          end
          DebugError = function(s)
            logs[#logs+1] = s
            local tag = s:match('NATIVE_GATE ([A-Z0-9_]+_ARMED)')
            if tag then armed_events[tag] = true end
            if s:find('ERROR ', 1, true) and not s:find('DEFAULT_SKIPPED', 1, true)
               and not s:find('CHAT_FRAME_ERROR', 1, true) then
              errors[#errors+1] = s
            end
          end
          RegisterEvent = function(ev, fn) events_cb[ev] = events_cb[ev] or {{}}; events_cb[ev][#events_cb[ev]+1] = fn end
          SetScript = function(_, fn) update = fn end
          GetSaveList = function() return {{{{filename='save_009'}}}} end
          LoadGame = function() end
          Pause = function() end; Unpause = function() end; SaveGame = function() end
          Helper = {{
            registerMenu = function() end,
            getMenu = function() return nil end,
            createFrameHandle = function()
              return {{display=function() end, addTable=function() return {{addRow=function() return {{}} end}} end}}
            end,
          }}
          Menus = {{}}
          GetComponentData = function(id, field)
            if field == 'owner' then return (id == 1002 and '{f2}' or 'player') end
            if field == 'name' then return 'Ship' end
            if field == 'macro' then return 'ship_arg_s_fighter_01_a_macro' end
            if field == 'sectorid' then return 500 end
            return nil
          end
          GetClusters = function() return {{}} end
          GetSectors = function() return {{}} end
          ConvertStringTo64Bit = function(s) return tonumber(s) or 0 end
          ConvertStringToLuaID = function(s) return tonumber(s) or 0 end
          ConvertIDTo64Bit = function(s) return tonumber(s) or 0 end
          GetPlayerMoney = function() return 0 end
          SignalObject = function() end
          for _, fn_name in ipairs({{
            'StartConversationFromMenu','StartSubConversationFromMenu','ProceedFromMenu',
            'ReturnFromMenu','CancelConversation','UnsuspendConversation',
            'SelectDialogOption','SelectBackOption'
          }}) do _G[fn_name] = function() end end
          AddUITriggeredEvent = function(screen, ctrl, param)
            if screen == 'X4LAN_PlayerIdentity' and ctrl == 'Step' then
              md_seq = md_seq + 1
              for _, cb in ipairs(events_cb['X4LAN_PlayerIdentity.Result'] or {{}}) do
                cb('X4LAN_PlayerIdentity.Result', md_seq .. '|applied|ok')
              end
            end
          end
        ''')
        for _uname, usrc in self.ui_sources:
            lua.execute(usrc)
        lua.execute(self.probe_lua)
        lua.execute('update()')
        lua.execute('''
          state.boot_phase = 3
          is_menu = false
          for _, t in ipairs({1, 2, 19, 20, 21, 39, 40, 41, 60, 120, 300, 3600}) do
            state.issued = t
            state.completed = t - 1
            state.inputs_tick = t > 1 and (t - 2) or nil
            update()
          end
          state.active = 0
          state.completed = state.issued
          update()
        ''')
        return (
            bool(lua.globals().booted),
            lua.globals().boot_err,
            int(lua.globals().reports),
            list(lua.globals().errors.values()),
            set(lua.globals().armed_events.keys()),
        )

    def test_2p_coop_and_factions_full_lifecycle_nil_safe(self):
        required_armed = {
            'PLAY_MODE_ARMED',
            'FAST_READS_ARMED',
            'RENDER_RNG_SPLIT_ARMED',
            'BULLET_CADENCE_ARMED',
            'SCRIPT_RNG_ARMED',
            'GRAVIDAR_KEY_ARMED',
            'PILOT_STOCK_ARMED',
            'PILOT_PRESENT_ARMED',
            'PILOT_FIRE_ARMED',
            'PILOT_AIM_ARMED',
            'PILOT_DEATH_ARMED',
            'UI_GUARD_ARMED',
            'UI_REPLAY_ARMED',
            'UI_CODES_ARMED',
            'UI_RELOAD_HOLD_ARMED',
            'CHAT_ARMED',
            'TICK_DYNAMIC_ARMED',
            'ACTOR_RNG_ML_ARMED',
            'MOVE_RNG_ARMED',
            'TURRET_BOOT_ARMED',
            'VIEW_EVENTS_ARMED',
            'NAV_WALK_STAMP_ARMED',
        }
        for mode in ('coop', 'factions'):
            with self.subTest(mode=mode):
                booted, boot_err, reports, errors, armed = self._run_linux_session(mode)
                self.assertIsNone(boot_err, f'boot refused on unported option bit: {boot_err}')
                self.assertTrue(booted, f'{mode} session did not boot')
                self.assertEqual(errors, [], f'{mode} session emitted ERROR rows: {errors}')
                self.assertEqual(reports, 12, f'{mode} session did not complete all 12 admitted ticks')
                missing_armed = sorted(required_armed - armed)
                self.assertEqual(missing_armed, [], f'{mode} missing expected armed Linux modules: {missing_armed}')

    def test_slice_2d_vas_mapped_in_build_table_linux_634655(self):
        bt = BUILD_TABLE_H.read_text(encoding='utf-8')
        fwd_block = bt.split('x4lb1_forward')[1].split('x4lb1_back')[0]
        segs = [(int(a, 16), int(b, 16), int(d)) for a, b, d in re.findall(
            r'\{(0x[0-9a-fA-F]+)u,(0x[0-9a-fA-F]+)u,(-?\d+)\}', fwd_block
        )]
        self.assertGreater(len(segs), 0)
        image_base = 0x400000
        checked = 0
        unmapped = []
        for hdr in SLICE_2D_HEADERS:
            txt = hdr.read_text(encoding='utf-8')
            for name, raw_va in re.findall(r'#define\s+(LX_[A-Z0-9_]+(?:_VA|_VTABLE))\s+(0x[0-9a-fA-F]+)u?', txt):
                va = int(raw_va, 16)
                rva = va - image_base
                checked += 1
                if not any(lo <= rva < hi for lo, hi, _ in segs):
                    unmapped.append((hdr.name, name, hex(va), hex(rva)))
        self.assertGreaterEqual(checked, 140)
        self.assertEqual(unmapped, [], f'Slice 2D VAs outside x4lb1_forward segments: {unmapped}')


if __name__ == '__main__':
    unittest.main()
