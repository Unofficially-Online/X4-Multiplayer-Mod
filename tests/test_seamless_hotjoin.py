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
import types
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
import test_launcher_netplay as flows  # noqa: E402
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


class PoolNat(fakes.FakeNat):
    """A line whose provider gives every new connection another address of its pool (27 Dec, a player's game)."""
    def __init__(self, seen):
        super().__init__(reachable=False)
        self.seen = seen

    def line_addresses(self, host, echo_port=47101):
        return list(self.seen)


class ChangingLineFlow(FlowCase):
    """The host's line is asked before anything loads (netplay.line_check): the lobby server's relay hears only the addresses
    his web calls came from, his X4 stood at its first step for a minute and stopped."""
    POOL = ('203.0.113.4', '203.0.113.9', '203.0.113.21', '203.0.113.7')

    def hosted(self, seen, tokens='0', friend=None):
        """(the host's start, the master's game, the host's flow) of a game of 4: 'tokens' '0' is a server without the relay's
        question to unknown addresses."""
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '1', 'X4MP_ADMIT_BY_TOKEN': tokens}):
            broker = mock.Mock(enabled=True)
            broker.mint.return_value = {'urls': ['turn:127.0.0.1:3478?transport=udp'], 'username': 'u', 'credential': 'c', 'ttl': 3600}
            master = master_server.Master(master_server.MasterOptions(
                bind='127.0.0.1', http_port=0, echo_port=0, public_host='127.0.0.1', turn_broker=broker,
                relay_ports=master_support.free_relay_ports(), data=Path(tmp) / 'data',
                limits=master_support.MasterLimits()), log=lambda line: None).start()
            bridges = []

            class Bridge:
                relayed_ip, relayed_port = '198.51.100.9', 5000

                def __init__(self, *a, **kw): bridges.append(self)
                def allow_peer(self, ip): pass
                def close(self): pass
            try:
                def net(nat):
                    out = fakes.network(nat=nat)
                    out.modules['masterclient'] = masterclient
                    return out
                sessions = lambda players, progress, cancelled, open_slots=(), **kw: fakes.make_session(   # noqa: E731
                    self.root / f'pool-{players}-{len(open_slots)}', players, open_slots=open_slots)
                url = f'http://127.0.0.1:{master.http_port}'
                with mock.patch('lockstep.launcher.turn.TurnHostBridge', Bridge):
                    host = self.flow(f'host{len(self.flows)}', net(PoolNat(seen)), master_url=url, auto_start=False)
                    host.backend.host_session = sessions
                    host.request('HOST|0|4|x')
                    self.wait_phase(host, 'hosting')
                    stored = next(iter(master.games.values()))
                    if friend is not None:
                        other = self.flow('ana', net(PoolNat(friend)), master_url=url)
                        other.request(f'JOINCODE|{stored.code}')
                        self.assertTrue(fakes.wait_for(lambda: len(stored.players) == 2 and stored.players[2].ready, 20), other.logs[-10:])
                        self.friend_notice = lambda: (self.fields(other).get('notice') or {}).get('text')
                        self.assertEqual(fakes.wait_for(lambda: self.friend_notice() == getattr(netjoin, 'LINE_CHANGES', ''), 5 if len(set(friend)) > 1 else 1),
                                         len(set(friend)) > 1)
                    self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start'), 10), host.state.lines)
                    notice = (self.fields(host).get('notice') or {}).get('text')
                    host.request('START')
                    start = host.take_start(timeout=30)
                    self.assertIsNotNone(start, (host.state.lines, host.logs[-10:]))
                    return start, stored, host, notice, len(bridges)
            finally:
                for fl in self.flows:
                    fl.cancel()
                master.close()

    def test_the_host_of_a_continued_game_with_places_is_told_what_to_do(self):
        """The server's relay would not hear him, and with places open there is no Cloudflare (27 Dec, found by reading)."""
        text = lambda **game: (nethost.host_notice({'line_changes': True, **game}).get('notice') or {}).get('text') or ''   # noqa: E731
        words = "'At the start, with everyone'"
        self.assertIn(words, text(continued=True, open=(2, 3)))
        self.assertLess(len(text(continued=True, open=(2, 3))), netplay.LINE_MAX_CHARS)
        self.assertEqual(text(continued=True, open=()), '')          # Cloudflare takes it: nothing to say
        self.assertEqual(text(open=(2, 3)), nethost.LINE_CHOSEN_OPEN)
        self.assertEqual(text(open=(2, 3), auto_open_promoted=(2, 3)), nethost.LINE_CHANGES)
        self.assertEqual(text(continued=True, open=(2, 3), line_changes=False), '')
        page = (Path(__file__).parents[1] / 'tools/dev/native_gate_lobby.lua').read_text(encoding='utf-8')
        self.assertIn(f"id = 'start', text = {words}", page)         # the form's own words

    def test_the_page_of_a_continued_game_says_it_before_the_start(self):
        """The whole way to the page (28 Dec): the launcher's own flow at a real server, a save continued with a place for later."""
        for seen, words in ((self.POOL, getattr(nethost, 'LINE_CONTINUED_OPEN', 'told what to do')), (self.POOL[:1] * 4, None)):
            with self.subTest(addresses=len(set(seen))), tempfile.TemporaryDirectory() as tmp, \
                    mock.patch.dict(os.environ, {'X4MP_ADMIT_BY_TOKEN': '0'}):
                master = master_server.Master(master_server.MasterOptions(
                    bind='127.0.0.1', http_port=0, echo_port=0, public_host='127.0.0.1', relay_ports=master_support.free_relay_ports(),
                    data=Path(tmp) / 'data', limits=master_support.MasterLimits()), log=lambda line: None).start()
                try:
                    net = fakes.network(nat=PoolNat(seen))
                    net.modules['masterclient'] = masterclient
                    host, save_id = flows.ContinuedByAnyPlayer.continuing(self, f'ana{len(self.flows)}', net, 'Ana', 1)
                    host.config.master_url = f'http://127.0.0.1:{master.http_port}'
                    host.backend.continue_session = lambda saved, progress, cancelled, folder=self.root / f'three{len(self.flows)}', **kw: (
                        fakes.make_session(folder, 3, open_slots=(3,)))
                    host.request(f'CONTINUE|0|{save_id}|x|players=3|open=3')
                    self.wait_phase(host, 'hosting', 20)
                    self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start'), 10), host.state.lines)
                    notice = lambda: (self.fields(host).get('notice') or {}).get('text')   # noqa: E731
                    fakes.wait_for(lambda: notice() is not None, 5 if words else 1)
                    self.assertEqual(notice(), words, host.logs[-10:])
                finally:
                    for fl in self.flows:
                        fl.cancel()
                    master.close()

    def test_the_host_alone_plays_on_his_own_pc_at_once(self):
        start, stored, host, notice, _ = self.hosted(self.POOL)
        self.assertEqual((start.mode, start.relay_host, start.open_slots, start.stand_in), ('lan', '127.0.0.1', (2, 3, 4), ()))
        self.assertIsNotNone(start.relay)
        self.assertEqual(notice, nethost.LINE_CHANGES)       # told before he starts
        self.assertIsNone(stored.start)                      # the server's relay was never started for it
        self.assertFalse([line for line in host.logs if any(ip in line for ip in self.POOL)])

    def test_with_a_friend_in_the_lobby_the_game_takes_cloudflare_and_keeps_no_place_open(self):
        start, stored, host, notice, bridges = self.hosted(self.POOL, friend=self.POOL[:1] * 4)
        self.assertEqual((start.path, start.open_slots, start.stand_in, bridges), ('turn', (), (3, 4), 1), host.logs[-12:])

    def test_a_friend_on_such_a_line_is_told_while_he_waits(self):
        start, _, _, notice, _ = self.hosted(self.POOL[:1] * 4, friend=self.POOL)
        self.assertEqual((start.open_slots, notice), ((3, 4), None))     # the host's own line is fine: as before

    def test_a_line_of_one_address_and_one_nobody_could_ask_start_as_before(self):
        for seen in (('203.0.113.4',) * 4, (), ('203.0.113.4',)):
            with self.subTest(seen=seen):
                start, stored, _, notice, _ = self.hosted(seen)
                self.assertEqual((start.mode, start.open_slots, stored.open_slots, notice), ('relay', (2, 3, 4), (2, 3, 4), None))

    def test_a_server_whose_relay_asks_unknown_addresses_needs_none_of_it(self):
        start, _, _, notice, _ = self.hosted(self.POOL, tokens='')
        self.assertEqual((start.mode, start.open_slots, notice), ('relay', (2, 3, 4), None))


