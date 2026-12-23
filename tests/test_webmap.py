"""Unit & integration tests for `x4ls webmap` (streaming save extractor, sidecar merger, HTTP server, and Lua opt-in hook)."""
from __future__ import annotations

import gzip
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest
from urllib.error import HTTPError
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))

from lockstep.webmap import MapStore, WebMapOptions, create_server, extract_save, parse_chat_log  # noqa: E402
from lockstep.webmap.galaxy_data import player_slot_for_owner, sector_display_name  # noqa: E402


SAMPLE_SAVE_XML = """<?xml version="1.0" encoding="UTF-8"?>
<savegame>
<info>
  <save name="Split Companies Live" date="1797585135"/>
  <game id="X4" version="900" build="634655" time="1234.5" start="x4ep1_gamestart_discover"/>
  <player name="Commander One" money="250000"/>
</info>
<universe>
<component class="galaxy" macro="xu_ep2_universe_macro" id="[0x1]">
<connections>
  <connection connection="cluster_14_connection">
    <component class="cluster" macro="cluster_14_macro" connection="galaxy" code="CLU-014" id="[0x10]">
      <offset default="1"/>
      <connections>
        <connection connection="cluster_14_sector001_connection">
          <component class="sector" macro="cluster_14_sector001_macro" connection="cluster" code="SEC-ARG" owner="argon" id="[0x11]">
            <resourceareas>
              <area id="[0x99]">
                <offset><position x="-999999" y="0" z="-999999"/></offset>
              </area>
            </resourceareas>
            <offset default="1"/>
            <connections>
              <connection connection="zone_arg_1">
                <component class="zone" macro="zone001_macro" connection="sector" id="[0x12]">
                  <offset><position x="10000" y="0" z="-20000"/></offset>
                  <connections>
                    <connection connection="gates">
                      <component class="gate" macro="props_gates_anc_gate_macro" connection="space" code="GAT-001" id="[0x13]">
                        <offset><position x="5000" y="0" z="3000"/></offset>
                        <connections>
                          <connection connection="clustergate14to01" id="[0x13a]">
                            <connected connection="[0x23a]"/>
                          </connection>
                        </connections>
                      </component>
                    </connection>
                    <connection connection="stations">
                      <component class="station" macro="station_gen_factory_base_01_macro" connection="space" name="Argon Prime Wharf" code="WHF-001" owner="argon" id="[0x14]">
                        <offset><position x="2000" y="100" z="4000"/></offset>
                        <source entry="arg_wharf_01"/>
                        <construction>
                          <sequence>
                            <entry id="[0x14a]" macro="buildmodule_gen_ships_s_m_01_macro"/>
                          </sequence>
                        </construction>
                      </component>
                    </connection>
                    <connection connection="ships">
                      <component class="ship_s" macro="ship_arg_s_fighter_01_a_macro" connection="space" name="Vanguard Alpha" code="P1S-101" owner="player" id="[0x15]">
                        <offset><position x="1500" y="0" z="-500"/></offset>
                      </component>
                    </connection>
                    <connection connection="ships">
                      <component class="ship_m" macro="ship_tel_m_trans_container_01_a_macro" connection="space" name="Company Two Hauler" code="P2S-202" owner="x4lan_player2" id="[0x16]">
                        <offset><position x="-3000" y="0" z="7000"/></offset>
                      </component>
                    </connection>
                    <connection connection="ships">
                      <component class="ship_l" macro="ship_arg_l_destroyer_01_a_macro" connection="space" name="Behemoth Sentinel" code="NPC-900" owner="argon" id="[0x17]">
                        <offset><position x="25000" y="0" z="12000"/></offset>
                      </component>
                    </connection>
                    <connection connection="ships">
                      <component class="ship_s" macro="ship_xen_s_fighter_01_a_macro" connection="space" state="wreck" code="WRK-001" owner="xenon" id="[0x18]">
                        <offset><position x="0" y="0" z="0"/></offset>
                      </component>
                    </connection>
                  </connections>
                </component>
              </connection>
            </connections>
          </component>
        </connection>
      </connections>
    </component>
  </connection>
  <connection connection="cluster_01_connection">
    <component class="cluster" macro="cluster_01_macro" connection="galaxy" code="CLU-001" id="[0x20]">
      <offset default="1"/>
      <connections>
        <connection connection="cluster_01_sector001_connection">
          <component class="sector" macro="cluster_01_sector001_macro" connection="cluster" code="SEC-GE1" owner="teladi" contested="1" id="[0x21]">
            <offset><position x="-50000" y="0" z="0"/></offset>
            <connections>
              <connection connection="zone_ge_1">
                <component class="zone" macro="zone002_macro" connection="sector" id="[0x22]">
                  <offset><position x="-15000" y="0" z="10000"/></offset>
                  <connections>
                    <connection connection="gates">
                      <component class="gate" macro="props_gates_anc_gate_macro" connection="space" code="GAT-002" id="[0x23]">
                        <offset default="1"/>
                        <connections>
                          <connection connection="clustergate01to14" id="[0x23a]">
                            <connected connection="[0x13a]"/>
                          </connection>
                        </connections>
                      </component>
                    </connection>
                    <connection connection="gates">
                      <component class="highwayentrygate" macro="he_gen_superhighway_entrance_01_macro" connection="space" code="HWE-001" id="[0x24]">
                        <offset><position x="4000" y="0" z="4000"/></offset>
                        <connections>
                          <connection connection="connection01" id="[0x24a]">
                            <connected connection="[0x29a]"/>
                          </connection>
                        </connections>
                      </component>
                    </connection>
                    <connection connection="stations">
                      <component class="station" macro="station_pla_headquarters_base_01_macro" connection="space" name="Player HQ" code="PHQ-001" owner="x4lan_player3" id="[0x25]">
                        <offset><position x="0" y="0" z="0"/></offset>
                      </component>
                    </connection>
                    <connection connection="ships">
                      <component class="ship_s" macro="ship_par_s_scout_01_a_macro" connection="dock_s_01" name="Company Three Scout" code="P3S-303" owner="x4lan_player3" id="[0x26]"/>
                    </connection>
                    <connection connection="ships">
                      <component class="ship_s" macro="ship_spl_s_fighter_01_a_macro" connection="space" name="Company Four Asp" code="P4S-404" owner="x4lan_player4" id="[0x27]">
                        <offset><position x="1200" y="0" z="3400"/></offset>
                      </component>
                    </connection>
                  </connections>
                </component>
              </connection>
            </connections>
          </component>
        </connection>
        <connection connection="cluster_01_sector002_connection">
          <component class="sector" macro="cluster_01_sector002_macro" connection="cluster" code="SEC-GE3" owner="teladi" id="[0x28]">
            <offset><position x="50000" y="0" z="0"/></offset>
            <connections>
              <connection connection="zone_ge_2">
                <component class="zone" macro="zone003_macro" connection="sector" id="[0x28b]">
                  <offset default="1"/>
                  <connections>
                    <connection connection="entrypoint1" id="[0x28e]">
                      <connected connection="[0x29b]"/>
                    </connection>
                  </connections>
                </component>
              </connection>
            </connections>
          </component>
        </connection>
        <connection connection="superhighway001">
          <component class="highway" macro="superhighway001_cluster_01_macro" connection="cluster" code="SHW-001" id="[0x29]">
            <connections>
              <connection connection="entrygate" id="[0x29a]">
                <connected connection="[0x24a]"/>
              </connection>
              <connection connection="exitpoint" id="[0x29b]">
                <connected connection="[0x28e]"/>
              </connection>
            </connections>
          </component>
        </connection>
      </connections>
    </component>
  </connection>
</connections>
</component>
</universe>
</savegame>
"""


