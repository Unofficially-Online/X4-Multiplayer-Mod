"""Seamless hot-join tests (Steps 1-5 on feat/seamless-hotjoin).

Synthetic unit & integration tests (no X4 process, loopback-only sockets).
"""
import argparse
import hashlib
import json
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from lockstep.launcher import masterclient, netcli, nethost, netjoin, netplay  # noqa: E402
from lockstep.master import server as master_server  # noqa: E402
import master_support  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
from test_launcher_netplay import FlowCase  # noqa: E402


class Step1SeamlessOpenSlotsUnit(unittest.TestCase):
    """Step 1: drop-in joins enabled by default, dormant open-slot helpers, and dedicated server 8-slot default."""

    def test_drop_in_enabled_by_default_with_clean_opt_out(self):
        self.assertTrue(netplay.DROP_IN_JOINS)
        self.assertTrue(netplay.drop_in_on({}))
        self.assertFalse(netplay.drop_in_on({netplay.DROP_IN_ENV: '0'}))
        self.assertFalse(netplay.drop_in_on({netplay.DROP_IN_ENV: 'off'}))
        with mock.patch.object(netplay, 'DROP_IN_JOINS', False):
            self.assertFalse(netplay.drop_in_on({}))
            self.assertTrue(netplay.drop_in_on({netplay.DROP_IN_ENV: '1'}))

    def test_auto_open_and_dormant_open_slots(self):
        cfg = netplay.FlowConfig(kit=Path('.'), release='0.28.13')
        self.assertTrue(netplay.auto_open_on(cfg, {}))
        self.assertFalse(netplay.auto_open_on(netplay.FlowConfig(kit=Path('.'), release='0.28.13', auto_open=False), {}))
        self.assertFalse(netplay.auto_open_on(cfg, {netplay.AUTO_OPEN_ENV: '0'}))
        self.assertFalse(netplay.auto_open_on(cfg, {netplay.DROP_IN_ENV: '0'}))
        # Host alone in an 8-player lobby -> slots 2..8 become dormant open hot-join slots
        self.assertEqual(netplay.dormant_open_slots(8, {1}), (2, 3, 4, 5, 6, 7, 8))
        # Host + 2 lobby friends in an 8-player lobby -> slots 4..8 become dormant open hot-join slots
        self.assertEqual(netplay.dormant_open_slots(8, {1, 2, 3}), (4, 5, 6, 7, 8))
        # Full lobby -> no extra dormant slots
        self.assertEqual(netplay.dormant_open_slots(4, {1, 2, 3, 4}), ())
        # Preserves explicit open slots
        self.assertEqual(netplay.dormant_open_slots(6, {1, 2}, existing_open=(5, 6)), (3, 4, 5, 6))

    def test_server_cli_defaults_to_8_slots(self):
        parser = argparse.ArgumentParser()
        sub = parser.add_subparsers(dest='command', required=True)
        netcli.add_parsers(sub)
        args = parser.parse_args(['server', '--name', 'Public Server', '--public'])
        self.assertEqual(args.slots, 8)
        env = {}
        req = netcli.server_request(args, env)
        self.assertEqual(req, 'HOST|1|1+7|Public Server')
        self.assertEqual(env['X4LS_SERVER_SLOT'], '1')