class SilentNat(fakes.FakeNat):
    """A net that lets no game packets through, or lets them back late: what each question of the echo gets."""
    def __init__(self, *answers):
        super().__init__(reachable=False)
        self.answers, self.asked = list(answers), []

    def line_addresses(self, host, echo_port=47101, timeout=2.0):
        self.asked.append(timeout)
        return list(self.answers.pop(0)) if self.answers else []


class NoGamePackets(FlowCase):
    """28 Dec, main: a player whose game packets never arrive reads it before the start, not 'the host left the game' after his
    X4 has loaded. A warning only: the join and the start go on. Both launchers' own flows at a real server."""
    def pages(self, host_nat, friend_nat):
        """(the host's notice, the friend's) in the lobby, and that both still get to play."""
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '1'}):
            master = master_server.Master(master_server.MasterOptions(
                bind='127.0.0.1', http_port=0, echo_port=0, public_host='127.0.0.1', relay_ports=master_support.free_relay_ports(),
                data=Path(tmp) / 'data', limits=master_support.MasterLimits()), log=lambda line: None).start()
            try:
                flows = []
                for name, nat in (('host', host_nat), ('ana', friend_nat)):
                    net = fakes.network(nat=nat)
                    net.modules['masterclient'] = masterclient
                    flows.append(self.flow(f'{name}{len(self.flows)}', net, master_url=f'http://127.0.0.1:{master.http_port}',
                                           auto_start=False))
                host, ana = flows
                host.backend.host_session = lambda players, progress, cancelled, open_slots=(), **kw: fakes.make_session(
                    self.root / f'quiet-{len(self.flows)}', players, open_slots=open_slots)
                host.request('HOST|0|2|x')
                self.wait_phase(host, 'hosting')
                ana.request('JOINCODE|' + next(iter(master.games.values())).code)
                self.wait_phase(ana, 'waiting', 20)
                said = lambda flow: (self.fields(flow).get('notice') or {}).get('text')   # noqa: E731
                fakes.wait_for(lambda: said(host) and said(ana), 3)
                notices = said(host), said(ana)
                self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start'), 10), host.state.lines)
                host.request('START')
                for flow in flows:
                    self.assertIsNotNone(flow.take_start(timeout=30), (flow.state.lines, flow.logs[-6:]))
                return notices
            finally:
                for flow in self.flows:
                    flow.cancel()
                master.close()

    def test_who_hears_nothing_reads_it_before_the_start_and_plays_on(self):
        self.assertLessEqual(len(netplay.NO_PACKETS), netplay.LINE_MAX_CHARS)
        fine = ['203.0.113.4'] * 4
        friend = SilentNat()
        self.assertEqual(self.pages(SilentNat(fine), friend), (None, netplay.NO_PACKETS))
        self.assertEqual(friend.asked, [2.0, netplay.LINE_LATE_S])
        self.assertEqual(self.pages(SilentNat(), SilentNat(fine)), (netplay.NO_PACKETS, None))

    def test_a_net_that_answers_late_or_once_is_told_nothing(self):
        self.assertEqual(self.pages(SilentNat((), ['203.0.113.4']), SilentNat(['203.0.113.4'], ['203.0.113.4'])), (None, None))


class LineCheckTests(unittest.TestCase):
    def test_every_socket_asks_for_itself(self):
        from lockstep.launcher import nat
        from lockstep.master import udp
        from lockstep.master.limits import MasterLimits
        echo = udp.EchoServer('127.0.0.1', 0, MasterLimits(), log=lambda line: None)
        echo.thread.start()
        try:
            self.assertEqual(nat.line_addresses('127.0.0.1', echo.port, sockets=3), ['127.0.0.1'] * 3)
        finally:
            echo.close()
        self.assertEqual(nat.line_addresses('127.0.0.1', echo.port, timeout=.3), [])

    def test_a_check_that_breaks_holds_no_start_up(self):
        with mock.patch.object(netplay, 'line_check', side_effect=RuntimeError('broken')), mock.patch('threading.excepthook'):
            line, began = netplay.line_beside(None, {}), time.monotonic()
            self.assertIsNone(line(20.0))
        self.assertLess(time.monotonic() - began, 10.0)
        self.assertFalse(line.silent())