class TestWebMapExtractor(unittest.TestCase):
    def test_extract_gzipped_save_entities_links_and_split_companies(self):
        with tempfile.TemporaryDirectory() as td:
            save_gz = Path(td) / 'session-save.xml.gz'
            with gzip.open(save_gz, 'wb') as fh:
                fh.write(SAMPLE_SAVE_XML.encode('utf-8'))

            data = extract_save(save_gz)
            self.assertEqual(data['schema'], 'x4mp-webmap-v1')
            self.assertEqual(data['save_info']['save_name'], 'Split Companies Live')
            self.assertEqual(data['save_info']['player_name'], 'Commander One')
            self.assertEqual(data['stats']['clusters'], 2)
            self.assertEqual(data['stats']['sectors'], 3)
            self.assertEqual(data['stats']['stations'], 2)
            self.assertEqual(data['stats']['player_ships'], 4)
            # Wrecked xenon ship must be excluded from NPC ships
            self.assertEqual(data['stats']['npc_ships'], 1)

            # Verify canonical X4 sector naming and multi-sector sub-hex layout
            sectors_by_id = {s['id']: s for s in data['sectors']}
            self.assertEqual(sectors_by_id['[0x11]']['name'], 'Argon Prime')
            self.assertEqual(sectors_by_id['[0x21]']['name'], 'Grand Exchange I')
            self.assertEqual(sectors_by_id['[0x28]']['name'], 'Grand Exchange III')
            self.assertTrue(sectors_by_id['[0x21]']['contested'])
            self.assertLess(sectors_by_id['[0x21]']['hex_scale'], 1.0)
            self.assertNotEqual(sectors_by_id['[0x21]']['gx'], sectors_by_id['[0x28]']['gx'])

            # Verify both Jump Gate link and Superhighway link resolved accurately
            link_kinds = {(lk['from_sector'], lk['to_sector']): lk['kind'] for lk in data['links']}
            self.assertEqual(len(data['links']), 2)
            self.assertIn('gate', link_kinds.values())
            self.assertIn('superhighway', link_kinds.values())

            # Verify station classification & zone+local coordinate accumulation
            stations_by_code = {st['code']: st for st in data['stations']}
            self.assertEqual(stations_by_code['WHF-001']['kind'], 'wharf')
            self.assertEqual(stations_by_code['WHF-001']['x'], 12000)
            self.assertEqual(stations_by_code['WHF-001']['z'], -16000)
            self.assertEqual(stations_by_code['PHQ-001']['kind'], 'hq')
            self.assertEqual(stations_by_code['PHQ-001']['owner'], 'x4lan_player3')

            # Verify Split Companies player slots 1..4 and docked detection
            pships = {sh['code']: sh for sh in data['player_ships']}
            self.assertEqual(pships['P1S-101']['slot'], 1)
            self.assertEqual(pships['P1S-101']['x'], 11500)
            self.assertEqual(pships['P2S-202']['slot'], 2)
            self.assertEqual(pships['P3S-303']['slot'], 3)
            self.assertTrue(pships['P3S-303']['docked'])
            self.assertEqual(pships['P3S-303']['docked_station'], 'PHQ-001')
            self.assertEqual(pships['P4S-404']['slot'], 4)

    def test_chat_log_and_helpers(self):
        self.assertEqual(player_slot_for_owner('player'), 1)
        self.assertEqual(player_slot_for_owner('x4lan_player4'), 4)
        self.assertIsNone(player_slot_for_owner('argon'))
        self.assertEqual(sector_display_name('cluster_14_sector001_macro'), 'Argon Prime')
        self.assertIn('Custom', sector_display_name('custom_ring_sector_macro'))

        with tempfile.TemporaryDirectory() as td:
            chat_p = Path(td) / 'chat.log'
            chat_p.write_text(
                '2026-12-23 19:01:02  tick 1200  Claude-Opus-1 (player 1): Trading in Argon Prime!\n'
                '2026-12-23 19:01:08  tick 1380  * Codex-Astra-1 (player 3) docks at PHQ\n'
                '2026-12-23 19:01:15  tick 1590  Codex-Astra-2 (player 4) joined the game.\n',
                encoding='utf-8',
            )
            rows = parse_chat_log(chat_p)
            self.assertEqual(len(rows), 3)
            self.assertEqual(rows[0]['kind'], 'say')
            self.assertEqual(rows[0]['slot'], 1)
            self.assertEqual(rows[0]['name'], 'Claude-Opus-1')
            self.assertEqual(rows[1]['kind'], 'me')
            self.assertEqual(rows[2]['kind'], 'event')


