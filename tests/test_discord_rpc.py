"""Unit tests for Discord Rich Presence (src/lockstep/launcher/discord_rpc.py) and
Lua Steam Rich Presence wiring (tools/dev/native_gate_syncview.lua)."""
import json
from pathlib import Path
import struct
import sys
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from lockstep.launcher import discord_rpc  # noqa: E402
from test_native_gate_chat import FakeX4  # noqa: E402

SYNCVIEW = (ROOT / 'tools/dev/native_gate_syncview.lua').read_text(encoding='utf-8')
REPLAY = (ROOT / 'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')


class FakeTransport:
    """In-memory Discord IPC pipe/socket fake recording raw framed writes."""

    def __init__(self, *, connect_ok=True, fail_on_write=None):
        self.connect_ok = connect_ok
        self.fail_on_write = fail_on_write
        self.connected = False
        self.closed = False
        self.sent = []
        self._rx = bytearray()

    def connect(self):
        if not self.connect_ok:
            return False
        self.connected = True
        return True

    def write(self, data):
        if self.fail_on_write is not None and len(self.sent) >= self.fail_on_write:
            raise TimeoutError('simulated IPC stall')
        op, length = struct.unpack('<II', data[:8])
        payload = json.loads(data[8:8 + length].decode('utf-8'))
        self.sent.append((op, payload))
        if op == discord_rpc.OP_HANDSHAKE:
            resp = discord_rpc.pack_frame(discord_rpc.OP_FRAME, {'evt': 'READY', 'cmd': 'DISPATCH'})
            self._rx.extend(resp)
        elif op == discord_rpc.OP_FRAME:
            resp = discord_rpc.pack_frame(discord_rpc.OP_FRAME, {'cmd': 'SET_ACTIVITY', 'nonce': payload.get('nonce')})
            self._rx.extend(resp)

    def read_exact(self, n):
        if len(self._rx) < n:
            raise EOFError('short fake rx')
        out = bytes(self._rx[:n])
        del self._rx[:n]
        return out

    def close(self):
        self.connected = False
        self.closed = True


