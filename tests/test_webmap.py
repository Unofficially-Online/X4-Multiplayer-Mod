"""Unit & integration tests for `x4ls webmap` (streaming save extractor, sidecar merger, HTTP server, and Lua opt-in hook)."""
from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
import gzip
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import unittest
from unittest.mock import Mock, patch
from urllib.error import HTTPError
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))

from lockstep.webmap import MapStore, WebMapOptions, create_server, extract_save, parse_chat_log  # noqa: E402
from lockstep.webmap.galaxy_data import player_slot_for_owner, sector_display_name  # noqa: E402
from lockstep.webmap.server import _WebMapHandler  # noqa: E402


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
    def test_fleet_marker_moves_with_live_pilot_and_returns_when_feed_stops(self):
        with tempfile.TemporaryDirectory() as td:
            save, live = Path(td)/'save.xml', Path(td)/'live.json'
            save.write_text(SAMPLE_SAVE_XML, encoding='utf-8')
            store = MapStore(save_path=save, live_file=live)
            def marker():
                store.refresh_once()
                return next(s for s in store.get_live_dict()['player_ships'] if s['code'] == 'P1S-101')
            origin = marker()
            live.write_text(json.dumps({'players': [{'slot': 1, 'ship_code': 'P1S-101', 'x': 777, 'z': -33,
                                                    'sector_macro': 'cluster_01_sector001_macro'}]}))
            updated = marker()
            self.assertNotEqual(updated['sector_id'], origin['sector_id'])
            self.assertEqual((updated['x'], updated['z']), (777, -33))
            live.unlink()
            self.assertEqual(marker(), origin)

    def test_relay_needs_a_pair_before_showing_sync(self):
        with tempfile.TemporaryDirectory() as td:
            folder = Path(td)
            store = MapStore(lanes_dir=folder, save_path=folder / 'session-save.xml.gz')
            for change, expected in [
                ({'tick': -1}, 'unconfirmed'),
                ({'tick': None}, 'unconfirmed'),
                ({'tick': 0}, 'in_sync'),
                ({'mismatches': 1}, 'out_of_sync'),
                ({'diverged_now': True}, 'out_of_sync'),
                ({'clock_splits': 1}, 'out_of_sync'),
                ({'stand_in': [2]}, 'unconfirmed'),
                ({'dropped': {'1': 42}}, 'unconfirmed'),
                ({'failure': 'host_left_tick_42'}, 'unconfirmed'),
            ]:
                with self.subTest(change=change):
                    status = {'tick': 42, 'mismatches': 0, **change}
                    (folder / 'desync-status.json').write_text(json.dumps(status))
                    store.refresh_once()
                    self.assertEqual(store.get_live_dict()['server']['sync_state'], expected)

    def test_local_save_has_no_sync_verdict_before_comparison(self):
        with tempfile.TemporaryDirectory() as td:
            folder = Path(td)
            save = folder / 'session-save.xml.gz'
            store = MapStore(lanes_dir=folder, save_path=save)
            store.refresh_once()
            self.assertEqual(store.get_live_dict()['server']['sync_state'], 'waiting')
            save.write_bytes(gzip.compress(SAMPLE_SAVE_XML.encode()))
            store.refresh_once()
            data = store.get_live_dict()
            self.assertTrue(data['save_status']['loaded'])
            self.assertIsNone(data['server']['tick'])
            self.assertEqual(data['server']['sync_state'], 'save_only')
            (folder / 'desync-status.json').write_text('{"tick":9,"diverged":true}')
            store.refresh_once()
            self.assertEqual(store.get_live_dict()['server']['sync_state'], 'out_of_sync')

    def test_missing_live_speed_is_distinct_from_a_stationary_ship(self):
        with tempfile.TemporaryDirectory() as td:
            path = Path(td) / 'live-map.json'
            path.write_text(json.dumps({'players': [{'slot': 1, 'speed': 0}, {'slot': 2, 'speed': None}]}))
            store = MapStore(lanes_dir=td, live_file=path)
            store.refresh_once()
            speeds = {p['slot']: p['speed'] for p in store.get_live_dict()['players']}
            self.assertEqual(speeds[1], 0)
            self.assertIsNone(speeds[2])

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