class Step2AdaptiveHotJoinTests(unittest.TestCase):
    """Step 2: X4MJ SEC_ADAPT + protocol-5 AdaptiveJoinBarrier (adaptive window + dynamic tick-rate hot-join)."""

    def _gate_dict(self, tick=50, slot=1, wire_version=5, lookahead=2, tick_hz=30):
        return {
            'tick': tick, 'game': 0x3ff0000000000000, 'real': 0x4000000000000000,
            'wire_version': wire_version, 'clients': 3, 'lookahead': lookahead, 'tick_hz': tick_hz,
            'slot': slot, 'md_seq': 1, 'rid_next': 100, 'created_generation': 1, 'created_live': 0,
            'identities': 0, 'ctx_count': 0, 'wake_count': 0, 'vec_index': 0, 'vec0': 0, 'vec1': 0,
            'md_count': 0, 'md_void': 0, 'md_release': 0, 'md_queued': 0, 'unsupported': 0,
            'digest': 'a' * 64, 'portable': '0' * 32, 'save_us': 100, 'capture_us': 100,
            'ambiguous': 0, 'flags': 0, 'fixture': '0' * 12, 'flight': [0] * 12, 'cid': 0, 'unpaused': 0,
        }

    def test_x4mj_sec_adapt_round_trip_and_shape_validation(self):
        sys.path.insert(0, str(ROOT / 'tools/dev'))
        import native_gate_join as ngj
        adapt_rec = (
            12,   # entry_start
            48,   # cursor
            2,    # tick_rate_epoch
            40,   # tick_rate_start
            5,    # protocol_version
            8,    # kmax
            3,    # epoch
            2,    # k
            3,    # lag (k + 1)
            4,    # pilot_delay
            0,    # dropped_mask
            1,    # follows
            45,   # tick_hz
            ngj.ADAPT_FLAG_ADAPTIVE | ngj.ADAPT_FLAG_TRATE_ARMED,
        )
        pkg = ngj.write_package(self._gate_dict(tick=50, tick_hz=45), {ngj.SEC_ADAPT: [adapt_rec]})
        loaded = ngj.read_package(pkg)
        self.assertEqual(loaded['header']['version'], 13)
        self.assertEqual(loaded['sections']['adapt'], [adapt_rec])

        # Fail-closed shape checks
        bad_records = [
            [(0, 0, 0, 0, 3, 8, 1, 2, 3, 4, 0, 0, 30, 1)],         # bad protocol_version=3
            [(0, 0, 0, 0, 5, 8, 1, 2, 4, 4, 0, 0, 30, 1)],         # lag != k + 1
            [(0, 0, 0, 0, 5, 8, 0, 2, 3, 4, 0, 0, 30, 1)],         # epoch=0
            [(0, 0, 0, 0, 5, 8, 1, 2, 3, 0, 0, 0, 30, 1)],         # pilot_delay=0
            [(0, 0, 0, 0, 5, 8, 1, 2, 3, 4, 0, 0, 15, 1)],         # tick_hz out of 20..120
            [(0, 0, 0, 0, 5, 8, 1, 2, 3, 4, 0, 0, 30, 0x10)],      # unknown flag bit
            [adapt_rec, adapt_rec],                                # more than 1 record
        ]
        for bad in bad_records:
            bad_pkg = ngj.write_package(self._gate_dict(), {ngj.SEC_ADAPT: bad})
            with self.assertRaises(ngj.JoinError) as ctx:
                ngj.read_package(bad_pkg)
            self.assertEqual(str(ctx.exception), 'adapt_shape')

    def test_adaptive_join_barrier_protocol5_hotjoin_with_dynamic_rate_and_schedule(self):
        import struct
        sys.path.insert(0, str(ROOT / 'tools/dev'))
        import native_gate_join as ngj

        token = 'a' * 32
        b = ngj.AdaptiveJoinBarrier(
            token, absent=(3,), clients=3, ticks=200, kmax=8, kmin=1, tick_hz=30,
            samples=2, measure_seconds=1.0, changes=True, stall_drop_ms=15000.0, hold_seconds=0.0,
            join_options={'lead': 4, 'handover_gap': 5, 'handover_lead': 4, 'savers': [1]},
        )
        b.enable_tick_dynamic(20, 60)
        p1, p2, p3 = ('127.0.0.1', 5001), ('127.0.0.1', 5002), ('127.0.0.1', 5003)
        digest = 'b' * 64
        game_t = 100.0
        real_t = 200.0
        clocks = {0: (game_t, real_t)}

        def state_pkt(slot, tick, epoch, blob=''):
            g, r = clocks[tick]
            return f'NGSTATE|5|{token}|{slot}|{tick}|{struct.pack(">d", g).hex()}|{struct.pack(">d", r).hex()}|{digest}|3|{epoch}|{blob}'.encode('ascii')

        def step_clocks(tick):
            dt = 1.0 / b.rate_at(tick)
            pg, pr = clocks[tick - 1]
            clocks[tick] = (pg + dt, pr + dt)

        now = 10.0
        # Tick 0 reports from present slots 1 and 2 + RTT measurement -> plan epoch 1
        b.receive(state_pkt(1, 0, 0), p1, now)
        b.receive(state_pkt(2, 0, 0), p2, now)
        for _ in range(3):
            now += 0.1
            for dest, pkt in b.poll(now):
                parts = pkt.decode('ascii').split('|')
                if parts[0] == 'NGPING':
                    slot, nonce = parts[3], parts[4]
                    b.receive(f'NGPONG|5|{token}|{slot}|{nonce}|0'.encode('ascii'), dest, now + 0.02)
        now += 0.2
        b.poll(now)
        self.assertEqual(len(b.schedule), 1)
        self.assertEqual(b.released, 0)

        # Advance 10 ticks, then trigger a dynamic tick-rate change to 45 Hz
        epoch_seen = {1: 1, 2: 1}
        for t in range(1, 12):
            now += 0.03
            step_clocks(t)
            for s, addr in ((1, p1), (2, p2)):
                for _, pkt in b.receive(state_pkt(s, t, epoch_seen[s]), addr, now):
                    f = pkt.decode('ascii').split('|')
                    if f[0] == 'NGGO':
                        epoch_seen[s] = max(epoch_seen[s], int(f[6]))
        b.rate.add(25, 45)  # dynamic tick-rate switch at tick 25 -> 45 Hz

        # Joiner (slot 3) asks to join via NGJOIN
        nonce = '0123456789abcdef'
        ans = b.receive(ngj.message('NGJOIN', token, 3, nonce), p3, now)
        self.assertEqual(len(ans), 1)
        self.assertIn(b'|queued|', ans[0][1])
        save_tick = b.join.save_tick
        self.assertGreater(save_tick, 12)

        # Advance session past save_tick; slot 1 sends SAVED after save_tick
        saved_sent = False
        for t in range(12, save_tick + 6):
            now += 0.03
            step_clocks(t)
            blob1 = ''
            if t == save_tick + 2 and not saved_sent:
                rec = ngj.encode_record(ngj.OP_SAVED, 3, save_tick, size=4096, package=b'\x11' * 32, portable=b'\x22' * 16)
                blob1 = ngj.record_blob(rec)
                saved_sent = True
            for s, addr, blob in ((1, p1, blob1), (2, p2, '')):
                for _, pkt in b.receive(state_pkt(s, t, epoch_seen[s], blob), addr, now):
                    f = pkt.decode('ascii').split('|')
                    if f[0] == 'NGGO':
                        epoch_seen[s] = max(epoch_seen[s], int(f[6]))
        self.assertEqual(b.join.state, 'saved', b.take_notices())

        # Joiner boots at save_tick and catches up on protocol 5 (receiving replayed permits including rate field!)
        jt = save_tick
        replayed = []
        while jt <= b.released:
            now += 0.01
            pkts = b.receive(state_pkt(3, jt, 1), p3, now)
            replayed.extend(pkt.decode('ascii') for _, pkt in pkts)
            b.poll(now)
            jt += 1
        self.assertTrue(any(p.startswith(f'NGGO|5|{token}|3|') for p in replayed))
        self.assertIn(b.join.state, ('catching_up', 'handover'))

        # Advance present slots + joiner to handover tick H and beyond
        while b.join.handover is None:
            now += 0.03
            t = b.released + 1
            step_clocks(t)
            b.receive(state_pkt(1, t, epoch_seen[1]), p1, now)
            b.receive(state_pkt(2, t, epoch_seen[2]), p2, now)
            b.receive(state_pkt(3, jt, 1), p3, now)
            jt += 1
            b.poll(now)

        H = b.join.handover
        while jt < H:
            if jt > b.released:
                now += 0.03
                t = b.released + 1
                step_clocks(t)
                b.receive(state_pkt(1, t, epoch_seen[1]), p1, now)
                b.receive(state_pkt(2, t, epoch_seen[2]), p2, now)
            b.receive(state_pkt(3, jt, 1), p3, now)
            jt += 1
        # At tick H: slot 3 hands over and becomes a full protocol-5 client!
        while b.released < H:
            now += 0.03
            t = b.released + 1
            step_clocks(t)
            b.receive(state_pkt(1, t, epoch_seen[1]), p1, now)
            b.receive(state_pkt(2, t, epoch_seen[2]), p2, now)
            if t == H:
                b.receive(state_pkt(3, H, 1), p3, now)
        self.assertEqual(b.join.state, 'joined')
        self.assertNotIn(3, b.absent)
        self.assertEqual(b.dropped, {})  # protocol-5 monotonic drop mask stayed 0!
        self.assertFalse(b.failed)

        # Next tick after handover: all 3 slots step together on protocol 5
        t = H + 1
        step_clocks(t)
        now += 0.03
        b.receive(state_pkt(1, t, epoch_seen[1]), p1, now)
        b.receive(state_pkt(2, t, epoch_seen[2]), p2, now)
        out = b.receive(state_pkt(3, t, 1), p3, now)
        self.assertEqual(b.released, t)
        self.assertTrue(any(p.startswith(f'NGGO|5|{token}|3|'.encode('ascii')) for _, p in out))
        self.assertFalse(b.failed)

    def test_adaptive_join_barrier_rejoin_drop_keeps_mask_clean(self):
        import struct
        sys.path.insert(0, str(ROOT / 'tools/dev'))
        import native_gate_join as ngj

        token = 'c' * 32
        b = ngj.AdaptiveJoinBarrier(
            token, absent=(), rejoin=(2,), clients=2, ticks=100, kmax=8, kmin=1, tick_hz=30,
            samples=2, measure_seconds=1.0, stall_drop_ms=2000.0, stall_report_ms=500.0,
        )
        p1, p2 = ('127.0.0.1', 6001), ('127.0.0.1', 6002)
        digest = 'd' * 64

        def state_pkt(slot, tick, epoch):
            v = 100.0 + tick / 30.0
            return f'NGSTATE|5|{token}|{slot}|{tick}|{struct.pack(">d", v).hex()}|{struct.pack(">d", v).hex()}|{digest}|2|{epoch}|'.encode('ascii')

        now = 10.0
        b.receive(state_pkt(1, 0, 0), p1, now)
        b.receive(state_pkt(2, 0, 0), p2, now)
        for _ in range(3):
            now += 0.1
            for dest, pkt in b.poll(now):
                f = pkt.decode('ascii').split('|')
                if f[0] == 'NGPING':
                    b.receive(f'NGPONG|5|{token}|{f[3]}|{f[4]}|0'.encode('ascii'), dest, now + 0.01)
        now += 0.2
        b.poll(now)
        self.assertEqual(b.released, 0)

        # Slot 2 stalls at tick 1 -> dropped as rejoinable stand-in (NOT in permanent protocol-5 mask!)
        now += 0.05
        b.receive(state_pkt(1, 1, 1), p1, now)
        now += 3.0
        out = b.poll(now)
        self.assertIn(2, b.absent)
        self.assertIn(2, b.rejoin_dropped)
        self.assertEqual(b.dropped, {})  # monotonic mask untouched -> slot 2 can hot-join back!
        self.assertTrue(any(p.startswith(b'NGDROP|5|') for _, p in out))
        self.assertEqual(b.released, 1)

        # Slot 2 can immediately request NGJOIN again!
        ans = b.receive(ngj.message('NGJOIN', token, 2, 'fedcba9876543210'), ('127.0.0.1', 6099), now)
        self.assertIn(b'|queued|', ans[0][1])

    def test_master_relay_command_combines_adaptive_and_join(self):
        from lockstep.master import relays
        recipe_bytes = json.dumps({
            'kind': 'x4ls-play-recipe', 'version': 1, 'players': 4, 'mode': 'coop',
            'window': [0, 3600], 'open': [3, 4], 'set': [], 'mixed_platform': False,
        }).encode('utf-8')
        settings = relays.recipe_settings(recipe_bytes, 4, (3, 4), adaptive=True)
        self.assertTrue(settings.adaptive)
        self.assertEqual(settings.open_slots, (3, 4))
        with tempfile.TemporaryDirectory() as tmp:
            cmd = relays.relay_command(settings, 47300, 'e' * 32, Path(tmp), '0.0.0.0', ['198.51.100.1'], Path(tmp) / 'allow.txt')
        text = ' '.join(cmd)
        self.assertIn('--adaptive', text)
        self.assertIn('--join --absent 3,4 --join-savers 1,2', text)
        self.assertIn('--tick-dynamic', text)