class Step1MasterStartOpenSlots(master_support.MasterCase):
    """Step 1: master POST /games/{id}/start promotes unfilled lobby slots to dormant open_slots cleanly."""

    def _upload_dummy_session(self, game_id, secret, players=8, opened=()):
        recipe = json.dumps({
            'kind': 'x4ls-play-recipe', 'version': 1, 'players': players, 'mode': 'coop',
            'window': [0, 3600], 'open': list(opened), 'set': [],
        }).encode('utf-8')
        for name, data in (
            ('session.json', b'{"players":8}'),
            ('session-save.xml.gz', b'fake-save-bytes'),
            ('play-recipe.json', recipe),
        ):
            r = self.call('PUT', f'/api/v1/games/{game_id}/files/{name}', raw=data,
                          headers={'X-X4MP-Auth': secret, 'X-X4MP-SHA256': master_support.sha256(data)})
            self.assertEqual(r.status, 200, r.body)

    def test_start_promotes_unfilled_slots_to_open_slots_and_rejects_occupied(self):
        created = self.call('POST', '/api/v1/games', {
            'name': 'Seamless Room', 'public': True, 'release': master_support.RELEASE,
            'players_max': 8, 'session_sha256': master_support.SESSION_SHA, 'open_slots': [],
            'want': 'direct', 'direct': {'udp_port': 47000, 'tcp_port': 47001},
        }, ip=master_support.HOST_IP)
        self.assertEqual(created.status, 200, created.body)
        game = created.json
        # Mark host probe passed so direct start succeeds
        self.master.probes[master_support.HOST_IP] = {(47000, 47001): (True, time.monotonic())}
        # Slot 2 joins in lobby and readies up
        p2 = self.call('POST', f"/api/v1/games/{game['game_id']}/join",
                       {'release': master_support.RELEASE}, ip=master_support.PLAYER_IP)
        self.assertEqual(p2.status, 200, p2.body)
        self.assertEqual(p2.json['slot'], 2)
        self.call('POST', f"/api/v1/games/{game['game_id']}/ready", {'ready': True},
                  ip=master_support.PLAYER_IP, headers={'X-X4MP-Auth': p2.json['ticket']})
        self._upload_dummy_session(game['game_id'], game['secret'], players=8, opened=[3, 4, 5, 6, 7, 8])

        # Attempting to mark occupied slot 2 as open must fail closed (400)
        bad = self.call('POST', f"/api/v1/games/{game['game_id']}/start",
                        {'secret': game['secret'], 'open_slots': [2, 3, 4, 5, 6, 7, 8]}, ip=master_support.HOST_IP)
        self.assertEqual(bad.status, 400, bad.body)
        self.assertIn('open_slots', bad.body.decode('utf-8'))

        # Promoting unfilled slots 3..8 succeeds and lets a 3rd player hot-join mid-game!
        started = self.call('POST', f"/api/v1/games/{game['game_id']}/start",
                            {'secret': game['secret'], 'open_slots': [3, 4, 5, 6, 7, 8]}, ip=master_support.HOST_IP)
        self.assertEqual(started.status, 200, started.body)
        self.assertEqual(started.json['mode'], 'direct')
        stored = self.master.games[game['game_id']]
        self.assertEqual(stored.open_slots, (3, 4, 5, 6, 7, 8))

        p3 = self.call('POST', f"/api/v1/games/{game['game_id']}/join",
                       {'release': master_support.RELEASE}, ip=master_support.OTHER_IP)
        self.assertEqual(p3.status, 200, p3.body)
        self.assertEqual(p3.json['slot'], 3)
        self.assertTrue(p3.json.get('late'))


class Step1LobbyFirstAutoOpenFlow(FlowCase):
    """Step 1 end-to-end flow: lobby-first host picks max players=6 (no +M), starts alone,
    unfilled slots automatically become dormant open slots."""

    def test_flow_defaults_drop_in_true_in_state(self):
        host = self.flow('host', fakes.network(None), master_url=None)
        self.assertTrue(self.fields(host).get('drop_in'))

    def test_lobby_first_host_starts_immediately_and_promotes_unfilled_slots_to_open(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '1'}):
            master = master_server.Master(master_server.MasterOptions(
                bind='127.0.0.1', http_port=0, echo_port=0,
                relay_ports=master_support.free_relay_ports(), data=Path(tmp) / 'data',
                limits=master_support.MasterLimits(),
            ), log=lambda line: None).start()
            try:
                url = f'http://127.0.0.1:{master.http_port}'

                def real_net():
                    net = fakes.network(nat=fakes.FakeNat(reachable=True))
                    net.modules['masterclient'] = masterclient
                    return net

                def fake_host_session(players, progress, cancelled, open_slots=(), **kw):
                    return fakes.make_session(self.root / f'sess-{players}-{len(open_slots)}', players, open_slots=open_slots)

                host = self.flow('host', real_net(), master_url=url, auto_start=False)
                host.backend.host_session = fake_host_session
                # Host requests 6 max players with NO manual drop-in syntax!
                host.request('HOST|1|6|Seamless Coop')
                self.wait_phase(host, 'hosting')
                self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start'), 10), host.state.lines)

                # Mark probe passed so direct start completes without launching a real relay subprocess
                stored = next(iter(master.games.values()))
                master.probes['127.0.0.1'] = {(stored.direct['udp_port'], stored.direct['tcp_port']): (True, time.monotonic())}

                # Host clicks Start ALONE (1/6) — slots 2..6 automatically become dormant open slots!
                host.request('START')
                start = host.take_start(timeout=20)
                self.assertIsNotNone(start, (host.state.lines, host.logs[-10:]))
                self.assertEqual(start.clients, 6)
                self.assertEqual(start.open_slots, (2, 3, 4, 5, 6))
                self.assertEqual(stored.open_slots, (2, 3, 4, 5, 6))
            finally:
                for fl in self.flows:
                    fl.cancel()
                master.close()


if __name__ == '__main__':
    unittest.main()
