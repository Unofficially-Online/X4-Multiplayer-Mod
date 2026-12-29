"""The adaptive input delay as a session default (1 Dec: an internet game at about 170 ms round trip ran at 0.3x with the
fixed window k=1): which sessions get it (session.adaptive_window), the relay's and the clients' side of it, the netplay
start, the master's ask, the relay's plan with the internet slack, and the chat's delay line.

Unit tests of the launcher, the relay's plan and the chat module under LuaJIT; the live proof is a native run."""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import lobby, masterclient, netplay, session  # noqa: E402
from native_gate_adaptive import AdaptiveBarrier  # noqa: E402

CONFIG = '''X4LAN_CONFIG.enabled = false
X4LAN_CONFIG.native_gate_test = true
X4LAN_CONFIG.port = @X4LANE_PORT@
X4LAN_CONFIG.token = "@X4LANE_TOKEN@"
X4LAN_CONFIG.slot = "@X4LANE_SLOT@"
X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@
X4LAN_CONFIG.native_gate_pilot_window = {40,72040}
X4LAN_CONFIG.native_gate_play_mode = true
'''


def overlay(folder, extra='', recipe=None):
    path = Path(folder) / 'overlay'
    (path / 'ui').mkdir(parents=True)
    (path / 'ui/config.lua.append').write_text(CONFIG + extra)
    data = {'kind': 'x4ls-play-recipe', 'version': 1, 'players': 2, 'open': [], 'mixed_platform': False, 'set': []}
    data.update(recipe or {})
    (path / 'play-recipe.json').write_text(json.dumps(data))
    return path


class WhichSessionsTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        patcher = mock.patch.dict(os.environ)
        patcher.start()
        os.environ.pop('X4LS_FIXED_WINDOW', None)
        self.addCleanup(patcher.stop)

    def make(self, name, extra='', recipe=None):
        return overlay(Path(self.folder.name) / name, extra, recipe)

    def test_a_play_session_on_the_defaults_is_adaptive(self):
        self.assertTrue(session.adaptive_window(self.make('a')))

    def test_sessions_that_need_a_fixed_window_keep_it(self):
        fixed = {'lookahead': "X4LAN_CONFIG.native_gate_lookahead = 2\n",
                 'pilot': 'X4LAN_CONFIG.native_gate_pilot_delay = 5\n',
                 'predict': 'X4LAN_CONFIG.native_gate_pilot_predict = true\n',
                 'orders': 'X4LAN_CONFIG.native_gate_player_orders = true\n',
                 'crypto': "X4LAN_CONFIG.native_gate_wire_crypto = 'x4c1:abc'\n",
                 'peer': 'X4LAN_CONFIG.native_gate_peer_window = 2\n'}
        for name, extra in fixed.items():
            self.assertFalse(session.adaptive_window(self.make(name, extra)), name)
        # Hot-joinable games now support protocol 5 adaptive window (X4MJ SEC_ADAPT)
        self.assertTrue(session.adaptive_window(self.make('join', 'X4LAN_CONFIG.native_gate_join = {absent={2}}\n')))
        self.assertTrue(session.adaptive_window(self.make('open', recipe={'open': [2]})))
        self.assertFalse(session.adaptive_window(self.make('mixed', recipe={'mixed_platform': True})))
        plain = self.make('plain')
        self.assertTrue(session.adaptive_window(plain, open_slots=(2,)))
        self.assertFalse(session.adaptive_window(plain, solo=1))
        os.environ['X4LS_FIXED_WINDOW'] = '1'
        self.assertFalse(session.adaptive_window(plain))

    def test_an_overlay_built_adaptive_is_one(self):
        built = self.make('built', "X4LAN_CONFIG.native_gate_lookahead = 'adaptive'\nX4LAN_CONFIG.native_gate_lookahead_max = 6\n")
        self.assertTrue(session.adaptive_window(built))

    def test_an_unreadable_overlay_is_not_adaptive(self):
        self.assertFalse(session.adaptive_window(Path(self.folder.name) / 'missing'))