class Step3RecyclableVacatedSlotsTests(master_support.MasterCase):
    """Step 3: returning players reclaim their own vacated slot by name_key; new players recycle vacated slots
    once never-used dormant open slots are full; multi-rotation stability; audit fixes #1 and #3."""

    def _start_dropin_game(self, players=4, open_slots=(2, 3, 4)):
        created = self.call('POST', '/api/v1/games', {
            'name': 'Persistent Server', 'public': True, 'release': master_support.RELEASE,
            'players_max': players, 'session_sha256': master_support.SESSION_SHA,
            'open_slots': list(open_slots), 'want': 'relay',
        }, ip=master_support.HOST_IP)
        self.assertEqual(created.status, 200, created.body)
        game = created.json
        recipe = json.dumps({
            'kind': 'x4ls-play-recipe', 'version': 1, 'players': players, 'mode': 'coop',
            'window': [0, 3600], 'open': list(open_slots), 'set': [],
        }).encode('utf-8')
        for name, data in (
            ('session.json', b'{"players":4}'),
            ('session-save.xml.gz', b'fake-save'),
            ('play-recipe.json', recipe),
        ):
            r = self.call('PUT', f"/api/v1/games/{game['game_id']}/files/{name}", raw=data,
                          headers={'X-X4MP-Auth': game['secret'], 'X-X4MP-SHA256': master_support.sha256(data)})
            self.assertEqual(r.status, 200, r.body)
        started = self.call('POST', f"/api/v1/games/{game['game_id']}/start",
                            {'secret': game['secret']}, ip=master_support.HOST_IP)
        self.assertEqual(started.status, 200, started.body)
        stored = self.master.games[game['game_id']]
        from lockstep.launcher import serve
        stand_in = stored.relay.run_dir / 'stand-in-relay.log'
        stand_in.write_text('', encoding='utf-8')
        stored.relay.dropin.relay_log = serve.RelayLog(stand_in)
        return game, stored, stand_in

    def test_returning_player_reclaims_own_slot_and_new_player_recycles_when_dormant_full(self):
        game, stored, relay_log = self._start_dropin_game(players=3, open_slots=(2, 3))
        gid = game['game_id']
        alice_key = 'a' * 32
        bob_key = 'b' * 32
        charlie_key = 'c' * 32

        # Alice joins dormant slot 2
        r_a1 = self.call('POST', f'/api/v1/games/{gid}/join',
                         {'release': master_support.RELEASE, 'name': 'Alice', 'name_key': alice_key},
                         ip='198.51.100.10')
        self.assertEqual(r_a1.status, 200, r_a1.body)
        self.assertEqual(r_a1.json['slot'], 2)
        with relay_log.open('a', encoding='utf-8') as f:
            f.write('NATIVE_GATE JOIN slot=2 queued\nNATIVE_GATE JOIN slot=2 joined\n')
        self.master.read_relay(gid)

        # Alice disconnects and relay drops slot 2 -> slot 2 becomes vacated (NOT permanently gone!)
        with relay_log.open('a', encoding='utf-8') as f:
            f.write('NATIVE_GATE DROP slot=2 tick=120 waited_ms=0 remaining=1 at=2026-12-21T00:00:00Z\n')
        self.master.read_relay(gid)
        self.assertIn(2, stored.vacated_slots)
        self.assertEqual(stored.slot_keys.get(2), alice_key)

        # New player Bob joins while dormant slot 3 is still free -> Bob gets dormant slot 3 (Alice's slot 2 stays preserved!)
        r_b = self.call('POST', f'/api/v1/games/{gid}/join',
                        {'release': master_support.RELEASE, 'name': 'Bob', 'name_key': bob_key},
                        ip='198.51.100.11')
        self.assertEqual(r_b.status, 200, r_b.body)
        self.assertEqual(r_b.json['slot'], 3)
        self.assertFalse(r_b.json.get('recycled', False))
        with relay_log.open('a', encoding='utf-8') as f:
            f.write('NATIVE_GATE JOIN slot=3 queued\nNATIVE_GATE JOIN slot=3 joined\n')
        self.master.read_relay(gid)

        # Alice returns -> reclaims her OWN slot 2!
        r_a2 = self.call('POST', f'/api/v1/games/{gid}/join',
                         {'release': master_support.RELEASE, 'name': 'Alice', 'name_key': alice_key},
                         ip='198.51.100.12')
        self.assertEqual(r_a2.status, 200, r_a2.body)
        self.assertEqual(r_a2.json['slot'], 2)
        self.assertFalse(r_a2.json.get('recycled', False))
        with relay_log.open('a', encoding='utf-8') as f:
            f.write('NATIVE_GATE JOIN slot=2 queued\nNATIVE_GATE JOIN slot=2 joined\n')
        self.master.read_relay(gid)

        # Now Alice disconnects again (slot 2 vacated), and all dormant slots are taken;
        # new player Charlie joins -> cleanly recycles vacated slot 2 and takes ownership of slot_keys[2]!
        with relay_log.open('a', encoding='utf-8') as f:
            f.write('NATIVE_GATE DROP slot=2 tick=240 waited_ms=0 remaining=1,3 at=2026-12-21T00:01:00Z\n')
        self.master.read_relay(gid)

        r_c = self.call('POST', f'/api/v1/games/{gid}/join',
                        {'release': master_support.RELEASE, 'name': 'Charlie', 'name_key': charlie_key},
                        ip='198.51.100.13')
        self.assertEqual(r_c.status, 200, r_c.body)
        self.assertEqual(r_c.json['slot'], 2)
        self.assertTrue(r_c.json.get('recycled'))
        self.assertEqual(stored.slot_keys.get(2), charlie_key)

    def test_multi_rotation_join_drop_rejoin_and_grace_period(self):
        game, stored, relay_log = self._start_dropin_game(players=3, open_slots=(2, 3))
        gid = game['game_id']
        # Fill both dormant slots
        for idx, (slot, ip) in enumerate(((2, '198.51.100.20'), (3, '198.51.100.21'))):
            r = self.call('POST', f'/api/v1/games/{gid}/join',
                          {'release': master_support.RELEASE, 'name': f'P{idx}', 'name_key': f'{idx:032x}'}, ip=ip)
            self.assertEqual(r.status, 200, r.body)
            self.assertEqual(r.json['slot'], slot)
            with relay_log.open('a', encoding='utf-8') as f:
                f.write(f'NATIVE_GATE JOIN slot={slot} queued\nNATIVE_GATE JOIN slot={slot} joined\n')
        self.master.read_relay(gid)

        # Rotate 6 different players through slots 2 & 3 repeatedly
        for rot in range(6):
            slot = 2 if rot % 2 == 0 else 3
            with relay_log.open('a', encoding='utf-8') as f:
                f.write(f'NATIVE_GATE DROP slot={slot} tick={300 + rot * 50} waited_ms=0 remaining=1 at=2026-12-21T00:02:00Z\n')
            self.master.read_relay(gid)
            key = f'{100 + rot:032x}'
            r = self.call('POST', f'/api/v1/games/{gid}/join',
                          {'release': master_support.RELEASE, 'name': f'Rot{rot}', 'name_key': key},
                          ip=f'198.51.100.{30 + rot}')
            self.assertEqual(r.status, 200, r.body)
            self.assertEqual(r.json['slot'], slot)
            self.assertTrue(r.json.get('recycled'))
            self.assertEqual(stored.slot_keys.get(slot), key)
            with relay_log.open('a', encoding='utf-8') as f:
                f.write(f'NATIVE_GATE JOIN slot={slot} queued\nNATIVE_GATE JOIN slot={slot} joined\n')
            self.master.read_relay(gid)

        # Respects optional recycle_grace_s for a *different* player while still letting owner reclaim immediately
        stored.recycle_grace_s = 60.0
        owner_key = stored.slot_keys[2]
        with relay_log.open('a', encoding='utf-8') as f:
            f.write('NATIVE_GATE DROP slot=2 tick=900 waited_ms=0 remaining=1,3 at=2026-12-21T00:05:00Z\n')
        self.master.read_relay(gid)
        # Stranger blocked during grace window
        r_stranger = self.call('POST', f'/api/v1/games/{gid}/join',
                               {'release': master_support.RELEASE, 'name': 'Stranger', 'name_key': 'f' * 32},
                               ip='198.51.100.99')
        self.assertEqual(r_stranger.status, 409)
        # Returning owner reclaims immediately despite grace window!
        r_owner = self.call('POST', f'/api/v1/games/{gid}/join',
                            {'release': master_support.RELEASE, 'name': 'Owner', 'name_key': owner_key},
                            ip='198.51.100.98')
        self.assertEqual(r_owner.status, 200, r_owner.body)
        self.assertEqual(r_owner.json['slot'], 2)