class DiscordRpcFramingAndPrivacy(unittest.TestCase):
    def test_binary_framing_roundtrip(self):
        payload = {'v': 1, 'client_id': discord_rpc.DEFAULT_CLIENT_ID}
        frame = discord_rpc.pack_frame(discord_rpc.OP_HANDSHAKE, payload)
        op, length = discord_rpc.unpack_header(frame[:8])
        self.assertEqual(op, discord_rpc.OP_HANDSHAKE)
        self.assertEqual(length, len(frame) - 8)
        self.assertEqual(json.loads(frame[8:].decode('utf-8')), payload)
        with self.assertRaises(ValueError):
            discord_rpc.unpack_header(b'short')

    def test_client_id_default_and_override(self):
        self.assertEqual(discord_rpc.DEFAULT_CLIENT_ID, '1583998400695767183')
        self.assertEqual(discord_rpc.client_id({}), '1583998400695767183')
        self.assertEqual(discord_rpc.client_id({'X4LS_DISCORD_CLIENT_ID': '999888777666'}), '999888777666')
        # Non-numeric override safely falls back to default
        self.assertEqual(discord_rpc.client_id({'X4LS_DISCORD_CLIENT_ID': 'not-a-number'}), '1583998400695767183')

    def test_privacy_scrubbing_and_session_hashing(self):
        raw_secret = 'deadbeef0123456789abcdef01234567'
        hashed = discord_rpc.hash_session_id(raw_secret)
        self.assertTrue(hashed.startswith('x4_'))
        self.assertNotIn(raw_secret[:8], hashed)
        self.assertEqual(hashed, discord_rpc.hash_session_id(raw_secret))
        self.assertEqual(discord_rpc.hash_session_id(''), '')

        dirty = 'Hosting 192.168.1.42:47777 code=ABCD-1234 https://example.com/join ' + raw_secret
        clean = discord_rpc.scrub_text(dirty)
        self.assertNotIn('192.168.1.42', clean)
        self.assertNotIn('47777', clean)
        self.assertNotIn('ABCD-1234', clean)
        self.assertNotIn('https://', clean)
        self.assertNotIn(raw_secret, clean)

        act = discord_rpc.build_activity(
            'playing',
            company='own',
            connected=3,
            max_players=4,
            session_id='192.168.1.42:47777:' + raw_secret,
            start_ts=1700000000,
        )
        serialized = json.dumps(act)
        self.assertNotIn('192.168.1.42', serialized)
        self.assertNotIn(raw_secret, serialized)
        self.assertEqual(act['details'], "Silver's Multiplayer Mod · Own Companies")   # Discord writes 'Playing' above it
        self.assertEqual(act['state'], 'Own Companies · In Sync')
        self.assertEqual(act['assets']['large_text'], "Silver's Multiplayer Mod")
        self.assertEqual(act['party']['size'], [3, 4])
        self.assertEqual(act['timestamps']['start'], 1700000000)

        # Sector & activity scrubbing + formatting
        act2 = discord_rpc.build_activity(
            'playing',
            company='shared',
            connected=2,
            max_players=4,
            activity='In Combat 10.0.0.5',
            sector="Hatikvah's Choice I code=SECRET99",
        )
        self.assertEqual(act2['details'], "In Combat · Hatikvah's Choice I")
        self.assertEqual(act2['state'], 'Co-op · In Sync')
        self.assertNotIn('10.0.0.5', json.dumps(act2))
        self.assertNotIn('SECRET99', json.dumps(act2))

    def test_parse_presence_line_and_scrubbing(self):
        self.assertEqual(
            discord_rpc.parse_presence_line("[X4LAN] PRESENCE_STATE activity=In Combat sector=Hatikvah's Choice I"),
            ('In Combat', "Hatikvah's Choice I"),
        )
        self.assertEqual(
            discord_rpc.parse_presence_line('[X4LAN] PRESENCE_STATE activity=Trading sector=-'),
            ('Trading', ''),
        )
        self.assertEqual(
            discord_rpc.parse_presence_line('[X4LAN] PRESENCE_STATE activity=Cruising sector=Argon Prime 192.168.1.9'),
            ('Cruising', 'Argon Prime'),
        )
        self.assertIsNone(discord_rpc.parse_presence_line('[X4LAN] SYNCVIEW_STATUS frames=100'))

    def test_unix_ipc_candidates_include_xdg_and_tmp(self):
        paths = discord_rpc.unix_ipc_candidates({'XDG_RUNTIME_DIR': '/run/user/1000', 'TMPDIR': '/var/tmp'})
        self.assertIn(str(Path('/run/user/1000/discord-ipc-0')), [str(Path(p)) for p in paths])
        self.assertIn(str(Path('/tmp/discord-ipc-9')), [str(Path(p)) for p in paths])