class SidesTests(unittest.TestCase):
    def test_the_relay_runs_protocol_5_with_the_stall_drop(self):
        o = session.Options(clients=2, overlay=Path('x'), ticks=900, tick_hz=30, play=True, lookahead=1,
                            stall_drop_ms=15000, adaptive=True)
        cmd = session.relay_command(o, 47000, 'b' * 32, Path('run'))
        text = ' '.join(cmd)
        self.assertIn(f'--lookahead {session.ADAPTIVE_KMAX} --adaptive --adaptive-changes --adaptive-raise-settle 2 --adaptive-slack '
                      f'{session.ADAPTIVE_SLACK} --adaptive-pilot-max {session.ADAPTIVE_PILOT_MAX}', text)
        self.assertEqual(cmd.count('--lookahead'), 1)
        self.assertIn('--stall-drop-ms 15000', text)
        self.assertNotIn('--end-with-host', text)   # x4ls play: the others play on without player 1
        o.host_left_s = session.HOST_LEFT_S          # netplay: the game ends with its host, after the others saved it
        self.assertIn(f'--end-with-host {session.HOST_LEFT_S:g}', ' '.join(session.relay_command(o, 47000, 'b' * 32, Path('run'))))
        o.adaptive = False
        self.assertIn('--lookahead 1', ' '.join(session.relay_command(o, 47000, 'b' * 32, Path('run'))))
        self.assertNotIn('--end-with-host', ' '.join(session.relay_command(o, 47000, 'b' * 32, Path('run'))))   # protocol 5 only

    def test_the_master_and_serve_relays_end_with_the_host(self):
        from lockstep.master import relays
        settings = type('S', (), dict(players=2, ticks=900, tick_hz=30, lookahead=1, adaptive=True, tick_dynamic=None,
                                      open_slots=(), present=()))()
        text = ' '.join(relays.relay_command(settings, 47000, 'b' * 32, 'run', '0.0.0.0', ['1.2.3.4'], Path('allow.txt')))
        self.assertIn(f'--end-with-host {session.HOST_LEFT_S:g}', text)
        self.assertNotIn('--host-slot', text)
        self.assertNotIn('--stand-in', text)
        # hostslot (7 Dec): a continued game hosted by its player 2 without its player 1: the master's relay parks slot 1
        settings.host_slot, settings.stand_in = 2, (1,)
        text = ' '.join(relays.relay_command(settings, 47000, 'b' * 32, 'run', '0.0.0.0', ['1.2.3.4'], Path('allow.txt')))
        self.assertIn('--host-slot 2', text)
        self.assertIn('--stand-in 1', text)
        self.assertIn('--adaptive', text)

    def test_forwarding_is_on_by_default(self):
        """Relay forwarding (protocol 5 extension 2) unless X4LS_ADAPTIVE_FORWARD=0: the relay's --adaptive-forward and the
        clients' native_gate_adaptive_forward always together."""
        self.assertTrue(session.forward_switch({}))
        self.assertTrue(session.forward_switch({'X4LS_ADAPTIVE_FORWARD': '1'}))
        self.assertFalse(session.forward_switch({'X4LS_ADAPTIVE_FORWARD': '0'}))
        self.assertEqual(session.ADAPTIVE_FORWARD, session.forward_switch(os.environ))
        for on in (True, False):
            with mock.patch.object(session, 'ADAPTIVE_FORWARD', on):
                self.assertEqual('--adaptive-forward' in session.adaptive_relay_args(), on)
                self.assertEqual('X4LAN_CONFIG.native_gate_adaptive_forward = true' in session.adaptive_tail(), on)

    def test_the_bulk_lane_is_on_unless_turned_off(self):
        """X4LS_BULK_LANE=0 leaves the relay's --bulk-lane out (the gates then send batches as in-input parts); the relay
        parses it."""
        self.assertTrue(session.bulk_lane_switch({}) and session.bulk_lane_switch({'X4LS_BULK_LANE': '1'}))
        self.assertFalse(session.bulk_lane_switch({'X4LS_BULK_LANE': '0'}))
        for value, on in (('1', True), ('0', False)):
            with mock.patch.dict(os.environ, {'X4LS_BULK_LANE': value}):
                self.assertEqual('--bulk-lane' in session.adaptive_relay_args(), on)
        help_text = subprocess.run([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--help'], capture_output=True,
                                   text=True, timeout=60).stdout
        self.assertIn('--bulk-lane', help_text)

    def test_early_inputs_are_on_unless_turned_off(self):
        """X4LS_PILOT_EARLY=0: the relay's --adaptive-early and the clients' native_gate_pilot_early always together."""
        self.assertTrue(session.early_switch({}) and session.early_switch({'X4LS_PILOT_EARLY': '1'}))
        self.assertFalse(session.early_switch({'X4LS_PILOT_EARLY': '0'}))
        for on in (True, False):
            with mock.patch.object(session, 'PILOT_EARLY', on):
                self.assertEqual('--adaptive-early' in session.adaptive_relay_args(), on)
                self.assertEqual('X4LAN_CONFIG.native_gate_pilot_early = true' in session.adaptive_tail(), on)

    def test_the_short_delay_is_the_relays_default_unless_turned_off(self):
        """X4LS_DELAY_SHORT=0: the relay's delay always covers the p90 path (--adaptive-delay-pace-loss -1); else the relay's own
        default (one step less where the median path allows the rate). The relay parses both."""
        with mock.patch.dict(os.environ, {'X4LS_DELAY_SHORT': '1'}):
            self.assertNotIn('--adaptive-delay-pace-loss', session.adaptive_relay_args())
        with mock.patch.dict(os.environ, {'X4LS_DELAY_SHORT': '0'}):
            args = session.adaptive_relay_args()
            self.assertEqual(args[args.index('--adaptive-delay-pace-loss')+1], '-1')
        help_text = subprocess.run([sys.executable, str(ROOT/'tools/dev/native_gate_relay.py'), '--help'], capture_output=True,
                                   text=True, timeout=60).stdout
        self.assertIn('--adaptive-delay-pace-loss', help_text)
        self.assertIn('default 0.04', ' '.join(help_text.split()))

    def test_the_clients_config_takes_the_window_after_the_overlays(self):
        tail = session.client_tail(123, relay_host='127.0.0.1', adaptive=True)
        self.assertIn("X4LAN_CONFIG.native_gate_lookahead = 'adaptive'", tail)
        self.assertIn(f'X4LAN_CONFIG.native_gate_lookahead_max = {session.ADAPTIVE_KMAX}', tail)
        self.assertNotIn('adaptive', session.client_tail(123))
        self.assertTrue(session.remote_config('127.0.0.1', 47000, 'b' * 32, 2, 2, 5, adaptive=True)['adaptive'])

    def test_the_lobby_config_follows_the_overlay_or_the_start(self):
        with tempfile.TemporaryDirectory() as folder:
            path = overlay(folder)
            text = lobby.session_config(path, [], 2, 47000, 'b' * 32, 2, 45855, 5, '127.0.0.1')
            self.assertIn("native_gate_lookahead = 'adaptive'", text)
            text = lobby.session_config(path, [], 2, 47000, 'b' * 32, 2, 45855, 5, '127.0.0.1', adaptive=False)
            self.assertNotIn("native_gate_lookahead = 'adaptive'", text)

    def test_a_kmax_plan_fits_the_own_ship_prediction(self):
        self.assertLessEqual(session.ADAPTIVE_KMAX + 2, session.ADAPTIVE_PILOT_MAX)


class NetDelayTests(unittest.TestCase):
    """Test rigs play at an emulated 150 ms round trip unless asked otherwise (user, 1 Dec)."""
    def options(self, **kw):
        return session.Options(clients=2, overlay=Path('x'), ticks=900, tick_hz=30, play=True, **kw)

    def test_the_default_and_who_asks_otherwise(self):
        with mock.patch.dict(os.environ):
            os.environ.pop('X4LS_NET_DELAY_MS', None)
            self.assertEqual(session.net_delay_ms(self.options()), 150)
            self.assertEqual(session.net_delay_ms(self.options(solo=1)), 0)
            self.assertEqual(session.net_delay_ms(self.options(remote_slots=(2,))), 0)
            self.assertEqual(session.net_delay_ms(self.options(bind='0.0.0.0', open_slots=(2,))), 0)
            self.assertEqual(session.net_delay_ms(self.options(net_delay_ms=0)), 0)
            os.environ['X4LS_NET_DELAY_MS'] = '80'
            self.assertEqual(session.net_delay_ms(self.options()), 80)
            self.assertEqual(session.net_delay_ms(self.options(remote_slots=(2,))), 80)   # asked: honoured
            self.assertEqual(session.net_delay_ms(self.options(net_delay_ms=20)), 20)     # the flag wins
            os.environ['X4LS_NET_DELAY_MS'] = 'fast'
            with self.assertRaises(SystemExit):
                session.net_delay_ms(self.options())
            with self.assertRaises(SystemExit):
                session.net_delay_ms(self.options(net_delay_ms=5000))

    def test_a_kits_server_only_when_asked(self):
        """x4ls serve (a kit's server, its players on a real network): no default, X4LS_NET_DELAY_MS only (a one-PC rig)."""
        with mock.patch.dict(os.environ):
            os.environ.pop('X4LS_NET_DELAY_MS', None)
            self.assertIsNone(session.explicit_net_delay_ms())
            os.environ['X4LS_NET_DELAY_MS'] = '150'
            self.assertEqual(session.explicit_net_delay_ms(), 150)
            os.environ['X4LS_NET_DELAY_MS'] = '0'
            self.assertIsNone(session.explicit_net_delay_ms())
            for bad in ('fast', '5000'):
                os.environ['X4LS_NET_DELAY_MS'] = bad
                with self.assertRaises(SystemExit):
                    session.explicit_net_delay_ms()
        serve = (Path(__file__).resolve().parents[1] / 'src/lockstep/launcher/serve.py').read_text(encoding='utf-8')
        self.assertIn('net_delay_ms=session.explicit_net_delay_ms()', serve)

    def test_the_relay_gets_it_only_when_resolved(self):
        text = ' '.join(session.relay_command(self.options(net_delay_ms=150), 47000, 'b' * 32, Path('run')))
        self.assertIn('--latency-ms 150', text)
        for o in (self.options(), self.options(net_delay_ms=0)):   # None: a netplay path, which never adds delay
            self.assertNotIn('--latency-ms', ' '.join(session.relay_command(o, 47000, 'b' * 32, Path('run'))))


class DropInWindowTests(unittest.TestCase):
    """Drop-in games stay on protocol 4 (hot join) with a window measured at the start, which every joiner adopts."""
    def test_the_window_for_a_round_trip(self):
        self.assertEqual([session.window_for_rtt(r) for r in (0, 50, 100, 150, 250, 900)], [1, 3, 4, 6, 8, 8])
        self.assertEqual(session.window_for_rtt(150, 60), 8)
        self.assertEqual(session.window_tail(6), 'X4LAN_CONFIG.native_gate_lookahead = 6\nX4LAN_CONFIG.native_gate_pilot_delay = 8\n')
        tail = session.client_tail(5, window=6)
        self.assertIn('native_gate_lookahead = 6', tail)
        self.assertNotIn("'adaptive'", tail)
        self.assertIn("'adaptive'", session.client_tail(5, adaptive=True, window=6))   # adaptive wins: never both

    def test_which_drop_in_overlays_take_it(self):
        with tempfile.TemporaryDirectory() as folder:
            drop_in = overlay(Path(folder) / 'd', 'X4LAN_CONFIG.native_gate_join = {absent={2}}\n', recipe={'open': [2]})
            self.assertTrue(session.measured_window_ok(drop_in))
            self.assertTrue(session.adaptive_window(drop_in))
            own = overlay(Path(folder) / 'o', 'X4LAN_CONFIG.native_gate_lookahead = 2\n', recipe={'open': [2]})
            self.assertFalse(session.measured_window_ok(own))
            mixed = overlay(Path(folder) / 'm', recipe={'open': [2], 'mixed_platform': True})
            self.assertFalse(session.measured_window_ok(mixed))

    def test_the_hosts_join_line_and_the_start_carry_it(self):
        o = session.Options(clients=2, overlay=Path('x'), window=6)
        self.assertIn('--window 6 ', session.join_command(o, '127.0.0.1', 47000, 'b' * 32, 2, None))
        start = netplay.checked_start({'load_at': 1, 'mode': 'relay',
                                       'relay': {'host': '127.0.0.1', 'port': 47000, 'token': 'a' * 32, 'lookahead': 6}})
        self.assertEqual(start['window'], 6)
        bad = netplay.checked_start({'load_at': 1, 'mode': 'relay',
                                     'relay': {'host': '127.0.0.1', 'port': 47000, 'token': 'a' * 32, 'lookahead': 99}})
        self.assertIsNone(bad['window'])


class NetplayStartTests(unittest.TestCase):
    def start(self, mode, **relay):
        return netplay.checked_start({'load_at': 100, 'mode': mode,
                                      'relay': dict({'host': '127.0.0.1', 'port': 47000, 'token': 'a' * 32}, **relay)})

    def test_direct_follows_the_overlay_relay_the_masters_word(self):
        with tempfile.TemporaryDirectory() as folder:
            path = overlay(folder)
            self.assertTrue(netplay.start_adaptive(self.start('direct'), path))
            self.assertFalse(netplay.start_adaptive(self.start('relay'), path))     # a master before 1 Dec
            self.assertTrue(netplay.start_adaptive(self.start('relay', adaptive=True), path))
            self.assertFalse(netplay.start_adaptive(self.start('relay', adaptive='yes'), path))
            drop_in = overlay(Path(folder) / 'n', recipe={'open': [2]})
            self.assertTrue(netplay.start_adaptive(self.start('relay', adaptive=True), drop_in))
            mixed = overlay(Path(folder) / 'm', recipe={'open': [2], 'mixed_platform': True})
            self.assertFalse(netplay.start_adaptive(self.start('relay', adaptive=True), mixed))

    def test_the_host_asks_the_master_only_when_it_can(self):
        client = masterclient.MasterClient.__new__(masterclient.MasterClient)
        bodies = []
        client._call = lambda method, path, body=None, **kw: bodies.append(body) or {}
        client.create_game('g', True, 'r', 2, 'a' * 64)
        client.create_game('g', True, 'r', 2, 'a' * 64, adaptive=True)
        self.assertNotIn('adaptive', bodies[0])   # the body of an older release, byte for byte
        self.assertIs(bodies[1]['adaptive'], True)


class PlanTests(unittest.TestCase):
    def barrier(self, **kw):
        return AdaptiveBarrier('a' * 32, ticks=100, clients=2, kmax=8, tick_hz=30, changes=True, **kw)

    def test_a_lan_plan_keeps_the_fixed_windows_delay_and_an_internet_one_gets_room(self):
        b = self.barrier(slack=1, pilot_max=10)
        self.assertEqual(b.plan_pilot(1), 3)      # k=1: pilot 3, as the fixed default
        self.assertEqual(b.plan_pilot(5), 8)      # 150 ms: k=5, one tick to raise k later
        self.assertEqual(b.plan_pilot(8), 10)     # capped at the prediction horizon, never below k+2
        self.assertEqual(self.barrier().plan_pilot(5), 7)   # without slack: k+2 as before
        self.assertEqual(b.wanted_k(150), 5)
        self.assertEqual(b.wanted_k(0), 1)
        with self.assertRaises(ValueError):
            self.barrier(slack=-1)
        with self.assertRaises(ValueError):
            self.barrier(pilot_max=2)


class RobustLinkTests(unittest.TestCase):
    def test_a_raise_waits_for_the_settle_intervals(self):
        b = AdaptiveBarrier('a' * 32, ticks=1000, clients=2, kmax=8, tick_hz=30, changes=True, slack=2, pilot_max=10,
                            raise_settle=2)
        b.schedule.add(0, 3, b.plan_pilot(2), 8)            # planned k=2 at 40 ms: pilot 6, room to k=4
        b.plan_at, b.next_policy, b.next_permit = 0.0, 0.0, 50
        b.epochs = {s: 1 for s in b.epochs}
        b.round_trip = lambda since=None, which='mid': 110.0   # the link got worse: wants k=4
        b.policy(10.0)
        self.assertEqual(len(b.schedule), 1)                 # one interval: a wobble, no raise
        b.round_trip = lambda since=None, which='mid': 40.0
        b.policy(20.0)
        b.round_trip = lambda since=None, which='mid': 110.0
        b.policy(30.0)
        self.assertEqual(len(b.schedule), 1)                 # the run was broken: counts from 1 again
        b.policy(40.0)
        self.assertEqual(len(b.schedule), 2)                 # two in a row: raised
        self.assertEqual(b.schedule.entries[-1][1] - 1, 4)
        with self.assertRaises(ValueError):
            AdaptiveBarrier('a' * 32, ticks=10, clients=2, kmax=8, tick_hz=30, raise_settle=0)

    def test_the_shim_loses_datagrams_and_copies_permits(self):
        import native_gate_relay as relay
        link = relay.LinkDelay(150, 0, None, seed=7, loss=0.02)
        lost = sum(link.dropped() for _ in range(20000))
        self.assertTrue(300 <= lost <= 500, lost)
        self.assertTrue(link)
        link = relay.LinkDelay(seed=7, slot_of={'b': 2, 'c': 3}.get, loss_slots={3: .10})   # one bad line among good ones
        self.assertTrue(link)
        self.assertEqual(sum(link.dropped('b') for _ in range(5000)), 0)
        self.assertTrue(400 <= sum(link.dropped('c') for _ in range(5000)) <= 600)
        self.assertFalse(relay.LinkDelay())
        self.assertTrue(relay.is_permit(b'NGGO|5|t|1|2|-|1|0:2:3|00|'))
        self.assertFalse(relay.is_permit(b'NGPING|5|t|1|9'))
        self.assertFalse(relay.is_permit(b'\x01sealed'))


class ChatDelayLineTests(unittest.TestCase):
    def setUp(self):
        try:
            from test_native_gate_chat import FakeX4
        except ImportError as error:   # lupa missing
            self.skipTest(f'LuaJIT (lupa): {error}')
        self.FakeX4 = FakeX4

    @staticmethod
    def delay_lines(x):
        from urllib.parse import unquote
        return [unquote(line.split(' text=', 1)[1]) for line in x.logs() if 'CHAT_LOCAL kind=delay' in line]

    def test_the_planned_delay_shows_once_and_again_after_a_raise(self):
        x = self.FakeX4(self, cfg={'native_gate_tick_hz': 30, 'native_gate_lookahead': 'adaptive',
                                   'native_gate_chat': {'hint': False}})
        x.run("status='adaptive kmax=8 epoch=0 k=0 lag=0 pilot=0' gate.adaptive_status=function() return status end")
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(60)
        self.assertEqual(self.delay_lines(x), [])     # no plan yet
        x.run("status='adaptive kmax=8 epoch=1 k=5 lag=6 pilot=8 start=0 cursor=0'")
        x.update(120)
        self.assertEqual(self.delay_lines(x), ['Network: input delay 267 ms, planned for a ping up to 156 ms.'])
        self.assertNotIn('Network: input delay', ' '.join(x.plain()))   # a quiet kind: no HUD frame for it (M.QUIET)
        x.M.open_input('test')
        x.update(1)
        self.assertIn('Network: input delay 267 ms', ' '.join(x.plain()))   # in the open box
        x.update(120)
        self.assertEqual(len(self.delay_lines(x)), 1)   # once
        x.run("status='adaptive kmax=8 epoch=2 k=6 lag=7 pilot=8 start=0 cursor=0'")
        x.update(60)
        self.assertEqual(len(self.delay_lines(x)), 2)   # again after a raise

    def test_a_fixed_window_shows_its_delay(self):
        x = self.FakeX4(self, cfg={'native_gate_tick_hz': 30, 'native_gate_lookahead': 1, 'native_gate_pilot_delay': 3,
                                   'native_gate_chat': {'hint': False}})
        x.lines_from(1, 'say', 'Vex', 'Hello there')
        x.update(120)
        self.assertEqual(self.delay_lines(x), ['Network: input delay 100 ms (fixed).'])


if __name__ == '__main__':
    unittest.main()