class TestWebMapStoreAndHTTPServer(unittest.TestCase):
    def test_live_overlay_merge_and_http_endpoints_with_base_path(self):
        with tempfile.TemporaryDirectory() as td:
            lanes = Path(td) / 'lanes'
            run_dir = lanes / 'run-01'
            (run_dir / 'saves').mkdir(parents=True)
            save_gz = run_dir / 'saves' / 'session-save.xml.gz'
            with gzip.open(save_gz, 'wb') as fh:
                fh.write(SAMPLE_SAVE_XML.encode('utf-8'))

            (run_dir / 'chat.log').write_text(
                '2026-12-23 19:10:00  tick 4200  Claude-Opus-2 (player 2): Building hull parts!\n',
                encoding='utf-8',
            )
            (run_dir / 'desync-status.json').write_text(
                json.dumps({'tick': 4200, 'diverged': False, 'mismatches': 0}),
                encoding='utf-8',
            )
            (run_dir / 'session.json').write_text(
                json.dumps({'name': 'Public Split Companies', 'mode': 'factions'}),
                encoding='utf-8',
            )
            live_file = lanes / 'live-map.json'
            live_file.write_text(
                json.dumps({
                    'mode': 'factions',
                    'tick': 4260,
                    'hz': 30.0,
                    'sync_state': 'in_sync',
                    'players': [
                        {
                            'slot': 1,
                            'name': 'Claude-Opus-1',
                            'faction': 'player',
                            'online': True,
                            'sector': 'Argon Prime',
                            'ship_name': 'Vanguard Alpha',
                            'ship_code': 'P1S-101',
                            'x': 22000,
                            'z': -14000,
                            'speed': 412.5,
                            'docked': False,
                        }
                    ],
                }),
                encoding='utf-8',
            )

            opts = WebMapOptions(
                lanes=lanes,
                host='127.0.0.1',
                port=0,
                base_path='/x4map',
                dashboard_url='/x4agents/',
                title='Test Galaxy Map',
            )
            httpd, store = create_server(opts, start_watcher=False)
            thread = threading.Thread(target=httpd.serve_forever, kwargs={'poll_interval': 0.1}, daemon=True)
            thread.start()
            base = f'http://127.0.0.1:{httpd.server_port}'
            try:
                # 1. HTML UI with injected config and zero external CDN links
                html = urlopen(f'{base}/x4map/').read().decode('utf-8')
                self.assertIn('Test Galaxy Map', html)
                self.assertIn('/x4agents/', html)
                self.assertNotIn('https://cdn.', html)
                self.assertNotIn('unpkg.com', html)

                # 2. /api/map.json (both prefixed and proxy-stripped, plus gzip support)
                req = Request(f'{base}/x4map/api/map.json', headers={'Accept-Encoding': 'gzip'})
                with urlopen(req) as resp:
                    raw = resp.read()
                    if resp.headers.get('Content-Encoding') == 'gzip':
                        raw = gzip.decompress(raw)
                    map_json = json.loads(raw.decode('utf-8'))
                self.assertEqual(map_json['stats']['sectors'], 3)
                self.assertEqual(map_json['stats']['links'], 2)

                # Proxy-stripped root route also works cleanly
                live_root = json.loads(urlopen(f'{base}/api/live.json').read().decode('utf-8'))
                self.assertEqual(live_root['server']['tick'], 4260)
                self.assertEqual(live_root['server']['hz'], 30.0)
                self.assertEqual(live_root['server']['mode'], 'factions')
                p1 = next(p for p in live_root['players'] if p['slot'] == 1)
                self.assertEqual(p1['name'], 'Claude-Opus-1')
                self.assertEqual(p1['sector_id'], '[0x11]')
                self.assertEqual(p1['x'], 22000)
                self.assertAlmostEqual(p1['speed'], 412.5)
                self.assertTrue(p1['online'])
                # Chat name backfilled for slot 2
                p2 = next(p for p in live_root['players'] if p['slot'] == 2)
                self.assertEqual(p2['name'], 'Claude-Opus-2')
                self.assertEqual(len(live_root['chat']), 1)

                # 3. /health
                health = json.loads(urlopen(f'{base}/x4map/health').read().decode('utf-8'))
                self.assertTrue(health['ok'])
                self.assertTrue(health['has_map'])
                self.assertEqual(health['sectors'], 3)

                # 4. Unknown route returns 404
                with self.assertRaises(HTTPError) as ctx:
                    urlopen(f'{base}/x4map/does-not-exist')
                self.assertEqual(ctx.exception.code, 404)
            finally:
                httpd.shutdown()
                httpd.server_close()
                store.stop()

    def test_x4ls_webmap_cli_help(self):
        proc = subprocess.run(
            [sys.executable, str(ROOT / 'tools' / 'x4ls.py'), 'webmap', '--help'],
            capture_output=True, text=True, timeout=20,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        for flag in ('--lanes', '--save', '--live-file', '--host', '--port', '--base-path', '--dashboard-url', '--title'):
            self.assertIn(flag, proc.stdout)


class TestLuaOptInWebMapExporter(unittest.TestCase):
    def test_syncview_webmap_poll_inert_when_unset_and_writes_when_set(self):
        from lupa.luajit21 import LuaRuntime

        syncview_lua = (ROOT / 'tools' / 'dev' / 'native_gate_syncview.lua').read_text(encoding='utf-8')
        old_env = os.environ.pop('X4MP_WEBMAP_FILE', None)
        try:
            lua = LuaRuntime(unpack_returned_tuples=True)
            lua.execute('DebugError = function() end; getElapsedTime = function() return 10 end')
            M = lua.execute(syncview_lua)
            M.cfg = lua.table_from({'slot': 'p1'})
            M.slot = 1
            self.assertFalse(M.webmap_poll(10.0, lua.table_from({'step': 500, 'steps_s': 30.0}), True))
            self.assertFalse(M.webmap_path)

            with tempfile.TemporaryDirectory() as td:
                out_file = Path(td) / 'live-map.json'
                os.environ['X4MP_WEBMAP_FILE'] = str(out_file)
                lua2 = LuaRuntime(unpack_returned_tuples=True)
                lua2.execute(
                    'DebugError = function() end\n'
                    'getElapsedTime = function() return 12 end\n'
                    'GetPlayerOccupiedShipID = function() return 101 end\n'
                    'GetComponentData = function(id, prop)\n'
                    '  if prop == "sector" then return "Argon Prime" end\n'
                    '  if prop == "name" then return "Discovery Vanguard" end\n'
                    '  if prop == "idcode" then return "ABC-123" end\n'
                    '  if prop == "macro" then return "ship_arg_s_scout_01_a_macro" end\n'
                    '  if prop == "speed" then return 255.5 end\n'
                    '  if prop == "isdocked" then return false end\n'
                    '  return nil\n'
                    'end\n'
                    'X4LAN_CHAT = { names = { [1] = "PilotOne" } }\n'
                )
                M2 = lua2.execute(syncview_lua)
                M2.cfg = lua2.table_from({'native_gate_player_identity_plan': lua2.table_from({'mode': 'factions'})})
                M2.slot = 1
                M2.ffi = lua2.table_from({
                    'C': lua2.table_from({
                        'GetObjectPositionInSector': lambda _id: lua2.table_from({'x': 1234.5, 'y': 0.0, 'z': -5678.0, 'yaw': 90.0}),
                    })
                })
                wrote = M2.webmap_poll(12.0, lua2.table_from({'step': 900, 'steps_s': 30.0}), True)
                self.assertTrue(wrote)
                self.assertTrue(out_file.is_file())
                exported = json.loads(out_file.read_text(encoding='utf-8'))
                self.assertEqual(exported['mode'], 'factions')
                self.assertEqual(exported['tick'], 900)
                self.assertEqual(len(exported['players']), 1)
                self.assertEqual(exported['players'][0]['name'], 'PilotOne')
                self.assertEqual(exported['players'][0]['sector'], 'Argon Prime')
                self.assertAlmostEqual(exported['players'][0]['x'], 1234.5, places=1)
        finally:
            if old_env is not None:
                os.environ['X4MP_WEBMAP_FILE'] = old_env
            else:
                os.environ.pop('X4MP_WEBMAP_FILE', None)

    def test_probe_headless_webmap_tick_inert_when_unset_and_writes_when_set(self):
        """Headless Linux servers skip native_gate_syncview UI frames; native_gate_probe.lua writes X4MP_WEBMAP_FILE
        every ~60 ticks when set and is strictly inert when unset."""
        from lupa.luajit21 import LuaRuntime

        probe_lua = (ROOT / 'tools' / 'dev' / 'native_gate_probe.lua').read_text(encoding='utf-8')
        harness = (
            'local state = { active = 1, issued = 0, completed = 0, boot_phase = 3, slot = 1, report_tick = 0, rng = "0" }\n'
            'local gate = {\n'
            '  boot = function() return 0 end,\n'
            '  poll = function() return state end,\n'
            '  load_requested = function() state.boot_phase = 1; return 1 end,\n'
            '  tick_now = function() return 30 end,\n'
            '  sync_view = function() return "age_ms=10 count=1 view=60|0|0|0|1:abcd|1:10|2|4" end,\n'
            '  report = function(tick) state.report_tick = tick; return 1 end,\n'
            '  stop = function() state.active = 0; return 1 end,\n'
            '}\n'
            'package.loadlib = function() return function() return gate end end\n'
            'local ffi_mock = {\n'
            '  cdef = function() end,\n'
            '  typeof = function() return true end,\n'
            '  string = function(s) return tostring(s) end,\n'
            '  C = {\n'
            '    GetSaveFolderPath = function() return "/tmp/45850/save" end,\n'
            '    GetCurrentGameTime = function() return 7 end,\n'
            '    IsStartmenu = function() return false end,\n'
            '    ReloadSaveList = function() end,\n'
            '    IsSaveListLoadingComplete = function() return true end,\n'
            '    GetObjectPositionInSector = function(id)\n'
            '      if id == 101 then return { x = 4200.5, y = 0, z = -1800.0, yaw = 45.0 } end\n'
            '      return { x = -900.0, y = 0, z = 3100.0, yaw = 180.0 }\n'
            '    end,\n'
            '  }\n'
            '}\n'
            'require = function(name) assert(name == "ffi"); return ffi_mock end\n'
            'DebugError = function() end\n'
            'RegisterEvent = function() end\n'
            'SetScript = function(_, fn) _G._probe_update = fn end\n'
            'GetSaveList = function() return { { filename = "save_009" } } end\n'
            'LoadGame = function() end\n'
            'GetCurTime = function() return state.issued / 30.0 end\n'
            'GetPlayerOccupiedShipID = function() return 101 end\n'
            'GetComponentData = function(id, prop)\n'
            '  local is_p1 = (id == 101 or id == "101")\n'
            '  if prop == "sector" then return is_p1 and "Argon Prime" or "Grand Exchange I" end\n'
            '  if prop == "name" then return is_p1 and "Server Scout" or "Remote Vanguard" end\n'
            '  if prop == "idcode" then return is_p1 and "SRV-001" or "REM-002" end\n'
            '  if prop == "macro" then return "ship_arg_s_scout_01_a_macro" end\n'
            '  if prop == "speed" then return is_p1 and 120.0 or 310.0 end\n'
            '  if prop == "isdocked" then return false end\n'
            '  return nil\n'
            'end\n'
            'X4LAN_SHA256 = { digest = function() return string.rep("a", 64) end }\n'
            'X4LAN_CHAT = { names = { [1] = "LinuxVPS", [2] = "Claude-Opus-1" } }\n'
            'X4LAN_SYNCVIEW = nil\n'
            'X4LAN_CONFIG = {\n'
            '  test_profile = "45850",\n'
            '  native_gate_defaults = false,\n'
            '  native_gate_test = true,\n'
            '  native_gate_hash = "clock",\n'
            '  native_gate_snapshot_sha = string.rep("a", 64),\n'
            '  slot = "p1",\n'
            '  port = 47000,\n'
            '  token = string.rep("c", 32),\n'
            '  native_gate_tick_hz = 30,\n'
            '  native_gate_player_identity_plan = {\n'
            '    mode = "factions",\n'
            '    slots = {\n'
            '      { faction = "player", ship = "65" },\n'
            '      { faction = "x4lan_player2", ship = "ca" },\n'
            '    },\n'
            '  },\n'
            '}\n'
            '_G._test_state = state\n'
        )
        old_env = os.environ.pop('X4MP_WEBMAP_FILE', None)
        try:
            # 1. Unset: strictly inert, writes nothing even when _probe_update() ticks
            lua1 = LuaRuntime(unpack_returned_tuples=True)
            lua1.execute(harness)
            lua1.execute(probe_lua)
            lua1.execute('_test_state.issued = 60; _probe_update()')
            self.assertFalse(lua1.globals().X4LAN_WEBMAP_TICK())

            # 2. Set (headless: X4LAN_SYNCVIEW == nil): _probe_update() writes at tick 60, throttles tick 90, updates at tick 120
            with tempfile.TemporaryDirectory() as td:
                out_file = Path(td) / 'live-map.json'
                os.environ['X4MP_WEBMAP_FILE'] = str(out_file)
                lua2 = LuaRuntime(unpack_returned_tuples=True)
                lua2.execute(harness)
                lua2.execute(probe_lua)

                lua2.execute('_test_state.issued = 60; _probe_update()')
                self.assertTrue(out_file.is_file())
                first = json.loads(out_file.read_text(encoding='utf-8'))
                self.assertEqual(first['mode'], 'factions')
                self.assertEqual(first['tick'], 60)
                self.assertAlmostEqual(first['hz'], 30.0, places=1)
                self.assertEqual(first['sync_state'], 'in_sync')
                self.assertEqual(len(first['players']), 2)
                self.assertEqual(first['players'][0]['name'], 'LinuxVPS')
                self.assertEqual(first['players'][0]['sector'], 'Argon Prime')
                self.assertAlmostEqual(first['players'][0]['x'], 4200.5, places=1)
                self.assertEqual(first['players'][1]['name'], 'Claude-Opus-1')
                self.assertEqual(first['players'][1]['sector'], 'Grand Exchange I')

                # Within 60-tick stride: skipped (file stays at tick 60)
                lua2.execute('_test_state.issued = 90; _probe_update()')
                mid = json.loads(out_file.read_text(encoding='utf-8'))
                self.assertEqual(mid['tick'], 60)

                # 60 ticks later: updated via _probe_update()
                lua2.execute('_test_state.issued = 120; _probe_update()')
                second = json.loads(out_file.read_text(encoding='utf-8'))
                self.assertEqual(second['tick'], 120)
        finally:
            if old_env is not None:
                os.environ['X4MP_WEBMAP_FILE'] = old_env
            else:
                os.environ.pop('X4MP_WEBMAP_FILE', None)


if __name__ == '__main__':
    unittest.main()