class Step3AuditFixesTests(unittest.TestCase):
    """Audit fixes #1 (M.asked collision in native_gate_probe.lua) and #3 (milestone.pool_factions XML attrs)."""

    def test_milestone_pool_factions_handles_arbitrary_attribute_order_and_multiline(self):
        import gzip
        from lockstep.launcher import milestone
        xml = (
            b'<?xml version="1.0" encoding="UTF-8"?>\n'
            b'<savegame><universe><factions>\n'
            b'<faction id="x4lan_player1" active="1" known="1"/>\n'
            b'<faction active="1" known="1" id="x4lan_player2"/>\n'
            b"<faction active='1' known='1' id='x4lan_player3'/>\n"
            b'<faction active="1"\n'
            b'         known="1"\n'
            b'         id="x4lan_player4"/>\n'
            b'</factions></universe></savegame>\n'
        )
        with tempfile.TemporaryDirectory() as tmp:
            save = Path(tmp) / 'save.xml.gz'
            with gzip.open(save, 'wb') as f:
                f.write(xml)
            self.assertEqual(milestone.pool_factions(save), {1, 2, 3, 4})

    def test_probe_save_debounce_does_not_collide_with_mission_match_count(self):
        probe_text = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertIn('M.missions_asked,M.ask_failed,M.offers_asked=asked,failed,#offers', probe_text)
        self.assertNotIn('M.asked,M.ask_failed,M.offers_asked=asked,failed,#offers', probe_text)


class Step4LateInPlaceJoinTests(unittest.TestCase):
    """Step 4: late hot-joins (not just early joins) run in-place via session.join_running without restarting X4."""

    def test_session_join_running_accepts_late_snapshot_without_early_hook(self):
        from lockstep.launcher import session
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            overlay = root / 'overlay'
            (overlay / 'ui').mkdir(parents=True)
            save = root / 'j100.xml.gz'
            save.write_bytes(b'fake-save')
            calls = []

            class FakeRunning:
                def __init__(self):
                    self.view = root / 'view'
                    self.profile_id = 'p2'
                    self.proc = types.SimpleNamespace(pid=4242)
                    self.lane = 1
                    self.log_from = None

                def take(self, ov, slot, port, token, clients, host, seed, window=None, adaptive=False, snapshot=None):
                    calls.append(('take', Path(ov), slot, port, clients, host, seed, adaptive, Path(snapshot) if snapshot else None))
                    return True

                def started(self):
                    calls.append(('started',))

            running = FakeRunning()
            opts = session.JoinOptions(
                relay='127.0.0.1:47700', token='a' * 32, slot=2, clients=4, arm_at=None,
                overlay=overlay, snapshot=save, runs=root / 'runs', running=running, seed=123456, adaptive=True,
            )
            with mock.patch.object(session.extension, 'verify_overlay', lambda ov: None), \
                 mock.patch.object(session, 'monitor_play', lambda play, run_dir, r, procs, log, **kw: {'outcome': 'ok'}):
                res = session.join_running(opts, log=lambda *a: None)
            self.assertTrue(res['in_place'])
            self.assertEqual(res['snapshot'], str(save))
            self.assertEqual(calls[0][0], 'take')
            self.assertEqual(calls[0][2], 2)
            self.assertEqual(calls[0][6], 123456)
            self.assertTrue(calls[0][7])
            self.assertEqual(calls[0][8], save)
            self.assertEqual(calls[1], ('started',))