class DiscordPresenceLifecycle(unittest.TestCase):
    def make_client(self, *, environ=None, connect_ok=True, fail_on_write=None):
        now = [100.0]
        wall = [1700000000.0]
        transports = []

        def factory():
            t = FakeTransport(connect_ok=connect_ok, fail_on_write=fail_on_write)
            transports.append(t)
            return t

        client = discord_rpc.DiscordPresence(
            environ={} if environ is None else environ,
            clock=lambda: now[0],
            wall_clock=lambda: wall[0],
            transport_factory=factory,
            pid=4242,
        )
        return client, transports, now, wall

    def test_full_phase_transitions_and_clear(self):
        client, transports, now, wall = self.make_client()

        # 1. Lobby (host)
        self.assertTrue(client.update('lobby', role='host', connected=1, max_players=4, session_id='secret-token-1'))
        self.assertEqual(len(transports), 1)
        sent = transports[0].sent
        self.assertEqual(sent[0], (discord_rpc.OP_HANDSHAKE, {'v': 1, 'client_id': discord_rpc.DEFAULT_CLIENT_ID}))
        self.assertEqual(sent[1][0], discord_rpc.OP_FRAME)
        act1 = sent[1][1]['args']['activity']
        self.assertEqual(sent[1][1]['args']['pid'], 4242)
        self.assertEqual(act1['details'], 'In Multiplayer Lobby')
        self.assertEqual(act1['state'], 'Hosting · Waiting for players')
        self.assertEqual(act1['party']['size'], [1, 4])
        self.assertEqual(act1['assets']['large_image'], 'x4_online')

        # 2. Loading (phase change fires immediately even within 5 s)
        now[0] += 1.0
        self.assertTrue(client.update('loading', connected=2, max_players=4, session_id='secret-token-1'))
        self.assertEqual(sent[-1][1]['args']['activity']['details'], "Silver's Multiplayer Mod")
        self.assertEqual(sent[-1][1]['args']['activity']['state'], 'Loading Shared Universe')

        # 3. Playing (Co-op, sets start timestamp + live sector & activity)
        now[0] += 1.0
        wall[0] = 1700000123.0
        self.assertTrue(client.update('playing', company='shared', connected=2, max_players=4, session_id='secret-token-1'))
        act_play = sent[-1][1]['args']['activity']
        self.assertEqual(act_play['details'], "Silver's Multiplayer Mod · Co-op")
        self.assertEqual(act_play['state'], 'Co-op · In Sync')
        self.assertEqual(act_play['assets']['large_text'], "Silver's Multiplayer Mod")
        self.assertEqual(act_play['timestamps']['start'], 1700000123)

        # 3b. Live activity + sector update while playing (after 5 s rate limit)
        now[0] += 6.0
        self.assertTrue(client.update(
            'playing', company='shared', connected=2, max_players=4, session_id='secret-token-1',
            activity='Trading', sector='Argon Prime',
        ))
        act_live = sent[-1][1]['args']['activity']
        self.assertEqual(act_live['details'], 'Trading · Argon Prime')
        self.assertEqual(act_live['state'], 'Co-op · In Sync')
        self.assertEqual(act_live['timestamps']['start'], 1700000123)

        # 4. Resyncing
        now[0] += 1.0
        self.assertTrue(client.update('resyncing', connected=2, max_players=4, session_id='secret-token-1'))
        self.assertEqual(sent[-1][1]['args']['activity']['details'], "Silver's Multiplayer Mod")
        self.assertEqual(sent[-1][1]['args']['activity']['state'], 'Resyncing Session')

        # 5. Clear sends empty SET_ACTIVITY + OP_CLOSE and closes transport
        self.assertTrue(client.clear())
        self.assertEqual(sent[-2][0], discord_rpc.OP_FRAME)
        self.assertNotIn('activity', sent[-2][1]['args'])
        self.assertEqual(sent[-1][0], discord_rpc.OP_CLOSE)
        self.assertTrue(transports[0].closed)

    def test_rate_limiting_and_dedup(self):
        client, transports, now, _ = self.make_client()
        self.assertTrue(client.update('lobby', role='host', connected=1, max_players=4, session_id='s1'))
        # Same payload -> deduped even after 10 s
        now[0] += 10.0
        self.assertFalse(client.update('lobby', role='host', connected=1, max_players=4, session_id='s1'))
        # Changed player count within 5 s of last send -> rate-limited
        self.assertTrue(client.update('lobby', role='host', connected=2, max_players=4, session_id='s1'))
        now[0] += 2.0
        self.assertFalse(client.update('lobby', role='host', connected=3, max_players=4, session_id='s1'))
        # After 5 s -> allowed
        now[0] += 3.5
        self.assertTrue(client.update('lobby', role='host', connected=3, max_players=4, session_id='s1'))
        self.assertEqual(transports[0].sent[-1][1]['args']['activity']['party']['size'], [3, 4])

    def test_opt_out_and_custom_client_id(self):
        for off in ('0', 'false', 'OFF', 'no'):
            client, transports, _, _ = self.make_client(environ={'X4LS_DISCORD_RPC': off})
            self.assertFalse(client.enabled())
            self.assertFalse(client.update('playing', connected=2, max_players=2))
            self.assertEqual(len(transports), 0)

        client, transports, _, _ = self.make_client(environ={'X4LS_DISCORD_CLIENT_ID': '123456789012'})
        self.assertTrue(client.update('lobby', role='join', connected=2, max_players=3))
        self.assertEqual(transports[0].sent[0][1]['client_id'], '123456789012')
        self.assertEqual(transports[0].sent[1][1]['args']['activity']['state'], 'Joining Session')

    def test_fail_silent_and_reconnect_backoff(self):
        # Discord not running
        client, transports, now, _ = self.make_client(connect_ok=False)
        self.assertFalse(client.update('lobby', connected=1, max_players=2))
        self.assertEqual(len(transports), 1)
        # Backoff suppresses immediate retry spam
        now[0] += 5.0
        self.assertFalse(client.update('playing', connected=2, max_players=2))
        self.assertEqual(len(transports), 1)
        # After reconnect backoff (30 s), retries cleanly
        now[0] += 31.0
        self.assertFalse(client.update('playing', connected=2, max_players=2))
        self.assertEqual(len(transports), 2)

        # Mid-session write timeout disconnects cleanly without raising
        client2, transports2, _, _ = self.make_client(fail_on_write=1)
        self.assertFalse(client2.update('playing', connected=2, max_players=2))
        self.assertTrue(transports2[0].closed)
        self.assertTrue(client2.clear())

    def test_on_progress_phase_mapping(self):
        seen = []
        orig_notify, orig_clear = discord_rpc.notify, discord_rpc.clear
        try:
            discord_rpc.notify = lambda phase, **kw: seen.append((phase, kw))
            discord_rpc.clear = lambda: seen.append(('clear', {}))
            discord_rpc.on_progress_phase('hosting', {'game': {'players_max': 4, 'company': 'own'},
                                                      'players': [{'slot': 1}, {'slot': 2}]}, kind='host')
            discord_rpc.on_progress_phase('loading', {'game': {'players_max': 4}}, kind='host')
            discord_rpc.on_progress_phase('preparing', {'game': {'players_max': 4}}, kind='restart_host')
            discord_rpc.on_progress_phase('idle', {}, kind='host')
        finally:
            discord_rpc.notify, discord_rpc.clear = orig_notify, orig_clear
        self.assertEqual([item[0] for item in seen], ['lobby', 'loading', 'resyncing', 'clear'])
        self.assertEqual(seen[0][1]['company'], 'own')
        self.assertEqual(seen[0][1]['max_players'], 4)