class TestTwoPilotMap(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.a, self.b = (Path(tmp.name) / folder / 'live-map.json' for folder in ('client1', 'client2'))
        self.a.parent.mkdir()
        self.b.parent.mkdir()
        self.primary = dict(mode='coop', sync_state='in_sync', source_slot=1, tick=600, players=[
            dict(slot=1, ship_code='ABC-001', speed=0),
            dict(slot=2, ship_code='DEF-002', speed=None, x=42),
        ])
        self.peer = dict(mode='coop', sync_state='in_sync', source_slot=2, tick=660, players=[
            dict(slot=2, ship_code='DEF-002', speed=321.5, x=99),
            dict(slot=1, ship_code='ABC-001', speed=999),
        ])
        self.store = MapStore(live_file=self.a, peer_live_file=self.b)
        self.a.write_text(json.dumps(self.primary))
        self.b.write_text(json.dumps(self.peer))

    def read(self):
        self.store.refresh_once()
        return self.store.get_live_dict()['players']

    def test_only_merge_the_reporting_pilots_speed(self):
        a, b = self.read()
        self.assertEqual((a['speed'], b['speed'], b['x']), (0, 321.5, 42))
        self.store = MapStore(live_file=self.b, peer_live_file=self.a)
        a, b = self.read()
        self.assertEqual((a['speed'], b['speed']), (0, 321.5))

    def test_a_players_own_colour_and_none_that_is_no_colour(self):
        self.primary['players'][0]['color'] = '#be6e28'
        self.primary['players'][1]['color'] = 'red;x'
        self.a.write_text(json.dumps(self.primary))
        a, b = self.read()
        self.assertEqual((a['color'], b['color']), ('#be6e28', '#06b6d4'))

    def test_two_live_feeds_never_claim_to_have_checked_the_world(self):
        def state():
            self.read()
            return self.store.get_live_dict()['server']['sync_state']

        self.assertEqual(state(), 'pilot_reports')
        self.b.write_text(json.dumps(dict(self.peer, sync_state='out_of_sync')))
        self.assertEqual(state(), 'out_of_sync')
        self.b.unlink()
        self.assertEqual(state(), 'unpaired')
        self.a.unlink()
        self.assertEqual(state(), 'unpaired')

    def test_missing_remote_slot_in_coop(self):
        self.primary['players'].pop()
        self.a.write_text(json.dumps(self.primary))
        a, b = self.read()
        self.assertEqual((a['speed'], b['speed'], b['x']), (0, 321.5, 99))

    def test_owner_reports_walking_while_the_ship_marker_stays_in_its_sector(self):
        self.peer['players'][0].update(on_foot=True, pilot_location='station', docked=True)
        self.b.write_text(json.dumps(self.peer))
        a, b = self.read()
        self.assertEqual((a['speed'], b['speed'], b['x']), (0, None, 42))
        self.assertTrue(b['on_foot'])
        self.assertEqual(b['pilot_location'], 'station')
        self.assertEqual(self.store.get_live_dict()['server']['sync_state'], 'pilot_reports')
        self.store = MapStore(live_file=self.b, peer_live_file=self.a)
        a, b = self.read()
        self.assertEqual((a['speed'], b['speed'], b['x'], b['pilot_location']), (0, None, 99, 'station'))

    def test_ignore_unconfirmed_foreign_foot_status_and_clear_it_when_the_owner_returns(self):
        self.primary['players'][1].update(on_foot=True, pilot_location='station', speed=50)
        self.a.write_text(json.dumps(self.primary))
        self.peer['players'][0].update(on_foot=True, pilot_location='ship_interior')
        for change in (dict(tick=661), dict(source_slot=1), dict(sync_state='out_of_sync'),
                       dict(players=[dict(self.peer['players'][0], ship_code='ABC-001')])):
            self.b.write_text(json.dumps({**self.peer, **change}))
            b = self.read()[1]
            self.assertFalse(b['on_foot'])
            self.assertIsNone(b.get('pilot_location'))
            self.assertIsNone(b['speed'])
        self.b.write_text(json.dumps(self.peer))
        self.assertEqual(self.read()[1]['pilot_location'], 'ship_interior')
        self.peer['players'][0].update(on_foot=False, pilot_location='occupied')
        self.b.write_text(json.dumps(self.peer))
        b = self.read()[1]
        self.assertEqual((b['on_foot'], b['pilot_location'], b['speed']), (False, 'occupied', 321.5))

    def test_old_foot_flag_and_missing_coop_slot(self):
        self.primary['players'].pop()
        self.a.write_text(json.dumps(self.primary))
        self.peer['players'][0].update(on_foot=True)
        self.b.write_text(json.dumps(self.peer))
        a, b = self.read()
        self.assertEqual((b['on_foot'], b['speed'], b['x']), (True, None, 99))
        self.assertFalse(a['on_foot'])

    def test_only_the_owner_can_publish_a_location_even_with_one_file(self):
        self.store = MapStore(live_file=self.a)
        self.primary['players'][0].update(pilot_location='ship_interior', on_foot=True)
        self.primary['players'][1].update(pilot_location='station', on_foot=True, speed=70)
        self.a.write_text(json.dumps(self.primary))
        a, b = self.read()
        self.assertEqual((a['pilot_location'], a['on_foot'], a['speed']), ('ship_interior', True, None))
        self.assertEqual((b['pilot_location'], b['on_foot'], b['speed']), (None, False, None))
        del self.primary['source_slot']
        self.a.write_text(json.dumps(self.primary))
        for row in self.read():
            self.assertEqual((row['pilot_location'], row['on_foot'], row['speed']), (None, False, None))
        self.a.write_text(json.dumps({'players': [{'slot': 1, 'on_foot': True}, {'slot': 2, 'speed': 8}]}))
        a, b = self.read()
        self.assertEqual((a['on_foot'], b['speed']), (True, 8))

    def test_expired_peer_cannot_leave_a_walking_status_behind(self):
        self.peer['players'][0].update(pilot_location='station')
        self.b.write_text(json.dumps(self.peer))
        self.assertEqual(self.read()[1]['pilot_location'], 'station')
        os.utime(self.b, (1, 1))
        b = self.read()[1]
        self.assertEqual((b['pilot_location'], b['on_foot'], b['speed'], b['x']), (None, False, None, 42))

    def test_reject_ambiguous_stale_or_invalid_measurement(self):
        own = self.peer['players'][0]
        for change in (dict(source_slot=None), dict(source_slot=1), dict(tick=661), dict(tick=539),
                       dict(mode='factions'), dict(sync_state='out_of_sync'), dict(players=[own, own]),
                       dict(players=[dict(own, ship_code='DIFFERENT')]), dict(players=[dict(own, ship_code='')]),
                       dict(players=[dict(own, on_foot=True)]), dict(players=[dict(own, online=False)]),
                       dict(players=[dict(own, speed=None)]), dict(players=[dict(own, speed=float('inf'))])):
            with self.subTest(change=change):
                self.b.write_text(json.dumps({**self.peer, **change}))
                self.assertEqual([p['speed'] for p in self.read()], [0, None])

    def test_lose_and_recover_telemetry(self):
        self.assertEqual(self.read()[1]['speed'], 321.5)
        os.utime(self.b, (1, 1))
        self.assertIsNone(self.read()[1]['speed'])
        self.b.write_text('{')
        self.assertIsNone(self.read()[1]['speed'])
        self.b.unlink()
        self.assertIsNone(self.read()[1]['speed'])
        self.b.write_text(json.dumps(self.peer))
        self.assertEqual(self.read()[1]['speed'], 321.5)
        os.utime(self.a, (1, 1))
        self.assertEqual(self.read(), [])

    def test_no_accidental_run_mixing(self):
        for path in (None, self.b, self.a.parent / 'other-run' / 'client1' / 'live-map.json'):
            with self.assertRaises(ValueError):
                MapStore(live_file=path, peer_live_file=self.b)


class TestWebMapStoreAndHTTPServer(unittest.TestCase):
    @staticmethod
    def request(server, route, writes=None):
        connection = Mock()
        connection.makefile.return_value = BytesIO(f'GET {route} HTTP/1.0\r\n\r\n'.encode())
        connection.sendall.side_effect = writes
        _WebMapHandler(connection, ('127.0.0.1', 12345), server)
        return [call.args[0] for call in connection.sendall.call_args_list]

    def test_disconnect_only_during_response_writes(self):
        server = Mock(lazy=False, base_path='', stop_token='')
        server.store.get_live_dict.return_value = {}
        for error in (ConnectionAbortedError(10053, 'closed'), ConnectionResetError(), BrokenPipeError()):
            for writes in ([error], [None, error]):
                with self.subTest(error=type(error), writes=len(writes)):
                    sent = self.request(server, '/api/live.json', writes)
                    self.assertEqual(len(sent), len(writes))
        with self.assertRaises(OSError):
            self.request(server, '/api/live.json', [None, OSError('unexpected I/O error')])
        server.store.get_live_dict.side_effect = ConnectionAbortedError('upstream failed')
        with self.assertRaisesRegex(ConnectionAbortedError, 'upstream failed'):
            self.request(server, '/api/live.json')

    def test_live_poll_can_report_waiting_during_first_map_read(self):
        with tempfile.TemporaryDirectory() as folder:
            save = Path(folder) / 'save.xml'
            save.write_text(SAMPLE_SAVE_XML, encoding='utf-8')
            store = MapStore(save_path=save)
            server = Mock(lazy=True, base_path='', stop_token='', store=store, _start_lock=threading.Lock())
            reading, resume = threading.Event(), threading.Event()

            def read():
                reading.set()
                self.assertTrue(resume.wait(10))
                store.refresh_once()

            with patch.object(store, 'start', side_effect=read) as start, ThreadPoolExecutor(2) as pool:
                first = pool.submit(self.request, server, '/api/map.json')
                try:
                    self.assertTrue(reading.wait(3))
                    poll = pool.submit(self.request, server, '/api/live.json')
                    loading = json.loads(poll.result(timeout=3)[1])
                    self.assertEqual(loading['server']['sync_state'], 'waiting')
                    self.assertEqual(loading['server']['mode_label'], 'Loading')
                    self.assertFalse(loading['save_status']['loaded'])
                finally:
                    resume.set()
                self.assertEqual(json.loads(first.result(timeout=3)[1])['stats']['sectors'], 3)
                self.assertTrue(json.loads(self.request(server, '/api/live.json')[1])['save_status']['loaded'])
                start.assert_called_once_with()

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

    def test_stop_is_local_and_explicit(self):
        for args in (dict(host='0.0.0.0'), dict(base_path='/proxy')):
            with self.assertRaises(ValueError):
                create_server(WebMapOptions(port=0, local_stop=True, **args))
        httpd, store = create_server(WebMapOptions(port=0), start_watcher=False)
        with httpd:
            self.assertFalse(httpd.stop_token)
            self.assertIn(b'"stopToken": ""', httpd._ui_bytes)
            thread = threading.Thread(target=httpd.serve_forever, args=(0.02,), daemon=True)
            thread.start()
            base = f'http://127.0.0.1:{httpd.server_port}'
            try:
                with self.assertRaises(HTTPError) as err:
                    urlopen(Request(base+'/api/stop', method='POST'), timeout=2)
                self.assertEqual(err.exception.code, 404)
            finally:
                httpd.shutdown()
                thread.join(2)

    def test_local_stop_accepts_only_this_pages_post(self):
        httpd, store = create_server(WebMapOptions(port=0, local_stop=True), start_watcher=False)
        with httpd:
            thread = threading.Thread(target=httpd.serve_forever, args=(0.02,), daemon=True)
            thread.start()
            base = f'http://127.0.0.1:{httpd.server_port}'
            try:
                with urlopen(base+'/', timeout=2) as page:
                    self.assertIn(httpd.stop_token.encode(), page.read())
                    self.assertEqual(page.headers['Cache-Control'], 'no-store')
                    self.assertEqual(page.headers['X-Frame-Options'], 'DENY')
                headers = {'Origin': base, 'X-X4-Map-Stop': httpd.stop_token}
                for method, extra, status in (
                    ('GET', {}, 404), ('POST', {'Origin': 'null'}, 403),
                    ('POST', {'Host': 'other.invalid'}, 403),
                    ('POST', {'X-X4-Map-Stop': 'another-session'}, 403),
                ):
                    req = Request(base+'/api/stop', method=method, headers={**headers, **extra})
                    with self.assertRaises(HTTPError) as err:
                        urlopen(req, timeout=2)
                    self.assertEqual(err.exception.code, status)
                with urlopen(base+'/health', timeout=2) as resp:
                    self.assertEqual(resp.status, 200)
                with urlopen(Request(base+'/api/stop', method='POST', headers=headers), timeout=2) as resp:
                    self.assertTrue(json.load(resp)['stopping'])
                thread.join(2)
                self.assertFalse(thread.is_alive())
            finally:
                httpd.shutdown()
                thread.join(2)

    def test_x4ls_webmap_cli_help(self):
        proc = subprocess.run(
            [sys.executable, str(ROOT / 'tools' / 'x4ls.py'), 'webmap', '--help'],
            capture_output=True, text=True, timeout=20,
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        for flag in ('--lanes', '--save', '--live-file', '--peer-live-file', '--host', '--port', '--base-path', '--dashboard-url', '--title', '--local-stop', '--current', '--open'):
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
                    '  if prop == "isdocked" then return false end\n'
                    '  return nil\n'
                    'end\n'
                    'GetPlayerSpeed = function() return 1, 2, 255.5 end\n'
                    'X4LAN_CHAT = { names = { [1] = "PilotOne" } }\n'
                )
                M2 = lua2.execute(syncview_lua)
                M2.cfg = lua2.table_from({'native_gate_player_identity_plan': lua2.table_from({'mode': 'factions'})})
                M2.slot = 1
                M2.cfg.native_gate_pilot_window = lua2.table_from([40, 1200])
                self.assertFalse(M2.webmap_poll(11.9, lua2.table_from({'step': 39}), True, True))
                self.assertFalse(out_file.exists())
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
                self.assertEqual(exported['source_slot'], 1)
                self.assertEqual(exported['tick'], 900)
                self.assertEqual(len(exported['players']), 1)
                self.assertEqual(exported['players'][0]['name'], 'PilotOne')
                self.assertEqual(exported['players'][0]['speed'], 255.5)
                M2.slot = 2
                self.assertTrue(M2.webmap_poll(12.5, lua2.table_from({'step': 930}), True, True))
                peer = json.loads(out_file.read_text(encoding='utf-8'))
                self.assertEqual(peer['source_slot'], 2)
                self.assertEqual(peer['players'][0]['slot'], 2)
                self.assertEqual(peer['players'][0]['speed'], 255.5)
                lua2.execute('GetPlayerSpeed = function() return 0, 0, 0/0 end')
                self.assertTrue(M2.webmap_poll(13.0, lua2.table_from({'step': 960}), True, True))
                self.assertIsNone(json.loads(out_file.read_text(encoding='utf-8'))['players'][0]['speed'])
                self.assertEqual(exported['players'][0]['sector'], 'Argon Prime')
                self.assertAlmostEqual(exported['players'][0]['x'], 1234.5, places=1)
                M2.cfg.native_gate_webmap_log = True
                self.assertFalse(M2.webmap_poll(14.0, lua2.table_from({'step': 1020}), True, True))
                self.assertEqual(json.loads(out_file.read_text())['tick'], 960)
        finally:
            if old_env is not None:
                os.environ['X4MP_WEBMAP_FILE'] = old_env
            else:
                os.environ.pop('X4MP_WEBMAP_FILE', None)

    @staticmethod
    def probe_harness():
        return (
            'local state = { active = 1, issued = 0, completed = 0, boot_phase = 3, slot = 1, report_tick = 0, rng = "0" }\n'
            'local gate = {\n'
            '  boot = function() return 0 end,\n'
            '  poll = function() return state end,\n'
            '  load_requested = function() state.boot_phase = 1; return 1 end,\n'
            '  tick_now = function() return 30 end,\n'
            '  pilot_ship = function(k) return ({101,202})[k] end,\n'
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
            '    IsFactionEnemyToFaction = function() return false end,\n'
            '    IsFactionHostileToFaction = function() return false end,\n'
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
            'ConvertStringToLuaID = function(...)\n'
            '  assert(select("#", ...) == 1, "X4 accepts one argument")\n'
            '  local id = ...; assert(id == "101" or id == "202"); return "component:" .. id\n'
            'end\n'
            'GetComponentData = function(id, prop)\n'
            '  assert(id == "component:101" or id == "component:202", "expected component ID")\n'
            '  local is_p1 = id == "component:101"\n'
            '  if prop == "sector" then return is_p1 and "Argon Prime" or "Grand Exchange I" end\n'
            '  if prop == "name" then return is_p1 and "Server Scout" or "Remote Vanguard" end\n'
            '  if prop == "idcode" then return is_p1 and "SRV-001" or "REM-002" end\n'
            '  if prop == "macro" then return "ship_arg_s_scout_01_a_macro" end\n'
            '  if prop == "isdocked" then return false end\n'
            '  return nil\n'
            'end\n'
            'GetPlayerSpeed = function() return 1, 2, 120 end\n'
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
            '      { faction = "player", ship = "00000000000b1573" },\n'
            '      { faction = "x4lan_player2", ship = "0000000000178630" },\n'
            '    },\n'
            '  },\n'
            '}\n'
            '_G._test_state = state\n'
        )

    def test_session_probe_filters_current_enemies_in_both_directions_before_position_lookup(self):
        from lupa.luajit21 import LuaRuntime

        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(self.probe_harness() + """
            X4LAN_CONFIG.native_gate_webmap_log = true
            X4LAN_CONFIG.slot = 'p2'
            _test_state.slot = 2
            GetPlayerOccupiedShipID = function() return 202 end
            gate.faction_present_open = function() return 1 end
            ffi_mock.C.IsFactionEnemyToFaction = function(a,b)
                -- Inside client 2's view its own faction is 'player'.
                first_query = first_query or (a .. '/' .. b)
                return enemy and a == 'x4lan_player2'
            end
            ffi_mock.C.IsFactionHostileToFaction = function(a,b) return war and a == 'player' end
            local position = ffi_mock.C.GetObjectPositionInSector
            lookups = 0
            ffi_mock.C.GetObjectPositionInSector = function(id)
                if id == 101 then lookups = lookups + 1 end
                return position(id)
            end
            samples = {}
            DebugError = function(row)
                local text = row:match('WEBMAP_PAYLOAD (.*)')
                if text then samples[#samples + 1] = text end
            end
            function step(tick, a, b)
                enemy, war = a, b
                _test_state.issued = tick
                _probe_update()
            end
            function missing() ffi_mock.C.IsFactionEnemyToFaction = nil end
        """)
        for name in ('native_gate_transfer_core.lua', 'native_gate_probe.lua'):
            lua.execute((ROOT / 'tools' / 'dev' / name).read_text(encoding='utf-8'))
        lua.execute("""
            step(60, false, false)
            step(120, true, false)
            step(180, false, true)
            step(240, false, false)
            missing()
            X4LAN_CHAT = {color_of = function(k) return k == 2 and {r = 190, g = 110, b = 40} or nil end}
            step(300, false, false)
        """)
        self.assertEqual(lua.globals().first_query, 'player/x4lan_player2')
        self.assertEqual(lua.globals().lookups, 2)
        samples = [json.loads(v) for v in lua.globals().samples.values()]
        self.assertTrue(all(s['company_filter'] for s in samples))
        self.assertEqual([[p['slot'] for p in s['players']] for s in samples], [[1, 2], [2], [2], [1, 2], [2]])
        self.assertEqual([samples[k]['players'][-1].get('color') for k in (3, 4)], [None, '#be6e28'])   # what /color gave

    def test_probe_log_export_in_restricted_game_lua(self):
        from lupa.luajit21 import LuaRuntime

        probe_lua = (ROOT / 'tools' / 'dev' / 'native_gate_probe.lua').read_text(encoding='utf-8')
        for enabled in ('nil', 'false', '"true"', 'true'):
            with self.subTest(enabled=enabled):
                lua = LuaRuntime(unpack_returned_tuples=True)
                lua.execute(self.probe_harness())
                lua.execute('X4LAN_CONFIG.native_gate_webmap_log = ' + enabled)
                lua.execute("""
                    os, io = nil, nil
                    X4LAN_CONFIG.slot = 'p2'
                    _test_state.slot = 2
                    GetPlayerOccupiedShipID = function() return 202 end
                    GetPlayerSpeed = function() return 0, 0, 154.5 end
                    samples = {}
                    DebugError = function(row)
                        local prefix = '[X4LAN] WEBMAP_PAYLOAD '
                        if row:sub(1, #prefix) == prefix then
                            samples[#samples + 1] = row:sub(#prefix + 1)
                        end
                    end
                """)
                lua.execute(probe_lua)
                lua.execute("""
                    X4LAN_SYNCVIEW = {webmap_poll = function() return true end}
                    _test_state.issued = 60; _probe_update()
                    _test_state.issued = 90; _probe_update()
                    _test_state.issued = 120; _probe_update()
                """)
                samples = [json.loads(v) for v in lua.globals().samples.values()]
                if enabled != 'true':
                    self.assertEqual(samples, [])
                    continue
                self.assertEqual([s['tick'] for s in samples], [60, 120])
                for sample in samples:
                    self.assertEqual(sample['source_slot'], 2)
                    self.assertEqual([(p['slot'], p['speed']) for p in sample['players']], [(1, None), (2, 154.5)])

    def test_walk_from_a_docked_ship_to_a_station_and_back_on_both_export_paths(self):
        from lupa.luajit21 import LuaRuntime

        for exporter in ('probe', 'syncview'):
            with self.subTest(exporter=exporter), tempfile.TemporaryDirectory() as td:
                lua = LuaRuntime(unpack_returned_tuples=True)
                lua.execute(self.probe_harness() + """
                    test_gate = gate
                    gate.pilot_foot_walking = function(slot)
                        if slot ~= 2 then wrong_slot = slot end
                        return walking
                    end
                    X4LAN_CONFIG.slot = 'p2'
                    X4LAN_CONFIG.native_gate_pilot_window = {40,1840}
                    _test_state.slot = 2
                    GetPlayerOccupiedShipID = nil
                    ffi_mock.C.GetPlayerOccupiedShipID = function()
                        if occupied == nil then error('unavailable') end
                        return occupied
                    end
                    ffi_mock.C.GetPlayerContainerID = function() return container end
                    ffi_mock.C.GetContextByClass = function(id, kind, self)
                        assert(self and id == container)
                        if kind == 'ship' then return id == 202 and 202 or 0 end
                        if kind == 'station' then return (id == 202 or id == 303) and 303 or 0 end
                        return 0
                    end
                    local prop = GetComponentData
                    GetComponentData = function(id, key)
                        if key == 'isdocked' then return true end
                        return prop(id, key)
                    end
                    GetPlayerSpeed = function() return 0, 0, nil end
                    DebugError = function(row)
                        payload = row:match('%[X4LAN%] WEBMAP_PAYLOAD (.+)') or payload
                    end
                """)
                g = lua.globals()
                path = Path(td) / 'live-map.json'
                if exporter == 'probe':
                    lua.execute('os, io = nil, nil; X4LAN_CONFIG.native_gate_webmap_log = true')
                    lua.execute((ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8'))
                else:
                    view = lua.execute((ROOT / 'tools/dev/native_gate_syncview.lua').read_text(encoding='utf-8'))
                    view.cfg, view.slot, view.gate = g.X4LAN_CONFIG, 2, g.test_gate
                    view.ffi, view.webmap_path = lua.eval('require("ffi")'), str(path)
                for i, (occupied, container, walking, location, foot) in enumerate([
                    (202, 202, 0, 'occupied', False), (0, 202, 0, 'unseated', False),
                    (0, 202, 1, 'ship_interior', True), (0, 0, 1, 'on_foot', True),
                    (0, 303, 1, 'station', True), (101, 303, 1, 'station', True), (0, 404, 1, 'on_foot', True),
                    (None, 303, 1, 'station', True), (None, 303, None, 'unknown', False),
                    (0, 303, None, 'station', True), (202, 202, 0, 'occupied', False),
                ]):
                    tick = 40 + i * 60
                    g.occupied, g.container, g.walking = occupied, container, walking
                    if exporter == 'probe':
                        g._test_state.issued = tick
                        g._probe_update()
                        report = json.loads(g.payload)
                    else:
                        self.assertTrue(view.webmap_poll(i * 3, lua.table_from({'step': tick}), True, True))
                        report = json.loads(path.read_text())
                    self.assertEqual((report['source_slot'], report['tick']), (2, tick))
                    a, b = report['players']
                    self.assertNotIn('pilot_location', a)
                    self.assertFalse(a.get('on_foot'))
                    self.assertEqual((b.get('pilot_location'), b['on_foot'], b['speed']), (location, foot, None))
                    self.assertEqual((b['ship_code'], b['x'], b['z']), ('REM-002', -900, 3100))
                self.assertIsNone(g.wrong_slot)
                if exporter == 'probe':
                    g.payload, g._test_state.issued = None, 1900
                    g._probe_update()
                    self.assertIsNone(g.payload)
                else:
                    self.assertFalse(view.webmap_poll(99, lua.table_from({'step': 1900}), True, True))

    def test_first_pilot_on_foot_keeps_own_coop_ship_despite_a_stale_occupied_id(self):
        from lupa.luajit21 import LuaRuntime

        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(self.probe_harness() + """
            X4LAN_CONFIG.native_gate_player_identity_plan = nil
            X4LAN_CONFIG.native_gate_webmap_log = true
            X4LAN_CONFIG.native_gate_pilot_window = {40,1840}
            gate.pilot_foot_walking = function(k) assert(k == 1); return 1 end
            GetPlayerOccupiedShipID = function() return 202 end
            GetPlayerContainerID = function() return 303 end
            DebugError = function(row) payload = row:match('WEBMAP_PAYLOAD (.+)$') or payload end
        """)
        lua.execute((ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8'))
        lua.execute('_test_state.issued = 1840; _probe_update()')
        report = json.loads(lua.globals().payload)
        self.assertEqual((report['source_slot'], report['tick']), (1, 1840))
        pilot, = report['players']
        self.assertEqual((pilot['pilot_location'], pilot['on_foot'], pilot['speed']), ('on_foot', True, None))
        self.assertEqual((pilot['ship_code'], pilot['x']), ('SRV-001', 4200.5))

    def test_second_pilot_does_not_publish_the_first_ship_during_snapshot_load(self):
        from lupa.luajit21 import LuaRuntime

        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(self.probe_harness())
        lua.execute("""
            X4LAN_CONFIG.native_gate_webmap_log = true
            X4LAN_CONFIG.native_gate_pilot_window = {40, 1840}
            X4LAN_CONFIG.slot = 'p2'
            _test_state.slot = 2
            GetPlayerOccupiedShipID = function() return _test_state.issued < 20 and 101 or 202 end
            samples = {}
            DebugError = function(row)
                local payload = row:match('WEBMAP_PAYLOAD (.+)$')
                if payload then samples[#samples + 1] = payload end
            end
        """)
        lua.execute((ROOT / 'tools' / 'dev' / 'native_gate_probe.lua').read_text(encoding='utf-8'))
        lua.execute("""
            for _, tick in ipairs({1, 19, 20, 39, 40, 41, 99, 100}) do
                _test_state.issued = tick
                _probe_update()
            end
        """)
        samples = [json.loads(v) for v in lua.globals().samples.values()]
        self.assertEqual([s['tick'] for s in samples], [40, 100])
        for sample in samples:
            self.assertEqual(sample['source_slot'], 2)
            self.assertEqual([(p['slot'], p['x']) for p in sample['players']], [(1, 4200.5), (2, -900.0)])

    def test_probe_headless_webmap_tick_inert_when_unset_and_writes_when_set(self):
        """A headless server can still write directly to X4MP_WEBMAP_FILE every 60 ticks."""
        from lupa.luajit21 import LuaRuntime

        probe_lua = (ROOT / 'tools' / 'dev' / 'native_gate_probe.lua').read_text(encoding='utf-8')
        harness = self.probe_harness()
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
                self.assertEqual(first['source_slot'], 1)
                self.assertEqual(first['tick'], 60)
                self.assertAlmostEqual(first['hz'], 30.0, places=1)
                self.assertEqual(first['sync_state'], 'in_sync')
                self.assertEqual(len(first['players']), 2)
                self.assertEqual(first['players'][0]['name'], 'LinuxVPS')
                self.assertEqual(first['players'][0]['sector'], 'Argon Prime')
                self.assertAlmostEqual(first['players'][0]['x'], 4200.5, places=1)
                self.assertEqual(first['players'][1]['name'], 'Claude-Opus-1')
                self.assertEqual(first['players'][1]['sector'], 'Grand Exchange I')
                self.assertEqual([p['ship_code'] for p in first['players']], ['SRV-001', 'REM-002'])
                self.assertEqual(first['players'][0]['speed'], 120)
                self.assertIsNone(first['players'][1]['speed'])

                # Within 60-tick stride: skipped (file stays at tick 60)
                lua2.execute('_test_state.issued = 90; _probe_update()')
                mid = json.loads(out_file.read_text(encoding='utf-8'))
                self.assertEqual(mid['tick'], 60)

                # 60 ticks later: updated via _probe_update()
                lua2.execute('_test_state.issued = 120; _probe_update()')
                second = json.loads(out_file.read_text(encoding='utf-8'))
                self.assertEqual(second['tick'], 120)

                # The second exporter runs in its own Lua state and supplies a real zero.
                other_file = Path(td) / 'peer.json'
                os.environ['X4MP_WEBMAP_FILE'] = str(other_file)
                peer = LuaRuntime(unpack_returned_tuples=True)
                peer.execute(harness)
                peer.execute("""
                    X4LAN_CONFIG.slot = 'p2'
                    _test_state.slot = 2
                    GetPlayerOccupiedShipID = function() return 202 end
                    GetPlayerSpeed = function() return 9, 8, 0 end
                """)
                peer.execute(probe_lua)
                peer.execute('_test_state.issued = 120; _probe_update()')
                self.assertEqual(json.loads(other_file.read_text())['source_slot'], 2)
                store = MapStore(live_file=out_file, peer_live_file=other_file)
                store.refresh_once()
                self.assertEqual([(p['slot'], p['speed']) for p in store.get_live_dict()['players']],
                                 [(1, 120), (2, 0)])
        finally:
            if old_env is not None:
                os.environ['X4MP_WEBMAP_FILE'] = old_env
            else:
                os.environ.pop('X4MP_WEBMAP_FILE', None)


if __name__ == '__main__':
    unittest.main()