class Step4AutoSingleSlotResyncTests(unittest.TestCase):
    """Step 4: instant automatic single-slot hot-join resync on confirmed apart desync, with loop guard & fallback."""

    def _clock(self, start=1000.0):
        box = [start]
        def fn():
            return box[0]
        fn.box = box
        return fn

    def test_confirmed_single_slot_apart_desync_auto_rejoins_only_outlier_slot(self):
        from lockstep.launcher import rejoin
        clock = self._clock(1000.0)
        told_slots = []
        shown = []
        with tempfile.TemporaryDirectory() as tmp:
            w = rejoin.Watch(
                'host', Path(tmp), 900.0, log=lambda *a: None,
                tell=lambda word: True,
                where=lambda: rejoin.where_word('ABCD-EFGH', 47741, ['192.0.2.10']),
                show=lambda val: shown.append(val),
                own_relay=True, clock=clock,
                join_slots=(2, 3),
                tell_slot=lambda k, word: told_slots.append((k, word)) or True,
                join_on=True, hotjoin_auto_on=True,
                player_names={2: 'Bob', 3: 'Cara'},
            )
            # 1-tick blip: slot 2 differs then heals -> MUST NOT trigger auto hot-join resync
            w.relay_line('NATIVE_GATE DESYNC tick=50 slots=2 first=50 mismatches=1 active=3')
            w.poll()
            self.assertEqual(told_slots, [])
            clock.box[0] += 0.5
            w.relay_line('NATIVE_GATE RESYNC tick=51 mismatches=1')
            clock.box[0] += rejoin.HEAL_S + 0.1
            w.poll()
            self.assertEqual(told_slots, [])
            self.assertEqual(w.phase, 'off')

            # Confirmed persistent split on slot 2 only (slots 1 & 3 stay in sync) -> auto hot-join ONLY slot 2!
            clock.box[0] += 10.0
            w.relay_line('NATIVE_GATE DESYNC tick=200 slots=2 first=50 mismatches=2 active=3')
            w.poll()
            self.assertEqual(told_slots, [])   # still 'checking'
            clock.box[0] += rejoin.CHECK_S + 0.5
            w.poll()
            self.assertEqual(w.phase, 'joining')
            self.assertEqual([k for k, _w in told_slots], [2])   # slot 3 untouched!
            self.assertIn('0', told_slots[0][1])                 # kept word
            self.assertEqual(w.join_target_slots, (2,))
            self.assertTrue(any('Bob desynced, rejoining automatically...' in str(s.get('news', '')) for s in shown))

            # Slot 2 catches up and joins cleanly -> joincheck -> back in sync
            w.relay_line('NATIVE_GATE JOIN slot=2 joined tick=280 catch_up_s=15.0 digest_mismatches=0')
            w.poll()
            self.assertEqual(w.phase, 'joincheck')
            clock.box[0] += rejoin.JOIN_CHECK_S + 1.0
            w.poll()
            self.assertEqual(w.phase, 'play')
            self.assertEqual(w.join_count, 1)

    def test_master_relay_syncview_digests_and_host_outlier_guard(self):
        from lockstep.launcher import rejoin
        clock = self._clock(2000.0)
        told_slots = []
        with tempfile.TemporaryDirectory() as tmp:
            # Master relay (own_relay=False) with tell_slot wired: host outlier in 3-player game MUST NOT drop 2 & 3!
            w = rejoin.Watch(
                'host', Path(tmp), 1900.0, log=lambda *a: None,
                tell=lambda word: True, own_relay=False, clock=clock,
                join_slots=(2, 3), tell_slot=lambda k, word: told_slots.append((k, word)) or True,
                join_on=True, hotjoin_auto_on=True,
            )
            w.client_line(1, 'SYNCVIEW_OUT first=300 compared=300 mismatches=1 diverged=true digests=1:aaaa,2:bbbb,3:bbbb')
            w.client_line(1, 'SYNCVIEW_SPLIT kind=apart start=300 last=360 steps=60 why=stays digests=1:aaaa,2:bbbb,3:bbbb')
            w.poll()
            self.assertTrue(w.host_outlier)
            self.assertEqual(told_slots, [])   # host is outlier: do not drop in-sync peers 2 & 3!

            # Single non-host outlier on master relay -> triggers auto hot-join for slot 3 only!
            w2 = rejoin.Watch(
                'host', Path(tmp), 1900.0, log=lambda *a: None,
                tell=lambda word: True, own_relay=False, clock=clock,
                join_slots=(2, 3), tell_slot=lambda k, word: told_slots.append((k, word)) or True,
                join_on=True, hotjoin_auto_on=True,
            )
            w2.client_line(1, 'SYNCVIEW_OUT first=400 compared=400 mismatches=1 diverged=true digests=1:aaaa,2:aaaa,3:cccc')
            w2.client_line(1, 'SYNCVIEW_SPLIT kind=apart start=400 last=460 steps=60 why=stays digests=1:aaaa,2:aaaa,3:cccc')
            w2.poll()
            self.assertEqual([k for k, _w in told_slots], [3])

    def test_loop_guard_cooldown_and_max_per_window_and_opt_out(self):
        from lockstep.launcher import rejoin
        self.assertTrue(rejoin.hotjoin_resync_on({}))
        self.assertFalse(rejoin.hotjoin_resync_on({'X4MP_HOTJOIN_RESYNC': '0'}))
        clock = self._clock(5000.0)
        told_slots = []
        with tempfile.TemporaryDirectory() as tmp:
            w = rejoin.Watch(
                'host', Path(tmp), 4900.0, log=lambda *a: None,
                tell=lambda word: True, own_relay=True, clock=clock,
                join_slots=(2,), tell_slot=lambda k, word: told_slots.append((k, word)) or True,
                join_on=True, hotjoin_auto_on=True,
            )
            # Run SLOT_RESYNC_MAX auto resyncs spaced past cooldown
            for i in range(rejoin.SLOT_RESYNC_MAX):
                tick = 100 + i * 500
                w.relay_line(f'NATIVE_GATE DESYNC tick={tick} slots=2 first={tick} mismatches={i + 1} active=2')
                clock.box[0] += rejoin.CHECK_S + 0.5
                w.poll()
                self.assertEqual(len(told_slots), i + 1)
                w.relay_line(f'NATIVE_GATE JOIN slot=2 joined tick={tick + 50} catch_up_s=5.0 digest_mismatches=0')
                w.poll()
                clock.box[0] += rejoin.JOIN_CHECK_S + 1.0
                w.poll()
                clock.box[0] += rejoin.SLOT_RESYNC_COOLDOWN_S + 1.0
            # 4th split within 10 minutes: loop guard blocks automatic hot-join resync!
            w.relay_line('NATIVE_GATE DESYNC tick=3000 slots=2 first=3000 mismatches=4 active=2')
            clock.box[0] += rejoin.CHECK_S + 0.5
            w.poll()
            self.assertEqual(len(told_slots), rejoin.SLOT_RESYNC_MAX)


class Step4MasterSingleSlotResyncTests(master_support.MasterCase):
    """Step 4: master POST /api/v1/games/{id}/resync with optional slot=K writes resync-slot without restarting game."""

    def test_master_api_resync_with_slot_writes_resync_slot_and_keeps_game_running(self):
        from lockstep.master import relays
        created = self.call('POST', '/api/v1/games',
                            {'release': master_support.RELEASE, 'name': 'ResyncHost', 'players_max': 3,
                             'open_slots': [2, 3], 'public': True, 'want': 'relay', 'adaptive': True,
                             'session_sha256': 'a' * 64},
                            ip='198.51.100.1')
        self.assertEqual(created.status, 200, created.body)
        gid, secret = created.json['game_id'], created.json['secret']
        stored = self.master.games[gid]
        with tempfile.TemporaryDirectory() as tmp:
            relay_dir = Path(tmp) / 'relay-resync'
            relay_dir.mkdir(parents=True, exist_ok=True)
            stored.relay = types.SimpleNamespace(run_dir=relay_dir)
            try:
                # Single-slot resync writes 'resync-slot 2 ...' and does NOT set game.restarting
                res = self.call('POST', f'/api/v1/games/{gid}/resync',
                                {'secret': secret, 'info': '2:-:-:0', 'slot': 2}, ip='198.51.100.1')
                self.assertEqual(res.status, 200, res.body)
                self.assertFalse(stored.restarting)
                ctrl = (relay_dir / relays.CONTROL_FILE).read_text(encoding='ascii')
                self.assertIn('resync-slot 2 2:-:-:0\n', ctrl)
                # Host slot itself is rejected cleanly
                bad = self.call('POST', f'/api/v1/games/{gid}/resync',
                                {'secret': secret, 'info': '2:-:-:0', 'slot': 1}, ip='198.51.100.1')
                self.assertEqual(bad.status, 400)
            finally:
                stored.relay = None