class SteamRichPresenceLua(unittest.TestCase):
    def setUp(self):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(FakeX4.SETUP)
        lua.execute(REPLAY)
        lua.execute(SYNCVIEW)
        lua.execute('''
          steam_calls = {}
          steam_clears = 0
          sync_text = 'age_ms=200 count=5 refused=0 view=1200|0|-|0|1:aa,2:aa|1:30,2:35|2|4'
          poll = {issued = 1200, completed = 1199}
          in_menu = false
          gate = {
            sync_view = function() return sync_text end,
            poll = function() return poll end,
            ui_key = function() return 0 end,
            steam_rich_presence = function(status, group_id, group_size)
              steam_calls[#steam_calls + 1] = {status = status, group_id = group_id, group_size = group_size}
              return 1
            end,
            steam_rich_presence_clear = function()
              steam_clears = steam_clears + 1
              return 1
            end,
          }
          X4LAN_SYNCVIEW.now = function() return clock end
          X4LAN_SYNCVIEW.in_game = function() return not in_menu end
          function GetCurTime() return 100.0 end
          X4LAN_SYNCVIEW.start{
            cfg = {native_gate_tick_hz = 30, token = 'secret_raw_token_999', company = 'shared'},
            gate = gate, slot = 1, clients = 3, release = "Silver's Multiplayer Mod 0.25"
          }
        ''')
        self.g = lua.globals()
        self.M = self.g.X4LAN_SYNCVIEW

    def calls(self):
        t = self.g.steam_calls
        return [t[i] for i in range(1, len(t) + 1)]

    def test_throttled_updates_privacy_and_clear(self):
        self.g.clock = 0.0
        self.M.update()
        calls = self.calls()
        self.assertEqual(len(calls), 1)
        # 2 active digests out of 3 clients, fallback without live player globals
        self.assertEqual(calls[0].status, "Silver's Multiplayer Mod · Co-op · In Sync (2/3)")
        self.assertTrue(str(calls[0].group_id).startswith('x4_'))
        self.assertNotIn('secret_raw_token', str(calls[0].group_id))
        self.assertEqual(calls[0].group_size, 3)

        # Unchanged within 15 s -> throttled (no extra call)
        self.g.clock = 10.0
        self.M.update()
        self.assertEqual(len(self.calls()), 1)

        # After 15 s -> periodic refresh fires
        self.g.clock = 16.0
        self.M.update()
        self.assertEqual(len(self.calls()), 2)

        # Phase change (menu/loading) fires immediately without waiting 15 s
        self.g.in_menu = True
        self.g.clock = 17.0
        self.M.update()
        self.assertEqual(len(self.calls()), 3)
        self.assertEqual(self.calls()[-1].status, "Silver's Multiplayer Mod · Loading Shared Universe")

        # Clear hook calls gate.steam_rich_presence_clear()
        self.assertTrue(self.M.steam_clear())
        self.assertEqual(self.g.steam_clears, 1)

    def test_live_sector_activity_and_presence_log_bridge(self):
        self.lua.execute('''
          mock_ship = 101
          mock_comp = {
            [101] = {sector = "Hatikvah's Choice I", macro = 'ship_arg_s_fighter_01_a_macro',
                     shieldpercent = 72, shieldmax = 1000, isdocked = false}
          }
          function GetPlayerOccupiedShipID() return mock_ship end
          function GetPlayerContainerID() return mock_ship end
          function GetPlayerActivity() return 'none' end
          -- the words X4 knows; it writes an error row into the player's log for any other
          x4_words = {sector=1, sectorid=1, name=1, macro=1, isdocked=1, shieldpercent=1, shieldmax=1}
          asked_wrong = {}
          function GetComponentData(id, prop)
            if not x4_words[prop] then asked_wrong[#asked_wrong + 1] = prop end
            return mock_comp[id] and mock_comp[id][prop]
          end
        ''')
        self.g.clock = 0.0
        self.M.update()
        self.assertEqual(self.calls()[-1].status, "In Combat · Hatikvah's Choice I (2/3)")
        logs = [str(self.g.logs[i]) for i in range(1, len(self.g.logs) + 1)]
        self.assertIn("[X4LAN] PRESENCE_STATE activity=In Combat sector=Hatikvah's Choice I", logs)

        # Switching to Trading in Argon Prime after 5 s poll window updates Steam + emits new PRESENCE_STATE row
        self.lua.execute('''
          mock_comp[101].shieldpercent = 100
          mock_comp[101].sector = 'Argon Prime'
          Menus = {{name = 'TradeMenu', shown = true}}
        ''')
        self.g.clock = 6.0
        self.M.update()
        self.assertEqual(self.calls()[-1].status, 'Trading · Argon Prime (2/3)')
        logs = [str(self.g.logs[i]) for i in range(1, len(self.g.logs) + 1)]
        self.assertIn('[X4LAN] PRESENCE_STATE activity=Trading sector=Argon Prime', logs)

        # Unchanged state on next poll does NOT emit duplicate PRESENCE_STATE row
        before = sum('PRESENCE_STATE' in s for s in logs)
        self.g.clock = 12.0
        self.M.update()
        logs2 = [str(self.g.logs[i]) for i in range(1, len(self.g.logs) + 1)]
        self.assertEqual(sum('PRESENCE_STATE' in s for s in logs2), before)

        # The speed is X4's own HUD read; without it (the cases above) the ship counts as idle
        self.lua.execute('''
          Menus = {}
          X4LAN_SYNCVIEW.ffi = {C = {GetComponentDetails = function(id, connection)
            assert(id == 101 and connection == '')
            return {speed = 220}
          end}}
        ''')
        self.g.clock = 18.0
        self.M.update()
        self.assertEqual(self.calls()[-1].status, 'Cruising · Argon Prime (2/3)')
        self.assertEqual(list(self.g.asked_wrong.values()), [])

    def test_opt_out_and_missing_gate_method_fail_silent(self):
        self.lua.execute('X4LAN_SYNCVIEW.cfg.native_gate_steam_presence = false')
        self.g.clock = 1.0
        self.M.update()
        self.assertEqual(len(self.calls()), 0)

        self.lua.execute('X4LAN_SYNCVIEW.cfg.native_gate_steam_presence = true; gate.steam_rich_presence = nil; gate.steam_rich_presence_clear = nil')
        self.g.clock = 2.0
        self.M.update()
        self.assertFalse(self.M.steam_clear())


if __name__ == '__main__':
    unittest.main()