class Step4KeptReturnAuditFixTests(unittest.TestCase):
    """Audit Fix #2 (#10): kept-return verifies kept_game_id, rejects substituted slot, and CANCEL clears kept state."""

    def test_kept_return_joins_the_successor_as_a_new_round_and_rejects_a_substituted_slot(self):
        from lockstep.launcher import netjoin, netplay, rejoin
        orig = {'role': 'join', 'game_id': 'aaaa1111', 'slot': 2, 'save_sha256': 'a' * 64}
        kept = rejoin.next_info({'rejoin': {'role': 'join', 'where': {'kept': True}}}, orig, lambda t: None)
        self.assertEqual(kept['kept_game_id'], 'aaaa1111')
        self.assertEqual(kept['kept_slot'], 2)

        def make_job(info):
            job = netjoin.JoinJob.__new__(netjoin.JoinJob)
            cfg = netplay.FlowConfig(kit=None, release='r', rejoin=info)
            job.flow = types.SimpleNamespace(
                config=cfg, net={},
                log=lambda *a: None, name_key=lambda: 'k' * 32, chat_name=lambda: 'Bob', launcher_id=lambda: 'l1'
            )
            job.show = lambda *a, **kw: None
            job.check = lambda: None
            job.sleep = lambda s: None
            return job

        # The code went to the host's next round: joined as after a whole Resync, nothing of the kept return goes with it
        # (28 Dec: refused, and the host's next round waited for this player)
        job = make_job(dict(kept))
        code_master = types.SimpleNamespace(code=lambda c: {'game_id': 'bbbb2222', 'name': 'Successor'})
        self.assertEqual(job.look_up(code_master, 'ABCD-EFGH', None, None)['game_id'], 'bbbb2222')
        self.assertEqual((job.kept_slot(), job.kept_game_id(), job.rejoin_game_id()), (0, '', 'aaaa1111'))

        # Master substitutes slot 3 when returning to kept slot 2 -> leaves slot 3 and refuses!
        left = []
        job2 = make_job(kept)
        job2.leave = lambda g: left.append(g['ticket'])
        files = {name: {'size': 1, 'sha256': 'c' * 64} for name in ('session.xml.gz', 'play-recipe.json', 'session.json')}
        sub_master = types.SimpleNamespace(
            join=lambda gid, rel, code=None, **extra: {'ticket': '1' * 32, 'slot': 3, 'files': files, 'late': True}
        )
        with self.assertRaises(netplay.JobFailed) as err2:
            job2.master_join(sub_master, 'aaaa1111', 'ABCD-EFGH')
        self.assertIn('slot in the kept game', ' '.join(err2.exception.lines))
        self.assertEqual(left, ['1' * 32])

    def test_cancel_clears_kept_rejoin_state_in_loading_and_idle(self):
        from lockstep.launcher import netplay
        cfg = netplay.FlowConfig(kit=None, release='r', rejoin={'kept': True, 'kept_slot': 2, 'kept_game_id': 'aaaa1111'})
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.config = cfg
        flow.clear_rejoin()
        self.assertIsNone(flow.config.rejoin)


class Step5StartPickerProtocolTests(unittest.TestCase):
    """Step 5: deterministic OP_START_PICK wire record (Python + LuaJIT bit-for-bit) and relay NGJOIN validation."""

    def test_op_start_pick_python_and_luajit_bit_for_bit_parity(self):
        from lupa.luajit21 import LuaRuntime
        sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
        import native_gate_join as ngj

        hex_py = ngj.encode_record(ngj.OP_START_PICK, 3, 2500, start='x4ep1_gamestart_terran1', fresh=True)
        dec_py = ngj.decode_record(hex_py)
        self.assertEqual(dec_py, {'op': 'start_pick', 'slot': 3, 'tick': 2500, 'start': 'x4ep1_gamestart_terran1', 'fresh': True})

        # Fail-closed on invalid start IDs
        for bad_start in ('BAD_UPPER', '../escape', 'a b', 'x' * 65):
            with self.assertRaises(ngj.JoinError):
                ngj.encode_record(ngj.OP_START_PICK, 2, 100, start=bad_start)

        # LuaJIT parity & client apply
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute((ROOT / 'tools/dev/native_gate_join_core.lua').read_text(encoding='utf-8'))
        hex_lua = lua.eval("X4LAN_JOIN_CORE.encode({op='start_pick',slot=3,tick=2500,start='x4ep1_gamestart_terran1',fresh=true})")
        self.assertEqual(hex_lua, hex_py)
        dec_lua = lua.eval(f"X4LAN_JOIN_CORE.decode('{hex_py}')")
        self.assertEqual((dec_lua['op'], dec_lua['slot'], dec_lua['tick'], dec_lua['start'], dec_lua['fresh']),
                         ('start_pick', 3, 2500, 'x4ep1_gamestart_terran1', True))

        # Apply through X4LAN_JOIN_CORE.client: valid slot invokes callback; spoofed slot refused!
        events = []
        logs = []
        client = lua.eval("""
            function(log_fn, pick_fn)
                return X4LAN_JOIN_CORE.client({
                    slot=1, log=function(s) log_fn(s) end, arm=function() return true end,
                    result=function() return nil end, handover=function() end,
                    start_pick=function(k, h, s, f) pick_fn(k, h, s, f) end
                })
            end
        """)(logs.append, lambda k, h, s, f: events.append((k, h, s, f)))
        # Slot 3 carries slot 3's OP_START_PICK -> accepted
        inputs = lua.table_from(['', '', hex_py])
        client.apply(2490, inputs, 3)
        self.assertEqual(events, [(3, 2500, 'x4ep1_gamestart_terran1', True)])
        # Slot 2 tries to spoof slot 3's OP_START_PICK -> refused!
        spoof = lua.table_from(['', hex_py, ''])
        client.apply(2491, spoof, 3)
        self.assertEqual(len(events), 1)
        self.assertEqual(client.refusals, 1)

    def test_relay_ngjoin_validates_start_and_schedules_op_start_pick_before_handover(self):
        import struct
        sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
        import native_gate_join as ngj

        token = 'b' * 32
        barrier = ngj.AdaptiveJoinBarrier(
            token, absent=(2,), clients=2, tick_hz=30, kmin=1, kmax=2, ticks=500,
            samples=2, measure_seconds=0.5,
            join_options={'savers': [1], 'lead': 2, 'handover_lead': 2, 'handover_gap': 10},
        )
        barrier.allowed_starts = frozenset({'x4ep1_gamestart_discover', 'x4ep1_gamestart_terran1'})
        # Boot tick 0 + RTT probe so protocol-5 schedule is established
        p1 = ('127.0.0.1', 5001)
        g0 = struct.pack('>d', 100.0).hex()
        barrier.receive(f'NGSTATE|5|{token}|1|0|{g0}|{g0}|{"d" * 64}|2|0|'.encode('ascii'), p1, 1.0)
        now = 1.0
        for _ in range(3):
            now += 0.1
            for dest, pkt in barrier.poll(now):
                f = pkt.decode('ascii').split('|')
                if f[0] == 'NGPING':
                    barrier.receive(f'NGPONG|5|{token}|{f[3]}|{f[4]}|0'.encode('ascii'), dest, now + 0.01)
        now += 0.6
        barrier.poll(now)
        self.assertTrue(barrier.schedule.entries)

        # Invalid/unknown start -> refused fail-closed with bad_start!
        bad_msg = ngj.message('NGJOIN', token, 2, '1' * 16, 'not_a_valid_start', '0')
        out_bad = barrier.receive(bad_msg, ('127.0.0.1', 5002), now + 0.1)
        self.assertEqual(len(out_bad), 1)
        self.assertIn(b'|failed|0|0|0|-|bad_start', out_bad[0][1])

        # Valid start + fresh=1 -> accepted, stored on JoinCoordinator, and scheduled deterministically before HANDOVER!
        ok_msg = ngj.message('NGJOIN', token, 2, '2' * 16, 'x4ep1_gamestart_terran1', '1')
        out_ok = barrier.receive(ok_msg, ('127.0.0.1', 5002), now + 0.2)
        self.assertIn(b'|queued|', out_ok[0][1])
        self.assertEqual(barrier.join.start_pick, 'x4ep1_gamestart_terran1')
        self.assertTrue(barrier.join.fresh)

        # Simulate catch-up ready for handover -> verifies OP_START_PICK scheduled at placed and OP_HANDOVER at placed+1
        barrier.join.state = 'catching_up'
        barrier.join.joiner_tick = barrier.released
        barrier.join.catchup_started = now + 0.2
        scheduled = []
        orig_sched = barrier.schedule_control
        def capture_sched(slot, rec, at=None):
            scheduled.append((slot, ngj.decode_record(rec), at))
            return orig_sched(slot, rec, at)
        barrier.schedule_control = capture_sched
        barrier.join.consider_handover(now + 1.0)
        self.assertEqual(len(scheduled), 2)
        self.assertEqual(scheduled[0][1]['op'], 'start_pick')
        self.assertEqual(scheduled[0][1]['start'], 'x4ep1_gamestart_terran1')
        self.assertTrue(scheduled[0][1]['fresh'])
        self.assertEqual(scheduled[1][1]['op'], 'handover')
        self.assertEqual(scheduled[1][2], scheduled[0][2] + 1)
        self.assertEqual(scheduled[0][1]['tick'], scheduled[1][1]['tick'])


class Step5MasterAndLanStartPickerTests(master_support.MasterCase):
    """Step 5: Master & LAN start picker validation, returning player Resume vs Start Fresh."""

    def test_master_join_start_picker_fail_closed_and_returning_resume_vs_fresh(self):
        from lockstep.master import relays
        created = self.call('POST', '/api/v1/games',
                            {'release': master_support.RELEASE, 'name': 'StartPicker', 'players_max': 4,
                             'open_slots': [2, 3, 4], 'public': True, 'want': 'relay', 'adaptive': True,
                             'gamestart': 'x4ep1_gamestart_discover', 'session_sha256': 'a' * 64},
                            ip='198.51.100.1')
        self.assertEqual(created.status, 200, created.body)
        gid = created.json['game_id']
        stored = self.master.games[gid]
        stored.state = 'started'
        stored.allowed_starts = ('x4ep1_gamestart_discover', 'x4ep1_gamestart_terran1', 'x4ep1_gamestart_fight')
        alice_key = 'a' * 32

        # Invalid start format -> 400 bad_start
        bad1 = self.call('POST', f'/api/v1/games/{gid}/join',
                         {'release': master_support.RELEASE, 'name': 'Alice', 'name_key': alice_key,
                          'start': 'BAD!START'}, ip='198.51.100.10')
        self.assertEqual(bad1.status, 400)
        # Unknown start not in allowed_starts -> 400 bad_start
        bad2 = self.call('POST', f'/api/v1/games/{gid}/join',
                         {'release': master_support.RELEASE, 'name': 'Alice', 'name_key': alice_key,
                          'start': 'x4ep1_gamestart_nonexistent'}, ip='198.51.100.10')
        self.assertEqual(bad2.status, 400)

        # Hot-joiner Alice picks a different start than host -> accepted on slot 2!
        r1 = self.call('POST', f'/api/v1/games/{gid}/join',
                       {'release': master_support.RELEASE, 'name': 'Alice', 'name_key': alice_key,
                        'start': 'x4ep1_gamestart_terran1'}, ip='198.51.100.10')
        self.assertEqual(r1.status, 200, r1.body)
        self.assertEqual(r1.json['slot'], 2)
        self.assertEqual(r1.json.get('start'), 'x4ep1_gamestart_terran1')

        # Alice disconnects -> slot 2 is vacated (owned by alice_key)
        stored.players.pop(2, None)
        stored.vacated_slots[2] = time.monotonic()

        # Alice rejoins with default Resume (fresh=False) -> reclaims her OWN slot 2!
        r_resume = self.call('POST', f'/api/v1/games/{gid}/join',
                             {'release': master_support.RELEASE, 'name': 'Alice', 'name_key': alice_key},
                             ip='198.51.100.11')
        self.assertEqual(r_resume.status, 200, r_resume.body)
        self.assertEqual(r_resume.json['slot'], 2)
        self.assertFalse(r_resume.json.get('fresh', False))

        # Alice disconnects again and rejoins with Start Fresh + new start -> gets fresh dormant slot 3!
        stored.players.pop(2, None)
        stored.vacated_slots[2] = time.monotonic()
        r_fresh = self.call('POST', f'/api/v1/games/{gid}/join',
                            {'release': master_support.RELEASE, 'name': 'Alice', 'name_key': alice_key,
                             'fresh': True, 'start': 'x4ep1_gamestart_fight'},
                            ip='198.51.100.12')
        self.assertEqual(r_fresh.status, 200, r_fresh.body)
        self.assertEqual(r_fresh.json['slot'], 3)
        self.assertTrue(r_fresh.json.get('fresh'))
        self.assertEqual(r_fresh.json.get('start'), 'x4ep1_gamestart_fight')
        self.assertNotIn(2, stored.slot_keys)   # old slot claim cleanly released!


class Step5LauncherAndLobbyLuaTests(unittest.TestCase):
    """Step 5: netplay request parsing, netcli --start/--fresh, and native_gate_lobby.lua Join UI."""

    def test_netplay_parse_request_and_netcli_join_modifiers(self):
        # Round-trip all join kinds with start + fresh
        for text, kind, start, fresh in (
            ('JOINCODE|K7QX-3FNA|start=x4ep1_gamestart_terran1|fresh=1', 'JOINCODE', 'x4ep1_gamestart_terran1', True),
            ('JOINGAME|0123456789abcdef|start=x4ep1_gamestart_fight', 'JOINGAME', 'x4ep1_gamestart_fight', False),
            ('JOINLAN|2|fresh=1', 'JOINLAN', '', True),
            ('JOIN|start=x4ep1_gamestart_discover|fresh=1', 'JOIN', 'x4ep1_gamestart_discover', True),
        ):
            req = netplay.parse_request(text)
            self.assertIsNotNone(req, text)
            self.assertEqual((req.kind, req.start, req.fresh), (kind, start, fresh))
            self.assertEqual(netplay.request_text(req), text)

        # Fail-closed on bad start / unknown modifier
        self.assertIsNone(netplay.parse_request('JOINCODE|K7QX-3FNA|start=BAD!'))
        self.assertIsNone(netplay.parse_request('JOINCODE|K7QX-3FNA|bogus=1'))
        self.assertIsNone(netplay.parse_request('JOINGAME|0123456789abcdef|fresh=2'))

        # netcli.join_request with --start and --fresh
        ns = argparse.Namespace(code='K7QX-3FNA', address=None, game_id=None, start='x4ep1_gamestart_terran1', fresh=True)
        self.assertEqual(netcli.join_request(ns), 'JOINCODE|K7QX-3FNA|start=x4ep1_gamestart_terran1|fresh=1')
        bad_ns = argparse.Namespace(code='K7QX-3FNA', address=None, game_id=None, start='INVALID!', fresh=False)
        with self.assertRaises(SystemExit):
            netcli.join_request(bad_ns)

    def test_native_gate_lobby_lua_join_start_and_fresh_suffix(self):
        import test_native_gate_lobby_page as lobby_page
        page = lobby_page.Page()
        lua, g = page.start()
        # Default: join_suffix is empty -> backward compatible
        self.assertEqual(lua.eval('X4LAN_LOBBY.join_suffix()'), '')
        lua.execute("X4LAN_LOBBY.state = {phase = 'idle', lines = {}}")
        lua.execute("X4LAN_LOBBY.form.code = 'K7QX-3FNA'")
        lua.execute("X4LAN_LOBBY.form.join_start = 'x4ep1_gamestart_terran1'")
        lua.execute("X4LAN_LOBBY.form.join_fresh = true")
        self.assertEqual(lua.eval('X4LAN_LOBBY.join_suffix()'), '|start=x4ep1_gamestart_terran1|fresh=1')
        lua.execute("X4LAN_LOBBY.join_typed()")
        self.assertIn('JOINCODE|K7QX-3FNA|start=x4ep1_gamestart_terran1|fresh=1', page.requests(g))

    def test_probe_allows_hotjoin_with_protocol5_adaptive_lookahead(self):
        """22 Dec: commit 1d414f2002 enabled protocol-5 adaptive hot-join via X4MJ SEC_ADAPT,
        so native_gate_probe.lua must not reject native_gate_join when native_gate_lookahead == 'adaptive'."""
        probe = (Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        idx = probe.index('if cfg.native_gate_join then')
        guard = probe[idx:idx + 400]
        self.assertNotIn("cfg.native_gate_lookahead~='adaptive'", guard)
        self.assertIn('not cfg.native_gate_wire_crypto', guard)
        self.assertIn('not cfg.native_gate_peer_window', guard)


if __name__ == '__main__':
    unittest.main()
